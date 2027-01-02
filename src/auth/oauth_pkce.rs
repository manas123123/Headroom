use std::{
    io::{Read, Write},
    net::TcpListener,
    time::Duration,
};

use super::AuthError;

pub struct LoopbackServer {
    listener: TcpListener,
    pub port: u16,
}

impl LoopbackServer {
    pub fn bind_ephemeral() -> Result<Self, AuthError> {
        let listener =
            TcpListener::bind("127.0.0.1:0").map_err(|e| AuthError::Io(e.to_string()))?;
        let port = listener
            .local_addr()
            .map_err(|e| AuthError::Io(e.to_string()))?
            .port();
        Ok(Self { listener, port })
    }

    pub fn redirect_uri(&self) -> String {
        format!("http://127.0.0.1:{}/callback", self.port)
    }

    /// Waits for a single OAuth redirect callback and returns the `code` query parameter.
    pub fn wait_for_code(self, timeout: Duration) -> Result<String, AuthError> {
        self.listener
            .set_nonblocking(false)
            .map_err(|e| AuthError::Io(e.to_string()))?;
        let (mut stream, _) = self
            .listener
            .accept()
            .map_err(|e| AuthError::Io(e.to_string()))?;
        let _ = stream.set_read_timeout(Some(timeout));
        let mut buf = [0u8; 2048];
        let n = stream
            .read(&mut buf)
            .map_err(|e| AuthError::Io(e.to_string()))?;
        let req = String::from_utf8_lossy(&buf[..n]);
        let code = extract_query_param(&req, "code");
        let body = if code.is_some() {
            "<html><body style='font-family:sans-serif;background:#0b0b0c;color:#f4f4f6;padding:40px'><h2>Signed in to Headroom</h2><p>You can close this tab and return to Headroom.</p></body></html>"
        } else {
            "<html><body style='font-family:sans-serif;background:#0b0b0c;color:#f87171;padding:40px'><h2>Sign-in cancelled</h2><p>No authorization code was received.</p></body></html>"
        };
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = stream.write_all(resp.as_bytes());
        code.ok_or_else(|| AuthError::InvalidFormat("missing oauth code parameter".to_string()))
    }
}

fn extract_query_param(http_req: &str, name: &str) -> Option<String> {
    let first_line = http_req.lines().next()?;
    let target = first_line.split_whitespace().nth(1)?;
    let query = target.split_once('?')?.1;
    let prefix = format!("{name}=");
    query.split('&').find_map(|pair| {
        pair.strip_prefix(&prefix)
            .map(|v| v.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_oauth_code_from_http_request() {
        let req = "GET /callback?state=xyz&code=abc123 HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n";
        assert_eq!(extract_query_param(req, "code").as_deref(), Some("abc123"));
        assert!(extract_query_param(req, "missing").is_none());
    }
}
