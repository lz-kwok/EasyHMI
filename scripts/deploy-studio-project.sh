#!/usr/bin/env bash
# 编译并部署 Studio 当前工程（Device+Logic+Scene -> IR）到 RK3506 的 pump-hmi
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PROJECT_REL="${1:?usage: deploy-studio-project.sh <project-relative-path>}"
PROJECT_DIR="$(realpath -m "$ROOT/$PROJECT_REL")"
case "$PROJECT_DIR" in
  "$ROOT"/*) ;;
  *) echo "project must be inside easyhmi workspace" >&2; exit 2 ;;
esac
if [ ! -f "$PROJECT_DIR/project.json" ]; then
  echo "project.json not found in $PROJECT_DIR" >&2
  exit 2
fi
source "$ROOT/scripts/env-rk3506.sh"
IR_PATH="$PROJECT_DIR/generated/ir.json"
cargo run --quiet -p easyhmi-compiler -- compile --project "$PROJECT_DIR" --out "$IR_PATH" >/dev/null
export EASYHMI_IR_PATH="$IR_PATH"
cargo build --release --target armv7-unknown-linux-gnueabihf -p pump-hmi >/dev/null
STRIP="$EASYHMI_TOOLCHAIN/bin/arm-buildroot-linux-gnueabihf-strip"
BIN="$ROOT/target/armv7-unknown-linux-gnueabihf/release/pump-hmi"
cp "$BIN" /tmp/easyhmi-studio-pump-hmi
"$STRIP" /tmp/easyhmi-studio-pump-hmi
echo "Deploying Studio project $PROJECT_REL to RK3506..."
adb push /tmp/easyhmi-studio-pump-hmi /usr/bin/pump-hmi >/dev/null
adb shell '
  chmod +x /usr/bin/pump-hmi
  for name in easyhmi-launcher neon-snake angry-birds snake-game easyhmi-video pump-hmi; do
    pid=$(pidof $name 2>/dev/null || true)
    [ -n "$pid" ] && kill $pid 2>/dev/null || true
  done
  sleep 0.6
  nohup /usr/bin/pump-hmi >/tmp/pump-hmi.log 2>&1 &
  sleep 1
  echo "--- process ---"
  ps | grep pump-hmi | grep -v grep
  echo "--- log ---"
  cat /tmp/pump-hmi.log
  pid=$(pidof pump-hmi)
  if [ -n "$pid" ]; then
    echo "--- memory ---"
    grep -E "VmRSS|VmSize" /proc/$pid/status 2>/dev/null
  fi
'
