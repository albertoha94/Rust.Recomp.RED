"""PS5 DualSense (user's line-art reference, images/4.png) and Switch 2 Pro Controller
(front view images/5.png for the icon, front-and-above view images/6.png for the controls
drawing). Replaces lib2's ps5 / switch / icons."""
import lib2 as L
from lib2 import (ACCENT, ACCENT_HI, INK, DIM, BODY, BODY_LOW, WELL, DEEP, DEEPI, HOLE, smooth, mirror_half, grow,
                  stick, ps_shape, minus_sym, plus_sym, FACE_LET, Dev)

# ---- DualSense: reference px (980 wide, centre x 490) -> units (x-490)*0.225, (y-450)*0.225
PS5_HALF = [(0, -42.3), (15.8, -42.3), (33.8, -41.0), (47.3, -38.3), (58.5, -36.9), (64.1, -34.2), (68.6, -27.0),
            (72.5, -11.3), (76.1, 6.8), (79.2, 24.8), (81.0, 40.5), (80.6, 51.8), (77.0, 58.5), (69.8, 61.7),
            (63.0, 61.2), (58.0, 57.4), (52.9, 47.3), (47.3, 36.0), (42.3, 28.1), (36.0, 24.8), (15.8, 24.1)]
PS5_PAD = [(-32.2, -40.0), (32.2, -40.0), (27.0, -8.1), (-27.0, -8.1)]   # touchpad (trapezoid)
PS5_DPAD = (-49.5, -14.0); PS5_FACE = (49.5, -14.0); PS5_STICKS = [(-25.2, 9.0), (24.1, 9.0)]

def petal(c, d, k=1.0):
    """One D-pad petal pointing at the centre c, direction d = (dx, dy) outward."""
    dx, dy = d; nx, ny = -dy, dx
    pts = [(2.5, 0), (5.6, 4.3), (12.5, 4.3), (12.5, -4.3), (5.6, -4.3)]  # along d, across n
    return [(c[0] + (a * dx + b * nx) * k, c[1] + (a * dy + b * ny) * k) for a, b in pts]

def ps5(s, cx, cy):
    d = Dev(cx, cy, 0.85); k = d.k; T = d.T
    for side in (-1, 1):  # L2 / R2 behind, then L1 / R1
        X, Y = T((side * 50 - 8, -50.5)); s.rr([X, Y, 16 * k, 8 * k], 3 * k, ACCENT, DEEP)
        X, Y = T(((40 if side > 0 else -61), -45.5)); s.rr([X, Y, 21 * k, 8 * k], 3 * k, ACCENT_HI, ACCENT)
    o = [T(p) for p in smooth(mirror_half(PS5_HALF), 4)]; s.poly(grow(o, 1.6), ACCENT_HI, ACCENT); s.poly(o, BODY, BODY_LOW)
    tp = [T(p) for p in PS5_PAD]; s.poly(grow(tp, 0.8), DIM); s.poly(tp, INK, WELL)          # touchpad (dim)
    for x in (-37.1, 37.1):                                                                # Create / Options
        c = T((x, -30.5)); s.rr([c[0] - 2 * k, c[1] - 3.4 * k, 4 * k, 6.8 * k], 1.8 * k, ACCENT_HI)
        s.rr([c[0] - 1.1 * k, c[1] - 2.5 * k, 2.2 * k, 5 * k], 1 * k, INK)
    s.circ(T(PS5_DPAD), 14.5 * k, WELL)
    for dd in ((0, -1), (0, 1), (-1, 0), (1, 0)): s.poly([T(p) for p in petal(PS5_DPAD, dd)], ACCENT_HI, ACCENT)
    fx, fy = PS5_FACE; o_ = 11.5
    for (x, y, kind) in [(fx, fy - o_, 'triangle'), (fx + o_, fy, 'circle'), (fx, fy + o_, 'cross'), (fx - o_, fy, 'square')]:
        c = T((x, y)); s.circ(c, 5.6 * k, ACCENT_HI); s.circ(c, 4.5 * k, INK); ps_shape(s, kind, c, 0.78 * k)
    for p in PS5_STICKS: s.circ(T(p), 14 * k, WELL); stick(s, T(p), 10.5 * k)
    for i, x in enumerate((-6, -3, 0, 3, 6)): s.circ(T((x, -3.2)), 0.9 * k, DIM)       # speaker grille (dim)
    for x in (-4.5, -1.5, 1.5, 4.5): s.circ(T((x, -0.2)), 0.9 * k, DIM)
    X, Y = T((-3.8, 16.2)); s.rr([X, Y, 7.6 * k, 2.2 * k], 1.1 * k, DIM)                   # PS pill (dim)
    return {'LT': [T((-58, -46.5))], 'LB': [T((-61, -41.5))], 'DP': [T((-62.5, -14))], 'LS': [T((-39.7, 9))],
            'VIEW': T((-37.1, -34.4)),
            'RT': [T((58, -46.5))], 'Y': [T((55.1, -25.5))], 'B': [T((66.6, -14))], 'A': [T((55.1, -2.5))],
            'X': [T((41, -9.2)), T((41, 33))]}

# ---- Switch 2 Pro Controller: front reference px (800 wide, centre 400) -> units (x-400)*0.33, (y-210)*0.33
S2_HALF = [(0, -48.8), (33, -47.9), (52.8, -45.5), (62.7, -41.3), (67.7, -33), (70, -19.8), (72.6, -3.3), (75.9, 16.5),
           (79.2, 36.3), (79.9, 46.2), (76.6, 54.5), (69.3, 57.8), (61, 56.1), (54.5, 47.9), (47.9, 34.7), (39.6, 29.7)]
S2 = dict(ls=(-43.6, -18.2), dp=(-23.8, 4.0), rs=(19.1, 5.0), face=(41.8, -17.8), fo=12.8, minus=(-19.5, -30.7),
          plus=(19.5, -30.7), cap=(-9.9, -18.2), home=(9.9, -18.2), c=(0, 17.2))

def letter(s, c, L_, q):
    fn, w, h, ns = L.CAPS[FACE_LET[L_]]; s.img('font/' + fn, c[0] - w / 4 * q, c[1] - h / 4 * q, w / 2 * q, h / 2 * q)

def switch(s, cx, cy):
    d = Dev(cx, cy, 0.85); k = d.k; T = d.T
    # shoulders seen from above (images/6.png): ZL / ZR behind and higher, L / R in front, a connector strip between
    for side in (-1, 1):
        X, Y = T(((36 if side > 0 else -64), -67)); s.rr([X, Y, 28 * k, 14 * k], 4 * k, ACCENT, DEEP)          # ZL / ZR
        lp = [(30, -46), (31, -54), (40, -59), (58, -59.5), (68, -55), (71, -47)]
        s.poly([T((x * side, y)) for x, y in lp], ACCENT_HI, ACCENT)                                             # L / R
    X, Y = T((-15, -60)); s.rr([X, Y, 30 * k, 13 * k], 3 * k, DIM); s.rr([X + 0.7, Y + 0.7, 30 * k - 1.4, 13 * k - 1.4], 2.4 * k, INK)
    for x in (-3, 0, 3): s.circ(T((x, -51.5)), 0.7 * k, DIM)
    s.circ(T((-9, -56)), 1.2 * k, DIM); X, Y = T((-2.5, -57)); s.rr([X, Y, 5 * k, 2 * k], 1 * k, DIM)
    o = [T(p) for p in smooth(mirror_half(S2_HALF), 4)]; s.poly(grow(o, 1.6), ACCENT_HI, ACCENT); s.poly(o, BODY, BODY_LOW)
    for p in (S2['ls'], S2['rs']): s.circ(T(p), 13 * k, WELL); stick(s, T(p), 10 * k)
    s.circ(T(S2['dp']), 13.5 * k, WELL); L.dpad(s, T(S2['dp']), 11 * k, [True] * 4)
    fx, fy = S2['face']; o_ = S2['fo']
    for (x, y, L_) in [(fx, fy - o_, 'X'), (fx + o_, fy, 'A'), (fx, fy + o_, 'B'), (fx - o_, fy, 'Y')]:  # printed letters
        c = T((x, y)); s.circ(c, 5.8 * k, ACCENT_HI); s.circ(c, 4.7 * k, INK); letter(s, c, L_, 0.5)
    for key, f in (('minus', minus_sym), ('plus', plus_sym)):
        c = T(S2[key]); s.circ(c, 3.6 * k, DIM); s.circ(c, 2.8 * k, INK); f(s, c, 0.55)
    c = T(S2['cap']); s.rr([c[0] - 2.4 * k, c[1] - 2.4 * k, 4.8 * k, 4.8 * k], 0.8 * k, DIM); s.rr([c[0] - 1.6 * k, c[1] - 1.6 * k, 3.2 * k, 3.2 * k], 0.5 * k, INK)
    c = T(S2['home']); s.circ(c, 2.8 * k, DIM); s.circ(c, 2.0 * k, INK)
    c = T(S2['c']); s.rr([c[0] - 2.4 * k, c[1] - 2.4 * k, 4.8 * k, 4.8 * k], 0.8 * k, DIM); s.rr([c[0] - 1.6 * k, c[1] - 1.6 * k, 3.2 * k, 3.2 * k], 0.5 * k, INK)
    return {'LT': [T((-64, -61))], 'LB': [T((-71, -49))], 'LS': [T((-56.6, -18.2))], 'DP': [T((-37.3, 4))],
            'VIEW': T((-19.5, -34.3)),
            'RT': [T((64, -61))], 'X': [T((fx + 5.8, fy - o_))], 'A': [T((fx + o_ + 5.8, fy))], 'B': [T((fx + 5.8, fy + o_))],
            'Y': [T((fx - o_, fy - 5.8)), T((fx - o_, -43))]}

# ---- icons
IK = 0.205
def icon_ps5(s, c):
    c = (c[0], c[1] - 1.5); pt = lambda q: (c[0] + q[0] * IK, c[1] + q[1] * IK)
    s.poly([pt(q) for q in smooth(mirror_half(PS5_HALF), 4)], ACCENT_HI, DEEPI)
    s.poly([pt(q) for q in PS5_PAD], HOLE)
    for dd in ((0, -1), (0, 1), (-1, 0), (1, 0)): s.poly([pt(p) for p in petal(PS5_DPAD, dd, 0.95)], HOLE)
    fx, fy = PS5_FACE
    for x, y in [(fx, fy - 11.5), (fx + 11.5, fy), (fx, fy + 11.5), (fx - 11.5, fy)]: s.circ(pt((x, y)), 4.8 * IK, HOLE)
    for p in PS5_STICKS: s.circ(pt(p), 11 * IK, HOLE)
def icon_switch2(s, c):
    c = (c[0], c[1] + 0.3); pt = lambda q: (c[0] + q[0] * IK, c[1] + q[1] * IK)
    s.poly([pt(q) for q in smooth(mirror_half(S2_HALF), 4)], ACCENT_HI, DEEPI)
    for p in (S2['ls'], S2['rs']): s.circ(pt(p), 11 * IK, HOLE)
    cx, cy = pt(S2['dp']); a, t = 11.5, 3.8
    s.rr([cx - a * IK, cy - t * IK, 2 * a * IK, 2 * t * IK], 1.2 * IK, HOLE); s.rr([cx - t * IK, cy - a * IK, 2 * t * IK, 2 * a * IK], 1.2 * IK, HOLE)
    fx, fy = S2['face']; o_ = S2['fo']
    for x, y in [(fx, fy - o_), (fx + o_, fy), (fx, fy + o_), (fx - o_, fy)]: s.circ(pt((x, y)), 5.3 * IK, HOLE)
    cx, cy = pt(S2['minus']); s.rect([cx - 3.5 * IK, cy - 1.1 * IK, 7 * IK, 2.2 * IK], HOLE)
    cx, cy = pt(S2['plus']); s.rect([cx - 3.5 * IK, cy - 1.1 * IK, 7 * IK, 2.2 * IK], HOLE); s.rect([cx - 1.1 * IK, cy - 3.5 * IK, 2.2 * IK, 7 * IK], HOLE)

def install():
    L.ps5 = ps5; L.switch = switch
    L.ICONS['ps5'] = icon_ps5; L.ICONS['switch'] = icon_switch2
