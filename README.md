<p align="center">
  <img src="assets/Mac2List.png" alt="Mac2List icon" width="112">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/version-1.1.0-blue" alt="version">
  <img src="https://img.shields.io/badge/language-Rust-blue?logo=rust" alt="Rust">
  <img src="https://img.shields.io/badge/license-MIT-lightgrey" alt="MIT">
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-lightgrey" alt="platform">
</p>

# Mac2List

A fast CLI tool written in **Rust** that converts your own Stalker/MAG portal **or Xtream Codes** subscription into standard M3U playlists — so you can use any lightweight player instead of the provider's heavy app.

> ⚠️ **Intended use:** This tool is meant only for converting a Stalker/MAG or Xtream subscription that you own or are otherwise authorized to access. It authenticates with your own credentials — it does not generate, guess, or brute-force credentials for portals you don't have access to. Use it only with accounts you're authorized on.

## Why Mac2List?

Most IPTV portal providers ship their own app to play your channels — and a lot of those apps are heavy or slow. Mac2List lets you take the channel/category data from your own **Stalker/MAG** or **Xtream Codes** subscription and turn it into standard M3U playlists — load them straight into any player you like (VLC, IPTV Smarters, Kodi, and more) without running the provider's bloated app.

Written in **Rust**, it compiles to a single standalone binary with no runtime dependencies.

## Features

- 🔑 **Stalker/MAG support** — connects to your portal using your own MAC address and portal URL.
- 🌐 **Xtream support** — scans providers using your Xtream credentials.
- 📡 **Provider scanning** — retrieves and organizes available categories and channels.
- 📊 **Performance metrics** — measures stream lifetime and connection speed to evaluate provider quality.
- 🏆 **Smart sorting** — ranks successfully scanned providers using measured lifetime and speed.
- 🔄 **M3U export** — separate Live, Movies, and Series playlists, ready for any player
- 📁 **Session management** — saves and organizes provider sessions and scan results.
- 🖥️ **Terminal interface** — provides an interactive CLI with scanning progress and navigation screens.
- 📦 **Standalone executable** — runs as a compiled Rust application without requiring a Python or Node.js runtime.
- ▶️ **Watch in VLC** — play live channels, movies, and series directly from the session.


## What's New in v1.1.0

- **Provider Performance Metrics:** Measure stream lifetime and connection speed.
- **Smarter Sorting:** Rank successfully scanned providers using measured performance.
- **Improved Fast Scan:** Redesigned progress display and scanning interface.
- **New More Screen:** Added a dedicated navigation section for additional features.
- **Windows Application Icon:** Added an embedded icon to the Windows executable.
- **UI Improvements:** Refined terminal layout, navigation, and provider information.


## Getting Started

### Requirements

- [Rust](https://www.rust-lang.org/tools/install) **1.85 or later** (edition 2024)
- [VLC](https://www.videolan.org/vlc/) — optional, only needed for Watch playback

### Installation

You can run **Mac2List** using pre-compiled binaries or by building it from source.

#### Option 1: Pre-compiled Binaries (Recommended)
Head over to the [Releases](../../releases) page and download the latest `v1.1.0` binary for your operating system (Windows, Linux, or macOS). Extract the archive and run the executable from your terminal.

#### Option 2: Build from Source

If you prefer to build it yourself or want the latest development changes, you will need [Rust](https://www.rust-lang.org/tools/install) installed on your system.

```bash
git clone https://github.com/Slimk-Code/mac2list-cli
cd mac2list-cli
cargo build --release
```
The compiled binary will be available at ./target/release/mac2list (mac2list.exe on Windows).

### Output

Export writes one playlist per section into `data/output/<id>/`, next to the executable:

| File | Contents |
|---|---|
| `<id>_LIVE.m3u` | Live channels |
| `<id>_MOVIE.m3u` | VOD movies |
| `<id>_SERIE.m3u` | Series |

All three use the standard M3U format and import directly into:

- VLC
- IPTV Smarters
- Kodi (via PVR IPTV Simple Client)
- Most other IPTV-capable players

Session data and scrape results are stored as JSON in `data/sessions/`.


## Disclaimer

This tool is provided for personal use with IPTV subscriptions you legitimately own or are authorized to access. It is not affiliated with, endorsed by, or supported by any IPTV provider. The author is not responsible for misuse against portals or accounts you do not have authorization to use. Always comply with your provider's terms of service.

## License

MIT © 2026 Slimk — see [LICENSE](LICENSE). Free to use, modify, and distribute.
