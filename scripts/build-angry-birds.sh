#!/usr/bin/env bash
# 构建 ANGRY BIRDS: SLINGSHOT STRIKE（RK3506 release）
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
source "$ROOT/scripts/env-rk3506.sh"
cargo build -p angry-birds --release --target armv7-unknown-linux-gnueabihf --manifest-path "$ROOT/Cargo.toml"
BIN="$ROOT/target/armv7-unknown-linux-gnueabihf/release/angry-birds"
"$EASYHMI_TOOLCHAIN/bin/arm-buildroot-linux-gnueabihf-strip" "$BIN"
echo "built: $BIN"
ls -lh "$BIN"
file "$BIN"
