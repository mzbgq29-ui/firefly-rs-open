#!/usr/bin/env bash
set -euo pipefail
for archive in "$@"; do
  if unzip -Z1 "$archive" | grep -Eiv '^([.]/)?(firefly(|-integration|\.exe|\.js|_bg\.wasm)|README\.md|START\.txt|index\.html|stage\.css|LICENSE|NOTICE)$'; then
    echo "Unexpected package content"
    exit 1
  fi
done
tag="build-$GITHUB_RUN_ID"
if ! gh release view "$tag" >/dev/null 2>&1; then
  gh release create "$tag" --target "$GITHUB_SHA" --prerelease --title "Firefly · $GITHUB_SHA" --notes "Rust binaries and WebAssembly runtime only. No model or game assets. See README for setup." || gh release view "$tag"
fi
gh release upload "$tag" "$@" --clobber
