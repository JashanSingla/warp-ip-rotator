#!/usr/bin/env bash

PROXY="http://127.0.0.1:40000"
INTERVAL=180
MAX_ATTEMPTS=15

while true; do
    PREVIOUS_IP=$(curl -s --max-time 10 --proxy "$PROXY" \
        https://www.cloudflare.com/cdn-cgi/trace | grep '^ip=' | cut -d= -f2)

    echo "Current IPv6: ${PREVIOUS_IP:-Unavailable}"
    sleep "$INTERVAL"

    for ((i=1; i<=MAX_ATTEMPTS; i++)); do
        echo "[$i/$MAX_ATTEMPTS] Changing WARP IP..."

        warp-cli disconnect >/dev/null && warp-cli connect >/dev/null
        sleep 1

        CURRENT_IP=$(curl -s --max-time 10 --proxy "$PROXY" \
            https://www.cloudflare.com/cdn-cgi/trace | grep '^ip=' | cut -d= -f2)

        echo "IPv6: ${CURRENT_IP:-Unavailable}"

        if [[ -n "$CURRENT_IP" && "$CURRENT_IP" != "$PREVIOUS_IP" ]]; then
            echo "✓ IP changed successfully!"
            echo
            break
        fi

        echo "✗ IP unchanged. Retrying..."
        echo
    done

    echo "--------------------------------"
done

