#!/bin/bash
# Installs the app on the emulator, goes in with a new hero, and takes pictures into the log.
set -u
# Nothing may wait for ever on a phone that has no graphics chip.
adb() { timeout -k 5 "${LIMIT:-45}" "$(type -P adb)" "$@"; }
say() { echo "$(date +%T) $*"; }
shot() { adb exec-out screencap -p > /tmp/s.png; convert /tmp/s.png -resize 1100x -quality 70 /tmp/s.jpg 2>/dev/null || python3 -c "print('no convert')"; echo "SHOT $1 $(base64 -w0 /tmp/s.jpg)"; }
# Every dot is worked out by the processor here, so a quarter of them will do.
adb shell wm size 540x1200; adb shell wm density 210
free -m | head -2
say installing
LIMIT=240 adb install -r /tmp/Hellrift.apk || exit 1
adb logcat -c
adb shell settings put secure immersive_mode_confirmations confirmed
say starting
adb shell am start -n games.digital257.hellrift/.Play
# A computer without a graphics chip takes a while.
for i in $(seq 1 40); do
  sleep 6; say "round $i"
  [ "$(adb get-state 2>/dev/null)" = device ] || { echo "MEASURE android the emulator itself is gone, not the app"; free -m | head -2; exit 1; }
  adb shell pidof games.digital257.hellrift >/dev/null || adb shell pidof games.digital257.hellrift >/dev/null || { echo "MEASURE android the app is gone"; adb logcat -d | tail -80; exit 1; }
  adb logcat -d -s Hellrift | grep -q "panicked\|RuntimeError" && { adb logcat -d -s Hellrift | tail -40; exit 1; }
  [ "$i" = 3 ] && shot loading
  [ $((i % 4)) = 0 ] && adb logcat -d -s Hellrift | tail -3
  [ "$i" = 12 ] && shot after-72s
done
size=$(adb shell wm size | grep -o '[0-9]*x[0-9]*' | tail -1); short=${size%x*}; long=${size#*x}
echo "MEASURE android screen $long x $short held sideways"
shot heroes
# The first card, then past the mirror and the opening pictures.
tap() { adb shell input tap $((long * $1 / 1000)) $((short * $2 / 1000)); sleep "${3:-6}"; }
tap 170 480 16; shot mirror
tap 500 930 14; shot after-tap
tap 500 500 10; tap 500 500 10; shot in-the-game
adb shell input keyevent KEYCODE_BACK; sleep 10; shot after-back
adb shell pidof games.digital257.hellrift >/dev/null && echo "MEASURE android still running" || { echo "MEASURE android closed itself"; exit 1; }
adb logcat -d -s Hellrift | tail -25
adb shell dumpsys gfxinfo games.digital257.hellrift | head -12
