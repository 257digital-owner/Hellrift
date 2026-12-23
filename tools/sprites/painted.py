"""Turns the hand-supplied character paintings into animated sprite sheets.
Usage: python3 -I painted.py <folder of cut-outs> <assets/sprites> [preview folder]
Each painting is one pose. It is bent on a triangle mesh: every limb has an outline and a joint,
and the frames for standing, walking, striking and falling move those. The files match the other
sheets (see pack.py) but hold one facing, which the game mirrors, and a full alpha picture."""
import ctypes, os, struct, subprocess, sys, tempfile
import cv2
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
IDLE, WALK, DEATH = 8, 10, 8
PAD = 2

# Shoulder and elbow angles, cocked and struck, for a figure with forearms of their own.
CHOP = dict(
    right=dict(armR=((-140, -55), (-48, 8)), armL=((25, 10), (-12, 0))),
    left=dict(armL=((150, 40), (292, 340)), armR=((10, 0), (22, 0))),
    both=dict(armR=((-165, -35), (-40, 5)), armL=((165, 35), (295, 345))),
)


# An arm that hangs down behind, brought right over the head and down in front.
OVERHAND = ((140, 30), (262, 345))

# Outlines and joints are fractions of the cut-out's width and height. `height` is the figure's
# height in sheet pixels: 1.6 times the rendered monsters and twice the rendered heroes, so that the
# detail is still there when the camera comes close.
SPEC = {
    "barbarian": dict(
        height=265, anchor=(0.46, 0.955), bob=0.026, hero=True, moves=("right", "left", "both"),
        wield="armR", head=(0.48, 0.10), weapon=((0.73, 0.55), (0.90, 0.73)), back=(0.46, 0.30),
        swap=dict(left=("armL", (0.15, 0.60), (0.15, 0.80))),
        chop=CHOP,
        fore=dict(
            armL=((0.15, 0.36), [(0.00, 0.35), (0.10, 0.33), (0.23, 0.36), (0.24, 0.46), (0.20, 0.57), (0.24, 0.62), (0.30, 0.66), (0.31, 0.86), (0.22, 0.90), (0.08, 0.89), (0.02, 0.66), (0.00, 0.52)]),
            armR=((0.69, 0.34), [(0.62, 0.34), (0.73, 0.31), (0.81, 0.46), (0.80, 0.52), (0.90, 0.59), (1.00, 0.60), (1.00, 0.84), (0.84, 0.84), (0.72, 0.72), (0.68, 0.58), (0.64, 0.48)]),
        ),
        parts=dict(
            armL=((0.22, 0.26), [(0.13, 0.25), (0.27, 0.26), (0.28, 0.36), (0.22, 0.40), (0.09, 0.40), (0.10, 0.30)]),
            armR=((0.64, 0.25), [(0.60, 0.23), (0.69, 0.22), (0.75, 0.29), (0.77, 0.35), (0.66, 0.37), (0.60, 0.30)]),
            legL=((0.36, 0.63), [(0.24, 0.66), (0.45, 0.64), (0.46, 0.82), (0.40, 1.00), (0.19, 1.00), (0.20, 0.85), (0.26, 0.76)]),
            legR=((0.56, 0.63), [(0.48, 0.66), (0.66, 0.66), (0.70, 0.78), (0.76, 0.94), (0.56, 0.95), (0.50, 0.80)]),
            head=((0.47, 0.18), [(0.37, 0.00), (0.58, 0.00), (0.58, 0.18), (0.40, 0.19)]),
        )),
    "necromancer": dict(
        height=265, anchor=(0.56, 0.945), bob=0.018, hero=True, moves=("right", "left", "both"), hem=0.62,
        wield="armL", head=(0.64, 0.08),
        chop=dict(right=dict(armL=OVERHAND, armR=((25, 0), (-12, 0))),
                  left=dict(armL=((75, 15), (-55, -25)), armR=((48, 0), (-14, 0))),
                  both=dict(armL=((160, 35), (292, 345)), armR=((-42, 0), (28, 0)))),
        fore=dict(armL=((0.32, 0.50), [(0.24, 0.48), (0.38, 0.50), (0.32, 0.62), (0.20, 0.74), (0.13, 0.79), (0.15, 0.86), (0.22, 0.91), (0.34, 0.94), (0.48, 0.95), (0.45, 0.99), (0.30, 1.00), (0.10, 0.97), (0.00, 0.87), (0.00, 0.50), (0.12, 0.50), (0.16, 0.72)])), weapon=((0.31, 0.57), (0.07, 0.86)), back=(0.62, 0.30),
        flames=[[(0.84, 0.21), (1.00, 0.21), (1.00, 0.44), (0.84, 0.44)], [(0.00, 0.50), (0.16, 0.50), (0.18, 0.80), (0.00, 0.80)],
                [(0.06, 0.84), (0.34, 0.84), (0.34, 1.00), (0.06, 1.00)], [(0.37, 0.46), (0.53, 0.46), (0.53, 0.57), (0.37, 0.57)],
                [(0.84, 0.49), (0.93, 0.49), (0.93, 0.61), (0.84, 0.61)]],
        parts=dict(
            armL=((0.41, 0.29), [(0.34, 0.31), (0.40, 0.37), (0.36, 0.54), (0.32, 0.62), (0.20, 0.74), (0.13, 0.79), (0.15, 0.86), (0.22, 0.91), (0.34, 0.94), (0.48, 0.95), (0.45, 0.99), (0.30, 1.00), (0.10, 0.97), (0.00, 0.87), (0.00, 0.50), (0.12, 0.50), (0.16, 0.72), (0.27, 0.58), (0.24, 0.50), (0.28, 0.36)]),
            armR=((0.75, 0.24), [(0.74, 0.19), (0.86, 0.19), (1.00, 0.20), (1.00, 0.52), (0.84, 0.52), (0.78, 0.44), (0.73, 0.31)]),
            head=((0.62, 0.18), [(0.48, 0.00), (0.74, 0.00), (0.74, 0.16), (0.53, 0.18)]),
            legR=((0.72, 0.78), [(0.66, 0.81), (0.83, 0.81), (0.84, 0.93), (0.66, 0.93)]),
        )),
    "skeleton": dict(
        height=170, anchor=(0.56, 0.955), bob=0.030, moves=("left",), chop=dict(left=dict(armL=OVERHAND)),
        fore=dict(armL=((0.37, 0.37), [(0.29, 0.36), (0.44, 0.36), (0.39, 0.50), (0.39, 0.60), (0.16, 0.81), (0.05, 0.92), (0.00, 0.92), (0.00, 0.79), (0.18, 0.62), (0.23, 0.52), (0.28, 0.40)])),
        parts=dict(
            armL=((0.45, 0.22), [(0.36, 0.18), (0.46, 0.21), (0.43, 0.38), (0.39, 0.50), (0.39, 0.60), (0.16, 0.81), (0.05, 0.92), (0.00, 0.92), (0.00, 0.79), (0.18, 0.62), (0.23, 0.52), (0.30, 0.40), (0.33, 0.26)]),
            armR=((0.79, 0.22), [(0.74, 0.19), (0.90, 0.22), (1.00, 0.35), (1.00, 0.66), (0.86, 0.72), (0.73, 0.56), (0.73, 0.36), (0.80, 0.26)]),
            head=((0.57, 0.16), [(0.49, 0.00), (0.66, 0.00), (0.66, 0.145), (0.50, 0.145)]),
            legL=((0.49, 0.59), [(0.40, 0.62), (0.53, 0.62), (0.52, 0.80), (0.46, 0.93), (0.27, 0.93), (0.28, 0.83), (0.38, 0.76)]),
            legR=((0.65, 0.59), [(0.57, 0.62), (0.73, 0.62), (0.77, 0.80), (0.82, 1.00), (0.67, 1.00), (0.62, 0.80)]),
        )),
    "imp": dict(
        height=134, anchor=(0.50, 0.96), bob=0.045, moves=("left",), chop=dict(left=dict(armL=OVERHAND)),
        fore=dict(armL=((0.12, 0.54), [(0.00, 0.52), (0.14, 0.49), (0.26, 0.52), (0.20, 0.62), (0.22, 0.70), (0.25, 0.73), (0.47, 0.90), (0.46, 0.94), (0.19, 0.81), (0.00, 0.63)])),
        parts=dict(
            armL=((0.29, 0.37), [(0.22, 0.34), (0.33, 0.36), (0.26, 0.50), (0.20, 0.62), (0.22, 0.70), (0.25, 0.73), (0.47, 0.90), (0.46, 0.94), (0.19, 0.81), (0.00, 0.63), (0.05, 0.55), (0.15, 0.42)]),
            armR=((0.77, 0.36), [(0.74, 0.33), (0.86, 0.42), (0.95, 0.55), (1.00, 0.70), (0.97, 0.79), (0.85, 0.72), (0.79, 0.56), (0.70, 0.45)]),
            head=((0.62, 0.33), [(0.36, 0.00), (0.87, 0.00), (0.87, 0.28), (0.82, 0.42), (0.66, 0.44), (0.52, 0.28), (0.36, 0.15)]),
            legL=((0.40, 0.63), [(0.27, 0.65), (0.46, 0.65), (0.39, 0.80), (0.31, 0.90), (0.26, 1.00), (0.12, 1.00), (0.14, 0.86), (0.24, 0.74)]),
            legR=((0.60, 0.63), [(0.56, 0.65), (0.72, 0.63), (0.76, 0.78), (0.87, 0.95), (0.70, 0.97), (0.60, 0.80)]),
        )),
    "brute": dict(
        height=200, anchor=(0.50, 0.955), bob=0.022, moves=("both",),
        chop=dict(both=dict(armL=((148, 30), (286, 345)), armR=((-150, -30), (-55, 0)))),
        fore=dict(armL=((0.13, 0.48), [(0.00, 0.46), (0.25, 0.46), (0.22, 0.55), (0.26, 0.72), (0.20, 0.83), (0.00, 0.80)]),
                  armR=((0.87, 0.48), [(0.75, 0.46), (1.00, 0.46), (1.00, 0.79), (0.82, 0.79), (0.78, 0.60)])),
        parts=dict(
            armL=((0.23, 0.31), [(0.10, 0.20), (0.28, 0.27), (0.27, 0.40), (0.22, 0.55), (0.26, 0.72), (0.20, 0.83), (0.00, 0.80), (0.00, 0.45), (0.04, 0.30)]),
            armR=((0.79, 0.31), [(0.73, 0.23), (0.92, 0.30), (1.00, 0.55), (1.00, 0.79), (0.82, 0.79), (0.78, 0.60), (0.73, 0.45), (0.70, 0.34)]),
            head=((0.60, 0.27), [(0.50, 0.06), (0.68, 0.06), (0.68, 0.28), (0.52, 0.28)]),
            legL=((0.36, 0.67), [(0.24, 0.70), (0.47, 0.70), (0.45, 0.84), (0.38, 1.00), (0.14, 1.00), (0.17, 0.86), (0.24, 0.80)]),
            legR=((0.66, 0.67), [(0.56, 0.70), (0.76, 0.70), (0.80, 0.83), (0.83, 0.94), (0.62, 0.94), (0.56, 0.82)]),
        )),
    # Painted facing left, so it is turned round; the outlines are for the picture as painted.
    "thief": dict(
        height=146, anchor=(0.50, 0.96), bob=0.040, moves=("left",), turned=True,
        parts=dict(
            sack=((0.58, 0.58), [(0.28, 0.00), (1.00, 0.00), (1.00, 0.66), (0.66, 0.66), (0.54, 0.45), (0.42, 0.36), (0.28, 0.30)]),
            head=((0.38, 0.58), [(0.00, 0.38), (0.48, 0.36), (0.48, 0.62), (0.14, 0.62)]),
            armL=((0.28, 0.57), [(0.16, 0.60), (0.32, 0.60), (0.30, 0.84), (0.16, 0.84)]),
            legL=((0.38, 0.74), [(0.20, 0.79), (0.44, 0.73), (0.40, 0.86), (0.36, 0.97), (0.16, 0.97)]),
            legR=((0.65, 0.73), [(0.57, 0.73), (0.74, 0.73), (0.84, 0.90), (0.87, 1.00), (0.62, 1.00), (0.58, 0.84)]),
        )),
    "crusader": dict(
        height=265, anchor=(0.55, 0.955), bob=0.022, hero=True, moves=("right", "right", "both"), turned=True, hem=0.62,
        wield="armL", head=(0.54, 0.08), weapon=((0.20, 0.55), (0.10, 0.85)), back=(0.52, 0.28),
        chop=dict(right=dict(armL=((-140, -40), (-52, 6)), armR=((-8, 0), (12, 0))),
                  both=dict(armL=((-165, -35), (-40, 4)), armR=((-35, 0), (8, 0)))),
        parts=dict(
            armL=((0.32, 0.26), [(0.27, 0.24), (0.38, 0.24), (0.39, 0.34), (0.33, 0.38), (0.26, 0.37), (0.25, 0.30)]),
            armR=((0.78, 0.29), [(0.76, 0.33), (0.93, 0.26), (1.00, 0.33), (0.99, 0.62), (0.90, 0.91), (0.82, 0.84), (0.77, 0.66), (0.75, 0.40)]),
            head=((0.54, 0.17), [(0.45, 0.00), (0.63, 0.00), (0.63, 0.16), (0.47, 0.18)]),
            legL=((0.40, 0.66), [(0.28, 0.76), (0.42, 0.75), (0.45, 0.93), (0.25, 0.95)]),
            legR=((0.66, 0.66), [(0.58, 0.76), (0.74, 0.76), (0.78, 1.00), (0.64, 1.00)]),
        ),
        fore=dict(armL=((0.29, 0.36), [(0.26, 0.34), (0.35, 0.35), (0.33, 0.45), (0.32, 0.53), (0.27, 0.57), (0.19, 0.62), (0.18, 0.74), (0.26, 0.79), (0.28, 0.86), (0.20, 0.94), (0.08, 0.95), (0.00, 0.86), (0.00, 0.79), (0.08, 0.74), (0.12, 0.72), (0.13, 0.60), (0.18, 0.54), (0.20, 0.47), (0.22, 0.38)]))),
    "hunter": dict(
        height=265, anchor=(0.50, 0.955), bob=0.026, hero=True, moves=("right", "left", "both"), turned=True, hem=0.62, lean=0.35,
        wield="armL", head=(0.46, 0.08), weapon=((0.17, 0.55), (0.04, 0.65)), back=(0.62, 0.28),
        swap=dict(left=("armR", (0.74, 0.58), (0.84, 0.70))),
        chop=dict(right=dict(armL=((-14, -44), (-24, -58)), armR=((8, 0), (-4, 0))),
                  left=dict(armR=((-70, -12), (-92, -22)), armL=((8, 0), (-4, 0))),
                  both=dict(armL=((-14, -42), (-26, -58)), armR=((-60, -12), (-86, -20)))),
        parts=dict(
            armL=((0.32, 0.26), [(0.27, 0.23), (0.38, 0.24), (0.36, 0.36), (0.31, 0.42), (0.22, 0.41), (0.24, 0.30)]),
            armR=((0.66, 0.30), [(0.62, 0.28), (0.72, 0.28), (0.76, 0.38), (0.67, 0.40), (0.63, 0.34)]),
            head=((0.48, 0.18), [(0.35, 0.00), (0.63, 0.00), (0.63, 0.18), (0.36, 0.19)]),
            legL=((0.37, 0.60), [(0.26, 0.72), (0.40, 0.72), (0.38, 0.90), (0.19, 0.90)]),
            legR=((0.57, 0.60), [(0.55, 0.72), (0.70, 0.72), (0.76, 1.00), (0.62, 1.00)]),
        ),
        fore=dict(
            armL=((0.27, 0.35), [(0.24, 0.33), (0.34, 0.34), (0.27, 0.45), (0.25, 0.53), (0.30, 0.60), (0.31, 0.63), (0.16, 0.65), (0.07, 0.68), (0.00, 0.69), (0.00, 0.60), (0.03, 0.53), (0.01, 0.47), (0.07, 0.48), (0.14, 0.50), (0.17, 0.44), (0.21, 0.35)]),
            armR=((0.71, 0.38), [(0.65, 0.37), (0.77, 0.37), (0.81, 0.50), (0.79, 0.54), (0.84, 0.62), (0.92, 0.54), (0.91, 0.63), (0.88, 0.70), (0.89, 0.75), (0.81, 0.76), (0.75, 0.70), (0.53, 0.68), (0.53, 0.65), (0.70, 0.67), (0.72, 0.60), (0.69, 0.53), (0.67, 0.47)]))),
    "wizard": dict(
        height=265, anchor=(0.50, 0.955), bob=0.018, hero=True, moves=("right", "left", "both"), hem=0.55, lean=0.45,
        wield="armL", head=(0.52, 0.08), weapon=((0.15, 0.48), (0.09, 0.09)), back=(0.50, 0.28),
        swap=dict(right=("armR", (0.83, 0.37), (0.86, 0.26))),
        flames=[[(0.73, 0.11), (0.99, 0.11), (0.99, 0.34), (0.73, 0.34)]],
        chop=dict(right=dict(armR=((-58, -20), (16, 8)), armL=((6, 0), (-4, 0))),
                  left=dict(armL=((38, 12), (-16, -6)), armR=((10, 0), (-2, 0))),
                  both=dict(armL=((45, 14), (-14, -6)), armR=((-45, -12), (10, 4)))),
        parts=dict(
            armL=((0.37, 0.26), [(0.25, 0.22), (0.40, 0.24), (0.36, 0.36), (0.24, 0.40), (0.20, 0.34)]),
            armR=((0.65, 0.26), [(0.62, 0.22), (0.72, 0.24), (0.76, 0.34), (0.68, 0.38), (0.62, 0.30)]),
            head=((0.52, 0.20), [(0.41, 0.00), (0.63, 0.00), (0.63, 0.19), (0.45, 0.20)]),
            legR=((0.60, 0.70), [(0.55, 0.81), (0.75, 0.81), (0.76, 0.93), (0.57, 0.93)]),
        ),
        fore=dict(
            armL=((0.25, 0.35), [(0.00, 0.00), (0.20, 0.00), (0.19, 0.25), (0.15, 0.30), (0.17, 0.34), (0.24, 0.33), (0.31, 0.38), (0.27, 0.46), (0.20, 0.50), (0.22, 0.55), (0.25, 0.70), (0.30, 0.85), (0.33, 0.97), (0.25, 0.98), (0.22, 0.85), (0.16, 0.66), (0.12, 0.52), (0.11, 0.45), (0.13, 0.40), (0.09, 0.38), (0.05, 0.38), (0.00, 0.25)]),
            armR=((0.71, 0.34), [(0.68, 0.31), (0.77, 0.31), (0.72, 0.26), (0.75, 0.11), (1.00, 0.11), (1.00, 0.34), (0.94, 0.40), (0.84, 0.42), (0.79, 0.44), (0.72, 0.41), (0.68, 0.37)]))),
    "monk": dict(
        height=265, anchor=(0.54, 0.955), bob=0.028, hero=True, moves=("right", "left", "both"), hem=0.60,
        wield="armR", head=(0.54, 0.08), weapon=((0.86, 0.55), (0.93, 0.66)), back=(0.55, 0.26),
        swap=dict(left=("armL", (0.17, 0.45), (0.01, 0.54))),
        chop=CHOP,
        parts=dict(
            armL=((0.36, 0.21), [(0.33, 0.18), (0.42, 0.19), (0.40, 0.27), (0.34, 0.34), (0.30, 0.37), (0.22, 0.32), (0.27, 0.24)]),
            armR=((0.76, 0.22), [(0.70, 0.18), (0.85, 0.20), (0.94, 0.29), (0.97, 0.37), (0.84, 0.39), (0.78, 0.33), (0.72, 0.27)]),
            head=((0.54, 0.15), [(0.43, 0.00), (0.66, 0.00), (0.66, 0.11), (0.57, 0.15), (0.49, 0.13), (0.44, 0.08)]),
            legL=((0.41, 0.62), [(0.29, 0.73), (0.43, 0.73), (0.45, 0.80), (0.43, 0.86), (0.32, 0.91), (0.20, 0.91), (0.20, 0.86), (0.30, 0.80)]),
            legR=((0.68, 0.64), [(0.70, 0.81), (0.82, 0.81), (0.85, 1.00), (0.72, 1.00), (0.72, 0.90)]),
        ),
        fore=dict(
            armL=((0.28, 0.32), [(0.21, 0.28), (0.32, 0.31), (0.31, 0.37), (0.25, 0.41), (0.22, 0.47), (0.19, 0.50), (0.13, 0.49), (0.08, 0.49), (0.03, 0.57), (0.00, 0.56), (0.00, 0.48), (0.06, 0.42), (0.14, 0.40), (0.18, 0.33)]),
            armR=((0.88, 0.37), [(0.82, 0.36), (0.96, 0.34), (1.00, 0.40), (0.97, 0.52), (1.00, 0.58), (0.97, 0.64), (0.90, 0.69), (0.86, 0.66), (0.79, 0.67), (0.77, 0.65), (0.84, 0.59), (0.78, 0.56), (0.77, 0.50), (0.83, 0.47), (0.83, 0.40)]))),
    "warden": dict(
        height=330, anchor=(0.46, 0.965), bob=0.018, moves=("left",), turned=True, hem=0.62,
        chop=dict(left=dict(armL=((-48, -18), (52, 36)))),
        parts=dict(
            armL=((0.37, 0.36), [(0.33, 0.33), (0.42, 0.34), (0.40, 0.47), (0.30, 0.50), (0.28, 0.42)]),
            head=((0.48, 0.31), [(0.40, 0.17), (0.56, 0.17), (0.56, 0.31), (0.40, 0.32)]),
            legL=((0.40, 0.60), [(0.28, 0.76), (0.42, 0.76), (0.42, 0.95), (0.26, 0.96)]),
            legR=((0.53, 0.60), [(0.50, 0.76), (0.62, 0.76), (0.63, 1.00), (0.52, 1.00)]),
        ),
        fore=dict(armL=((0.29, 0.45), [(0.00, 0.20), (0.09, 0.00), (0.17, 0.00), (0.22, 0.18), (0.31, 0.24), (0.22, 0.26), (0.24, 0.40), (0.33, 0.42), (0.34, 0.49), (0.26, 0.50), (0.25, 0.56), (0.28, 0.70), (0.31, 0.85), (0.33, 0.90), (0.27, 0.92), (0.24, 0.75), (0.19, 0.60), (0.18, 0.46), (0.17, 0.34), (0.11, 0.44), (0.03, 0.30)]))),
    "goatman": dict(
        height=205, anchor=(0.50, 0.96), bob=0.032, moves=("left",), turned=True,
        chop=dict(left=dict(armL=((-30, -18), (58, 30)))),
        parts=dict(
            armL=((0.39, 0.38), [(0.28, 0.36), (0.44, 0.34), (0.40, 0.48), (0.27, 0.48)]),
            head=((0.50, 0.33), [(0.28, 0.08), (0.78, 0.08), (0.78, 0.26), (0.55, 0.36), (0.30, 0.34)]),
            legL=((0.42, 0.65), [(0.26, 0.79), (0.42, 0.77), (0.40, 0.90), (0.24, 0.90)]),
            legR=((0.66, 0.65), [(0.60, 0.80), (0.78, 0.80), (0.76, 1.00), (0.62, 1.00)]),
        ),
        fore=dict(armL=((0.27, 0.44), [(0.00, 0.00), (0.08, 0.02), (0.14, 0.22), (0.18, 0.36), (0.13, 0.40), (0.20, 0.40), (0.30, 0.39), (0.30, 0.47), (0.20, 0.48), (0.24, 0.52), (0.23, 0.58), (0.18, 0.55), (0.20, 0.68), (0.27, 0.82), (0.28, 0.86), (0.21, 0.88), (0.17, 0.75), (0.14, 0.60), (0.07, 0.60), (0.06, 0.48), (0.01, 0.45), (0.02, 0.30), (0.00, 0.20)]))),
    "cultist": dict(
        height=200, anchor=(0.55, 0.975), bob=0.020, moves=("left",), hem=0.55, lean=0.5,
        flames=[[(0.82, 0.21), (0.98, 0.21), (0.98, 0.44), (0.82, 0.44)]],
        chop=dict(left=dict(armL=((45, 10), (-22, 0)), armR=((-48, -12), (12, 6)))),
        parts=dict(
            armL=((0.38, 0.28), [(0.32, 0.25), (0.44, 0.26), (0.36, 0.42), (0.28, 0.42)]),
            armR=((0.71, 0.28), [(0.66, 0.24), (0.78, 0.26), (0.82, 0.36), (0.72, 0.38), (0.68, 0.32)]),
            head=((0.52, 0.21), [(0.40, 0.00), (0.66, 0.00), (0.66, 0.20), (0.42, 0.21)]),
        ),
        fore=dict(
            armL=((0.32, 0.40), [(0.27, 0.38), (0.38, 0.40), (0.34, 0.47), (0.30, 0.51), (0.28, 0.57), (0.18, 0.57), (0.10, 0.64), (0.00, 0.66), (0.00, 0.62), (0.14, 0.52), (0.18, 0.46), (0.24, 0.44)]),
            armR=((0.77, 0.36), [(0.72, 0.33), (0.82, 0.31), (0.84, 0.20), (0.96, 0.20), (0.98, 0.42), (0.96, 0.47), (0.92, 0.48), (0.90, 0.60), (0.83, 0.62), (0.78, 0.48), (0.73, 0.40)]))),
    "spider": dict(
        height=170, anchor=(0.48, 0.86), bob=0.022, moves=("bite",), crawls=True,
        parts=dict(
            leg1=((0.21, 0.37), [(0.00, 0.40), (0.19, 0.33), (0.23, 0.40), (0.06, 0.55), (0.00, 0.58)]),
            leg2=((0.25, 0.46), [(0.01, 0.58), (0.19, 0.43), (0.27, 0.49), (0.09, 0.66), (0.04, 0.75), (0.01, 0.75)]),
            leg3=((0.31, 0.55), [(0.12, 0.76), (0.24, 0.56), (0.33, 0.54), (0.21, 0.75), (0.17, 0.91), (0.12, 0.88)]),
            leg4=((0.39, 0.60), [(0.36, 0.58), (0.43, 0.60), (0.44, 0.80), (0.49, 1.00), (0.42, 0.97), (0.37, 0.75)]),
            leg5=((0.81, 0.43), [(0.78, 0.40), (0.88, 0.40), (1.00, 0.60), (1.00, 0.78), (0.96, 0.78), (0.93, 0.62), (0.81, 0.50)]),
            leg6=((0.70, 0.34), [(0.62, 0.18), (0.75, 0.20), (0.95, 0.42), (0.96, 0.52), (0.85, 0.40), (0.69, 0.36), (0.63, 0.34)]),
            fang1=((0.55, 0.64), [(0.52, 0.62), (0.60, 0.64), (0.75, 0.80), (0.73, 0.84), (0.60, 0.78), (0.52, 0.68)]),
            fang2=((0.79, 0.56), [(0.76, 0.53), (0.83, 0.54), (0.87, 0.66), (0.83, 0.83), (0.78, 0.82), (0.82, 0.68), (0.76, 0.60)]),
            sack=((0.46, 0.40), [(0.14, 0.00), (0.60, 0.00), (0.60, 0.36), (0.40, 0.46), (0.18, 0.40)]),
        )),
}
# How far from its joint a limb takes to move freely, as a fraction of the height.
EASE = dict(armL=0.12, armR=0.12, legL=0.10, legR=0.10, head=0.04, sack=0.10, leg1=0.08, leg2=0.08, leg3=0.08, leg4=0.08, leg5=0.08, leg6=0.08, fang1=0.05, fang2=0.05)


def smooth(x):
    x = np.clip(x, 0.0, 1.0)
    return x * x * (3.0 - 2.0 * x)


def ease(t):
    return float(smooth(t))


def curve(t):
    """Drawn back (-1), thrown forward (+1), and home again. It starts already drawn back a good
    way, because the game shows the first frame while a monster winds up."""
    if t < 0.20:
        return -0.75 - 0.25 * ease(t / 0.20)
    if t < 0.46:
        return -1.0 + 2.0 * ease((t - 0.20) / 0.26)
    if t < 0.62:
        return 1.0
    return 1.0 - ease((t - 0.62) / 0.38)


def strike(t):
    """A hero's blow as (how far cocked, how far through the sweep, how far home again). The
    first frame is already cocked, because the blow lands in the game as the swing starts."""
    return (1.0, ease((t - 0.16) / 0.30), ease((t - 0.70) / 0.30))


def chop(spec, limb, kind, t):
    """(shoulder, elbow) angles of one arm on this frame of a blow."""
    _, go, home = strike(t)
    (a0, e0), (a1, e1) = spec["chop"][kind][limb]
    a, e = a0 + (a1 - a0) * go, e0 + (e1 - e0) * go
    # An arm that came over the top finishes its circle on the way home.
    back_a, back_e = (360.0 if a1 > 180 else 0.0), (360.0 if e1 > 180 else 0.0)
    return a + (back_a - a) * home, e + (back_e - e) * home


def crawl(spec, anim, t, g, limb):
    """A many-legged thing: its legs step in turn, it rears and snaps forward to bite, and it
    goes down flat with its legs drawn in."""
    tau = 2.0 * np.pi
    a = tau * t
    if anim == "idle":
        b = np.sin(a)
        g.update(sy=1.0 + 0.014 * b)
        limb("sack", 1.6 * b)
        limb("fang1", 4.0 * b)
        limb("fang2", -4.0 * b)
    elif anim == "walk":
        g.update(dy=-abs(np.sin(a * 2.0)) * spec["bob"], angle=1.5 * np.sin(a))
        for i in range(1, 7):
            way = 1.0 if i % 2 else -1.0
            limb(f"leg{i}", 9.0 * way * np.cos(a * 2.0), dy=-max(0.0, way * np.sin(a * 2.0)) * 0.05)
        limb("sack", 2.5 * np.sin(a * 2.0 - 0.8))
    elif anim == "attack":
        k = curve(t)
        w, h = max(0.0, -k), max(0.0, k)
        g.update(angle=-14.0 * w + 11.0 * h, dx=-0.05 * w + 0.16 * h, dy=-0.05 * w, sy=1.0 + 0.04 * w - 0.06 * h)
        limb("fang1", 34.0 * w - 16.0 * h)
        limb("fang2", -30.0 * w + 14.0 * h)
        for i, turn in ((5, -30.0), (6, -18.0), (4, 16.0)):
            limb(f"leg{i}", turn * w - 0.3 * turn * h)
    else:
        e = ease(t)
        g.update(sy=1.0 - 0.45 * e, sx=1.0 + 0.08 * e, angle=-8.0 * e)
        for i in range(1, 7):
            limb(f"leg{i}", (22.0 if i <= 3 else -22.0) * e)
        limb("sack", 8.0 * e)


def move(spec, anim, t, step):
    """Where the whole figure and each limb go. Angles are degrees, clockwise on the screen (the
    figure faces right, so clockwise leans forward); shifts are fractions of the height."""
    g = dict(angle=0.0, dx=0.0, dy=0.0, sx=1.0, sy=1.0)
    p = {name: dict(angle=0.0, dx=0.0, dy=0.0) for name in spec["parts"]}

    def limb(name, angle=0.0, dx=0.0, dy=0.0):
        if name in p:
            p[name]["angle"] += angle
            p[name]["dx"] += dx
            p[name]["dy"] += dy

    tau = 2.0 * np.pi
    if spec.get("crawls"):
        crawl(spec, anim, t, g, limb)
    elif anim == "idle":
        b = np.sin(tau * t)
        g.update(sy=1.0 + 0.011 * b, sx=1.0 - 0.005 * b)
        limb("armL", 1.3 * b)
        limb("armR", -1.3 * b)
        limb("head", dy=-0.003 * np.sin(tau * t - 0.6))
        limb("sack", 0.9 * np.sin(tau * t - 1.0))
    elif anim == "walk":
        a = tau * t
        s, c, bob = np.sin(a), np.cos(a), spec["bob"]
        g.update(angle=2.0 + 2.4 * s, dx=0.008 * s, dy=-abs(s) * bob, sy=1.0 + 0.012 * abs(s), sx=1.0 - 0.006 * abs(s))
        lift = 0.055
        limb("legL", -10.0 * c, 0.032 * c, -max(0.0, s) * lift)
        limb("legR", 10.0 * c, -0.032 * c, -max(0.0, -s) * lift)
        limb("armL", 7.0 * s)
        limb("armR", -7.0 * s)
        limb("head", dy=-0.006 * abs(np.sin(a - 0.5)))
        limb("sack", 5.0 * np.sin(a - 0.9), dy=-0.022 * abs(np.sin(a - 0.7)))
    elif anim == "attack" and "chop" in spec:
        kind = spec["moves"][step]
        _, go, home = strike(t)
        w, h = (1.0 - go) * (1.0 - home), go * (1.0 - home)
        lean = spec.get("lean", 1.0)
        heavy = (1.6 if kind == "both" else 1.0) * lean
        g.update(angle=(-9.0 * w + 13.0 * h) * heavy, dx=(-0.035 * w + 0.095 * h) * heavy,
                 sy=1.0 + (0.035 * w - 0.065 * h) * heavy, sx=1.0 - 0.015 * w + 0.045 * h)
        for name in spec["chop"][kind]:
            a, e = chop(spec, name, kind, t)
            limb(name, a)
            p[name]["elbow"] = e
        limb("legR", -9.0 * h, dx=0.045 * h)
        limb("legL", 9.0 * h, dx=-0.040 * h)
        limb("head", dy=0.012 * h)
    elif anim == "attack":
        k = curve(t)
        w, h = max(0.0, -k), max(0.0, k)
        kind = spec["moves"][step]
        g.update(angle=-7.0 * w + 10.0 * h, dx=-0.022 * w + 0.065 * h, sy=1.0 + 0.022 * w - 0.050 * h, sx=1.0 - 0.012 * w + 0.040 * h)
        if kind == "right":
            limb("armR", -44.0 * w + 30.0 * h)
            limb("armL", 8.0 * w - 6.0 * h)
        elif kind == "left":
            limb("armL", 40.0 * w - 40.0 * h)
            limb("armR", -8.0 * w + 6.0 * h, dx=0.035 * h)
        else:
            limb("armR", -52.0 * w + 24.0 * h, dy=-0.02 * w)
            limb("armL", 46.0 * w - 30.0 * h, dy=-0.02 * w)
            g.update(angle=-10.0 * w + 14.0 * h, sy=1.0 + 0.045 * w - 0.085 * h, sx=1.0 - 0.02 * w + 0.06 * h)
        limb("legR", dx=0.022 * h)
        limb("legL", dx=-0.022 * h)
        limb("head", dy=0.012 * h)
        limb("sack", -8.0 * w + 8.0 * h)
    else:  # falling, on the back
        e = ease(t)
        g.update(angle=-80.0 * e, dx=0.34 * e, dy=-0.07 * e - 0.03 * np.sin(np.pi * t), sy=1.0 - 0.12 * e, sx=1.0 + 0.02 * e)
        limb("armL", -40.0 * e)
        limb("armR", 12.0 * e)
        limb("head", -14.0 * e)
        limb("legR", -16.0 * e)
        limb("sack", 16.0 * e)
    return g, p


def turn_about(points, pivot, angle, sx=1.0, sy=1.0):
    a = np.radians(angle)
    c, s = np.cos(a), np.sin(a)
    q = (points - pivot) * np.array([sx, sy], np.float32)
    return pivot + np.stack([q[..., 0] * c - q[..., 1] * s, q[..., 0] * s + q[..., 1] * c], -1)


class Figure:
    """One painting at working size (twice the sheet's), with its mesh and limb weights."""

    def __init__(self, name, spec, folder):
        im = cv2.imread(f"{folder}/{name}.png", cv2.IMREAD_UNCHANGED).astype(np.float32) / 255.0
        high = spec["height"] * 2
        wide = int(round(im.shape[1] * high / im.shape[0]))
        pm = im.copy()
        pm[..., :3] *= pm[..., 3:]
        self.pm = np.ascontiguousarray(cv2.resize(pm, (wide, high), interpolation=cv2.INTER_AREA))
        self.spec, self.w, self.h = spec, wide, high
        flip = spec.get("turned", False)
        if flip:
            self.pm = np.ascontiguousarray(self.pm[:, ::-1])
        self.at = lambda u, v: np.array([(1.0 - u if flip else u) * wide, v * high], np.float32)
        yy, xx = np.mgrid[0:high, 0:wide].astype(np.float32)
        self.pivot, self.weight, cut = {}, {}, {}
        for limb, (pivot, outline) in spec["parts"].items():
            self.pivot[limb] = self.at(*pivot)
            fill = np.zeros((high, wide), np.float32)
            cv2.fillPoly(fill, [np.array([self.at(u, v) for u, v in outline], np.int32)], 1.0)
            far = smooth(np.hypot(xx - self.pivot[limb][0], yy - self.pivot[limb][1]) / (EASE[limb] * high))
            if limb.startswith("arm"):
                cut[limb] = cv2.GaussianBlur(fill, (0, 0), 1.0)
                self.weight[limb] = far
                if limb in spec.get("fore", {}):
                    pivot, outline = spec["fore"][limb]
                    self.pivot["fore" + limb] = self.at(*pivot)
                    fill = np.zeros((high, wide), np.float32)
                    cv2.fillPoly(fill, [np.array([self.at(u, v) for u, v in outline], np.int32)], 1.0)
                    fore = cv2.GaussianBlur(fill, (0, 0), 1.0)
                    cut["fore" + limb] = fore
                    # The upper arm is what is left of the outline.
                    cut[limb] = cut[limb] * (1.0 - fore)
                    self.weight["fore" + limb] = np.ones((high, wide), np.float32)
                    # A rigid upper arm, overlapping the elbow so that no gap opens there.
                    self.weight[limb] = far
            else:
                self.weight[limb] = cv2.GaussianBlur(fill, (0, 0), high * 0.014) * far
        # The head comes first where outlines overlap, then legs and the rest.
        left = np.ones((high, wide), np.float32)
        for group in (("head",), ("legL", "legR", "sack")):
            total = sum((self.weight[n] for n in group if n in self.weight), np.zeros((high, wide), np.float32))
            share = np.where(total > 1.0, 1.0 / np.maximum(total, 1e-6), 1.0) * left
            for n in group:
                if n in self.weight:
                    self.weight[n] = self.weight[n] * share
            left = left * (1.0 - np.minimum(total, 1.0))
        self.layers = [(None, self.lift_off(cut))]
        for limb, mask in cut.items():
            self.layers.append((limb, np.ascontiguousarray(self.pm * mask[..., None])))
        self.flame = None
        if "flames" in spec:
            fill = np.zeros((high, wide), np.float32)
            for outline in spec["flames"]:
                cv2.fillPoly(fill, [np.array([self.at(u, v) for u, v in outline], np.int32)], 1.0)
            self.flame = cv2.GaussianBlur(fill, (0, 0), high * 0.012)
        step = 6
        xs = np.linspace(-step, wide + step, wide // step + 3)
        ys = np.linspace(-step, high + step, high // step + 3)
        gx, gy = np.meshgrid(xs, ys)
        self.grid = np.stack([gx, gy], -1).astype(np.float32).reshape(-1, 2)
        n, m = len(xs), len(ys)
        i = np.arange(n * m).reshape(m, n)
        a, b, c, d = i[:-1, :-1].ravel(), i[:-1, 1:].ravel(), i[1:, :-1].ravel(), i[1:, 1:].ravel()
        self.tris = np.ascontiguousarray(np.concatenate([np.stack([a, b, c], 1), np.stack([b, d, c], 1)]).astype(np.int32))
        level = np.zeros(len(self.grid), np.uint8)
        if "head" in self.weight:
            level[self.sample(self.weight["head"], self.grid) > 0.35] = 1
        self.level = np.ascontiguousarray(level[self.tris].max(1))

    def lift_off(self, cut):
        """The painting without its arms. Near each shoulder it keeps them, so that no gap opens,
        and where an arm lay across the body the body is painted in behind it."""
        gone = np.zeros((self.h, self.w), np.float32)
        every = np.zeros((self.h, self.w), np.float32)
        for limb, mask in cut.items():
            gone = np.maximum(gone, mask * self.weight[limb])
            every = np.maximum(every, mask)
        for limb, mask in cut.items():
            if limb.startswith("fore"):
                gone = np.maximum(gone, mask)
        body = self.pm * (1.0 - gone[..., None])
        a = self.pm[..., 3]
        there = ((a * (1.0 - every)) > 0.5).astype(np.uint8)
        k = int(self.h * 0.13) | 1
        closed = cv2.morphologyEx(there, cv2.MORPH_CLOSE, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (k, k)))
        hole = ((gone > 0.3) & (closed > 0) & (a > 0.5)).astype(np.uint8)
        if hole.any():
            flat = (np.clip(body[..., :3] / np.maximum(body[..., 3:], 1e-3), 0, 1) * 255).astype(np.uint8)
            unknown = ((body[..., 3] < 0.5) | (hole > 0)).astype(np.uint8)
            fill = cv2.inpaint(flat, unknown, 4, cv2.INPAINT_TELEA).astype(np.float32) / 255.0
            # A little darker, being in the arm's shade.
            body[hole > 0, :3] = fill[hole > 0] * 0.75
            body[hole > 0, 3] = 1.0
        return np.ascontiguousarray(body.astype(np.float32))

    def sample(self, field, points):
        x = np.clip(points[..., 0].astype(int), 0, self.w - 1)
        y = np.clip(points[..., 1].astype(int), 0, self.h - 1)
        return field[y, x]

    def bend(self, points, anim, t, step, clock, layer=None):
        """Where each point of one layer (an arm, or the body) lands on this frame, measured
        from the feet."""
        g, limbs = move(self.spec, anim, t, step)
        high = float(self.h)
        out = points.copy()
        for limb, m in limbs.items():
            if (limb.startswith("arm") or layer) and limb != layer:
                continue
            w = self.sample(self.weight[limb], points)[..., None]
            to = turn_about(points, self.pivot[limb], m["angle"]) + np.array([m["dx"], m["dy"]], np.float32) * high
            out += w * (to - points)
        if layer and layer.startswith("fore"):
            # The elbow bends first, then the whole thing swings from the shoulder.
            arm = layer[4:]
            m = limbs[arm]
            bent = turn_about(points, self.pivot[layer], m.get("elbow", 0.0))
            out = turn_about(bent, self.pivot[arm], m["angle"]) + np.array([m["dx"], m["dy"]], np.float32) * high
        x, y = points[..., 0], points[..., 1]
        if self.flame is not None:
            w = self.sample(self.flame, points)
            a = 2.0 * np.pi * clock
            out[..., 0] += w * np.sin(y * 0.11 + a * 2.0 + x * 0.05) * high * 0.008
            out[..., 1] += w * (np.sin(y * 0.07 + x * 0.13 - a * 2.0) - 0.6) * high * 0.011
        if "hem" in self.spec and not layer:
            low = np.clip(y / high - self.spec["hem"], 0.0, 1.0)
            swing = {"walk": 0.075, "idle": 0.018, "attack": 0.040}.get(anim, 0.0)
            out[..., 0] += low * np.sin(2.0 * np.pi * clock + y * 0.030 + x * 0.018) * high * swing
        feet = self.at(*self.spec["anchor"])
        out = turn_about(out, feet, g["angle"], g["sx"], g["sy"]) - feet
        return out + np.array([g["dx"], g["dy"]], np.float32) * high


class Raster:
    def __init__(self):
        so = os.path.join(tempfile.mkdtemp(), "warp.so")
        subprocess.run(["gcc", "-O3", "-march=native", "-ffast-math", "-shared", "-fPIC", "-o", so, f"{HERE}/warp.c", "-lm"], check=True)
        self.lib = ctypes.CDLL(so)

    def __call__(self, fig, anim, t, step, clock):
        """Draws one frame at sheet size; returns it with the feet's place in it."""
        W, H = int(fig.h * 3.4) // 2 * 2, int(fig.h * 3.0) // 2 * 2
        ax, ay = W // 2, int(H * 0.66) // 2 * 2
        out = np.zeros((H, W, 4), np.float32)
        one = np.zeros((H, W, 4), np.float32)
        ptr = lambda a: a.ctypes.data_as(ctypes.c_void_p)
        for layer, pm in fig.layers:
            dest = fig.bend(fig.grid, anim, t, step, clock, layer) + np.array([ax, ay], np.float32)
            verts = np.ascontiguousarray(np.concatenate([dest, fig.grid], 1).astype(np.float32))
            self.lib.raster(ptr(pm), fig.w, fig.h, ptr(verts), ptr(fig.tris), ptr(fig.level), len(fig.tris), ptr(one), W, H)
            out = one + out * (1.0 - one[..., 3:])
        assert out[0, :, 3].max() < 0.02 and out[-1, :, 3].max() < 0.02 and out[:, 0, 3].max() < 0.02 and out[:, -1, 3].max() < 0.02, f"a frame of {anim} {t:.2f} runs off the canvas"
        return cv2.resize(out, (W // 2, H // 2), interpolation=cv2.INTER_AREA), (ax // 2, ay // 2)


def finish(pm):
    """Straight colour and alpha, a touch brighter and crisper, with a thin light along the upper
    edges so that dark figures stand off a dark floor."""
    a = pm[..., 3]
    rgb = pm[..., :3] / np.maximum(a, 1e-4)[..., None]
    rgb = np.clip(rgb, 0, 1) ** 0.90
    grey = rgb.mean(2, keepdims=True)
    rgb = np.clip(grey + (rgb - grey) * 1.08, 0, 1)
    rgb = np.clip(rgb + 0.45 * (rgb - cv2.GaussianBlur(rgb, (0, 0), 0.9)), 0, 1)
    shifted = cv2.warpAffine(a, np.float32([[1, 0, 1.2], [0, 1, 2.2]]), (a.shape[1], a.shape[0]))
    rim = np.clip(a - shifted, 0, 1)[..., None]
    rgb = np.clip(rgb + rim * np.array([0.10, 0.17, 0.26], np.float32) * 1.3, 0, 1)
    a = np.where(a < 0.03, 0.0, np.clip(a, 0, 1))
    # Crumbs left behind by a moved limb.
    n, labels, stats, _ = cv2.connectedComponentsWithStats((a > 0.1).astype(np.uint8), 8)
    small = np.flatnonzero(stats[:, cv2.CC_STAT_AREA] < 24)
    a = np.where(np.isin(labels, small[small > 0]), 0.0, a)
    return (np.dstack([rgb, a]) * 255 + 0.5).astype(np.uint8)


def shelves(sizes, width):
    x = y = PAD
    row = 0
    place = {}
    for i in sorted(range(len(sizes)), key=lambda i: -sizes[i][1]):
        w, h = sizes[i]
        if x + w + PAD > width:
            x, y, row = PAD, y + row + PAD, 0
        place[i] = (x, y)
        x += w + PAD
        row = max(row, h)
    return place, y + row + PAD


def bleed(rgb, a):
    """Carries colour out past the outline, so that JPEG leaves no dark or light fringe."""
    known = (a > 40).astype(np.float32)
    out = rgb.astype(np.float32) * known[..., None]
    have = known.copy()
    for k in (3, 7, 17):
        w = cv2.blur(have, (k, k))
        c = cv2.blur(out * have[..., None], (k, k))
        new = (have == 0) & (w > 1e-4)
        out[new] = c[new] / w[new][:, None]
        have[new] = 1
    keep = a > 40
    out[keep] = rgb[keep]
    return out.astype(np.uint8)


def build(name, spec, folder, out, raster, preview):
    fig = Figure(name, spec, folder)
    steps = len(spec["moves"]) if spec.get("hero") else 1
    attack = 8
    plan = [("idle", i / IDLE, 0, i / IDLE) for i in range(IDLE)]
    plan += [("walk", i / WALK, 0, i / WALK) for i in range(WALK)]
    plan += [("attack", (i + 0.5) / attack, s, (i + 0.5) / attack) for s in range(steps) for i in range(attack)]
    plan += [("death", (i + 1) / DEATH, 0, 0.0) for i in range(DEATH)]
    frames, offsets, joints = [], [], []
    for anim, t, step, clock in plan:
        pm, (ax, ay) = raster(fig, anim, t, step, clock)
        img = finish(pm)
        ys, xs = np.nonzero((img[..., 3] > 6).any(1))[0], np.nonzero((img[..., 3] > 6).any(0))[0]
        l, r, u, d = xs[0], xs[-1] + 1, ys[0], ys[-1] + 1
        frames.append(img[u:d, l:r])
        offsets.append((int(l) - ax, int(u) - ay))
        if spec.get("hero"):
            marks = np.array([fig.at(*spec["head"]), fig.at(*spec["weapon"][0]), fig.at(*spec["weapon"][1]), fig.at(*spec["back"])])
            head, _, _, back = fig.bend(marks, anim, t, step, clock) / 2.0
            held, ends = spec["wield"], marks[1:3]
            if anim == "attack" and spec["moves"][step] in spec.get("swap", {}):
                held, a, b = spec["swap"][spec["moves"][step]]
                ends = np.array([fig.at(*a), fig.at(*b)])
            w0, w1 = fig.bend(ends, anim, t, step, clock, ("fore" if held in spec.get("fore", {}) else "") + held) / 2.0
            q = lambda v: int(round(float(v) * 8))
            joints.append(struct.pack("<14h", q(head[0]), q(head[1]), 0, 0, 0, 0, q(w0[0]), q(w0[1]), q(w1[0]), q(w1[1]), 1, q(back[0]), q(back[1]), 0))
    place, height = shelves([(f.shape[1], f.shape[0]) for f in frames], 2048)
    rgb, alpha = np.zeros((height, 2048, 3), np.uint8), np.zeros((height, 2048), np.uint8)
    records = []
    for i, f in enumerate(frames):
        x, y = place[i]
        h, w = f.shape[:2]
        rgb[y:y + h, x:x + w], alpha[y:y + h, x:x + w] = f[..., :3], f[..., 3]
        records.append(struct.pack("<4H2h", x, y, w, h, *offsets[i]))
    # Sixteen steps of alpha keep the edges soft and the file small.
    alpha = ((alpha.astype(np.uint16) + 8) // 17 * 17).astype(np.uint8)
    head = struct.pack("<8H", 1, IDLE, WALK, attack, steps, DEATH, 160 if not spec.get("hero") else 200, len(frames))
    cv2.imwrite(f"{out}/p_{name}.jpg", bleed(rgb, alpha), [cv2.IMWRITE_JPEG_QUALITY, 84])
    cv2.imwrite(f"{out}/p_{name}.a.png", alpha, [cv2.IMWRITE_PNG_COMPRESSION, 9])
    open(f"{out}/p_{name}.idx", "wb").write(head + b"".join(records) + b"".join(joints))
    kb = sum(os.path.getsize(f"{out}/p_{name}{e}") for e in (".jpg", ".a.png", ".idx")) // 1024
    print(f"p_{name}: 2048x{height}, {len(frames)} frames, {kb} KB", flush=True)
    if preview:
        sheet(frames, offsets, plan, f"{preview}/{name}.png")


def sheet(frames, offsets, plan, path):
    """A contact sheet for looking at: one row for each movement, feet lined up."""
    rows = {}
    for i, (anim, _, step, _) in enumerate(plan):
        rows.setdefault((anim, step), []).append(i)
    left = max(-o[0] for o in offsets)
    right = max(o[0] + f.shape[1] for f, o in zip(frames, offsets))
    top = max(-o[1] for o in offsets)
    low = max(o[1] + f.shape[0] for f, o in zip(frames, offsets))
    cw, ch = left + right + 6, top + low + 6
    cols = max(len(r) for r in rows.values())
    img = np.zeros((ch * len(rows), cw * cols, 3), np.float32)
    img[:] = (78, 96, 80)
    for y, ids in enumerate(rows.values()):
        img[y * ch + top + 3, :] = (110, 140, 110)
        for x, i in enumerate(ids):
            f, o = frames[i], offsets[i]
            u, l = y * ch + top + 3 + o[1], x * cw + left + 3 + o[0]
            a = f[..., 3:].astype(np.float32) / 255
            view = img[u:u + f.shape[0], l:l + f.shape[1]]
            view[:] = f[..., :3] * a + view * (1 - a)
    cv2.imwrite(path, img.astype(np.uint8))


def main():
    folder, out = sys.argv[1:3]
    preview = sys.argv[3] if len(sys.argv) > 3 else None
    only = sys.argv[4:] or list(SPEC)
    raster = Raster()
    for name in only:
        build(name, SPEC[name], folder, out, raster, preview)


if __name__ == "__main__":
    main()
