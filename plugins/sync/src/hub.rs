//! `te-sync hub serve`: a hub the user runs on their own machine (docs/adr/0028-sync-plugin.md).
//! It keeps what devices upload, already encrypted, and hands it back to anyone with the
//! secret: GET /v1/health, GET /v1/items, GET and PUT /v1/items/<name>. Plain HTTP on the
//! standard library; put it behind a TLS proxy to reach it from the internet.

use std::fs;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use crate::crypto::{hex, random};
use crate::http::{MAX_BODY, find, header, valid_secret};
use crate::store::valid_item;

const SECRET_FILE: &str = "secret.txt";
const ITEMS_DIR: &str = "items";
const MAX_HEAD: usize = 16 * 1024;
const TIMEOUT: Duration = Duration::from_secs(30);
/// Connections handled at once; more are closed at once.
const MAX_CONNECTIONS: usize = 32;
/// Items kept: a few per device.
const MAX_ITEMS: usize = 256;

/// The secret in `data`, made on first use. True when it was just made.
pub fn secret(data: &Path) -> io::Result<(String, bool)> {
    let path = data.join(SECRET_FILE);
    match fs::read_to_string(&path) {
        Ok(text) if valid_secret(text.trim()) => return Ok((text.trim().to_owned(), false)),
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "hub 密鑰檔不正確",
            ));
        }
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        Err(_) => {}
    }
    fs::create_dir_all(data)?;
    let secret = hex(&random::<24>()?);
    crate::state::write_private(&path, format!("{secret}\n").as_bytes())?;
    Ok((secret, true))
}

#[derive(Debug)]
struct Hub {
    items: PathBuf,
    secret: String,
    active: AtomicUsize,
}

/// A connection counted in `active`, until its thread ends or panics.
struct Connection(Arc<Hub>);

impl Drop for Connection {
    fn drop(&mut self) {
        self.0.active.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Serves on `listener` until the process ends.
pub fn serve(listener: TcpListener, data: &Path, secret: &str) -> io::Result<()> {
    let items = data.join(ITEMS_DIR);
    fs::create_dir_all(&items)?;
    let hub = Arc::new(Hub {
        items,
        secret: secret.to_owned(),
        active: AtomicUsize::new(0),
    });
    for stream in listener.incoming() {
        let Ok(stream) = stream else {
            continue;
        };
        if hub.active.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
            hub.active.fetch_sub(1, Ordering::SeqCst);
            continue;
        }
        let connection = Connection(Arc::clone(&hub));
        std::thread::spawn(move || {
            let _ = connection.0.handle(stream);
        });
    }
    Ok(())
}

struct Request {
    method: String,
    path: String,
    authorized: bool,
    body: Vec<u8>,
}

impl Hub {
    fn handle(&self, mut stream: TcpStream) -> io::Result<()> {
        stream.set_read_timeout(Some(TIMEOUT))?;
        stream.set_write_timeout(Some(TIMEOUT))?;
        let (status, body) = match self.read(&mut stream) {
            Ok(request) => self.route(&request),
            Err(status) => (status, Vec::new()),
        };
        let reason = match status {
            200 => "OK",
            204 => "No Content",
            400 => "Bad Request",
            401 => "Unauthorized",
            404 => "Not Found",
            405 => "Method Not Allowed",
            413 => "Payload Too Large",
            507 => "Insufficient Storage",
            _ => "Error",
        };
        let head = format!(
            "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\n\
             Content-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream.write_all(head.as_bytes())?;
        stream.write_all(&body)?;
        stream.flush()
    }

    fn read(&self, stream: &mut impl Read) -> Result<Request, u16> {
        let mut bytes = Vec::new();
        let mut chunk = [0u8; 8192];
        let end = loop {
            if let Some(end) = find(&bytes, b"\r\n\r\n") {
                break end;
            }
            if bytes.len() > MAX_HEAD {
                return Err(400);
            }
            match stream.read(&mut chunk) {
                Ok(0) | Err(_) => return Err(400),
                Ok(n) => bytes.extend_from_slice(&chunk[..n]),
            }
            // A TLS handshake, from an https:// address given for this hub, never sends the end
            // of a head: answered at once, the other side can say what is wrong.
            if !bytes[0].is_ascii_uppercase() {
                return Err(400);
            }
        };
        let head = std::str::from_utf8(&bytes[..end]).map_err(|_| 400u16)?;
        let mut lines = head.split("\r\n");
        let mut first = lines.next().unwrap_or_default().split(' ');
        let (Some(method), Some(path)) = (first.next(), first.next()) else {
            return Err(400);
        };
        let lines: Vec<&str> = lines.collect();
        if header(lines.iter().copied(), "transfer-encoding").is_some() {
            return Err(400);
        }
        let len: usize = match header(lines.iter().copied(), "content-length") {
            Some(len) => len.parse().map_err(|_| 400u16)?,
            None => 0,
        };
        if len > MAX_BODY {
            return Err(413);
        }
        let authorized = header(lines.iter().copied(), "authorization")
            .and_then(|value| value.strip_prefix("Bearer "))
            .is_some_and(|given| same(given.trim().as_bytes(), self.secret.as_bytes()));
        let mut body = bytes[end + 4..].to_vec();
        if body.len() > len {
            return Err(400);
        }
        if body.len() < len {
            let mut rest = vec![0u8; len - body.len()];
            stream.read_exact(&mut rest).map_err(|_| 400u16)?;
            body.extend_from_slice(&rest);
        }
        Ok(Request {
            method: method.to_owned(),
            path: path.to_owned(),
            authorized,
            body,
        })
    }

    fn route(&self, request: &Request) -> (u16, Vec<u8>) {
        if request.path == "/v1/health" {
            return (200, b"ok\n".to_vec());
        }
        if !request.authorized {
            return (401, Vec::new());
        }
        if request.path == "/v1/items" {
            if request.method != "GET" {
                return (405, Vec::new());
            }
            let mut names: Vec<String> = fs::read_dir(&self.items)
                .map(|entries| {
                    entries
                        .filter_map(Result::ok)
                        .filter_map(|e| e.file_name().into_string().ok())
                        .filter(|name| valid_item(name))
                        .collect()
                })
                .unwrap_or_default();
            names.sort();
            let mut text = names.join("\n");
            text.push('\n');
            return (200, text.into_bytes());
        }
        let Some(name) = request
            .path
            .strip_prefix("/v1/items/")
            .filter(|n| valid_item(n))
        else {
            return (404, Vec::new());
        };
        let path = self.items.join(name);
        match request.method.as_str() {
            "GET" => match fs::read(&path) {
                Ok(bytes) => (200, bytes),
                Err(_) => (404, Vec::new()),
            },
            "PUT" => {
                let count = fs::read_dir(&self.items).map_or(0, Iterator::count);
                if !path.exists() && count >= MAX_ITEMS {
                    return (507, Vec::new());
                }
                let temporary = self.items.join(format!(".{name}.{}", std::process::id()));
                let written = fs::write(&temporary, &request.body)
                    .and_then(|()| fs::rename(&temporary, &path));
                if written.is_err() {
                    let _ = fs::remove_file(&temporary);
                    return (507, Vec::new());
                }
                (204, Vec::new())
            }
            _ => (405, Vec::new()),
        }
    }
}

/// Compares every byte whatever the first difference, so the time taken does not tell how
/// much of a guessed secret was right.
fn same(given: &[u8], secret: &[u8]) -> bool {
    given.len() == secret.len()
        && given
            .iter()
            .zip(secret)
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::http::Client;

    pub fn start(data: &Path) -> (String, String) {
        let (secret, made) = secret(data).unwrap();
        assert!(made);
        assert_eq!(super::secret(data).unwrap(), (secret.clone(), false));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let data = data.to_path_buf();
        let served = secret.clone();
        std::thread::spawn(move || serve(listener, &data, &served));
        (url, secret)
    }

    #[test]
    fn items_are_kept_for_those_with_the_secret() {
        let data = std::env::temp_dir().join(format!("te-sync-hub-{}", std::process::id()));
        let _ = fs::remove_dir_all(&data);
        let (url, secret) = start(&data);
        let temp = data.join("client");
        let client = Client::new(&url, &secret, &temp).unwrap();
        let health = client.request("GET", "/v1/health", None).unwrap();
        assert_eq!(
            (health.status, health.body.as_slice()),
            (200, b"ok\n".as_slice())
        );
        let put = client
            .request("PUT", "/v1/items/0123456789abcdef.tesync", Some(b"sealed"))
            .unwrap();
        assert_eq!(put.status, 204);
        let got = client
            .request("GET", "/v1/items/0123456789abcdef.tesync", None)
            .unwrap();
        assert_eq!(
            (got.status, got.body.as_slice()),
            (200, b"sealed".as_slice())
        );
        let list = client.request("GET", "/v1/items", None).unwrap();
        assert_eq!(list.body, b"0123456789abcdef.tesync\n");
        assert_eq!(
            client
                .request("GET", "/v1/items/missing.tesync", None)
                .unwrap()
                .status,
            404
        );
        assert_eq!(
            client
                .request("GET", "/v1/items/..%2fsecret.txt", None)
                .unwrap()
                .status,
            404
        );
        let stranger = Client::new(&url, "wrong-secret-0123456789", &temp).unwrap();
        assert_eq!(
            stranger.request("GET", "/v1/items", None).unwrap().status,
            401
        );
        fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn a_tls_handshake_is_answered_at_once() {
        let data = std::env::temp_dir().join(format!("te-sync-tls-{}", std::process::id()));
        let _ = fs::remove_dir_all(&data);
        let (url, _) = start(&data);
        let mut stream = TcpStream::connect(url.strip_prefix("http://").unwrap()).unwrap();
        stream.set_read_timeout(Some(TIMEOUT / 6)).unwrap();
        stream.write_all(&[0x16, 0x03, 0x01, 0x00]).unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).unwrap();
        assert!(reply.starts_with("HTTP/1.1 400"), "{reply}");
        fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn damaged_requests_write_nothing_but_items() {
        let data = std::env::temp_dir().join(format!("te-sync-requests-{}", std::process::id()));
        let _ = fs::remove_dir_all(&data);
        let items = data.join(ITEMS_DIR);
        fs::create_dir_all(&items).unwrap();
        let hub = Hub {
            items: items.clone(),
            secret: "0123456789abcdef".to_owned(),
            active: AtomicUsize::new(0),
        };
        let request = |line: &str, body: &str| {
            let len = body.len();
            format!(
                "{line} HTTP/1.1\r\nHost: hub\r\nAuthorization: Bearer 0123456789abcdef\r\n\
                 Content-Length: {len}\r\n\r\n{body}"
            )
        };
        let samples = [
            request("PUT /v1/items/0123456789abcdef.tesync", "sealed"),
            request("GET /v1/items/0123456789abcdef.tesync", ""),
            request("GET /v1/items", ""),
        ];
        let samples: Vec<&[u8]> = samples.iter().map(|text| text.as_bytes()).collect();
        crate::damage::over_damaged(&samples, |bytes| {
            if let Ok(request) = hub.read(&mut &bytes[..]) {
                let _ = hub.route(&request);
            }
        });
        let names = |dir: &Path| -> Vec<String> {
            fs::read_dir(dir)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect()
        };
        assert_eq!(names(&data), [ITEMS_DIR]);
        assert!(names(&items).iter().all(|name| valid_item(name)));
        fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn secrets_compare_whole() {
        assert!(same(b"abc", b"abc"));
        assert!(!same(b"abd", b"abc") && !same(b"ab", b"abc"));
    }
}
