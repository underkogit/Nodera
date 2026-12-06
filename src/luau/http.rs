use std::time::Duration;

use ureq::Agent;

pub(super) struct Reply {
    pub status: u16,
    pub body: String,
    pub error: Option<String>,
}

const DEFAULT_TIMEOUT_MS: u64 = 10_000;
const MAX_BODY: u64 = 8 * 1024 * 1024;

pub(super) fn request(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: Option<&str>,
    timeout_ms: u64,
) -> Reply {
    let url = url.trim();

    if url.is_empty() {
        return Reply::error("empty url");
    }

    let timeout = Duration::from_millis(if timeout_ms == 0 { DEFAULT_TIMEOUT_MS } else { timeout_ms });
    let config = Agent::config_builder()
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        .build();
    let agent = Agent::new_with_config(config);
    let method = method.trim().to_uppercase();

    let response = if body.is_some() || matches!(method.as_str(), "POST" | "PUT" | "PATCH") {
        let mut request = match method.as_str() {
            "PUT" => agent.put(url),
            "PATCH" => agent.patch(url),
            _ => agent.post(url),
        };

        for (key, value) in headers {
            request = request.header(key.as_str(), value.as_str());
        }

        request.send(body.unwrap_or(""))
    } else {
        let mut request = match method.as_str() {
            "HEAD" => agent.head(url),
            "DELETE" => agent.delete(url),
            _ => agent.get(url),
        };

        for (key, value) in headers {
            request = request.header(key.as_str(), value.as_str());
        }

        request.call()
    };

    match response {
        Ok(mut response) => {
            let status = response.status().as_u16();
            let text = response
                .body_mut()
                .with_config()
                .limit(MAX_BODY)
                .read_to_string();

            match text {
                Ok(body) => Reply {
                    status,
                    body,
                    error: None,
                },
                Err(error) => Reply {
                    status,
                    body: String::new(),
                    error: Some(error.to_string()),
                },
            }
        }
        Err(error) => Reply::error(&error.to_string()),
    }
}

impl Reply {
    fn error(text: &str) -> Self {
        Self {
            status: 0,
            body: String::new(),
            error: Some(text.to_owned()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::thread;

    struct Server {
        port: u16,
        seen: mpsc::Receiver<String>,
    }

    fn server() -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let (seen_tx, seen) = mpsc::channel();

        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut request = [0u8; 8192];
                let mut read = 0;

                while read < request.len() {
                    match stream.read(&mut request[read..]) {
                        Ok(0) => break,
                        Ok(count) => {
                            read += count;
                            let head = String::from_utf8_lossy(&request[..read]);

                            if head.contains("\r\n\r\n") {
                                let length = head.split("\r\n").find_map(|line| {
                                    let (name, value) = line.split_once(':')?;
                                    name.eq_ignore_ascii_case("content-length")
                                        .then(|| value.trim().parse::<usize>().unwrap_or(0))
                                }).unwrap_or(0);

                                if read >= head.find("\r\n\r\n").unwrap_or(0) + 4 + length {
                                    break;
                                }
                            }
                        }
                        Err(_) => break,
                    }
                }

                let _ = seen_tx.send(String::from_utf8_lossy(&request[..read]).into_owned());

                let reply = "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 4\r\nConnection: close\r\n\r\npong";
                let _ = stream.write_all(reply.as_bytes());
            }
        });

        Server { port, seen }
    }

    #[test]
    fn a_get_request_sends_headers_and_reads_the_body() {
        let server = server();
        let reply = request(
            "GET",
            &format!("http://127.0.0.1:{}/ping", server.port),
            &[("X-Token".to_owned(), "abc".to_owned())],
            None,
            5000,
        );

        assert_eq!(reply.error, None, "{:?}", reply.error);
        assert_eq!(reply.status, 200);
        assert_eq!(reply.body, "pong");

        let seen = server.seen.recv().expect("request");
        assert!(seen.starts_with("GET /ping HTTP/1.1"), "{seen}");
        assert!(seen.to_lowercase().contains("x-token: abc"), "{seen}");
    }

    #[test]
    fn a_post_request_carries_the_body() {
        let server = server();
        let reply = request(
            "POST",
            &format!("http://127.0.0.1:{}/data", server.port),
            &[(String::from("Content-Type"), String::from("text/plain"))],
            Some("hello"),
            5000,
        );

        assert_eq!(reply.status, 200);
        assert_eq!(reply.body, "pong");

        let seen = server.seen.recv().expect("request");
        assert!(seen.starts_with("POST /data HTTP/1.1"), "{seen}");
        assert!(seen.ends_with("hello"), "{seen}");
    }

    #[test]
    fn an_unreachable_host_reports_an_error() {
        let reply = request("GET", "http://127.0.0.1:1/", &[], None, 2000);

        assert_eq!(reply.status, 0);
        assert!(reply.error.is_some());
        assert!(request("GET", "", &[], None, 1000).error.is_some());
        assert!(request("GET", "not a url", &[], None, 1000).error.is_some());
    }
}