#!/bin/bash
# Puts the Godot project for a phone together in the folder given: the scripts and levels from here,
# the figures and the lettering from the rest of the game.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); out=$1; hd=$here/../proto3d/models/hd
mkdir -p "$out/heroes" "$out/creatures"
cp -r "$here"/{project.godot,main.tscn,main.gd,figure.gd,level.gd,arcade_screen.gd,README.txt,PROMPT.txt,levels,icon.png} "$out/"
cp "$here"/../assets/fonts/{CrimsonText-SemiBold.ttf,OFL.txt} "$out/"
for pair in ravager stormcaller sunfist gravewright duskstalker aegisborn briarkin:druid pyrewitch:sorceress dawnsworn:paladin bogweaver:hexer longspear:huntress veilblade:assassin; do
  cp "$hd/${pair#*:}.glb" "$out/heroes/${pair%%:*}.glb"
done
cp "$hd"/{skeleton,hag,riftbrute}.glb "$out/creatures/"
mkdir -p "$out/sounds"
cp "$here"/../assets/sound/{battle,swing1,hit1,fallen}.ogg "$out/sounds/"
