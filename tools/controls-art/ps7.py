"""PS5 controls (help) drawing from the user's DualSense front view with the shoulders on top
(images/7.webp). Reference px (2000x1126) -> units (x-1000)*0.137, (y-600)*0.137. The scheme icon
keeps ps_ns (images/4.png)."""
import lib2 as L
from lib2 import ACCENT, ACCENT_HI, INK, DIM, BODY, BODY_LOW, WELL, DEEP, smooth, mirror_half, grow, stick, ps_shape, Dev
from ps_ns import petal

S = 0.137
U = lambda x, y: ((x - 1000) * S, (y - 600) * S)
# body without the shoulders (right half, from the traced silhouette)
HALF7 = [U(*p) for p in [(1000, 327), (1150, 330), (1290, 338), (1400, 345), (1470, 365), (1513, 434), (1575, 597), (1589, 667),
                         (1591, 742), (1580, 803), (1560, 851), (1526, 887), (1483, 911), (1440, 903), (1405, 885), (1330, 791),
                         (1282, 777), (1236, 813), (1206, 824), (1165, 819), (1110, 785)]]
R2 = [U(*p) for p in [(1306, 318), (1310, 282), (1326, 258), (1352, 247), (1385, 252), (1415, 272), (1440, 305), (1452, 330), (1380, 318)]]
R1 = [U(*p) for p in [(1304, 322), (1380, 322), (1455, 335), (1470, 365), (1478, 395), (1400, 405), (1310, 412), (1304, 370)]]
PAD7 = [U(*p) for p in [(755, 385), (1245, 385), (1215, 625), (785, 625)]]
DP7 = U(620, 598); FACE7 = U(1384, 597); FO7 = 11.5; FR7 = 5.8
STICKS7 = [U(812, 740), U(1188, 740)]
CREATE_X = 37.5; PILL_Y = -16.4
LOW_R = [U(*p) for p in [(1215, 632), (1290, 700), (1380, 800), (1440, 878), (1483, 909), (1440, 901), (1405, 883), (1330, 789),
                         (1282, 775), (1236, 811), (1206, 822), (1165, 817), (1110, 783)]]
LOW7 = LOW_R + [(0.0, LOW_R[-1][1])] + [(-x, y) for x, y in reversed(LOW_R)]

def below(p):
    x, y = abs(p[0]), p[1]
    yb = LOW_TOP if x < 30.8 else LOW_TOP + (x - 30.8) * (LOW_TIP[1] - LOW_TOP) / (LOW_TIP[0] - 30.8)
    return y >= yb - 0.01

def ps5(s, cx, cy):
    d = Dev(cx, cy, 0.9); k = d.k; T = d.T
    ou = smooth(mirror_half(HALF7), 4); o = [T(p) for p in ou]
    s.poly(grow(o, 1.6), ACCENT_HI, ACCENT); s.poly(o, BODY, BODY_LOW)
    # the dark lower half (between and around the sticks, down the inner grips), as in the reference
    s.poly([T(p) for p in grow(smooth(LOW7, 4), -0.9)], (0.085, 0.055, 0.03), WELL)
    tp = [T(p) for p in PAD7]; s.poly(grow(tp, 0.8), DIM); s.poly(tp, INK, WELL)        # touchpad (dim, unused)
    X, Y = T((-3.2, -35.6)); s.rr([X, Y, 6.4 * k, 1.6 * k], 0.8 * k, DIM)                # light bar slot (dim)
    for side in (-1, 1):                                                                # L2 / R2 behind, L1 / R1 in front
        for shp, top, bot in ((R2, ACCENT, DEEP), (R1, ACCENT_HI, ACCENT)):
            pts = [T((side * (x + 1.5), y)) for x, y in shp]
            if side < 0: pts = pts[::-1]
            s.poly(grow(pts, 0.7), INK); s.poly(pts, top, bot)
    for x in (-CREATE_X, CREATE_X):                                                     # Create / Options
        c = T((x, PILL_Y)); s.rr([c[0] - 2 * k, c[1] - 3.4 * k, 4 * k, 6.8 * k], 1.8 * k, ACCENT_HI)
        s.rr([c[0] - 1.1 * k, c[1] - 2.5 * k, 2.2 * k, 5 * k], 1 * k, INK)
    s.circ(T(DP7), 14.5 * k, WELL)
    for dd in ((0, -1), (0, 1), (-1, 0), (1, 0)): s.poly([T(p) for p in petal(DP7, dd, 1.05)], ACCENT_HI, ACCENT)
    fx, fy = FACE7
    for (x, y, kind) in [(fx, fy - FO7, 'triangle'), (fx + FO7, fy, 'circle'), (fx, fy + FO7, 'cross'), (fx - FO7, fy, 'square')]:
        c = T((x, y)); s.circ(c, FR7 * k, ACCENT_HI); s.circ(c, (FR7 - 1.1) * k, INK); ps_shape(s, kind, c, 0.8 * k)
    for p in STICKS7: s.circ(T(p), 12.6 * k, WELL); s.circ(T(p), 12.6 * k - 0.6, (0.03, 0.02, 0.01)); stick(s, T(p), 9.6 * k)
    for x in (-5.5, -2.75, 0, 2.75, 5.5): s.circ(T((x, 7.5)), 0.75 * k, DIM)          # speaker grille (dim)
    for x in (-4.1, -1.4, 1.4, 4.1): s.circ(T((x, 9.9)), 0.75 * k, DIM)
    X, Y = T((-3.8, 14.8)); s.rr([X, Y, 7.6 * k, 2.4 * k], 1.2 * k, DIM)                 # PS button: plain pill (dim)
    X, Y = T((-2.6, 21.4)); s.rr([X, Y, 5.2 * k, 1.6 * k], 0.8 * k, DIM)                 # mute (dim)
    sq = (fx - FO7, fy)
    return {'LT': [T((-60.0, -42.5))], 'LB': [T((-67.0, -30.0))], 'DP': [T((DP7[0] - 12.5 * 1.05, DP7[1]))],
            'LS': [T((STICKS7[0][0] - 12.6, STICKS7[0][1]))], 'VIEW': T((-CREATE_X, PILL_Y - 3.4)),
            'RT': [T((60.0, -42.5))], 'Y': [T((fx + FR7, fy - FO7))], 'B': [T((fx + FO7 + FR7, fy))],
            'A': [T((fx + FR7, fy + FO7))], 'X': [T((sq[0], sq[1] + FR7)), T((sq[0], 23.0))]}

def install():
    L.ps5 = ps5
