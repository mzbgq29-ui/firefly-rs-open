#!/usr/bin/env bash
# Restrict studio uploads to the outputs of this run. No external assets or builds.
set -euo pipefail
test "$GITHUB_REF" = refs/heads/main
for f in "$@"; do
  case "$f" in
    firefly-renders.zip|firefly-action-frames.zip|firefly_360_showcase.mp4|firefly_pv_actions.mp4|web_preview.png|web_wave.png|web_face.png|web_back.png|web_wind.png) ;;
    *) echo "Unexpected output $f" >&2; exit 1 ;;
  esac
  test -s "$f"
done
tag="studio-$GITHUB_RUN_ID"
if ! gh release view "$tag" >/dev/null 2>&1; then
  gh release create "$tag" --target "$GITHUB_SHA" --prerelease --title "Firefly studio · ${GITHUB_SHA:0:8}" --notes "Non-commercial rendered previews. Honkai: Star Rail · © miHoYo / HoYoverse · Model editing by 神帝宇 · Original distribution on 模之屋. See NOTICE for attribution and usage terms." || gh release view "$tag"
fi
for attempt in 1 2 3; do
  if gh release upload "$tag" "$@" --clobber; then exit 0; fi
  sleep $((attempt * 5))
done
exit 1
