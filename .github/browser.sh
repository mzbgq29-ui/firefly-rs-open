#!/usr/bin/env bash
# Drive the packaged site with W3C WebDriver, without injecting application logic.
set -euo pipefail
base=http://127.0.0.1:9515
printf ".wasm:application/wasm\n" > /tmp/httpd.conf
busybox httpd -c /tmp/httpd.conf -f -p 127.0.0.1:8080 -h "$PWD/site" &
http=$!
chromedriver --port=9515 --log-path=/tmp/firefly-driver.log &
driver=$!
trap 'kill "$driver" "$http" 2>/dev/null || true' EXIT
for i in {1..40}; do curl -sSf "$base/status" >/dev/null 2>&1 && break; sleep .5; done
post(){ curl --max-time 120 -sS -H 'Content-Type: application/json' -d "$2" "$base/$1"; }
session=$(post session '{"capabilities":{"alwaysMatch":{"browserName":"chrome","goog:loggingPrefs":{"browser":"ALL"},"goog:chromeOptions":{"args":["--headless=new","--disable-dev-shm-usage","--use-gl=angle","--use-angle=swiftshader","--enable-unsafe-swiftshader","--enable-webgl","--ignore-gpu-blocklist","--window-size=1344,960","--force-device-scale-factor=0.68","--lang=zh-CN"]}}}}')
sid=$(jq -er '.value.sessionId' <<<"$session") || { echo "$session"; exit 1; }
base="$base/session/$sid"
logs(){
  post se/log '{"type":"browser"}' | tee /tmp/console.json | jq -r '.value[]|[.level,.message]|@tsv'
  jq -e '[.value[]|select(.level=="SEVERE" or (.message|test("WebGL: INVALID|panic|GL_INVALID|GLSL [0-9]|shader compilation failed";"i")))]|length==0' /tmp/console.json
}
locate(){
  post element "$(jq -cn --arg s "$1" '{using:"css selector",value:$s}')" | jq -er '.value["element-6066-11e4-a52e-4f735466cecf"]'
}
click(){
  echo "WebDriver click $1"; local id; id=$(locate "$1")
  post "element/$id/click" '{}' |jq -e '.value==null' >/dev/null
}
# Wait for animation and camera easing in rendered frames, even on a slow software GPU.
settle(){
  local frame count
  frame=$(curl -fsS "$base/element/$canvas/attribute/data-frame" | jq -er .value)
  for _ in {1..120}; do
    sleep .6
    count=$(curl -fsS "$base/element/$canvas/attribute/data-frame" | jq -er .value)
    if (( count >= frame + 8 )); then return 0; fi
  done
  logs
  echo "Frame progression stalled at $count"
  exit 1
}
shot(){
  echo "WebDriver screenshot $1"
  settle
  local result
  for _ in 1 2; do
    result=$(curl -sS --max-time 90 "$base/screenshot")
    if jq -e '.value|type=="string"' <<<"$result" >/dev/null; then
      jq -r .value <<<"$result" | base64 -d > "$1"
      test -s "$1"
      return 0
    fi
    jq -r .value.message <<<"$result"
    logs
  done
  exit 1
}
post url '{"url":"http://127.0.0.1:8080/"}' |jq -e '.value==null'
post timeouts '{"implicit":90000}' >/dev/null
canvas=$(locate '#stage[data-frame]:not([data-frame="1"])') || { logs; exit 1; }
post timeouts '{"implicit":12000}' >/dev/null
profile=$(curl -fsS "$base/element/$canvas/attribute/data-gpu"|jq -r .value)
echo "WebGL profile $profile"
[[ "$profile" == *"Bloom 5"* ]]
logs
click '#pause'
locate '#pause[aria-pressed="true"]' >/dev/null
click '#pause'
click '#tab2'
click '#light1'
click '#wind0'
click '#wind2'
click '#light2'
click '#motes'
click '#motes'
click '#quality2'
profile=$(curl -fsS "$base/element/$canvas/attribute/data-gpu"|jq -r .value)
echo "Multisample WebGL profile $profile"
[[ "$profile" == *"Bloom 5"* && "$profile" != *" 0×"* ]]
shot web_stage.png
click '#wind1'
click '#light0'
click '#tab0'
click '#cam1'
shot web_waist.png
click '#cam3'
settle
shot web_back.png
click '#reset'
settle
click '#photo'
locate '#stage[data-photo="saved"]' >/dev/null
shot web_preview.png
click '#cam2'
click '#tab1'
for i in 1 2 3 4 5 0;do
  click "#face$i"
  locate "#stage[data-face='$i']" >/dev/null
done
click '#look'
click '#look'
click '#auto'
click '#auto'
for i in {1..6}; do click '#vowel'; done
locate '#vowel[aria-pressed="false"]' >/dev/null
click '#blink'
settle
shot web_face.png
# Check the published attribution and the clean photo view independently.
badge=$(locate '#rights')
curl -fsS "$base/element/$badge/text" | jq -e '.value | contains("miHoYo") and contains("神帝宇")'
click '#credits summary'
locate '#credits[open]' >/dev/null
click '#hide'
locate '#interface[data-hidden="yes"]' >/dev/null
curl -fsS "$base/element/$badge/displayed" | jq -e '.value == false'
click '#hide'
locate '#interface[data-hidden="no"]' >/dev/null
logs
curl -fsS -X DELETE "$base" >/dev/null
