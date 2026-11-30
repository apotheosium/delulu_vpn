#!/usr/bin/env bash
# TUN smoke test. Requires root (creates a TUN device and changes routes).
# Runs the full-tunnel config for ~40 seconds, collects checks, then stops.
#
#   sudo bash scripts/spike-tun.sh 'vless://...'
#
# Nothing is persisted: the tunnel and routes disappear when the script exits.
set -euo pipefail

LINK="${1:-${DELULU_TEST_LINK:-}}"
if [[ -z "$LINK" ]]; then
  echo "usage: sudo bash scripts/spike-tun.sh 'vless://...'" >&2
  exit 2
fi

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="$ROOT/resources/bin/sing-box"
WORK="$(mktemp -d)"
CONFIG="$WORK/config.json"
LOG="$WORK/sing-box.log"
PID=""

cleanup() {
  if [[ -n "$PID" ]] && kill -0 "$PID" 2>/dev/null; then
    kill "$PID" 2>/dev/null || true
    wait "$PID" 2>/dev/null || true
  fi
  rm -rf "$WORK"
}
trap cleanup EXIT

if [[ $EUID -ne 0 ]]; then
  echo "must run as root" >&2
  exit 2
fi

if [[ ! -x "$BIN" ]]; then
  echo "missing $BIN, run scripts/fetch-sing-box.sh first" >&2
  exit 1
fi

echo "==> building cli (so the generated config is current)"
CALLER="${SUDO_USER:-root}"
CALLER_HOME="$(getent passwd "$CALLER" | cut -d: -f6)"
sudo -u "$CALLER" env HOME="$CALLER_HOME" PATH="$CALLER_HOME/.cargo/bin:/usr/local/bin:/usr/bin:/bin" \
  cargo build -q --manifest-path "$ROOT/Cargo.toml" -p delulu-cli

echo "==> generating config"
"$ROOT/target/debug/delulu-vpn-cli" config \
  --link "$LINK" \
  --out "$CONFIG" \
  --sing-box "$BIN"

IFACE="$(python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); print([i for i in d["inbounds"] if i["type"]=="tun"][0]["interface_name"])' "$CONFIG")"
echo "==> TUN interface: $IFACE"

echo "==> starting sing-box"
"$BIN" run -c "$CONFIG" >"$LOG" 2>&1 &
PID=$!
sleep 4

if ! kill -0 "$PID" 2>/dev/null; then
  echo "sing-box died:" >&2
  cat "$LOG" >&2
  exit 1
fi

show() { echo; echo "=== $1"; shift; "$@" 2>&1 | head -12 || true; }

show "interface" ip -brief addr show "$IFACE"
echo
echo "=== policy routing (sing-box uses fwmark + table, not the main default route)"
ip rule show | head -6
ip route show table all | grep -E "($IFACE|default)" | head -6

show "direct ipv4 (should be the VPS address)" curl -sS -4 -m 10 https://ifconfig.me
echo
echo "=== ipv6 (expected to fail: tunnel has no IPv6)"
curl -sS -6 -m 8 https://ifconfig.me 2>&1 | head -2 || true

show "DNS example.com (through the tunnel)" getent ahostsv4 example.com
show "DNS yandex.ru (local resolver / direct outbound)" getent ahostsv4 yandex.ru
show "systemd-resolved DNS per link" resolvectl dns

SECRET="$(python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); print(d["experimental"]["clash_api"].get("secret",""))' "$CONFIG")"
PORT="$(python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); print(d["experimental"]["clash_api"]["external_controller"].rsplit(":",1)[1])' "$CONFIG")"
show "clash api /version" curl -sS -m 5 -H "Authorization: Bearer $SECRET" "http://127.0.0.1:$PORT/version"

echo
echo "=== sing-box log"
tail -n 15 "$LOG"

echo
echo "==> tunnel stays up for 15 more seconds"
sleep 15
