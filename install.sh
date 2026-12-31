#!/usr/bin/env bash
# Build and install the `readme` tool.
# Usage: ./install.sh [install-dir]   (default: ~/.local/bin)
set -euo pipefail

cd "$(dirname "$0")"
DEST="${1:-$HOME/.local/bin}"

if ! command -v cargo >/dev/null 2>&1; then
    echo "error: cargo not found. Install Rust first: https://rustup.rs" >&2
    exit 1
fi

echo "Building readme (release)..."
cargo build --release

mkdir -p "$DEST"
install -m 755 target/release/readme "$DEST/readme"
echo "Installed: $DEST/readme"

case ":$PATH:" in
    *":$DEST:"*) echo "Run 'readme' in any folder with a README.md." ;;
    *) echo "warning: $DEST is not in your PATH. Add this to your shell rc:"
       echo "    export PATH=\"$DEST:\$PATH\"" ;;
esac
