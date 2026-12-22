#!/bin/sh
# Renders every character and packs the sheets into assets/sprites. Takes about 20 minutes on two cores.
# Needs gcc, python3, numpy and Pillow.
set -e
cd "$(dirname "$0")"
work=$(mktemp -d)
gcc -O3 -march=native -ffast-math -fopenmp -o "$work/sprites" sprites.c -lm
"$work/sprites" "$work"
python3 pack.py "$work" ../../assets/sprites
rm -r "$work"
