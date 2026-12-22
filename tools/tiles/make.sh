#!/bin/sh
# Paints the dungeon surfaces and the effect atlas into assets/tiles and assets/fx. Takes about
# fifteen seconds. Needs gcc, python3, numpy and Pillow.
set -e
cd "$(dirname "$0")"
work=$(mktemp -d)
gcc -O3 -march=native -ffast-math -fopenmp -o "$work/tiles" tiles.c -lm
gcc -O3 -march=native -ffast-math -fopenmp -o "$work/fx" fx.c -lm
"$work/tiles" "$work"
"$work/fx" "$work"
python3 pack.py "$work" ../../assets
rm -r "$work"
