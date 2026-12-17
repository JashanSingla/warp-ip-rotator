# WARP IP Rotator

A small Cloudflare WARP IP rotation tool with **3 interfaces**:

- **GUI** (GPUI desktop widget) — compact glassy window
- **TUI** (interactive terminal dashboard) — default when run with no args
- **CLI** (scriptable commands) — for automation/shell usage

It rotates your WARP egress IP by disconnecting/reconnecting `warp-cli`, then verifies the public IP via Cloudflare trace through the local WARP proxy.

> The original `warp-ip-rotator.sh` is kept unchanged in this repo.

## Features (all interfaces)

1. **Current IPv6 visible** (fetched via `https://www.cloudflare.com/cdn-cgi/trace` through proxy)
2. **Change IP now** (one-shot rotation, retries until IP changes)
3. **Auto-rotate** with configurable interval (seconds) + countdown/status

## Installation

### Quick install (Linux x86_64, TUI/CLI binary)

```bash
curl -fsSL https://github.com/JashanSingla/warp-ip-rotator/releases/download/v0.2.1/warp-ip-rotator-v0.2.1-linux-x86_64.tar.gz | tar -xz -C /tmp && sudo install -m 755 /tmp/warp-ip-rotator-0.2.0-linux-x86_64/warp-ip-rotator /usr/local/bin/warp-ip-rotator
```

Then run:

```bash
warp-ip-rotator
```

> This installs the same binary used for **TUI/CLI** (and also supports `warp-ip-rotator gui` if GUI runtime libs are present).

### Other install options

**AppImage (portable):**
```bash
curl -fsSLO https://github.com/JashanSingla/warp-ip-rotator/releases/download/v0.2.1/warp-ip-rotator-v0.2.1-x86_64.AppImage && chmod +x warp-ip-rotator-v0.2.1-x86_64.AppImage && ./warp-ip-rotator-v0.2.1-x86_64.AppImage
```

**Debian/Ubuntu (.deb):**
```bash
curl -fsSLO https://github.com/JashanSingla/warp-ip-rotator/releases/download/v0.2.1/warp-ip-rotator_0.2.0_amd64.deb && sudo dpkg -i warp-ip-rotator_0.2.0_amd64.deb
```

**Build from source (Cargo):**
```bash
cargo install --git https://github.com/JashanSingla/warp-ip-rotator.git
```

For a CLI/TUI-only build (no GPUI GUI dependency):

```bash
cargo install --git https://github.com/JashanSingla/warp-ip-rotator.git --no-default-features
```

## Requirements

- Linux (X11/Wayland desktop for GUI)
- [Cloudflare WARP](https://developers.cloudflare.com/warp-client/) installed and configured (`warp-cli`)
- `curl`
- Common GUI runtime libs (for GUI mode): `libxcb`, `libxkbcommon`, `libxkbcommon-x11` (usually already present)

## Usage

### TUI (default)

```bash
warp-ip-rotator
# or
warp-ip-rotator dashboard
```

**TUI controls**
- `c` — change IP now
- `a` — toggle auto-rotate (starts immediately when enabled)
- `r` — refresh current IP / WARP status
- `0-9` + `Enter` — set interval seconds
- `s` — save interval to config
- `q` / `Esc` — quit

### GUI

```bash
warp-ip-rotator gui
```

GUI provides the same 3 core features in a small widget:
- Current IPv6 at top
- `Change IP` button
- `Auto Rotate` toggle + interval input + countdown

### CLI commands

```bash
# Show current IP + WARP status + auto-rotate state
warp-ip-rotator status

# Print current public IPv6 (and refresh cached state)
warp-ip-rotator refresh

# Rotate once immediately
warp-ip-rotator change

# Auto rotate every 180 seconds (default interval)
warp-ip-rotator auto

# Auto rotate every 60 seconds
warp-ip-rotator auto --interval 60

# Run 10 rotations, one every 60 seconds
warp-ip-rotator auto --interval 60 --count 10

# Stop a running CLI auto-rotation process
warp-ip-rotator stop

# View config
warp-ip-rotator config

# Change defaults
warp-ip-rotator config --interval 180 --proxy http://127.0.0.1:40000
```

## Config / State

Stored in your user config directory:

- Config: `~/.config/warp-ip-rotator/config.json`
- State:  `~/.config/warp-ip-rotator/state.json`

Example config:
```json
{
  "proxy": "http://127.0.0.1:40000",
  "interval_secs": 180
}
```

## How rotation works

Same core logic as the script (without fixed outer delay in manual mode):

1. Read current IP via Cloudflare trace through WARP proxy
2. Run `warp-cli disconnect && warp-cli connect`
3. Poll for a new IP (retries)
4. Report success / unchanged

## Notes

- `warp-ip-rotator auto` is a foreground process; use `Ctrl+C` or `warp-ip-rotator stop` from another terminal.
- GUI/TUI auto-rotate runs inside the app process.
- If WARP/proxy is not ready, IP may show as `Unavailable`.
