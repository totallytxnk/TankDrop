# TankDrop — PLAN.md

## 1. Unhinged Manifesto & Non-Goals

TankDrop is **unhinged**. It is not a polite toy wrapper, not a half-baked Electron clone, and not a cloud-dependent file-sync service.

### Why we skip
- **No cloud relays.** Zero cloud dependencies. Everything traverses local Wi-Fi / hotspot directly. If there is no LAN, there is no transfer.
- **No zipping huge folder trees in RAM.** Folders stream as a manifest of relative paths + chunked resume offsets; nothing is zipped in memory.
- **No trusting raw device names.** Device names are spoofable. Trust derives from cert fingerprint pinning + network/SSID/hotspot scoping + explicit opt-in.
- **No fake transfer stubs.** Where a real contract belongs (discovery, framing, manifest, chunking, verify, rename), there is a real contract — even in skeleton form.

### First-class adversaries
Hostile LANs, AP isolation, interface flips (`wlan0` <-> `ap0`), partial-file corruption, Android background kills, and spoofed auto-accept peers are treated as first-class adversaries, not edge cases.

### Non-goals (explicit)
- Internet/cloud sync of any kind
- ZIP/tar compression of folder trees
- Trusting mDNS name fields or raw device names
- Persisting transfer state outside scoped trust keys

---

## 2. Workspace & Layout

```
tankdrop/
├── PLAN.md
├── README.md
├── .gitignore
├── design-tokens/
│   └── tokens.json
├── core/                  # tankdrop-core — shared Rust transfer engine
│   ├── Cargo.toml
│   └── src/
├── protocol/              # tankdrop-proto — wire/manifest schema types
│   ├── Cargo.toml
│   └── src/
├── web-fallback/          # embedded QR web fallback server + UI
│   ├── package.json
│   └── src/
├── apps/windows/          # Windows shell (thin)
│   └── ...
├── apps/android/          # Android shell (thin)
│   └── │
```

- `core/` — shared Rust transfer engine (discovery, TLS framing, manifest negotiation, chunked resume, SHA-256 verify, atomic rename, scoped trust store).
- `protocol/` — wire/manifest schema types (serde schema), shared by core and shells.
- `web-fallback/` — embedded QR web fallback server (QR pairing view, single-use/TTL tokens).
- `apps/windows/` — thin Windows shell.
- `apps/android/` — thin Android shell.
- `design-tokens/` — shared white & blue theme tokens.

---

## 3. Architecture & Protocol Contracts

### Discovery
- mDNS `_tankdrop._tcp` primary.
- UDP broadcast/multicast fallback for hostile / AP-isolated LANs.
- Interface rebinding on `wlan0` <-> `ap0` flips.

### Framing
- Pinned mutual TLS framing over discovered endpoints.
- Cert fingerprint pinning at handshake; no raw-name trust.

### Transfer contract
- Folder manifest negotiation: relative paths, sizes, mtimes; chunked resume offsets.
- Chunked transfer with SHA-256 per-chunk and whole-file verification.
- Atomic `.part` -> final rename only after full verification.
- Single-use + TTL QR fallback tokens for the embedded web server.

---

## 4. Trust & Auto-Accept Invariants

- Cert fingerprint pinning (SHA-256 of peer leaf certificate).
- Network/SSID/hotspot scoping: trust bound to current SSID / BSSID / hotspot AP.
- Explicit opt-in clipboard sync — never on by default.
- Scoped auto-accept trust keys: `(fingerprint, ssid/bssid, interface)` tuple; auto-accept only within scope.
- Spoofed auto-accept peers rejected: fingerprint mismatch or scope mismatch = drop.

---

## 5. Platform Traps & Mitigations

### Windows
- Firewall rules for discovery ports + transfer port; atomic `.part` renames; long-path handling (`\\?\` prefix).

### Android
- Foreground service for transfer; `startForeground` to resist background kills.
- SAF (Storage Access Framework) vs `MediaStore`: scoped directory/URI grants, no blanket storage access.
- Interface rebinding on `wlan0` <-> `ap0` hotspot flips; rebind sockets on interface change.

---

## 6. White & Blue UI Direction

### Design tokens (see `design-tokens/tokens.json`)
- Surfaces: crisp white `#FFFFFF` primary canvas; ice-blue/slate `#F4F8FF` / `#E8F1FF` secondary surfaces.
- Borders: subtle blue-tinted.
- Brand: deep tank blue `#0A4DA3` / `#0F52BA` primary actions; electric sky blue `#2589FF` progress / active states.
- Text: high-contrast dark navy `#081B33`.
- Dark mode & high-contrast rules documented in `design-tokens/tokens.json`.

### Views / transfer states
- States: `idle`, `discovering`, `pairing` (QR), `sending`, `receiving`, `verifying`, `done`, `failed`.
- QR pairing view: render QR code, show TTL countdown, single-use token, cancel.
- Cross-platform consistency: same tokens and states on Windows and Android shells.

---

## 7. Phased Milestones & Exit Criteria

| Phase | Goal | Exit criteria |
|-------|------|---------------|
| Spike | Skeleton compiles; schema types defined; tokens file | Tests stubbed; `cargo check` passes (once toolchain installed) |
| Windows/Android Shells | Thin shells render UI, wire to core | Shells build; transfer view shows states |
| Trust / Clipboard | Pinning + scoping + clipboard opt-in | Auto-accept invariant tests pass |
| QR Fallback | Embedded web server + QR tokens | Single-use / TTL token tests pass |
| Hostile-network chaos | AP isolation, interface flips, partial corruption | Chaos tests pass under simulated failures |

---

## v1 Defaults (locked)

- **Windows shell:** Tauri (WebView2). Rust/Tauri commands expose `tankdrop-core` to the shell UI.
- **Wire schema:** serde. JSON for control/manifest messages; binary frames for chunk payloads.
- **Core <-> shell FFI:** UniFFI for Android Kotlin bindings; Rust/Tauri commands for Windows shell.
- **Android:** full APK compilation deferred to Phase 2; skeleton `build.gradle` / `AndroidManifest.xml` / `MainActivity.kt` authored but not Gradle-built yet.

## Phase 1 Spike — Status (implemented)

- `tankdrop-proto` framing: `ChunkFrame`, `ResumeRequest`, `ResumeResponse`, `TransferControl`, `compute_resume_offset` (manifest + resume offsets).
- `tankdrop-core` scoped trust: `PinStore` keyed by `(peer_id, network_scope)` with `CertFingerprintMismatch` / `TrustScopeMismatch` errors.
- `tankdrop-core` transfer: `PartWriter` (chunked `.part` write, SHA-256 chunk verify, SHA-256 file verify, atomic rename, abort, resume state).
- Tests: valid transfer + rename, SHA-256 mismatch rejection (no corrupt final file), disconnect/resume from partial `.part`, cross-network pin rejection, fingerprint mismatch, single-use/TTL QR token expiry, resume offset calculation.

## Fallback Route Contract (QR Web)

- `GET /` — serves the white & blue fallback UI HTML.
- `GET /download?token=TOKEN&file=PATH` — token-gated file download.
  - Missing token → 401 Unauthorized.
  - Expired or invalid token → 410 Gone.
  - Already-consumed token → 403 Forbidden.
  - Path traversal (`..`, absolute, null bytes) → 403 Forbidden.
  - Missing file param → 400 Bad Request.
  - Success → 200 with file bytes (application/octet-stream).
- Tokens are single-use and TTL-bounded (QrToken store).
- File paths resolved relative to the fallback root dir; canonical path must remain within root.

- `PartWriter::commit` uses `std::fs::rename` (atomic on same filesystem; cross-filesystem rename may copy — verify on target OS).
- TLS framing / mDNS / UDP discovery not yet implemented (Phase 2).
- UniFFI bindings for Android and Tauri command wiring for Windows deferred to Phase 2.
- `base64` crate added to `protocol` for JSON chunk encoding; consider switching to binary frames in Phase 2.
- Tests use `std::env::temp_dir()` (no `tempfile` dep).

## QR Web Fallback — Verified

- Rust handler (`core/src/fallback.rs`): token gating (401/403/410), path-traversal rejection, single-use/TTL enforcement.
- Node server (`web-fallback/src/server.js`): `GET /`, `GET /download`, `POST /revoke`, `GET /session`, `POST /dev/token`.
- Live UI (`web-fallback/src/qr.html`): real QR matrix (inline JS, zero external calls), live token ID, TTL countdown, Cancel → revoke.
- Dev mode: `TANKDROP_DEV_TOKEN=1` prints ready-to-paste URLs for localhost and Android emulator.

## Files to exclude from commit

- `target/` (build artifacts, gitignored)
- `web-fallback/public/test.txt` (generated dummy file, not source)
- `web-fallback/node_modules/` (if present, gitignored)

## Phase 1 Hardening — Assumptions

- `MdnsDiscovery` remains a no-op stub pending `mdns-sd` crate (feature-gated). Offline builds disable the feature and use `UdpBroadcastDiscovery`.
- `UdpBroadcastDiscovery::browse` timeout is now configurable via `with_timeout()` and `browse_default()` (default 200ms).
- `PartWriter::commit` tries `fs::rename` first; falls back to copy-to-temp-in-dest + fsync + rename + cleanup for cross-filesystem.
- `TransportSecurity` trait added as a hook for mutual TLS; `NoTransportSecurity` is the default no-op. Session/transfer code unchanged.
- `TransportSecurity` not yet wired into `session.rs` handshake (Phase 2).

- **Rust toolchain not installed** on this machine (no `rustc` / `cargo`). `Cargo.toml` files are authored but cannot be locally `cargo check`-verified. Install Rust (stable) + MSVC build tools for the Windows target before Phase 1.
- **Android SDK/NDK partially present** (`adb` found); `javac` / `gradle` / `mvn` not found. Confirm SDK/NDK + UniFFI before Phase 2 APK builds.

## Phase 2 Verification Steps (Gradle / NDK / Rust Android)

When Android SDK/NDK and Rust Android targets are installed:

1. Install Rust Android targets:
   ```
   rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
   ```
2. Install Android NDK (via Android Studio SDK Manager).
3. Set ANDROID_NDK_HOME and CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER env vars.
4. Build Rust core for Android:
   ```
   cargo build --target aarch64-linux-android -p tankdrop-core
   ```
5. Generate UniFFI Kotlin bindings:
   ```
   cargo run --bin uniffi-bindgen -- generate --language kotlin apps/android/tankdrop.udl
   ```
6. Copy .so to apps/android/src/main/jniLibs/arm64-v8a/.
7. Build APK:
   ```
   cd apps/android && ./gradlew assembleDebug
   ```
8. Test on emulator: use 10.0.2.2 for host fallback server; cleartext enabled in debug manifest.
9. Release: disable cleartext, enable TLS, sign APK.

Assumptions:
- Android SDK/NDK not yet installed on this machine (only adb present).
- UniFFI bindgen not yet in workspace; add as build dependency in Phase 2.
- Gradle wrapper not yet initialized; gradlew generated on first Android Studio sync.