#!/bin/sh
# Renders every modelled character and prop and animates the paintings, into assets/sprites.
# Takes about 40 minutes on two cores. Needs gcc, python3, numpy, Pillow, SciPy and OpenCV.
set -e
cd "$(dirname "$0")"
work=$(mktemp -d)
out=../../assets/sprites
gcc -O3 -march=native -ffast-math -fopenmp -o "$work/sprites" sprites.c -lm
mkdir "$work/color" "$work/mask" "$work/joints"
heroes="barbarian wizard monk necromancer hunter crusader"
all="$heroes $(echo $heroes | sed 's/[a-z]*/&2/g') wizard_b necromancer_b hunter_b crusader_b $(echo $heroes | sed 's/[a-z]*/&2_b/g')"
"$work/sprites" "$work/joints" "$all" joints
"$work/sprites" "$work/color"
"$work/sprites" "$work/color" "headgear companions"
"$work/sprites" "$work/mask" "$all headgear" mask
python3 pack.py "$work" "$out"
python3 props.py "$work" "$out"
python3 -I painted.py painted "$out"
rm -r "$work"
