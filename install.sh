#!/usr/bin/env sh
set -eu

REPO="longint2/deckc"
VERSION="${DECKC_VERSION:-latest}"
INSTALL_DIR="${DECKC_INSTALL_DIR:-$HOME/.local/bin}"

OS="$(uname -s)"
ARCH="$(uname -m)"

case "${OS}-${ARCH}" in
  Darwin-arm64|Darwin-aarch64) ASSET="deckc-macos-arm64" ;;
  Linux-x86_64)                ASSET="deckc-linux-x86_64" ;;
  *)
    echo "No prebuilt binary for ${OS}/${ARCH}." >&2
    echo "Install from source with: cargo install --git https://github.com/${REPO}" >&2
    exit 1
    ;;
esac

if [ "${VERSION}" = "latest" ]; then
  URL="https://github.com/${REPO}/releases/latest/download/${ASSET}"
else
  URL="https://github.com/${REPO}/releases/download/${VERSION}/${ASSET}"
fi

TMPFILE="$(mktemp)"
trap 'rm -f "${TMPFILE}"' EXIT

echo "Downloading deckc (${ASSET})..."
curl -fsSL "${URL}" -o "${TMPFILE}"

mkdir -p "${INSTALL_DIR}"
install -m 0755 "${TMPFILE}" "${INSTALL_DIR}/deckc"

echo "Installed deckc to ${INSTALL_DIR}/deckc"
case ":${PATH}:" in
  *":${INSTALL_DIR}:"*) ;;
  *) echo "Add ${INSTALL_DIR} to your PATH to run 'deckc' directly." ;;
esac
