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

# Upstream occasionally re-uploads release assets, so keep every checksum we
# have verified for this version. Any listed archive is accepted; anything else
# fails closed.
case "$(uname -m)" in
  x86_64|amd64)
    ARCH="amd64"
    SHA256_LIST=(
      273e16c1c7881bee94d71e2e38f5bbb5e14971995fd8dd4e145394bf6d23311b
      11ed56d0e5619ae779fd76cecd44513d463aaeb4508d1cf45cd61eca285a6663
    )
    ;;
  aarch64|arm64) ARCH="arm64"; SHA256_LIST=() ;;
  *) echo "unsupported architecture: $(uname -m)" >&2; exit 1 ;;
esac

if [[ ${#SHA256_LIST[@]} -eq 0 ]]; then
  echo "no pinned checksum for linux-$ARCH yet; add it to this script first" >&2
  exit 1
fi

KIND="linux-$ARCH-glibc"
TARBALL="sing-box-${VERSION}-${KIND}.tar.gz"
URL="https://github.com/SagerNet/sing-box/releases/download/v${VERSION}/${TARBALL}"

echo "==> downloading $URL"
curl -fsSL --retry 3 -o "$TMP/$TARBALL" "$URL"

echo "==> verifying checksum"
ACTUAL="$(sha256sum "$TMP/$TARBALL" | cut -d' ' -f1)"
SHA256=""
for candidate in "${SHA256_LIST[@]}"; do
  if [[ "$candidate" == "$ACTUAL" ]]; then
    SHA256="$candidate"
    break
  fi
done
if [[ -z "$SHA256" ]]; then
  echo "checksum mismatch for $TARBALL" >&2
  echo "  expected one of: ${SHA256_LIST[*]}" >&2
  echo "  got:             $ACTUAL" >&2
  exit 1
fi

tar -xzf "$TMP/$TARBALL" -C "$TMP"
install -d "$DEST"
install -m 0755 "$TMP/sing-box-${VERSION}-${KIND}/sing-box" "$DEST/sing-box"
echo "$SHA256  $TARBALL" > "$DEST/SHA256SUMS"

echo "==> $("$DEST/sing-box" version | head -1)"
