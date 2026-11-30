#!/usr/bin/env bash
# Start the Tauri app in dev mode. Fails early with a readable message when the
# system packages or the pinned sing-box binary are missing.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

missing=()
for pkg in webkit2gtk-4.1 gtk+-3.0 libsoup-3.0; do
  pkg-config --exists "$pkg" || missing+=("$pkg")
done
if ((${#missing[@]})); then
  cat >&2 <<EOF
missing pkg-config modules: ${missing[*]}
install them with:
  sudo apt install -y build-essential pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev \\
    libayatana-appindicator3-dev librsvg2-dev libsecret-1-dev libssl-dev
EOF
  exit 1
fi

if [[ ! -x resources/bin/sing-box ]]; then
  bash scripts/fetch-sing-box.sh
fi

export DELULU_VPN_SING_BOX="$ROOT/resources/bin/sing-box"

if [[ ! -d node_modules ]]; then
  npm install
fi

exec npm run tauri dev
