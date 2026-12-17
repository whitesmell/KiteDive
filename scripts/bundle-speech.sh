#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
contents="${1:?Specify the target app}/Contents"
mkdir -p .study/{sensevoice,sherpa} "$contents/Frameworks" "$contents/Resources/sensevoice"
fetch() {
  if [[ ! -f ".study/$1" ]]; then
    curl -fLsS --retry 2 "$3" -o ".study/$1.part"
    mv ".study/$1.part" ".study/$1"
  fi
  echo "$2  .study/$1" | shasum -a 256 -c -
}
fetch sherpa.tar.bz2 60fe212f37171107d4d8939cdfc4614e4591572d2c0b6e55e30edef5e9ed0c7f https://github.com/k2-fsa/sherpa-onnx/releases/download/v1.12.14/sherpa-onnx-v1.12.14-osx-universal2-shared-no-tts.tar.bz2
tar -xjf .study/sherpa.tar.bz2 -C .study/sherpa --strip-components 1
base=https://huggingface.co/csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17/resolve/main
fetch sensevoice/model.int8.onnx c71f0ce00bec95b07744e116345e33d8cbbe08cef896382cf907bf4b51a2cd51 "$base/model.int8.onnx"
fetch sensevoice/tokens.txt f449eb28dc567533d7fa59be34e2abca8784f771850c78a47fb731a31429a1dc "$base/tokens.txt"
fetch sensevoice/silero_vad.onnx 9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6 https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx
cp .study/sensevoice/{model.int8.onnx,tokens.txt,silero_vad.onnx} "$contents/Resources/sensevoice/"
for lib in libsherpa-onnx-c-api.dylib libonnxruntime.1.17.1.dylib; do
  lipo ".study/sherpa/lib/$lib" -thin arm64 -output "$contents/Frameworks/$lib"
  codesign --force --sign "${KITEDIVE_SIGN_ID:--}" "$contents/Frameworks/$lib"
done
clang -dynamiclib -O2 -arch arm64 -mmacosx-version-min=14.0 -I.study/sherpa/include src-tauri/native/SpeechGate.c \
  -L"$contents/Frameworks" -lsherpa-onnx-c-api -Wl,-rpath,@loader_path -o "$contents/Frameworks/SpeechGate.dylib"
codesign --force --sign "${KITEDIVE_SIGN_ID:--}" "$contents/Frameworks/SpeechGate.dylib"
clang -O2 -arch arm64 -mmacosx-version-min=14.0 -I.study/sherpa/include src-tauri/native/Offline.c \
  -L"$contents/Frameworks" -lsherpa-onnx-c-api -Wl,-rpath,@executable_path/../Frameworks -o "$contents/MacOS/KiteDiveASR"
codesign --force --sign "${KITEDIVE_SIGN_ID:--}" "$contents/MacOS/KiteDiveASR"
