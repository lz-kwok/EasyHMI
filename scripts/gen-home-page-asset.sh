#!/usr/bin/env bash
# Regenerate crates/launcher/src/home_page0.z from crates/launcher/src/render.rs
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
cat > "$TMP/gen.rs" <<RS
#[path = "$ROOT/crates/launcher/src/calendar.rs"]
mod calendar;
#[path = "$ROOT/crates/launcher/src/render.rs"]
mod render;
fn main() {
    let mut buf = vec![0u32; 800 * 480];
    render::render_home_page(&mut buf, 0);
    let bytes: Vec<u8> = buf.iter().flat_map(|v| v.to_le_bytes()).collect();
    std::fs::write("$TMP/page0.raw", bytes).unwrap();
}
RS
rustc -O "$TMP/gen.rs" -o "$TMP/gen"
"$TMP/gen"
python3 - <<PY
import zlib
raw = open("$TMP/page0.raw", "rb").read()
assert len(raw) == 800 * 480 * 4
open("$ROOT/crates/launcher/src/home_page0.z", "wb").write(zlib.compress(raw, 9))
PY
echo "Generated $ROOT/crates/launcher/src/home_page0.z"
