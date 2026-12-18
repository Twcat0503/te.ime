//! Reaching a hub (docs/adr/0028-sync-plugin.md). `http://` goes through the standard library
//! and only to addresses on the user's own networks; `https://` goes through the system's
//! `curl`, so te-sync carries no TLS code of its own. The hub secret travels in the
//! `Authorization` header, given to curl on its standard input, never on its command line.

use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::crypto::{hex, random};

/// A body past this is not one te-sync sent.
pub const MAX_BODY: usize = 16 << 20;
const MAX_HEAD: usize = 16 * 1024;
const TIMEOUT: Duration = Duration::from_secs(60);
/// Lets tests drive curl against a hub on loopback, which serves plain HTTP.
const CURL_FOR_HTTP: &str = "TE_SYNC_CURL_FOR_HTTP";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Url {
    pub https: bool,
    pub host: String,
    pub port: u16,
    /// The path before `/v1`, without a trailing `/`.
    pub base: String,
}

impl Url {
    pub fn parse(text: &str) -> Result<Url, String> {
        let bad = || format!("網址不正確：{text}");
        let (https, rest) = if let Some(rest) = text.strip_prefix("https://") {
            (true, rest)
        } else if let Some(rest) = text.strip_prefix("http://") {
            (false, rest)
        } else {
            return Err("網址要以 https:// 或 http:// 開頭".to_owned());
        };
        if text
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '"' || c == '\\')
        {
            return Err(bad());
        }
        let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        if authority.contains('@') || path.contains(['?', '#']) {
            return Err(bad());
        }
        let (host, port) = if let Some(inner) = authority.strip_prefix('[') {
            let (host, after) = inner.split_once(']').ok_or_else(bad)?;
            (host, after.strip_prefix(':'))
        } else {
            match authority.rsplit_once(':') {
                Some((host, port)) => (host, Some(port)),
                None => (authority, None),
            }
        };
        let port = match port {
            Some(port) => port.parse().map_err(|_| bad())?,
            None if https => 443,
            None => 80,
        };
        if host.is_empty() {
            return Err(bad());
        }
        Ok(Url {
            https,
            host: host.to_owned(),
            port,
            base: path.trim_end_matches('/').to_owned(),
        })
    }

    fn origin(&self) -> String {
        let scheme = if self.https { "https" } else { "http" };
        if self.host.contains(':') {
            format!("{scheme}://[{}]:{}", self.host, self.port)
        } else {
            format!("{scheme}://{}:{}", self.host, self.port)
        }
    }
}

/// Addresses of the user's own networks: loopback, private, shared (CGNAT, as Tailscale uses),
/// link-local and unique local.
pub fn is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || (a == 100 && (64..128).contains(&b))
        }
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => is_private(IpAddr::V4(v4)),
            None => {
                let first = v6.segments()[0];
                v6.is_loopback() || first & 0xfe00 == 0xfc00 || first & 0xffc0 == 0xfe80
            }
        },
    }
}

/// A secret goes into a header: printable ASCII without spaces.
pub fn valid_secret(secret: &str) -> bool {
    (16..=256).contains(&secret.len())
        && secret
            .bytes()
            .all(|b| b.is_ascii_graphic() && b != b'"' && b != b'\\')
}

#[derive(Debug)]
pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

#[derive(Debug)]
pub struct Client {
    url: Url,
    secret: String,
    /// For curl's request and response bodies: this device's private folder.
    temp: PathBuf,
    /// curl also for `http://`, to test the path `https://` takes against a hub on loopback.
    curl_for_http: bool,
}

impl Client {
    pub fn new(url: &str, secret: &str, temp: &Path) -> Result<Client, String> {
        let url = Url::parse(url)?;
        if !valid_secret(secret) {
            return Err("hub 密鑰不正確".to_owned());
        }
        Ok(Client {
            url,
            secret: secret.to_owned(),
            temp: temp.to_path_buf(),
            curl_for_http: std::env::var_os(CURL_FOR_HTTP).is_some(),
        })
    }

    /// `path` starts with `/v1/`.
    pub fn request(&self, method: &str, path: &str, body: Option<&[u8]>) -> io::Result<Response> {
        let path = format!("{}{path}", self.url.base);
        if self.url.https || self.curl_for_http {
            if !self.url.https {
                self.private_address()?;
            }
            return self.curl(method, &path, body);
        }
        let address = self.private_address()?;
        self.plain(address, method, &path, body)
    }

    fn private_address(&self) -> io::Result<SocketAddr> {
        let addresses: Vec<SocketAddr> = (self.url.host.as_str(), self.url.port)
            .to_socket_addrs()?
            .collect();
        match addresses.first() {
            Some(first) if addresses.iter().all(|a| is_private(a.ip())) => Ok(*first),
            Some(_) => Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "http:// 只能連到自己網路裡的 hub；網際網路上的請用 https://",
            )),
            None => Err(io::ErrorKind::NotFound.into()),
        }
    }

    fn plain(
        &self,
        address: SocketAddr,
        method: &str,
        path: &str,
        body: Option<&[u8]>,
    ) -> io::Result<Response> {
        let mut stream = TcpStream::connect_timeout(&address, TIMEOUT)?;
        stream.set_read_timeout(Some(TIMEOUT))?;
        stream.set_write_timeout(Some(TIMEOUT))?;
        let body = body.unwrap_or_default();
        let host = self.url.origin();
        let host = host.split_once("://").map_or(host.as_str(), |(_, h)| h);
        let head = format!(
            "{method} {path} HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {}\r\n\
             Content-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            self.secret,
            body.len()
        );
        stream.write_all(head.as_bytes())?;
        stream.write_all(body)?;
        stream.flush()?;
        let mut bytes = Vec::new();
        stream
            .take((MAX_BODY + MAX_HEAD) as u64)
            .read_to_end(&mut bytes)?;
        parse_response(&bytes)
    }

    fn curl(&self, method: &str, path: &str, body: Option<&[u8]>) -> io::Result<Response> {
        std::fs::create_dir_all(&self.temp)?;
        let name = hex(&random::<8>()?);
        let output = self.temp.join(format!("response-{name}.tmp"));
        let input = self.temp.join(format!("request-{name}.tmp"));
        let result = (|| {
            let protocols = if self.curl_for_http {
                "=http,https"
            } else {
                "=https"
            };
            let mut config = vec![
                format!("url = {}", quote(&format!("{}{path}", self.url.origin()))),
                format!("request = {}", quote(method)),
                format!(
                    "header = {}",
                    quote(&format!("Authorization: Bearer {}", self.secret))
                ),
                format!("output = {}", quote(&output.to_string_lossy())),
                format!("write-out = {}", quote("%{http_code}")),
                format!("proto = {}", quote(protocols)),
                format!("max-time = {}", TIMEOUT.as_secs() * 2),
                "silent".to_owned(),
                "show-error".to_owned(),
            ];
            if let Some(body) = body {
                crate::state::write_private(&input, body)?;
                config.push(format!(
                    "header = {}",
                    quote("Content-Type: application/octet-stream")
                ));
                config.push(format!(
                    "data-binary = {}",
                    quote(&format!("@{}", input.to_string_lossy()))
                ));
            }
            let mut child = Command::new("curl")
                .args(["--config", "-"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|error| match error.kind() {
                    io::ErrorKind::NotFound => io::Error::new(
                        io::ErrorKind::NotFound,
                        "找不到 curl：https:// 需要系統的 curl",
                    ),
                    _ => error,
                })?;
            let mut stdin = child.stdin.take().ok_or_else(|| io::Error::other("curl"))?;
            stdin.write_all((config.join("\n") + "\n").as_bytes())?;
            drop(stdin);
            let finished = child.wait_with_output()?;
            if !finished.status.success() {
                let reason = String::from_utf8_lossy(&finished.stderr);
                let reason = reason.lines().next().unwrap_or_default().trim();
                return Err(io::Error::other(format!("無法連線到 hub：{reason}")));
            }
            let status = String::from_utf8_lossy(&finished.stdout)
                .trim()
                .parse()
                .map_err(|_| io::Error::other("curl 沒有回報狀態"))?;
            let body = match std::fs::read(&output) {
                Ok(body) => body,
                Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
                Err(error) => return Err(error),
            };
            if body.len() > MAX_BODY {
                return Err(io::ErrorKind::InvalidData.into());
            }
            Ok(Response { status, body })
        })();
        let _ = std::fs::remove_file(&output);
        let _ = std::fs::remove_file(&input);
        result
    }
}

/// A value in curl's configuration syntax.
fn quote(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

fn parse_response(bytes: &[u8]) -> io::Result<Response> {
    let bad = || io::Error::new(io::ErrorKind::InvalidData, "hub 的回應不正確");
    let end = find(bytes, b"\r\n\r\n").ok_or_else(bad)?;
    let head = std::str::from_utf8(&bytes[..end]).map_err(|_| bad())?;
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .and_then(|line| line.split(' ').nth(1))
        .and_then(|code| code.parse().ok())
        .ok_or_else(bad)?;
    let mut body = bytes[end + 4..].to_vec();
    if let Some(len) = header(lines, "content-length").and_then(|v| v.parse::<usize>().ok()) {
        if body.len() < len {
            return Err(bad());
        }
        body.truncate(len);
    }
    Ok(Response { status, body })
}

pub fn header<'a>(lines: impl Iterator<Item = &'a str>, name: &str) -> Option<&'a str> {
    lines
        .filter_map(|line| line.split_once(':'))
        .find(|(key, _)| key.trim().eq_ignore_ascii_case(name))
        .map(|(_, value)| value.trim())
}

pub fn find(bytes: &[u8], needle: &[u8]) -> Option<usize> {
    bytes.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_are_read_with_their_defaults() {
        let url = Url::parse("https://hub.example.org/te/").unwrap();
        assert_eq!(
            (url.https, url.host.as_str(), url.port, url.base.as_str()),
            (true, "hub.example.org", 443, "/te")
        );
        let url = Url::parse("http://[fd00::1]:7651").unwrap();
        assert_eq!(
            (url.host.as_str(), url.port, url.base.as_str()),
            ("fd00::1", 7651, "")
        );
        assert_eq!(url.origin(), "http://[fd00::1]:7651");
        for bad in [
            "ftp://x",
            "https://user@host/",
            "https://host/a?b",
            "https://:80/",
            "https://host:port/",
            "https://ho st/",
            "https://host/\"",
        ] {
            assert!(Url::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_own_networks_are_private() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "192.168.0.10",
            "172.16.5.4",
            "100.100.1.1",
            "169.254.1.1",
            "::1",
            "fd12::1",
            "fe80::1",
            "::ffff:192.168.1.1",
        ] {
            assert!(is_private(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "100.128.0.1", "2001:db8::1", "::ffff:1.1.1.1"] {
            assert!(!is_private(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn curl_carries_requests_when_installed() {
        let data = std::env::temp_dir().join(format!("te-sync-curl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let curl = Command::new("curl").arg("--version").output();
        if !curl.is_ok_and(|output| output.status.success()) {
            eprintln!("curl not installed: the path https:// takes is not tested");
            return;
        }
        let (url, secret) = crate::hub::tests::start(&data);
        let mut client = Client::new(&url, &secret, &data.join("client")).unwrap();
        client.curl_for_http = true;
        let body = vec![0u8, 0xff, b'"', b'\\', b'\n'];
        let put = client
            .request("PUT", "/v1/items/x.tesync", Some(&body))
            .unwrap();
        assert_eq!(put.status, 204);
        let got = client.request("GET", "/v1/items/x.tesync", None).unwrap();
        assert_eq!((got.status, got.body), (200, body));
        assert_eq!(
            client
                .request("GET", "/v1/items/none.tesync", None)
                .unwrap()
                .status,
            404
        );
        // Nothing of the request is left behind
        let left = std::fs::read_dir(data.join("client")).unwrap().count();
        assert_eq!(left, 0);
        std::fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn responses_and_secrets_are_checked() {
        let response =
            parse_response(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nabcdef").unwrap();
        assert_eq!(
            (response.status, response.body.as_slice()),
            (200, b"abc".as_slice())
        );
        assert!(parse_response(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nabc").is_err());
        assert!(parse_response(b"garbage").is_err());
        assert!(valid_secret("0123456789abcdef0123"));
        assert!(!valid_secret("short") && !valid_secret("has a space in it ok"));
        assert_eq!(quote(r#"C:\a "b""#), r#""C:\\a \"b\"""#);
    }
}
