#!/usr/bin/env bash
set -euo pipefail
glxinfo -B
bin=./firefly
timeout 90 "$bin" --smoke --size 480x600 --quality low
shot() {
  local name="$1"
  shift
  "$bin" --render-still "renders/$name.png" --quality ultra --size 1280x1600 "$@"
  test -s "renders/$name.png"
}
shot full_front --preset full --time 1.1
shot waist_up --preset waist --time 1.4
shot face_closeup --preset face --time 0.85
shot back_view --preset back --time 1.1
shot side_face_34 --preset face --azimuth 315 --time 1.1
shot right_profile --preset face --azimuth 78 --time 1.1
shot left_profile --preset face --azimuth 270 --time 1.1
shot hair_profile --preset waist --azimuth 235 --time 1.1 --wind night
shot golden --preset waist --lighting golden --time 2.4 --wind still
shot fireflies --preset waist --lighting night --wind night --time 1.5
for face in smile shy firm surprised relaxed; do
  shot "face_$face" --preset face --expression "$face" --time 1.1
done
for angle in 0 45 90 135 180 225 270 315; do
  printf -v name 'renders/menu_%03d_1080p.png' "$angle"
  "$bin" --render-still "$name" --preset full --azimuth "$angle" --time 1.1 --quality ultra --size 1920x1080
  test -s "$name"
done
test "$(find renders -name '*.png' | wc -l)" -eq 23
