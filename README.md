# WARP IP Rotator

A lightweight Cloudflare WARP IP rotation tool for Linux:

![WARP IP Rotator GUI](docs/screenshot.png)

- **TUI dashboard** (default) — interactive terminal UI
- **CLI** — scriptable commands for shells/automation
- **GUI widget** — small glass-style desktop window (pure Rust/GPUI)

It rotates your WARP egress IP by disconnecting/reconnecting `warp-cli`, then verifies the new public IP through the local WARP proxy using Cloudflare's trace endpoint.

> `warp-ip-rotator.sh` is kept in the repo unchanged (original shell version).

## Features

- **Current IPv6 display**
  - Shows the current public IPv6 detected via `https://www.cloudflare.com/cdn-cgi/trace` (through WARP proxy)
- **One-click / one-command IP change**
  - Manual rotation on demand (`Change IP` / `warp-ip-rotator change`)
  - Retries until the IP actually changes (or returns the last seen IP after max attempts)
- **Auto-rotate with interval + countdown**
  - Configurable interval (seconds)
  - Countdown/status visible in TUI and GUI
  - CLI `auto` mode supports interval and optional rotation count
- **Built-in updater**
  - `warp-ip-rotator update` checks GitHub releases and installs the latest version
  - TUI: press `u` to update
  - GUI: click `Update`
  - Works for standalone binary, `.deb` installs, and AppImage (in-place update)
- **Split binaries, shared core/config**
  - `warp-ip-rotator` → CLI+TUI binary (TUI dashboard default, same CLI commands)
  - `warp-ip-rotator-desktop` → Desktop GUI binary (GUI only)
- **Persistent config/state**
  - Saves default proxy/interval and last runtime state in `~/.config/warp-ip-rotator/`
- **Desktop GUI details (`warp-ip-rotator-desktop`)**
  - Pure Rust/GPUI (no HTML in the app)
  - GUI-only binary/package (never opens TUI)
  - Draggable title bar, resizable window, minimize/maximize(zoom)/close controls

## Installation

> Linux-only release assets follow the exact naming below. GUI packages open GUI only. CLI+TUI packages contain one terminal executable (`warp-ip-rotator`).
> Releases are built by GitHub Actions and published with `SHA256SUMS`.

### Desktop GUI (primary download) — GUI only

#### `warp-ip-rotator-desktop-linux-x86_64.AppImage` (x86_64, runner: `ubuntu-24.04`)
One-line command:
```bash
curl -fsSLO https://github.com/JashanSingla/warp-ip-rotator/releases/latest/download/warp-ip-rotator-desktop-linux-x86_64.AppImage && chmod +x warp-ip-rotator-desktop-linux-x86_64.AppImage && ./warp-ip-rotator-desktop-linux-x86_64.AppImage
```
Multi-line commands:
```bash
curl -fsSLO https://github.com/JashanSingla/warp-ip-rotator/releases/latest/download/warp-ip-rotator-desktop-linux-x86_64.AppImage
chmod +x warp-ip-rotator-desktop-linux-x86_64.AppImage
./warp-ip-rotator-desktop-linux-x86_64.AppImage
```

#### `warp-ip-rotator-desktop-linux-arm64.AppImage` (arm64, runner: `ubuntu-24.04-arm`)
One-line command:
```bash
curl -fsSLO https://github.com/JashanSingla/warp-ip-rotator/releases/latest/download/warp-ip-rotator-desktop-linux-arm64.AppImage && chmod +x warp-ip-rotator-desktop-linux-arm64.AppImage && ./warp-ip-rotator-desktop-linux-arm64.AppImage
```
Multi-line commands:
```bash
curl -fsSLO https://github.com/JashanSingla/warp-ip-rotator/releases/latest/download/warp-ip-rotator-desktop-linux-arm64.AppImage
chmod +x warp-ip-rotator-desktop-linux-arm64.AppImage
./warp-ip-rotator-desktop-linux-arm64.AppImage
```

#### `warp-ip-rotator-desktop-linux-amd64.deb` (amd64, runner: `ubuntu-24.04`)
One-line command:
```bash
curl -fsSLO https://github.com/JashanSingla/warp-ip-rotator/releases/latest/download/warp-ip-rotator-desktop-linux-amd64.deb && sudo dpkg -i warp-ip-rotator-desktop-linux-amd64.deb
```
Multi-line commands:
```bash
curl -fsSLO https://github.com/JashanSingla/warp-ip-rotator/releases/latest/download/warp-ip-rotator-desktop-linux-amd64.deb
sudo dpkg -i warp-ip-rotator-desktop-linux-amd64.deb
```
Run (GUI): launch **WARP IP Rotator** from app menu, or `warp-ip-rotator-desktop`

#### `warp-ip-rotator-desktop-linux-arm64.deb` (arm64, runner: `ubuntu-24.04-arm`)
One-line command:
```bash
curl -fsSLO https://github.com/JashanSingla/warp-ip-rotator/releases/latest/download/warp-ip-rotator-desktop-linux-arm64.deb && sudo dpkg -i warp-ip-rotator-desktop-linux-arm64.deb
```
Multi-line commands:
```bash
curl -fsSLO https://github.com/JashanSingla/warp-ip-rotator/releases/latest/download/warp-ip-rotator-desktop-linux-arm64.deb
sudo dpkg -i warp-ip-rotator-desktop-linux-arm64.deb
```
Run (GUI): launch **WARP IP Rotator** from app menu, or `warp-ip-rotator-desktop`

#### `warp-ip-rotator-desktop-linux-x86_64.rpm` (x86_64, runner: `ubuntu-24.04`)
One-line command:
```bash
curl -fsSLO https://github.com/JashanSingla/warp-ip-rotator/releases/latest/download/warp-ip-rotator-desktop-linux-x86_64.rpm && sudo rpm -Uvh ./warp-ip-rotator-desktop-linux-x86_64.rpm
```
Multi-line commands:
```bash
curl -fsSLO https://github.com/JashanSingla/warp-ip-rotator/releases/latest/download/warp-ip-rotator-desktop-linux-x86_64.rpm
sudo rpm -Uvh ./warp-ip-rotator-desktop-linux-x86_64.rpm
```
Run (GUI): launch **WARP IP Rotator** from app menu, or `warp-ip-rotator-desktop`

#### `warp-ip-rotator-desktop-linux-aarch64.rpm` (aarch64, runner: `ubuntu-24.04-arm`)
One-line command:
```bash
curl -fsSLO https://github.com/JashanSingla/warp-ip-rotator/releases/latest/download/warp-ip-rotator-desktop-linux-aarch64.rpm && sudo rpm -Uvh ./warp-ip-rotator-desktop-linux-aarch64.rpm
```
Multi-line commands:
```bash
curl -fsSLO https://github.com/JashanSingla/warp-ip-rotator/releases/latest/download/warp-ip-rotator-desktop-linux-aarch64.rpm
sudo rpm -Uvh ./warp-ip-rotator-desktop-linux-aarch64.rpm
```
Run (GUI): launch **WARP IP Rotator** from app menu, or `warp-ip-rotator-desktop`

### CLI + TUI (terminal package) — one executable (`warp-ip-rotator`)

#### `warp-ip-rotator-linux-x64.tar.gz` (x64, runner: `ubuntu-24.04`)
One-line command:
```bash
curl -fsSL https://github.com/JashanSingla/warp-ip-rotator/releases/latest/download/warp-ip-rotator-linux-x64.tar.gz | tar -xz && ./warp-ip-rotator
```
Multi-line commands:
```bash
curl -fsSLO https://github.com/JashanSingla/warp-ip-rotator/releases/latest/download/warp-ip-rotator-linux-x64.tar.gz
tar -xzf warp-ip-rotator-linux-x64.tar.gz
cd warp-ip-rotator-linux-x64
./warp-ip-rotator          # TUI (default)
./warp-ip-rotator status   # CLI example
```

#### `warp-ip-rotator-linux-x64-baseline.tar.gz` (x64 baseline / older CPUs, runner: `ubuntu-24.04`)
One-line command:
```bash
curl -fsSL https://github.com/JashanSingla/warp-ip-rotator/releases/latest/download/warp-ip-rotator-linux-x64-baseline.tar.gz | tar -xz && ./warp-ip-rotator
```
Multi-line commands:
```bash
curl -fsSLO https://github.com/JashanSingla/warp-ip-rotator/releases/latest/download/warp-ip-rotator-linux-x64-baseline.tar.gz
tar -xzf warp-ip-rotator-linux-x64-baseline.tar.gz
cd warp-ip-rotator-linux-x64-baseline
./warp-ip-rotator          # TUI (default)
./warp-ip-rotator status   # CLI example
```

#### `warp-ip-rotator-linux-arm64.tar.gz` (arm64, runner: `ubuntu-24.04-arm`)
One-line command:
```bash
curl -fsSL https://github.com/JashanSingla/warp-ip-rotator/releases/latest/download/warp-ip-rotator-linux-arm64.tar.gz | tar -xz && ./warp-ip-rotator
```
Multi-line commands:
```bash
curl -fsSLO https://github.com/JashanSingla/warp-ip-rotator/releases/latest/download/warp-ip-rotator-linux-arm64.tar.gz
tar -xzf warp-ip-rotator-linux-arm64.tar.gz
cd warp-ip-rotator-linux-arm64
./warp-ip-rotator          # TUI (default)
./warp-ip-rotator status   # CLI example
```

### Build from source

```bash
# CLI + TUI
cargo build --release --no-default-features --features cli --bin warp-ip-rotator

# Desktop GUI (GUI only)
cargo build --release --no-default-features --features gui --bin warp-ip-rotator-desktop
```

## Releases

- Releases: https://github.com/JashanSingla/warp-ip-rotator/releases
- Publish only architectures/formats that CI actually builds and tests.
- Each release includes `SHA256SUMS` for published assets.

**Linux release assets (exact naming):**
- `warp-ip-rotator-linux-arm64.tar.gz` (CLI+TUI)
- `warp-ip-rotator-linux-x64.tar.gz` (CLI+TUI)
- `warp-ip-rotator-linux-x64-baseline.tar.gz` (CLI+TUI, older x86_64 CPUs)
- `warp-ip-rotator-desktop-linux-arm64.AppImage` (Desktop GUI only)
- `warp-ip-rotator-desktop-linux-x86_64.AppImage` (Desktop GUI only)
- `warp-ip-rotator-desktop-linux-arm64.deb` (Desktop GUI only)
- `warp-ip-rotator-desktop-linux-amd64.deb` (Desktop GUI only)
- `warp-ip-rotator-desktop-linux-aarch64.rpm` (Desktop GUI only)
- `warp-ip-rotator-desktop-linux-x86_64.rpm` (Desktop GUI only)

## Dependencies

### Runtime dependencies (required)
- **Linux**
- **Cloudflare WARP CLI** (`warp-cli`) installed, registered, and working
- **curl** (used to fetch current public IP through the WARP proxy)

### Runtime dependencies (GUI mode only)
- A Linux desktop session (X11/Wayland)
- Common GUI runtime libraries (usually already installed on desktop distros), including:
  - `libxcb`
  - `libxkbcommon`
  - `libxkbcommon-x11`

### Build dependencies (only if building from source)
- Rust toolchain (`cargo`, `rustc`) with a recent stable Rust
- For GUI builds (default): system deps required by GPUI on Linux (varies by distro; commonly X11/Wayland dev libs)

## What the script does (`warp-ip-rotator.sh`)

The included shell script is the original/simple auto-rotator.

Run it with:

```bash
chmod +x ./warp-ip-rotator.sh
./warp-ip-rotator.sh
```

It works like this:

1. **Sets config values**
   - `PROXY="http://127.0.0.1:40000"` (local WARP proxy used for IP checks)
   - `INTERVAL=180` seconds (wait time between rotation cycles)
   - `MAX_ATTEMPTS=15` (max reconnect attempts per cycle)

2. **Reads current public IP (before rotation)**
   - Runs:
     - `curl -s --max-time 10 --proxy "$PROXY" https://www.cloudflare.com/cdn-cgi/trace`
   - Extracts the `ip=` line and stores it as `PREVIOUS_IP`
   - Prints `Current IPv6: ...` (or `Unavailable`)

3. **Waits for the configured interval**
   - Sleeps for `INTERVAL` seconds before attempting a rotation

4. **Attempts to rotate the WARP IP (retry loop)**
   - For up to `MAX_ATTEMPTS`:
     - Runs `warp-cli disconnect` then `warp-cli connect`
     - Sleeps 1 second
     - Fetches current IP again via the same Cloudflare trace endpoint through proxy
     - Compares new IP with previous IP
       - If different: prints success and breaks the retry loop
       - If same/unavailable: prints retry message and tries again

5. **Repeats forever**
   - Prints a separator line and starts the next cycle

This is useful for simple always-on rotation. The Rust app adds a GUI/TUI/CLI interface, manual one-shot changes, countdowns, and config commands.

## How the Rust app works (CLI+TUI / Desktop GUI)

The Rust binary uses the same core rotation idea:

- Fetch current IP from Cloudflare trace (`/cdn-cgi/trace`) through the configured proxy
- Run `warp-cli disconnect` + `warp-cli connect`
- Re-check IP (retry up to 15 attempts) until it changes
- Show status/countdown in the selected interface

**Important difference from the shell script:** manual `change` does not wait for an interval first; it rotates immediately. Auto-rotate modes use the interval/countdown.

## Commands (CLI)

### Main command

```bash
warp-ip-rotator [COMMAND]
```

If no command is provided, the **TUI dashboard** opens.

### Command list

| Command | What it does |
|---|---|
| `warp-ip-rotator` | Open interactive TUI dashboard (default) |
| `warp-ip-rotator dashboard` | Open interactive TUI dashboard |
| `warp-ip-rotator status` | Show current IPv6, WARP status, proxy/config, and auto-rotate state |
| `warp-ip-rotator refresh` | Fetch and print current public IPv6 |
| `warp-ip-rotator change` | Rotate IP once now (immediate) |
| `warp-ip-rotator auto` | Auto-rotate on interval (runs in foreground) |
| `warp-ip-rotator stop` | Stop a running auto-rotation process (started by CLI auto mode) |
| `warp-ip-rotator config` | View or update saved config |
| `warp-ip-rotator update` | Check for updates and install latest GitHub release |
| `warp-ip-rotator update --check` | Check only (no install) |
| `warp-ip-rotator enable-warp` | Enable/start WARP service (`systemctl enable --now warp-svc`) |
| `warp-ip-rotator install-warp` | Install Cloudflare WARP (apt), register, and configure proxy mode `127.0.0.1:40000` |

### CLI examples

```bash
# Open TUI dashboard (default)
warp-ip-rotator

# Check current status
warp-ip-rotator status

# Refresh and print current public IPv6
warp-ip-rotator refresh

# Rotate once immediately
warp-ip-rotator change

# Auto rotate forever every 180 seconds (default interval unless changed)
warp-ip-rotator auto

# Auto rotate every 60 seconds
warp-ip-rotator auto --interval 60

# Auto rotate every 60 seconds, only 10 rotations
warp-ip-rotator auto --interval 60 --count 10

# Quiet auto mode (less countdown output)
warp-ip-rotator auto --interval 60 --quiet

# Stop a running CLI auto-rotation process (from another terminal)
warp-ip-rotator stop

# Check/install updates
warp-ip-rotator update --check
warp-ip-rotator update

# Enable / install WARP
warp-ip-rotator enable-warp
warp-ip-rotator install-warp
```

### Config commands

```bash
# Show current config
warp-ip-rotator config
warp-ip-rotator config --show

# Set default interval (seconds)
warp-ip-rotator config --interval 180

# Set proxy used for IP checks
warp-ip-rotator config --proxy http://127.0.0.1:40000

# Reset config to defaults
warp-ip-rotator config --reset
```

## TUI dashboard (default)

Launch:

```bash
warp-ip-rotator
```

### TUI controls

- `c` — Change IP now
- `a` — Toggle auto-rotate (when enabled, it starts an immediate rotation)
- `r` — Refresh current IP / WARP status
- `u` — Check and install latest update
- `e` — Enable WARP service (`warp-svc`)
- `i` — Install Cloudflare WARP + configure proxy mode
- `0-9` — Type interval (seconds)
- `Enter` — Apply typed interval
- `s` — Save interval to config
- `q` / `Esc` — Quit
- `?` — Show help message

The TUI shows:
- Current IPv6
- WARP status
- Rotation status/messages
- Auto-rotate ON/OFF
- Interval and countdown

## Desktop GUI (desktop package)

Launch from your app menu, or run:

```bash
warp-ip-rotator-desktop
```

### GUI features/controls

- **Current IPv6** panel (top section)
- **Refresh** button (re-fetch current IP)
- **Change IP** button (manual one-shot rotation)
- **Auto Rotate** toggle (ON/OFF, color/state changes)
- **Interval input (seconds)** + countdown label
- **Update** button (checks GitHub releases and installs latest update)
- **Enable WARP** / **Install WARP** buttons (service enable + full install/setup)
- **Status text** (ready / changing / success / unchanged / errors)
- **Window controls**: minimize, maximize/zoom, close
- **Draggable** custom titlebar area
- **Resizable** window (responsive layout)

## Configuration & state files

The app stores config/state in:

- Config: `~/.config/warp-ip-rotator/config.json`
- State: `~/.config/warp-ip-rotator/state.json`

Default config values:

```json
{
  "proxy": "http://127.0.0.1:40000",
  "interval_secs": 180
}
```

## Notes / Troubleshooting

- Make sure WARP is installed and connected/usable via `warp-cli`.
- If the proxy is not reachable or WARP is not connected, IP may show as `Unavailable`.
- `warp-ip-rotator auto` runs in the foreground (stop with `Ctrl+C`, or `warp-ip-rotator stop` from another terminal).
- GUI/TUI auto-rotate runs inside that running app process.
- `warp-ip-rotator update` may need `sudo`/`pkexec` for system installs (e.g. `/usr/local/bin` or `.deb`).
- Linux release packaging targets the exact Linux asset names listed above (publish only architectures/formats actually built/tested).
