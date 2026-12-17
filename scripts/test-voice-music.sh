#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
: "${OPENAI_API_KEY:?Set OPENAI_API_KEY for this test only}"
export OPENAI_BASE_URL="${OPENAI_BASE_URL:-http://127.0.0.1:3425/v1}"
export MACOSX_DEPLOYMENT_TARGET=14.0
mkdir -p .study
say -v Tingting -r 165 -o .study/qq-command.aiff '打开 QQ 音乐，播放光辉岁月。'
afconvert -f WAVE -d LEI16@16000 -c 1 .study/qq-command.aiff .study/qq-command.wav
ffmpeg -y -v error -i .study/qq-command.wav -af 'adelay=4000,apad=pad_dur=2' .study/qq-mic-test.wav
# Only the short synthetic file is submitted. The padded copy is for speaker testing.
cargo test --manifest-path src-tauri/Cargo.toml --locked --release live_voice_music -- --ignored --nocapture
