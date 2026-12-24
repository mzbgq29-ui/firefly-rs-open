#!/usr/bin/env bash
set -euo pipefail
export LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe LP_NUM_THREADS=1
mkdir -p frames
pids=()
for start in 0 45 90 135; do
  ./firefly --render-turntable frames --size 960x1200 --quality high \
    --frames 180 --fps 30 --frame-start "$start" --frame-end "$((start+45))" &
  pids+=("$!")
done
failed=0
for pid in "${pids[@]}"; do wait "$pid" || failed=1; done
test "$failed" = 0
for i in {0..179}; do test -s "$(printf 'frames/frame_%04d.png' "$i")"; done
ffmpeg -v warning -y -framerate 30 -i frames/frame_%04d.png -frames:v 180 \
  -c:v libx264 -pix_fmt yuv420p -crf 17 -preset medium -movflags +faststart firefly_360_showcase.mp4
ffprobe -v error -select_streams v:0 -show_streams -of json firefly_360_showcase.mp4 | \
  jq -e '.streams[0] | .codec_name=="h264" and .pix_fmt=="yuv420p" and .nb_frames=="180" and .avg_frame_rate=="30/1" and .width==960 and .height==1200'
