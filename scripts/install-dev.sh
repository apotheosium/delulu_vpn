#!/usr/bin/env bash
# Install the privileged daemon, sing-box sidecar, systemd unit and polkit
# policy system-wide. Development helper: after editing the daemon, re-run it.
#
#   sudo bash scripts/install-dev.sh
#
# Uninstall:
#   sudo systemctl disable --now delulu-vpnd
#   sudo rm -f /usr/bin/delulu-vpnd /usr/lib/delulu-vpn/sing-box \
#     /etc/systemd/system/delulu-vpnd.service \
#     /usr/share/polkit-1/actions/org.delulu.vpn.policy \
#     /usr/share/dbus-1/system.d/org.delulu.vpn.conf
#   sudo systemctl daemon-reload
set -euo pipefail

if [[ $EUID -ne 0 ]]; then
  echo "must run as root" >&2
  exit 2
fi

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CALLER="${SUDO_USER:-root}"
CALLER_HOME="$(getent passwd "$CALLER" | cut -d: -f6)"

if [[ ! -x "$ROOT/resources/bin/sing-box" ]]; then
  echo "==> sing-box is missing, fetching"
  sudo -u "$CALLER" env HOME="$CALLER_HOME" bash "$ROOT/scripts/fetch-sing-box.sh"
fi

echo "==> building delulu-vpnd (release)"
sudo -u "$CALLER" env HOME="$CALLER_HOME" PATH="$CALLER_HOME/.cargo/bin:/usr/local/bin:/usr/bin:/bin" \
  cargo build --release --manifest-path "$ROOT/Cargo.toml" -p delulu-daemon

echo "==> installing files"
install -d -m 0755 /usr/lib/delulu-vpn
install -m 0755 "$ROOT/resources/bin/sing-box" /usr/lib/delulu-vpn/sing-box
install -m 0755 "$ROOT/target/release/delulu-vpnd" /usr/bin/delulu-vpnd
install -m 0644 "$ROOT/packaging/systemd/delulu-vpnd.service" /etc/systemd/system/delulu-vpnd.service
install -m 0644 "$ROOT/packaging/polkit/org.delulu.vpn.policy" /usr/share/polkit-1/actions/org.delulu.vpn.policy
install -m 0644 "$ROOT/packaging/dbus/org.delulu.vpn.conf" /usr/share/dbus-1/system.d/org.delulu.vpn.conf

echo "==> reloading dbus policy"
systemctl reload dbus.service 2>/dev/null || systemctl restart dbus.service

echo "==> starting delulu-vpnd"
systemctl daemon-reload
systemctl enable delulu-vpnd.service >/dev/null
systemctl restart delulu-vpnd.service
sleep 1

if ! systemctl is-active --quiet delulu-vpnd.service; then
  echo "daemon failed to start:" >&2
  journalctl -u delulu-vpnd.service -n 20 --no-pager >&2
  exit 1
fi

echo "==> daemon is active"
systemctl --no-pager status delulu-vpnd.service | head -8
echo
busctl --system status org.delulu.vpn 2>/dev/null | head -4 || true
echo
echo "Status: $(busctl --system call org.delulu.vpn /org/delulu/vpn org.delulu.vpn.Manager Status 2>&1 | head -1)"
