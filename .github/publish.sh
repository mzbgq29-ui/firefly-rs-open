#!/usr/bin/env bash
set -euo pipefail
tag="release-$GITHUB_RUN_ID"
short_sha="${GITHUB_SHA:0:7}"
if ! gh release view "$tag" >/dev/null 2>&1; then
  gh release create "$tag" \
    --target "$GITHUB_SHA" \
    --prerelease \
    --title "Firefly-RS 全平台发布 · $short_sha" \
    --notes "纯 Rust 零引擎流萤实时 3D 渲染器全平台构建（Android ARM64 原生 OpenGL ES 3.0 APK、Windows x64、macOS Universal、Linux x64、WebGL 2 离线包）。" \
    || gh release view "$tag" >/dev/null
fi
for attempt in 1 2 3; do
  if gh release upload "$tag" "$@" --clobber; then
    exit 0
  fi
  sleep 3
done
exit 1
