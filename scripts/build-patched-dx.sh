#!/usr/bin/env bash
# Build the htmloxus-patched `dx` (dioxus-cli) binary.
# Installs to .context/dx-htmloxus/bin/dx.
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT="$(pwd)"
DIOXUS_DIR="$ROOT/.context/dioxus"
INSTALL_ROOT="$ROOT/.context/dx-htmloxus"

if [ ! -d "$DIOXUS_DIR" ]; then
    echo "error: $DIOXUS_DIR not found — clone dioxus first:" >&2
    echo "  git clone https://github.com/DioxusLabs/dioxus $DIOXUS_DIR" >&2
    echo "  cd $DIOXUS_DIR && git checkout v0.7.9" >&2
    exit 1
fi

cd "$DIOXUS_DIR"
cargo install --path packages/cli --bin dx --root "$INSTALL_ROOT" --locked

echo
echo "Installed: $INSTALL_ROOT/bin/dx"
"$INSTALL_ROOT/bin/dx" --version
