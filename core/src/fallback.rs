//! Embedded QR web fallback HTTP handler gated by QrToken store.

use crate::qrtoken::QrTokenStore;
use std::path::PathBuf;

/// HTTP response from the fallback handler.
#[derive(Debug)]
pub struct FallbackResponse {
    pub status: u16,
    pub status_text: &'static str,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

impl FallbackResponse {
    pub fn new(
        status: u16,
        status_text: &'static str,
        content_type: &'static str,
        body: Vec<u8>,
    ) -> Self {
        Self {
            status,
            status_text,
            content_type,
            body,
        }
    }
}

/// Handler for the QR web fallback endpoint.
pub struct FallbackHandler {
    token_store: QrTokenStore,
    root_dir: PathBuf,
}

impl FallbackHandler {
    pub fn new(token_store: QrTokenStore, root_dir: PathBuf) -> Self {
        Self {
            token_store,
            root_dir,
        }
    }

    /// Validate a token and resolve a safe file path.
    /// Returns Ok(path) if valid, or an error with the appropriate HTTP status.
    pub fn validate_and_resolve(
        &self,
        token: Option<&str>,
        file: Option<&str>,
        now: u64,
    ) -> Result<PathBuf, u16> {
        // Missing token → 401
        let token = token.ok_or(401u16)?;

        // Check if token exists and is valid
        // We need to check expiry and used status without consuming yet
        // Consume will mark it used; if already used, consume returns false
        // But we need to distinguish expired (410) from used (403)

        // First check: does the token exist?
        // We'll try to consume; if it fails, determine why
        if !self.token_store.consume(token, now) {
            // Token is either expired, already used, or doesn't exist
            // Distinguish: check if it was already used
            if self.token_store.is_used(token) {
                return Err(403);
            }
            // Otherwise expired or invalid
            return Err(410);
        }

        // Token consumed successfully. Now resolve file path.
        let file = file.ok_or(400u16)?;
        let safe_path = self.safe_path(file).ok_or(403u16)?;

        Ok(safe_path)
    }

    /// Resolve a file path safely, rejecting path traversal.
    fn safe_path(&self, file: &str) -> Option<PathBuf> {
        // Reject path traversal attempts
        if file.contains("..") || file.starts_with('/') || file.starts_with('\\') {
            return None;
        }
        // Reject null bytes
        if file.contains('\0') {
            return None;
        }
        let path = self.root_dir.join(file);
        // Ensure the resolved path is still within root_dir
        let canonical_root = self.root_dir.canonicalize().ok()?;
        let canonical_file = path.canonicalize().ok()?;
        if !canonical_file.starts_with(&canonical_root) {
            return None;
        }
        if !canonical_file.is_file() {
            return None;
        }
        Some(canonical_file)
    }

    /// Handle an HTTP request line and return a response.
    pub fn handle(
        &self,
        _method: &str,
        path: &str,
        query: Option<&str>,
        now: u64,
    ) -> FallbackResponse {
        // Parse query params
        let params = parse_query(query.unwrap_or(""));

        if path == "/" || path == "/index.html" {
            return FallbackResponse::new(
                200,
                "OK",
                "text/html",
                FALLBACK_HTML.as_bytes().to_vec(),
            );
        }

        if path == "/download" {
            let token = params.get("token").map(|s| s.as_str());
            let file = params.get("file").map(|s| s.as_str());

            match self.validate_and_resolve(token, file, now) {
                Ok(safe_path) => match std::fs::read(&safe_path) {
                    Ok(data) => FallbackResponse::new(200, "OK", "application/octet-stream", data),
                    Err(_) => {
                        FallbackResponse::new(404, "Not Found", "text/plain", b"Not Found".to_vec())
                    }
                },
                Err(401) => FallbackResponse::new(
                    401,
                    "Unauthorized",
                    "text/plain",
                    b"Missing token".to_vec(),
                ),
                Err(403) => {
                    FallbackResponse::new(403, "Forbidden", "text/plain", b"Forbidden".to_vec())
                }
                Err(410) => FallbackResponse::new(
                    410,
                    "Gone",
                    "text/plain",
                    b"Token expired or invalid".to_vec(),
                ),
                Err(400) => FallbackResponse::new(
                    400,
                    "Bad Request",
                    "text/plain",
                    b"Missing file param".to_vec(),
                ),
                Err(_) => FallbackResponse::new(
                    500,
                    "Internal Server Error",
                    "text/plain",
                    b"Error".to_vec(),
                ),
            }
        } else {
            FallbackResponse::new(404, "Not Found", "text/plain", b"Not Found".to_vec())
        }
    }

    pub fn token_store(&self) -> &QrTokenStore {
        &self.token_store
    }
}

fn parse_query(query: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    for pair in query.split('&') {
        let mut parts = pair.splitn(2, '=');
        if let (Some(k), Some(v)) = (parts.next(), parts.next()) {
            map.insert(url_decode(k), url_decode(v));
        }
    }
    map
}

fn url_decode(s: &str) -> String {
    s.replace('+', " ")
        .replace("%20", " ")
        .replace("%2F", "/")
        .replace("%2f", "/")
}

const FALLBACK_HTML: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>TankDrop — QR Fallback</title>
<style>
  :root {
    --surface: #FFFFFF;
    --surface2: #F4F8FF;
    --surface3: #E8F1FF;
    --brand: #0A4DA3;
    --brand-alt: #0F52BA;
    --progress: #2589FF;
    --text: #081B33;
    --text2: #3A5A80;
    --border: #B9C8E0;
  }
  * { box-sizing: border-box; margin: 0; padding: 0; }
  body { font-family: system-ui, -apple-system, Segoe UI, Roboto, sans-serif; background: var(--surface); color: var(--text); min-height: 100vh; display: flex; flex-direction: column; align-items: center; justify-content: center; padding: 16px; }
  .card { background: var(--surface2); border: 1px solid var(--border); border-radius: 12px; padding: 24px; width: min(400px, 92vw); text-align: center; }
  h1 { color: var(--brand); font-size: 1.5rem; margin-bottom: 8px; }
  p { font-size: 0.9rem; color: var(--text2); margin-bottom: 16px; }
  #qr { margin: 16px 0; min-height: 120px; background: var(--surface); border: 1px solid var(--border); border-radius: 8px; display: flex; align-items: center; justify-content: center; color: var(--text2); }
  .token { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 0.85rem; margin: 8px 0; word-break: break-all; background: var(--surface); padding: 8px; border-radius: 6px; border: 1px solid var(--border); }
  .ttl { font-size: 0.8rem; color: var(--text2); margin: 4px 0; }
  .status { font-size: 0.9rem; margin: 12px 0; padding: 8px; border-radius: 6px; }
  .status.idle { background: var(--surface3); color: var(--text2); }
  .status.active { background: var(--surface3); color: var(--brand); }
  .status.done { background: #E8F5E9; color: #0E6B3C; }
  .status.error { background: #FDECEA; color: #B00020; }
  .progress { width: 100%; height: 6px; background: var(--surface3); border-radius: 3px; margin: 8px 0; overflow: hidden; }
  .progress-bar { height: 100%; background: var(--progress); width: 0%; transition: width 0.3s; }
  button { background: var(--brand); color: #FFFFFF; border: none; border-radius: 8px; padding: 10px 18px; font-size: 0.95rem; cursor: pointer; margin-top: 12px; }
  button:hover { background: var(--brand-alt); }
  button:disabled { opacity: 0.5; cursor: not-allowed; }
  a { color: var(--brand); text-decoration: none; }
  a:hover { text-decoration: underline; }
</style>
</head>
<body>
  <div class="card">
    <h1>TankDrop</h1>
    <p>Scan to pair. Token is single-use and expires after TTL.</p>
    <div id="qr">QR code renders here</div>
    <div class="token" id="token">token-id-stub</div>
    <div class="ttl" id="ttl">TTL: 300s</div>
    <div class="status idle" id="status">Idle — waiting for transfer</div>
    <div class="progress"><div class="progress-bar" id="progress-bar"></div></div>
    <button id="cancel" disabled>Cancel</button>
  </div>
  <script>
    // UI wiring for QR rendering, TTL countdown, progress, and download status.
    // Consumes design-tokens/tokens.json palette.
  </script>
</body>
</html>
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qrtoken::QrTokenStore;
    use std::fs;
    use std::path::PathBuf;

    fn tmpdir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("tankdrop-fallback-{}", name));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn make_handler() -> (FallbackHandler, PathBuf) {
        let dir = tmpdir("root");
        let file = dir.join("test.txt");
        fs::write(&file, b"hello fallback").unwrap();
        let store = QrTokenStore::default();
        let handler = FallbackHandler::new(store, dir.clone());
        (handler, dir)
    }

    #[test]
    fn missing_token_returns_401() {
        let (handler, _dir) = make_handler();
        let resp = handler.handle("GET", "/download", Some("file=test.txt"), 1000);
        assert_eq!(resp.status, 401);
    }

    #[test]
    fn expired_token_returns_410() {
        let (handler, _dir) = make_handler();
        handler.token_store().issue("tok-exp".to_string(), 60);
        // Consume with a far-future now → expired
        let resp = handler.handle(
            "GET",
            "/download",
            Some("token=tok-exp&file=test.txt"),
            u64::MAX,
        );
        assert_eq!(resp.status, 410);
    }

    #[test]
    fn consumed_token_returns_403() {
        let (handler, _dir) = make_handler();
        handler.token_store().issue("tok-used".to_string(), 300);
        let now = 1000;
        // First request consumes the token
        let resp1 = handler.handle(
            "GET",
            "/download",
            Some("token=tok-used&file=test.txt"),
            now,
        );
        assert_eq!(resp1.status, 200);
        // Second request with same token → 403 (already consumed)
        let resp2 = handler.handle(
            "GET",
            "/download",
            Some("token=tok-used&file=test.txt"),
            now + 1,
        );
        assert_eq!(resp2.status, 403);
    }

    #[test]
    fn single_use_token_download_ok() {
        let (handler, _dir) = make_handler();
        handler.token_store().issue("tok-ok".to_string(), 300);
        let resp = handler.handle("GET", "/download", Some("token=tok-ok&file=test.txt"), 1000);
        assert_eq!(resp.status, 200);
        assert_eq!(resp.body, b"hello fallback");
    }

    #[test]
    fn path_traversal_rejected() {
        let (handler, _dir) = make_handler();
        handler.token_store().issue("tok-pt".to_string(), 300);
        // Attempt path traversal
        let resp = handler.handle(
            "GET",
            "/download",
            Some("token=tok-pt&file=../etc/passwd"),
            1000,
        );
        assert_eq!(resp.status, 403);
    }

    #[test]
    fn path_traversal_backslash_rejected() {
        let (handler, _dir) = make_handler();
        handler.token_store().issue("tok-pt2".to_string(), 300);
        let resp = handler.handle(
            "GET",
            "/download",
            Some("token=tok-pt2&file=..\\windows\\system32"),
            1000,
        );
        assert_eq!(resp.status, 403);
    }

    #[test]
    fn invalid_token_returns_410() {
        let (handler, _dir) = make_handler();
        let resp = handler.handle(
            "GET",
            "/download",
            Some("token=nonexistent&file=test.txt"),
            1000,
        );
        assert_eq!(resp.status, 410);
    }

    #[test]
    fn root_serves_html() {
        let (handler, _dir) = make_handler();
        let resp = handler.handle("GET", "/", None, 1000);
        assert_eq!(resp.status, 200);
        assert_eq!(resp.content_type, "text/html");
        assert!(String::from_utf8_lossy(&resp.body).contains("TankDrop"));
    }
}
