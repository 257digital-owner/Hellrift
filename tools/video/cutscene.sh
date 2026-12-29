#!/bin/sh
# Bobby Joe's video cut scenes are all put into the game this way.
# Usage: cutscene.sh UPLOAD.mp4 NAME [FILTERS]
#   FILTERS: ffmpeg filters that paint out buttons or hints drawn into the upload, for instance
#   "delogo=x=1690:y=4:w=228:h=100:enable='between(t,0,2.6)'". The game draws its own Skip button.
# Makes web/cutscenes/NAME.mp4 (played with crate::phone::film) and assets/scenes/NAME.jpg, a late
# frame for builds that cannot play films. Look through the result before committing it.
set -e
in=$1; name=$2; f=${3:+$3,}
root=$(cd "$(dirname "$0")/../.." && pwd)
out=$root/web/cutscenes/$name.mp4
ffmpeg -v error -y -i "$in" -vf "${f}scale=1280:-2" -c:v libx264 -profile:v main -pix_fmt yuv420p -crf 24 \
  -c:a aac -b:a 96k -movflags +faststart "$out"
ffmpeg -v error -y -sseof -1.8 -i "$out" -frames:v 1 -q:v 3 "$root/assets/scenes/$name.jpg"
