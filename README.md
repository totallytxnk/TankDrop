# TankDrop

**Fast, zero-cloud P2P file, folder, and clipboard transfer for Windows and Android**

TankDrop moves files, folders, and clipboard data directly over local Wi-Fi and hotspots with no cloud dependencies. Built around a shared Rust transfer core, it treats hostile LANs, AP isolation, interface flips (`wlan0` <-> `ap0`), partial-file corruption, Android background kills, and spoofed auto-accept peers as first-class adversaries.

![Rust](https://img.shields.io/badge/Rust-1.101%2B-orange)
![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Android-lightgrey)
![Core](https://img.shields.io/badge/Core-Shared%20Rust-blue)
![Version](https://img.shields.io/badge/version-0.1.0--alpha-orange)

## Features

### Transfers & Discovery
- Local peer discovery via mDNS with UDP fallback
- Folder manifest negotiation and chunked transfer framing
- Pinned mutual TLS framing with scoped trusted auto-accept
- Embedded QR web fallback server for zero-install browser transfers
- Opt-in clipboard sync between paired devices

### Design System
- Consistent white & blue palette across Windows, Android, and the embedded QR web fallback UI
- **Surfaces:** `#FFFFFF` primary canvas, `#F4F8FF` / `#E8F1FF` secondary surfaces, subtle blue-tinted borders
- **Accents:** `#0A4DA3` / `#0F52BA` deep tank blue for primary actions, `#2589FF` electric sky blue for progress and active states
- **Text:** `#081B33` high-contrast dark navy
- Shared design tokens live in `design-tokens/tokens.json`

## Quick Start

### Prerequisites
- Rust toolchain (`rustc` / `cargo`)
- Visual Studio 2022 Build Tools with **Desktop development with C++** (MSVC `link.exe`)
- Node.js & npm (for `web-fallback/`)

### Build & Check

Run from the **VS 2022 Developer Command Prompt** (or an MSVC-initialized shell):

```powershell
# Rust core
cargo check -p tankdrop-core -p tankdrop-proto
cargo test -p tankdrop-core -p tankdrop-proto

# Web fallback
cd web-fallback
npm install
npm run lint

# Android (requires Android SDK/NDK + Gradle)

```

## Project Structure

```text
TankDrop/
├── core/              # tankdrop-core — shared Rust transfer engine
├── protocol/          # tankdrop-proto — wire & manifest schema types
├── web-fallback/      # embedded QR web fallback server + UI
├── apps/
│   ├── windows/       # thin Windows shell
│   └── android/       # thin Android shell
├── design-tokens/     # shared white & blue theme tokens (tokens.json)
└── PLAN.md            # full plan, trust invariants, platform traps & milestones

```

## Roadmap

See `PLAN.md` for the full plan, trust invariants, platform traps, and phased milestones.

## License

MIT