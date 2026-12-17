#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
: "${OPENAI_API_KEY:?Set OPENAI_API_KEY for this test only}"
export OPENAI_BASE_URL="${OPENAI_BASE_URL:-http://127.0.0.1:3425/v1}"
export MACOSX_DEPLOYMENT_TARGET=14.0
mkdir -p .study
# Test data never comes from a screen, a microphone or a user's files.
say -v Tingting -o .study/launch.aiff '打开QQ音乐。'
ffmpeg -y -v error -i .study/launch.aiff -ar 16000 -ac 1 .study/launch.wav
ffmpeg -y -v error -f lavfi -i "color=color=0x181a20:size=640x360,drawbox=x=84:y=230:w=80:h=52:color=blue:t=fill,drawbox=x=400:y=60:w=96:h=64:color=red:t=fill,drawbox=x=270:y=158:w=100:h=60:color=green:t=fill" -frames:v 1 .study/chart.jpg
cargo test --manifest-path src-tauri/Cargo.toml --locked --release live_gateway -- --ignored --nocapture
