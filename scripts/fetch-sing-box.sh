#!/usr/bin/env bash
# Download the pinned sing-box release into resources/bin and verify it.
#
# The version and checksums are pinned on purpose: the generated config targets
# a specific schema, and sing-box changes it between minor releases.
set -euo pipefail

VERSION="1.14.6"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DEST="$ROOT/resources/bin"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

case "$(uname -m)" in
  x86_64|amd64) ARCH="amd64"; SHA256="273e16c1c7881bee94d71e2e38f5bbb5e14971995fd8dd4e145394bf6d23311b" ;;
  aarch64|arm64) ARCH="arm64"; SHA256="" ;;
  *) echo "unsupported architecture: $(uname -m)" >&2; exit 1 ;;
esac

if [[ -z "$SHA256" ]]; then
  echo "no pinned checksum for linux-$ARCH yet; add it to this script first" >&2
  exit 1
fi

KIND="linux-$ARCH-glibc"
TARBALL="sing-box-${VERSION}-${KIND}.tar.gz"
URL="https://github.com/SagerNet/sing-box/releases/download/v${VERSION}/${TARBALL}"

echo "==> downloading $URL"
curl -fsSL --retry 3 -o "$TMP/$TARBALL" "$URL"

echo "==> verifying checksum"
echo "$SHA256  $TMP/$TARBALL" | sha256sum -c -

tar -xzf "$TMP/$TARBALL" -C "$TMP"
install -d "$DEST"
install -m 0755 "$TMP/sing-box-${VERSION}-${KIND}/sing-box" "$DEST/sing-box"
echo "$SHA256  $TARBALL" > "$DEST/SHA256SUMS"

echo "==> $("$DEST/sing-box" version | head -1)"
