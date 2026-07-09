#!/bin/bash
set -e

echo "==> Installing cargo-deb..."
cargo install cargo-deb 2>/dev/null || true

echo "==> Building .deb package..."
cd "$(dirname "$0")"
cargo deb

echo ""
echo "==> Done! Package at: target/debian/debclip_$(grep '^version' Cargo.toml | head -1 | cut -d'"' -f2)_amd64.deb"
