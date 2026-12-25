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
/// The settings window waits for te-sync, so an address nobody answers at is given up early.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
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
            return Err(
                "網址要以 https:// 或 http:// 開頭，例如 http://192.168.1.10:7651".to_owned(),
            );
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
            match after.strip_prefix(':') {
                None if !after.is_empty() => return Err(bad()),
                port => (host, port),
            }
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
        if host.parse::<IpAddr>().is_ok_and(|ip| ip.is_unspecified()) {
            return Err(format!(
                "{host} 不是可以連線的位址：請填 hub 那台裝置的 IP 位址"
            ));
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

pub const BAD_SECRET: &str = "hub 密鑰格式不正確：要 16 到 256 個半形英數字或符號，中間沒有空白";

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
            return Err(BAD_SECRET.to_owned());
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
        self.send(method, path, body, true)
    }

    /// Whether a hub answers at this address, asked without the secret: a mistyped address does
    /// not learn it, and a site that is no hub is not taken for a hub without a group.
    pub fn check_hub(&self) -> io::Result<()> {
        let response = self.send("GET", "/v1/health", None, false)?;
        match response.status {
            200 if response.body.trim_ascii() == b"ok" => Ok(()),
            status @ (300..=399 | 500..=599) => Err(status_error(status)),
            _ => Err(io::Error::new(io::ErrorKind::InvalidData, NOT_A_HUB)),
        }
    }

    fn send(
        &self,
        method: &str,
        path: &str,
        body: Option<&[u8]>,
        with_secret: bool,
    ) -> io::Result<Response> {
        let path = format!("{}{path}", self.url.base);
        if self.url.https || self.curl_for_http {
            if !self.url.https {
                self.private_addresses()?;
            }
            return self.curl(method, &path, body, with_secret);
        }
        let addresses = self.private_addresses()?;
        let exchange = || {
            let stream = self.connect(&addresses)?;
            self.plain(stream, method, &path, body, with_secret)
        };
        match exchange() {
            // Linux before 6.19 now and then resets a connection it has just accepted, whatever
            // the hub does. Asking again is safe: items are only read, or written whole.
            Err(error) if error.kind() == io::ErrorKind::ConnectionReset => exchange(),
            result => result,
        }
    }

    /// Only these are ever connected to. A name may have a public address too, as machines on
    /// a home network with IPv6 do. IPv4 first: `te-sync hub serve` listens on it unless told
    /// otherwise, and Windows takes two seconds to report a refused `localhost` over IPv6.
    fn private_addresses(&self) -> io::Result<Vec<SocketAddr>> {
        let found: Vec<SocketAddr> = (self.url.host.as_str(), self.url.port)
            .to_socket_addrs()
            .map_err(|_| self.unknown_host())?
            .collect();
        if found.is_empty() {
            return Err(self.unknown_host());
        }
        let mut private: Vec<SocketAddr> =
            found.into_iter().filter(|a| is_private(a.ip())).collect();
        if private.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "http:// 只能連到自己網路裡的 hub：網際網路上的請用 https://",
            ));
        }
        private.sort_by_key(|a| a.is_ipv6());
        Ok(private)
    }

    fn unknown_host(&self) -> io::Error {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!("找不到「{}」：請檢查 hub 網址", self.url.host),
        )
    }

    fn connect(&self, addresses: &[SocketAddr]) -> io::Result<TcpStream> {
        let mut failure = self.unknown_host();
        for address in addresses {
            match TcpStream::connect_timeout(address, CONNECT_TIMEOUT) {
                Ok(stream) => return Ok(stream),
                Err(error) => failure = connect_error(&error),
            }
        }
        Err(failure)
    }

    fn plain(
        &self,
        mut stream: TcpStream,
        method: &str,
        path: &str,
        body: Option<&[u8]>,
        with_secret: bool,
    ) -> io::Result<Response> {
        stream.set_read_timeout(Some(TIMEOUT))?;
        stream.set_write_timeout(Some(TIMEOUT))?;
        let body = body.unwrap_or_default();
        let host = self.url.origin();
        let host = host.split_once("://").map_or(host.as_str(), |(_, h)| h);
        let head = format!(
            "{method} {path} HTTP/1.1\r\nHost: {host}\r\n{}\
             Content-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            if with_secret {
                format!("Authorization: Bearer {}\r\n", self.secret)
            } else {
                String::new()
            },
            body.len()
        );
        let mut bytes = Vec::new();
        let exchanged = (|| {
            stream.write_all(head.as_bytes())?;
            stream.write_all(body)?;
            stream.flush()?;
            stream
                .take((MAX_BODY + MAX_HEAD) as u64)
                .read_to_end(&mut bytes)
        })();
        exchanged.map_err(|error| exchange_error(&error))?;
        parse_response(&bytes)
    }

    fn curl(
        &self,
        method: &str,
        path: &str,
        body: Option<&[u8]>,
        with_secret: bool,
    ) -> io::Result<Response> {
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
                format!("output = {}", quote(&output.to_string_lossy())),
                format!("write-out = {}", quote("%{http_code}")),
                format!("proto = {}", quote(protocols)),
                format!("connect-timeout = {}", CONNECT_TIMEOUT.as_secs()),
                format!("max-time = {}", TIMEOUT.as_secs() * 2),
                "silent".to_owned(),
                "show-error".to_owned(),
            ];
            if with_secret {
                config.push(format!(
                    "header = {}",
                    quote(&format!("Authorization: Bearer {}", self.secret))
                ));
            }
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
                return Err(self.curl_error(finished.status.code(), &reason));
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

impl Client {
    fn curl_error(&self, code: Option<i32>, reason: &str) -> io::Error {
        let reason = reason.lines().next().unwrap_or_default().trim();
        let is_about = |words: &[&str]| words.iter().any(|word| reason.contains(word));
        match code {
            Some(6) => self.unknown_host(),
            Some(7) => io::Error::new(io::ErrorKind::ConnectionRefused, REFUSED),
            // Schannel reports a bad certificate as a failed handshake (35).
            Some(35 | 51 | 58 | 60)
                if code != Some(35)
                    || is_about(&["CERT", "certificate", "UNTRUSTED", "WRONG_PRINCIPAL"]) =>
            {
                io::Error::other(
                    "hub 的 HTTPS 憑證無法驗證：請確認網址和憑證上的名稱相同，憑證沒有過期",
                )
            }
            Some(35) => io::Error::other(NO_TLS),
            Some(28) if is_about(&["SSL", "TLS"]) => io::Error::other(NO_TLS),
            Some(28) => io::Error::new(io::ErrorKind::TimedOut, NO_ANSWER),
            _ => io::Error::other(format!("無法連線到 hub：{reason}")),
        }
    }
}

const NOT_A_HUB: &str = "這個網址不是 te-sync hub：請檢查網址與埠號，後面不要加 /v1";
const NO_TLS: &str =
    "無法建立 HTTPS 連線：te-sync hub serve 本身只有 http://，https:// 要經過反向代理";
const REFUSED: &str =
    "無法連線到 hub：請確認 hub 已啟動、有開放給其他裝置（--listen），網址與埠號正確（預設 7651）";
const NO_ANSWER: &str = "無法連線到 hub：對方沒有回應，請確認兩台裝置在同一個網路或 VPN，而且 hub 那台的防火牆允許這個埠";
/// macOS 15 and later ask before a program may reach the local network, and a refusal looks
/// like a missing route.
const UNREACHABLE: &str = if cfg!(target_os = "macos") {
    "無法連線到 hub：請檢查網路或 VPN，並在「系統設定 → 隱私權與安全性 → 區域網路」允許 te.ime 與 te-sync"
} else {
    "無法連線到 hub：這個位址到不了，請檢查網路或 VPN"
};

/// The system's own text names neither the hub nor what to try, and only in its language.
fn connect_error(error: &io::Error) -> io::Error {
    use io::ErrorKind;
    let text = match error.kind() {
        ErrorKind::ConnectionRefused => REFUSED.to_owned(),
        ErrorKind::TimedOut | ErrorKind::WouldBlock => NO_ANSWER.to_owned(),
        ErrorKind::HostUnreachable | ErrorKind::NetworkUnreachable => UNREACHABLE.to_owned(),
        _ => format!("無法連線到 hub：{error}"),
    };
    io::Error::new(error.kind(), text)
}

fn exchange_error(error: &io::Error) -> io::Error {
    let text = match error.kind() {
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => {
            "hub 太久沒有回應：請確認網址與埠號正確，或稍後再試".to_owned()
        }
        _ => format!("和 hub 的連線中斷：{error}"),
    };
    io::Error::new(error.kind(), text)
}

/// What a status other than success means to the user.
pub fn status_error(status: u16) -> io::Error {
    match status {
        401 | 403 => io::Error::new(
            io::ErrorKind::PermissionDenied,
            "hub 拒絕了密鑰：請確認和 hub 上的密鑰相同",
        ),
        300..=399 => io::Error::other(format!(
            "hub 回應 {status}：這個網址會轉到別的網址，請填轉址後的網址"
        )),
        413 | 507 => io::Error::other(format!("hub 回應 {status}：hub 的空間不足或資料太大")),
        500..=599 => io::Error::other(format!(
            "hub 回應 {status}：請確認 hub 正在執行，反向代理的設定正確"
        )),
        _ => io::Error::other(format!("hub 回應 {status}")),
    }
}

/// A value in curl's configuration syntax.
fn quote(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

fn parse_response(bytes: &[u8]) -> io::Result<Response> {
    let bad = || io::Error::new(io::ErrorKind::InvalidData, NOT_A_HUB);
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
            "http://[fd00::1]7651",
        ] {
            assert!(Url::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn damaged_urls_and_replies_are_read_or_refused() {
        crate::damage::over_damaged_text(
            &[
                "https://hub.example.org:7651/te/",
                "http://[fd00::1]:7651",
                "http://0.0.0.0",
            ],
            |text| {
                if let Ok(url) = Url::parse(text) {
                    assert!(!url.host.is_empty(), "{}", url.origin());
                }
            },
        );
        let reply = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nX: y\r\n\r\nhello";
        crate::damage::over_damaged(&[reply], |bytes| {
            let _ = parse_response(bytes);
        });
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

    fn client(url: &str) -> Client {
        Client::new(url, "0123456789abcdef", &std::env::temp_dir()).unwrap()
    }

    /// Answers one connection with `reply` and hands back what was asked.
    fn answer_once(reply: &'static [u8]) -> (String, std::thread::JoinHandle<String>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let asked = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut bytes = Vec::new();
            let mut chunk = [0u8; 1024];
            while find(&bytes, b"\r\n\r\n").is_none() {
                let n = stream.read(&mut chunk).unwrap();
                assert_ne!(n, 0);
                bytes.extend_from_slice(&chunk[..n]);
            }
            stream.write_all(reply).unwrap();
            String::from_utf8(bytes).unwrap()
        });
        (url, asked)
    }

    #[test]
    fn a_site_that_is_no_hub_is_told_apart_without_the_secret() {
        let ok = b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nok\n";
        let (url, asked) = answer_once(ok);
        client(&url).check_hub().unwrap();
        assert!(!asked.join().unwrap().contains("Authorization"));

        for (reply, expected) in [
            (
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".as_slice(),
                "不是 te-sync hub",
            ),
            (
                b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\n<html>",
                "不是 te-sync hub",
            ),
            (b"SSH-2.0-x\r\n\r\n", "不是 te-sync hub"),
            (b"HTTP/1.1 301 Moved\r\n\r\n", "轉址後的網址"),
            (b"HTTP/1.1 502 Bad Gateway\r\n\r\n", "反向代理"),
        ] {
            let (url, asked) = answer_once(reply);
            let error = client(&url).check_hub().unwrap_err().to_string();
            asked.join().unwrap();
            assert!(error.contains(expected), "{error}");
        }
    }

    /// macOS ends a connection closed with unread data without a reset.
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn a_reset_connection_is_tried_once_more() {
        for resets in [1, 2] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}", listener.local_addr().unwrap());
            let hub = std::thread::spawn(move || {
                for _ in 0..resets {
                    let (stream, _) = listener.accept().unwrap();
                    stream.peek(&mut [0]).unwrap();
                }
                if resets == 1 {
                    let (mut stream, _) = listener.accept().unwrap();
                    let _ = stream.read(&mut [0; 1024]).unwrap();
                    let ok = b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nok\n";
                    stream.write_all(ok).unwrap();
                }
            });
            // Checked before the thread is joined: it waits for ever for a try that is not made
            let checked = client(&url).check_hub();
            match resets {
                1 => checked.unwrap(),
                _ => assert!(checked.unwrap_err().to_string().contains("連線中斷")),
            }
            hub.join().unwrap();
        }
    }

    #[test]
    fn localhost_reaches_a_hub_on_ipv4_alone() {
        let (url, asked) = answer_once(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nok\n");
        client(&url.replace("127.0.0.1", "localhost"))
            .check_hub()
            .unwrap();
        asked.join().unwrap();
    }

    #[test]
    fn failures_say_what_to_check() {
        // Port 1 rather than a freed ephemeral one, which a test running alongside may take.
        let error = client("http://127.0.0.1:1").check_hub().unwrap_err();
        assert_eq!(error.to_string(), REFUSED);
        let error = client("http://8.8.8.8:7651").check_hub().unwrap_err();
        assert!(error.to_string().contains("https://"), "{error}");
        assert!(Url::parse("http://0.0.0.0:7651").is_err());

        let hub = client("https://hub.example.org");
        let text = |code, reason| hub.curl_error(Some(code), reason).to_string();
        assert!(text(6, "curl: (6) x").contains("hub.example.org"));
        assert_eq!(text(7, "curl: (7) x"), REFUSED);
        assert_eq!(text(28, "curl: (28) Connection timed out"), NO_ANSWER);
        assert_eq!(text(28, "curl: (28) SSL connection timeout"), NO_TLS);
        assert_eq!(text(35, "curl: (35) SEC_E_INVALID_TOKEN"), NO_TLS);
        assert!(text(35, "curl: (35) SEC_E_CERT_EXPIRED").contains("憑證"));
        assert!(text(60, "curl: (60) SSL problem").contains("憑證"));
        assert!(text(56, "curl: (56) Recv failure").contains("Recv failure"));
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
