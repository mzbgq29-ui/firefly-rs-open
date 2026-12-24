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
shot full_front --preset full --mood 1 --time 1.1
shot waist_up --preset waist --mood 2 --gesture wave --time 1.4
shot face_closeup --preset face --mood 2 --time 0.85
shot back_view --preset back --mood 1 --time 1.1
shot pose_prop --preset waist --prop henshin --mood 6 --time 1.18
shot weapon --preset full --prop weapon --mood 4 --time 1.2
shot front_right --preset full --azimuth 45 --time 1.1
shot right_side --preset full --azimuth 90 --time 1.1
shot back_right --preset full --azimuth 135 --time 1.1
shot back_left --preset full --azimuth 225 --time 1.1
shot left_side --preset full --azimuth 270 --time 1.1
shot front_left --preset full --azimuth 315 --time 1.1
shot side_face_34 --preset face --azimuth 315 --time 1.1 --mood 2
shot right_profile --preset face --azimuth 78 --time 1.1
shot left_profile --preset face --azimuth 270 --time 1.1
shot hair_profile --preset waist --azimuth 235 --time 1.1
"$bin" --render-still renders/studio_1080.png --preset full --time 1.1 --quality ultra --size 1920x1080
# Crosswind contact, profile clearance, flaring locks, and return to camera.
shot wind_peak --gesture wind --preset full --azimuth 352 --time 1.52
shot wind_temple --gesture wind --preset waist --azimuth 352 --time 2.17
shot wind_profile --gesture wind --preset waist --azimuth 64 --time 2.54
shot wind_back --gesture wind --preset waist --azimuth 197 --time 2.27
shot wind_smile --gesture wind --preset waist --azimuth 352 --time 4.66
