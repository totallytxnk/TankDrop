// TankDrop embedded QR web fallback server.
// Serves the white & blue fallback UI and a token-gated download endpoint.
// Token validation mirrors tankdrop-core QrToken rules (single-use, TTL).

const http = require('http');
const fs = require('fs');
const path = require('path');
const url = require('url');
const crypto = require('crypto');

const PORT = process.env.TANKDROP_PORT || 8765;
const ROOT = path.join(__dirname, '..');
const DEV_TOKEN = process.env.TANKDROP_DEV_TOKEN === '1' || process.argv.includes('--dev-token');
const TEST_ROOT = process.env.TANKDROP_ROOT || path.join(ROOT, 'public');

// Ensure test root exists with a dummy file
if (!fs.existsSync(TEST_ROOT)) {
  fs.mkdirSync(TEST_ROOT, { recursive: true });
}
const dummyFile = path.join(TEST_ROOT, 'test.txt');
if (!fs.existsSync(dummyFile)) {
  fs.writeFileSync(dummyFile, 'TankDrop fallback test file\n');
}

// In-memory token store (mirrors QrTokenStore)
const tokens = new Map();

function issueToken(id, ttlSeconds) {
  tokens.set(id, { id, ttl: ttlSeconds, created: Date.now(), used: false });
  return id;
}

function consumeToken(id, now) {
  const tok = tokens.get(id);
  if (!tok) return { ok: false, reason: 'invalid' };
  if (tok.used) return { ok: false, reason: 'used' };
  if (now > tok.created + tok.ttl * 1000) return { ok: false, reason: 'expired' };
  tok.used = true;
  return { ok: true };
}

function mintToken() {
  const id = crypto.randomBytes(16).toString('hex');
  issueToken(id, 300);
  return id;
}

const server = http.createServer((req, res) => {
  const parsed = url.parse(req.url, true);

  // POST /dev/token — mint a fresh token (only when DEV_TOKEN enabled)
  if (req.method === 'POST' && parsed.pathname === '/dev/token') {
    if (!DEV_TOKEN) {
      res.writeHead(404, { 'Content-Type': 'text/plain' });
      res.end('Not Found');
      return;
    }
    const id = mintToken();
    res.writeHead(200, { 'Content-Type': 'application/json' });
    res.end(JSON.stringify({ token: id, ttl: 300 }));
    return;
  }

    // GET /session — return live session state
  if (parsed.pathname === '/session') {
    // Find the most recent active (non-used) token
    let activeToken = null;
    let activeEntry = null;
    for (const [id, tok] of tokens) {
      if (!tok.used) {
        activeToken = id;
        activeEntry = tok;
        break;
      }
    }
    if (!activeToken) {
      // Mint one if dev mode or none exists
      if (DEV_TOKEN || tokens.size === 0) {
        const id = mintToken();
        activeToken = id;
        activeEntry = tokens.get(id);
      }
    }
    if (!activeToken) {
      res.writeHead(404, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ error: 'no active session' }));
      return;
    }
    const now = Date.now();
    const expiresAt = activeEntry.created + activeEntry.ttl * 1000;
    const remaining = Math.max(0, Math.ceil((expiresAt - now) / 1000));
    const downloadUrl = `/download?token=${activeToken}&file=test.txt`;
    res.writeHead(200, { 'Content-Type': 'application/json' });
    res.end(JSON.stringify({
      tokenId: activeToken,
      expiresAt: expiresAt,
      ttlSeconds: activeEntry.ttl,
      remainingSeconds: remaining,
      downloadUrl: downloadUrl,
      revoked: activeEntry.used,
    }));
    return;
  }
  if (parsed.pathname === '/' || parsed.pathname === '/index.html') {
    const html = fs.readFileSync(path.join(ROOT, 'src', 'qr.html'), 'utf8');
    res.writeHead(200, {
      'Content-Type': 'text/html; charset=utf-8',
      'Content-Security-Policy': "default-src 'self'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src 'self' data:; connect-src 'self'",
      'X-Content-Type-Options': 'nosniff',
    });
    res.end(html);
    return;
  }

  // POST /revoke — cancel/revoke a token
  if (req.method === 'POST' && parsed.pathname === '/revoke') {
    const token = parsed.query.token;
    if (token && tokens.has(token)) {
      tokens.get(token).used = true;
      res.writeHead(200, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ revoked: true }));
    } else {
      res.writeHead(404, { 'Content-Type': 'text/plain' });
      res.end('Token not found');
    }
    return;
  }

  if (parsed.pathname === '/download') {
    const token = parsed.query.token;
    const file = parsed.query.file;

    if (!token) {
      res.writeHead(401, { 'Content-Type': 'text/plain' });
      res.end('Missing token');
      return;
    }

    const result = consumeToken(token, Date.now());
    if (!result.ok) {
      if (result.reason === 'used') {
        res.writeHead(403, { 'Content-Type': 'text/plain' });
        res.end('Token already consumed');
      } else if (result.reason === 'expired') {
        res.writeHead(410, { 'Content-Type': 'text/plain' });
        res.end('Token expired');
      } else {
        res.writeHead(410, { 'Content-Type': 'text/plain' });
        res.end('Token invalid');
      }
      return;
    }

    if (!file) {
      res.writeHead(400, { 'Content-Type': 'text/plain' });
      res.end('Missing file param');
      return;
    }

    // Path traversal protection
    if (file.includes('..') || file.startsWith('/') || file.startsWith('\\') || file.includes('\0')) {
      res.writeHead(403, { 'Content-Type': 'text/plain' });
      res.end('Forbidden');
      return;
    }

    const filePath = path.join(TEST_ROOT, file);
    const resolved = path.resolve(filePath);
    const rootResolved = path.resolve(TEST_ROOT);
    if (!resolved.startsWith(rootResolved)) {
      res.writeHead(403, { 'Content-Type': 'text/plain' });
      res.end('Forbidden');
      return;
    }

    if (!fs.existsSync(resolved) || !fs.statSync(resolved).isFile()) {
      res.writeHead(404, { 'Content-Type': 'text/plain' });
      res.end('Not Found');
      return;
    }

    const data = fs.readFileSync(resolved);
    res.writeHead(200, { 'Content-Type': 'application/octet-stream' });
    res.end(data);
    return;
  }

  res.writeHead(404, { 'Content-Type': 'text/plain' });
  res.end('Not Found');
});

server.listen(PORT, () => {
  console.log(`TankDrop web fallback listening on :${PORT}`);
  if (DEV_TOKEN) {
    const tok = mintToken();
    const filename = 'test.txt';
    console.log('');
    console.log('Dev token (single-use, TTL 300s):');
    console.log(`  Local:     http://127.0.0.1:${PORT}/download?token=${tok}&file=${filename}`);
    console.log(`  Emulator:  http://10.0.2.2:${PORT}/download?token=${tok}&file=${filename}`);
    console.log('');
    console.log('Mint fresh tokens: curl -X POST http://127.0.0.1:' + PORT + '/dev/token');
  }
});

module.exports = { server, issueToken, consumeToken, mintToken };
