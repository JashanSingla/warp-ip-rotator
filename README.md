# WARP IP Rotator

A lightweight Bash utility that automatically rotates your Cloudflare WARP public IP address at configurable intervals using `warp-cli`.

It disconnects and reconnects Cloudflare WARP, checks the newly assigned public IP through a local proxy, and retries until a different IP address is detected or the maximum number of attempts is reached.

No Python, external libraries, or additional dependencies are required.

## Features

- **Automatic IP rotation:** Disconnects and reconnects Cloudflare WARP automatically.
- **IP change verification:** Compares the previous public IP with the newly assigned IP.
- **Automatic retries:** Retries up to 15 times if the IP remains unchanged or the IP lookup fails.
- **Configurable interval:** Defaults to 3 minutes between rotation cycles.
- **Live IP monitoring:** Displays the detected IP address after every attempt.
- **Clean terminal output:** Suppresses unnecessary WARP success messages.
- **Lightweight:** Entirely written in Bash with standard Linux utilities.
- **Continuous operation:** Runs indefinitely until manually stopped.

## Requirements

The following must be installed and configured:

| Requirement | Purpose |
|---|---|
| Linux | Operating system |
| Bash | Script execution |
| Cloudflare WARP CLI | Managing WARP connections |
| curl | Fetching public IP information |
| grep | Extracting the IP line |
| cut | Extracting the IP value |
| Local proxy | Routing IP checks through WARP |

### Cloudflare WARP

Cloudflare WARP must be installed, registered, and configured.

The script uses:

```bash
warp-cli disconnect
warp-cli connect
```

### Local proxy

The script expects a local proxy listening at:

```text
http://127.0.0.1:40000
```

Make sure your proxy is running and routing requests through Cloudflare WARP.

## Installation

Clone or download this repository, or simply save the script as:

```text
warp-ip-rotator.sh
```

Make it executable:

```bash
chmod +x warp-ip-rotator.sh
```

## Configuration

The script has three main configuration variables:

```bash
PROXY="http://127.0.0.1:40000"
INTERVAL=180
MAX_ATTEMPTS=15
```

| Variable | Default | Description |
|---|---:|---|
| `PROXY` | `http://127.0.0.1:40000` | Local proxy address |
| `INTERVAL` | `180` seconds | Time between rotation cycles |
| `MAX_ATTEMPTS` | `15` | Maximum retries per cycle |

### Changing the rotation interval

The interval is specified in seconds.

| Interval | Value |
|---|---:|
| 30 seconds | `30` |
| 1 minute | `60` |
| 3 minutes | `180` |
| 5 minutes | `300` |
| 10 minutes | `600` |
| 15 minutes | `900` |

For example, to rotate every 5 minutes:

```bash
INTERVAL=300
```

## Usage

Start the script:

```bash
./warp-ip-rotator.sh
```

The script will:

1. Fetch and store the current public IP address.
2. Wait for the configured interval.
3. Disconnect Cloudflare WARP.
4. Reconnect Cloudflare WARP.
5. Wait one second for the connection to settle.
6. Fetch the new public IP through the local proxy.
7. Compare the new IP with the previous IP.
8. Retry if the IP has not changed.
9. Continue to the next rotation cycle.

To stop the script:

```text
Ctrl + C
```

## Example Output

```text
Current IPv6: 2a09:bac1:36a0:5b70::29e:f8

[1/15] Changing WARP IP...
IPv6: Unavailable
✗ IP unchanged. Retrying...

[2/15] Changing WARP IP...
IPv6: 2a09:bac1:36c0:5b70::2a7:90
✓ IP changed successfully!

--------------------------------
Current IPv6: 2a09:bac1:36c0:5b70::2a7:90

[1/15] Changing WARP IP...
IPv6: 2a09:bac5:3ce7:1a46::29e:5f
✓ IP changed successfully!

--------------------------------
```

## How IP Detection Works

The script uses Cloudflare's diagnostic endpoint:

```text
https://www.cloudflare.com/cdn-cgi/trace
```

It retrieves connection information through the configured local proxy.

The relevant command is:

```bash
curl -s --max-time 10 --proxy "$PROXY" \
    https://www.cloudflare.com/cdn-cgi/trace | grep '^ip=' | cut -d= -f2
```

### Command breakdown

| Command | Function |
|---|---|
| `curl` | Makes an HTTP request |
| `-s` | Enables silent mode |
| `--max-time 10` | Limits the request to 10 seconds |
| `--proxy` | Routes the request through the local proxy |
| `grep '^ip='` | Extracts the IP information |
| `cut -d= -f2` | Extracts the IP address after `=` |

Example Cloudflare response:

```text
fl=453f378
h=www.cloudflare.com
ip=2a09:bac5:3cad:11c3::1c5:135
ts=1797513861.000
visit_scheme=https
warp=on
```

The script extracts:

```text
2a09:bac5:3cad:11c3::1c5:135
```

The `warp=on` field indicates that Cloudflare identifies the connection as WARP.

## IP Change Verification

The script uses a simple Bash conditional:

```bash
if [[ -n "$CURRENT_IP" && "$CURRENT_IP" != "$PREVIOUS_IP" ]]; then
```

It checks two conditions:

1. The newly detected IP must not be empty.
2. The newly detected IP must be different from the previously stored IP.

If both conditions are satisfied, the rotation is considered successful.

Otherwise, another attempt is made.

An unavailable IP lookup is treated as a failed attempt rather than a successful rotation.

## Retry Mechanism

The script uses a Bash `for` loop:

```bash
for ((i=1; i<=MAX_ATTEMPTS; i++)); do
```

Each attempt:

- Disconnects WARP.
- Reconnects WARP.
- Waits one second.
- Fetches the current public IP.
- Compares it with the previous IP.

If a different IP is detected, `break` exits the retry loop immediately.

If all 15 attempts fail, the script proceeds to the next rotation cycle.

## Technical Details

### Suppressing WARP output

```bash
warp-cli disconnect >/dev/null && warp-cli connect >/dev/null
```

Both commands send their standard output to `/dev/null`, preventing success messages from cluttering the terminal.

The `&&` operator ensures that the connection command runs only if disconnection succeeds.

### Continuous execution

```bash
while true; do
    # Rotation logic
done
```

An infinite Bash loop allows the utility to continue running without requiring manual restarts after every successful rotation.

### Visual terminal spacing

```bash
echo
```

Prints a blank line between attempts for cleaner terminal output.

## Troubleshooting

### IPv6 displays as Unavailable

Possible causes:

- The local proxy is temporarily unavailable.
- WARP is still reconnecting.
- The HTTP request timed out.
- Cloudflare did not return a valid trace response.

Check the proxy manually:

```bash
curl -s --proxy http://127.0.0.1:40000 \
    https://www.cloudflare.com/cdn-cgi/trace
```

### WARP fails to reconnect

Check the WARP connection:

```bash
warp-cli status
```

Try reconnecting manually:

```bash
warp-cli disconnect
warp-cli connect
```

### IP does not change

The script automatically retries up to the configured maximum number of attempts.

A successful WARP reconnection does not guarantee that Cloudflare will assign a different public IP every time.

### Proxy connection problems

Verify that something is listening on port `40000`:

```bash
ss -lntp | grep 40000
```

Also check that the proxy is configured to route traffic through WARP.

## Limitations

- Requires an already running and correctly configured local proxy.
- Does not guarantee a different IP on every reconnection.
- Uses a fixed one-second settling delay.
- An IP lookup failure consumes one retry attempt.
- Checks the public address returned by Cloudflare; it does not independently validate the `warp=on` field.
- The configured proxy must remain available throughout execution.

## Dependencies

No third-party programming libraries are needed.

The script relies on:

- Bash
- Cloudflare
