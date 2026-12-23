#!/bin/bash
# Makes the solid models from the sheets. Put each sheet (front, side and back on a dark page, 1920x1280)
# at /tmp/art/NAME.png, then: ./build.sh NAME...   Needs python3 with numpy, scipy and OpenCV, and gcc.
cd "$(dirname "$0")" && gcc -O3 -ffast-math -shared -fPIC help.c -o help.so -lm || exit 1
for n in "$@"; do PYTHONPATH=. python3 -c "
import sys, sculpt, specs
n = sys.argv[1]; m = sculpt.Model(n, specs.S[n]); m.build(); m.save('../../models/painted/' + n + '.glb', 1)" "$n"; done
