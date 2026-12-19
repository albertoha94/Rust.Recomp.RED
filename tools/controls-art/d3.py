"""3D-view help drawings (front, seen slightly from above) for Xbox, Steam Deck and Switch 2 Pro,
at the PS5 drawing's level: shoulders as stacked layers, a lighter top band, the darker lower half,
raised sticks / D-pad / face buttons. All traced from the user's references (controller-refs)."""
import math
import lib2 as L
from lib2 import (STICK_TOP, ACCENT, ACCENT_HI, INK, DIM, BODY, BODY_LOW, WELL, DEEP, smooth, mirror_half, grow, stick, dpad,
                  view_sym, menu_sym, minus_sym, plus_sym)
import grp, ps_ns

TOPB = (0.34, 0.21, 0.11)      # lighter top band (top surface catching the light)
LOWC = (0.085, 0.055, 0.03)    # darker lower half
SIDE = (0.20, 0.12, 0.06)      # sides of raised parts
CN = [0]

def clip_begin(s, pts):
    CN[0] += 1; i = f'cl{CN[0]}'
    s.defs.append(f'<clipPath id="{i}"><polygon points="' + ' '.join(f'{x:.2f},{y:.2f}' for x, y in pts) + '"/></clipPath>')
    s.raw(f'<g clip-path="url(#{i})">')
def clip_end(s): s.raw('</g>')

def body3(s, o, top_pts, low_pts):
    """o: smoothed outline (pt). top_pts / low_pts: regions clipped to the body."""
    s.poly(grow(o, 1.6), ACCENT_HI, ACCENT); s.poly(o, BODY, BODY_LOW)
    clip_begin(s, o)
    s.poly(top_pts, TOPB, BODY)
    s.poly(low_pts, LOWC, WELL)
    clip_end(s)

def layer(s, pts, top, bot):
    s.poly(grow(pts, 0.7), INK); s.poly(pts, top, bot)

def stick3(s, c, r):
    """raised cylinder: dark well, the side showing below, then ring + cap."""
    s.circ(c, r + 2.2, WELL)
    s.circ((c[0], c[1] + 1.5), r, SIDE); s.circ((c[0], c[1] + 1.5), r - 0.6, BODY_LOW)
    stick(s, c, r)

def button3(s, c, r):
    s.circ((c[0], c[1] + 0.9), r, SIDE)
    s.circ(c, r, ACCENT_HI); s.circ(c, r - 1.1, INK)

def dpad3(s, c, r):
    s.circ(c, r + 2.8, WELL)
    t = r * 0.66
    for dx, dy in ((0, 1.1),):
        s.rr([c[0] - r + dx, c[1] - t / 2 + dy, 2 * r, t], 1.2, SIDE); s.rr([c[0] - t / 2 + dx, c[1] - r + dy, t, 2 * r], 1.2, SIDE)
    dpad(s, c, r, [True] * 4)

def mir(pts, cx0): return [(2 * cx0 - x, y) for x, y in pts]
def full(half, cx0):
    """half: right side, top centre .. bottom centre (ref px) -> closed outline."""
    return half + [(2 * cx0 - x, y) for x, y in reversed(half)]

# ------------------------------------------------------------------ Xbox One (xbox_help_grouped.webp)
XC, XY, KX = 964.0, 540.0, 0.27
X_HALF = [(964, 424), (1054, 420), (1090, 410), (1130, 404), (1165, 418), (1199, 456), (1210, 475), (1243, 584), (1249, 639),
          (1244, 665), (1232, 686), (1207, 704), (1184, 710), (1155, 708), (1071, 684), (964, 684)]
X_RT = [(1098, 430), (1102, 388), (1110, 352), (1126, 334), (1146, 338), (1158, 366), (1166, 430)]
X_RB = [(1052, 421), (1090, 407), (1130, 400), (1170, 410), (1200, 440), (1214, 470), (1198, 466), (1168, 440), (1125, 428), (1082, 430)]
X_TOP = [(964, 420), (1060, 416), (1150, 400), (1215, 440), (1230, 520), (1150, 470), (1075, 458), (1060, 478), (964, 482)]
X_LOW = [(1250, 560), (1260, 720), (964, 720), (964, 668), (1050, 664), (1160, 618), (1222, 566)]

def xbox(s, cx, cy):
    U = lambda x, y: (cx + (x - XC) * KX, cy + (y - XY) * KX)
    P = lambda pts: [U(*p) for p in pts]
    for side in (P(X_RT), P(mir(X_RT, XC))): layer(s, side, ACCENT, DEEP)                       # LT / RT (behind)
    o = [U(x + XC, y) for x, y in smooth(mirror_half([(x - XC, y) for x, y in X_HALF[:-1]]), 4)]
    body3(s, o, P(full(X_TOP, XC)), P(full(X_LOW, XC)))
    for side in (P(X_RB), P(mir(X_RB, XC))): layer(s, side, ACCENT_HI, ACCENT)                  # LB / RB band (front)
    g = U(964, 478); s.circ(g, 25 * KX, DIM); s.circ(g, 25 * KX - 1.1, INK)                     # guide: plain, dim
    for x, f in ((918, view_sym), (1010, menu_sym)):
        c = U(x, 546); s.circ((c[0], c[1] + 0.7), 3.4, SIDE); s.circ(c, 3.4, DIM); s.circ(c, 2.6, INK); f(s, c, 0.55)
    stick3(s, U(790, 540), 33 * KX); stick3(s, U(1045, 625), 33 * KX)
    dpad3(s, U(880, 625), 40 * KX)
    for (x, y, c) in [(1130, 508, (0.95, 0.80, 0.25)), (1170, 542, (0.90, 0.30, 0.25)), (1125, 580, (0.40, 0.80, 0.30)), (1083, 545, (0.30, 0.55, 0.95))]:
        p = U(x, y); r = 21 * KX
        s.circ((p[0], p[1] + 0.9), r, SIDE); s.circ(p, r, c); s.circ(p, r - 1.2, INK); s.circ(p, r * 0.45, c, 0.6)
    return dict(LT=U(1928 - 1156, 372), LB=U(1928 - 1212, 466), RT=U(1156, 372), RB=U(1212, 466), VIEW=U(918, 533),
                LS=('side', U(790 - 33 - 8, 540)), RS=U(1045, 625 + 33), DP=('below', U(880, 625 + 46)), FACE=U(1125 + 21, 580),
                FACE_X=U(1170 + 21, 0)[0],
                BOT=U(0, 710)[1], TOPD=U(0, 334)[1])

# ------------------------------------------------------------------ Steam Deck (steamdeck_help_top.webp)
DC, DY, KD = 1003.5, 590.0, 0.112
D_HALF = [(1003.5, 372), (1600, 372), (1760, 378), (1840, 395), (1875, 444), (1876, 471), (1845, 653), (1810, 727),
          (1747, 782), (1627, 832), (1503, 851), (1003.5, 851)]
D_R2 = [(1640, 385), (1680, 330), (1730, 300), (1785, 296), (1825, 315), (1848, 350), (1856, 392), (1640, 392)]
D_R1 = [(1605, 370), (1700, 362), (1790, 364), (1848, 380), (1872, 410), (1862, 428), (1770, 416), (1615, 408)]
D_TOP = [(1003.5, 360), (1900, 360), (1900, 450), (1850, 446), (1600, 432), (1003.5, 430)]
D_LOW = [(1900, 560), (1900, 900), (1530, 900), (1530, 840), (1600, 800), (1700, 735), (1790, 640)]

def stroke(s, pts, w, col, a=1.0):
    s.raw('<polyline points="' + ' '.join(f'{x:.2f},{y:.2f}' for x, y in pts) + f'" fill="none" stroke="{L.css(col, a)}" '
          f'stroke-width="{w:.2f}" stroke-linecap="round" stroke-linejoin="round"/>')

def pill3(s, c, w, h, sym=None, k=0.42):
    """small raised pill: its side below, a dim rim, a dark face with a lit top edge."""
    s.rr([c[0] - w / 2, c[1] - h / 2 + 0.7, w, h], h / 2, SIDE)
    s.rr([c[0] - w / 2, c[1] - h / 2, w, h], h / 2, DIM, SIDE)
    s.rr([c[0] - w / 2 + 0.55, c[1] - h / 2 + 0.55, w - 1.1, h - 1.1], h / 2 - 0.55, (0.13, 0.08, 0.045), INK)
    stroke(s, [(c[0] - w / 2 + h / 2, c[1] - h / 2 + 0.6), (c[0] + w / 2 - h / 2, c[1] - h / 2 + 0.6)], 0.35, ACCENT_HI, 0.35)
    if sym: sym(s, c, k)

def stick_lit(s, c, r):
    """PS5-like stick: dark well, side, lit ring, shaded cap with a highlight."""
    s.circ(c, r + 2.4, WELL); s.circ(c, r + 2.4 - 0.5, (0.03, 0.02, 0.01))
    s.circ((c[0], c[1] + 1.6), r, SIDE); s.circ((c[0], c[1] + 1.6), r - 0.6, BODY_LOW)
    s.circ(c, r, ACCENT_HI); s.circ(c, r * 0.84, INK)
    s.raw(f'<circle cx="{c[0]:.2f}" cy="{c[1]:.2f}" r="{r * 0.68:.2f}" fill="{s.grad(STICK_TOP, ACCENT)}"/>')
    s.circ(c, r * 0.46, ACCENT, 0.55)
    s.circ((c[0] - r * 0.2, c[1] - r * 0.25), r * 0.2, STICK_TOP, 0.8)

D_GRIP = [(1530, 845), (1600, 805), (1690, 745), (1770, 676), (1828, 610), (1858, 560)]   # upper edge of the right grip
def pad_lit(s, r):
    """used trackpad: its side below, the used buttons' rim, a gap, a lit face."""
    s.rr([r[0] - 0.6, r[1] - 0.6 + 0.7, r[2] + 1.2, r[3] + 1.2], 2.6, SIDE)
    s.rr([r[0] - 0.6, r[1] - 0.6, r[2] + 1.2, r[3] + 1.2], 2.6, ACCENT_HI, ACCENT)
    s.rr([r[0] + 0.3, r[1] + 0.3, r[2] - 0.6, r[3] - 0.6], 2.0, INK)
    s.rr([r[0] + 0.9, r[1] + 0.9, r[2] - 1.8, r[3] - 1.8], 1.6, DEEP, BODY)

D_GRIP = [(1530, 845), (1600, 805), (1690, 745), (1770, 676), (1828, 610), (1858, 560)]   # upper edge of the right grip

def deck(s, cx, cy):
    U = lambda x, y: (cx + (x - DC) * KD, cy + (y - DY) * KD)
    P = lambda pts: [U(*p) for p in pts]
    R = lambda x, y, w, h: [*U(x, y), w * KD, h * KD]
    # L2 / R2: raised triggers behind, with a lit top face
    for side in (D_R2, mir(D_R2, DC)):
        p = P(side); layer(s, p, ACCENT, DEEP)
        top = P([q for q in side if q[1] < 360]); s.poly(top + [U(sum(q[0] for q in side) / len(side), 372)], ACCENT_HI, ACCENT, 0.55)
    o = [U(x + DC, y) for x, y in smooth(mirror_half([(x - DC, y) for x, y in D_HALF[:-1]]), 4)]
    # thickness strip along the bottom: the body's underside seen below the front face
    th = [(x, y + 2.4) for x, y in o]; s.poly(grow(th, 1.6), ACCENT, DEEP); s.poly(th, SIDE, WELL)
    body3(s, o, P(full(D_TOP, DC)), P(full(D_LOW, DC)))
    clip_begin(s, o)
    for g in (D_GRIP, mir(D_GRIP, DC)):                                                           # grips: lit upper edge
        stroke(s, P(g), 1.6, ACCENT, 0.18); stroke(s, P(g), 0.6, ACCENT_HI, 0.35)
    stroke(s, P([(400, 432), (1607, 432)]), 0.5, ACCENT_HI, 0.25)                                 # edge between top strip and face
    clip_end(s)
    # L1 / R1 bars in front, with a lit upper edge
    for side in (D_R1, mir(D_R1, DC)):
        p = P(side); layer(s, p, ACCENT_HI, ACCENT); stroke(s, p[:4], 0.45, (1, 0.9, 0.75), 0.45)
    # top strip: vent grille, volume rocker, headphone jack, slot, LED, power
    v = R(840, 380, 330, 38); s.rr(v, 1.6, DIM, SIDE); s.rr([v[0] + 0.6, v[1] + 0.6, v[2] - 1.2, v[3] - 1.2], 1.2, WELL)
    for i in range(11):
        X, Y = U(858 + i * 28.3, 387); s.rr([X, Y, 15 * KD, 24 * KD], 0.5, ACCENT, None, 0.55); s.rect([X + 0.35, Y + 0.35, 15 * KD - 0.7, 24 * KD - 1.0], WELL)
    pill3(s, U(515, 400), 3.6, 2.4); pill3(s, U(580, 400), 3.6, 2.4)
    c = U(700, 399); s.circ(c, 1.5, DIM); s.circ(c, 0.9, WELL)
    X, Y = U(1280, 393); s.rr([X, Y, 56 * KD, 13 * KD], 0.7, DIM); s.rr([X + 0.4, Y + 0.4, 56 * KD - 0.8, 13 * KD - 0.8], 0.5, WELL)
    s.circ(U(1388, 400), 0.9, ACCENT_HI, 0.7)
    c = U(1460, 399); s.circ((c[0], c[1] + 0.5), 1.8, SIDE); s.circ(c, 1.8, DIM); s.circ(c, 1.2, INK)
    # screen: bevel, dark inset, a faint diagonal sheen (no content)
    sc = R(487, 452, 1033, 399)
    s.rr([sc[0] - 0.9, sc[1] - 1.0, sc[2] + 1.8, sc[3] + 1.4], 3.0, SIDE, WELL)
    s.rr(sc, 2.6, DIM, SIDE)
    inner = [sc[0] + 0.9, sc[1] + 1.0, sc[2] - 1.8, sc[3] - 1.8]
    s.rr(inner, 2.0, (0.055, 0.035, 0.02), (0.015, 0.01, 0.006))
    x0, y0, w, h = inner
    s.poly([(x0 + w * 0.08, y0), (x0 + w * 0.42, y0), (x0 + w * 0.22, y0 + h), (x0, y0 + h), (x0, y0 + h * 0.55)], ACCENT_HI, None, 0.045)
    s.poly([(x0 + w * 0.47, y0), (x0 + w * 0.55, y0), (x0 + w * 0.35, y0 + h), (x0 + w * 0.27, y0 + h)], ACCENT_HI, None, 0.03)
    stroke(s, [(x0 + 1.5, y0 + 0.4), (x0 + w - 1.5, y0 + 0.4)], 0.4, ACCENT_HI, 0.18)
    # trackpads: the left one (does nothing in the game) an inset square with a soft rim, the right one (aims) lit
    r = R(298, 592, 190, 112)
    s.rr([r[0] - 0.6, r[1] - 0.6, r[2] + 1.2, r[3] + 1.2], 2.6, DIM, SIDE, 0.7)
    s.rr(r, 2.2, SIDE, BODY)
    s.rr([r[0] + 0.7, r[1] + 0.8, r[2] - 1.4, r[3] - 1.3], 1.8, WELL, (0.10, 0.065, 0.035))
    stroke(s, [(r[0] + 1.6, r[1] + 0.9), (r[0] + r[2] - 1.6, r[1] + 0.9)], 0.45, INK, 0.9)
    pad_lit(s, R(1520, 592, 190, 112))
    # STEAM / ... : small raised pills, no words (three dots on ...)
    pill3(s, U(450, 746), 8.6, 3.2); c = U(1557, 746); pill3(s, c, 8.6, 3.2)
    for dx in (-1.4, 0, 1.4): s.circ((c[0] + dx, c[1]), 0.38, DIM)
    # speaker grilles under them (dim)
    for xs in (450, 1557):
        for j in range(2):
            for i in range(6): s.circ(U(xs - 50 + i * 20, 785 + j * 16), 0.32, DIM, 0.7)
    dpad3(s, U(222, 512), 7.2)
    for x in (395, 1610): stick_lit(s, U(x, 545), 6.6)
    for (x, y) in [(1785, 487), (1835, 517), (1777, 553), (1730, 520)]:
        c = U(x, y); s.circ((c[0], c[1] + 1.0), 3.1, SIDE); s.circ(c, 3.1, ACCENT_HI); s.circ(c, 2.3, INK)
        s.circ(c, 1.15, ACCENT, 0.6); s.circ((c[0] - 0.6, c[1] - 0.7), 0.5, ACCENT_HI, 0.5)
    pill3(s, U(320, 467), 5.0, 3.0, view_sym, 0.36); pill3(s, U(1688, 467), 5.0, 3.0, menu_sym, 0.36)
    a = math.radians(-50); rim = (395 + math.cos(a) * 85, 545 + math.sin(a) * 85)
    return dict(LT=U(2007 - 1840, 325), LB=U(2007 - 1870, 412), RT=U(1840, 325), VIEW=U(320, 467 - 16),
                LS=('top', U(*rim)), DP=('col', U(222, 512 + 78)), FACE=U(1835 + 30, 517), FOFF=20,
                BOT=U(0, 851)[1] + 2.4, TOPD=U(0, 296)[1])

# ------------------------------------------------------------------ Switch 2 Pro (switch2_help_top.png)
SC, SY, KS = 237.0, 250.0, 0.41
S_HALF = [(237, 194), (296, 194), (311, 190), (378, 192), (398, 198), (420, 245), (437, 302), (437, 318), (431, 333),
          (417, 346), (394, 355), (361, 351), (335, 338), (237, 338)]
S_PIECE = [(237, 160), (296, 157), (318, 150), (345, 145), (370, 151), (392, 178), (400, 200), (237, 200)]   # light shoulder piece
S_ZR = [(304, 174), (312, 150), (342, 138), (370, 144), (386, 166), (350, 176)]
S_R = [(296, 196), (300, 180), (348, 173), (384, 170), (398, 188), (401, 200)]
S_TOP = [(237, 185), (450, 185), (450, 240), (400, 222), (300, 215), (237, 214)]
S_LOW = [(450, 260), (450, 380), (237, 380), (237, 345), (330, 340), (400, 300)]

def switch(s, cx, cy):
    U = lambda x, y: (cx + (x - SC) * KS, cy + (y - SY) * KS)
    P = lambda pts: [U(*p) for p in pts]
    pc = P(full(S_PIECE, SC)); s.poly(grow(pc, 1.0), INK); s.poly(pc, DIM, SIDE)                  # shoulder piece (light grey, dim)
    st = [U(180, 160), U(294, 160)]; X, Y = st[0]; s.rr([X, Y, 114 * KS, 30 * KS], 2.5, DIM, SIDE)   # connector strip
    X, Y = U(225, 166); s.rr([X, Y, 24 * KS, 7 * KS], 1.2, INK)
    for x in (224, 233, 242, 251): s.circ(U(x, 183), 0.7, INK)
    for side in (P(S_ZR), P(mir(S_ZR, SC))): layer(s, side, ACCENT, DEEP)                         # ZL / ZR (behind, higher)
    for side in (P(S_R), P(mir(S_R, SC))): layer(s, side, ACCENT_HI, ACCENT)                      # L / R (front)
    o = [U(x + SC, y) for x, y in smooth(mirror_half([(x - SC, y) for x, y in S_HALF[:-1]]), 4)]
    body3(s, o, P(full(S_TOP, SC)), P(full(S_LOW, SC)))
    stick3(s, U(127, 262), 22 * KS); stick3(s, U(284, 312), 21 * KS)
    dpad3(s, U(177, 305), 22 * KS)
    for (x, y, l) in [(342, 250, 'X'), (373, 270, 'A'), (342, 290, 'B'), (311, 270, 'Y')]:          # printed letters
        c = U(x, y); button3(s, c, 13 * KS); ps_ns.letter(s, c, l, 0.5)
    for x, f in ((190, minus_sym), (285, plus_sym)):
        c = U(x, 243); s.circ((c[0], c[1] + 0.6), 3.2, SIDE); s.circ(c, 3.2, DIM); s.circ(c, 2.4, INK); f(s, c, 0.5)
    c = U(210, 267); s.rr([c[0] - 2.4, c[1] - 2.4, 4.8, 4.8], 0.8, DIM); s.rr([c[0] - 1.6, c[1] - 1.6, 3.2, 3.2], 0.5, INK)
    c = U(262, 267); s.circ(c, 2.8, DIM); s.circ(c, 2.0, INK)
    c = U(237, 325); s.rr([c[0] - 2.2, c[1] - 1.8, 4.4, 3.6], 0.8, DIM); s.rr([c[0] - 1.4, c[1] - 1.0, 2.8, 2.0], 0.5, INK)
    return dict(LT=U(474 - 380, 156), LB=U(474 - 399, 194), RT=U(380, 156), RB=U(399, 194), VIEW=U(190, 235),
                LS=('side', U(127 - 22 - 6, 262)), RS=U(284, 312 + 21), DP=('below', U(177, 305 + 27)), FACE=U(373 + 14, 270),
                BOT=U(0, 355)[1], TOPD=U(0, 145)[1])

def install():
    grp.DRAW['xbox'] = (xbox, 182.0); grp.DRAW['deck'] = (deck, 180.0); grp.DRAW['switch'] = (switch, 186.0)

# ------------------------------------------------------------------ Steam Deck, large: labels above and below the drawing
def deck_picture(s, title='Controller'):
    L.panel(s, title)
    cx, cy, f = 240.0, 168.0, 0.2 / KD                       # drawn at KD, scaled to 0.2 pt per photo pixel (349 pt wide)
    s.raw(f'<g transform="translate({cx:.2f},{cy:.2f}) scale({f:.4f})">'); deck(s, 0.0, 0.0); s.raw('</g>')
    K = KD * f; U = lambda x, y: (cx + (x - DC) * K, cy + (y - DY) * K)
    lines, todo = [], []
    def line(g, pts, end=None): lines.append({'name': g + str(len(lines)), 'grp': g, 'pts': pts, 'end': end})
    PH = L.PROMPT / 2
    # above, left: Aim (hold) [L2] over Ashley [L1]: glyph then label, one line down the left, a stub to each shoulder
    gx = 54.0; LT = U(172, 325); LB = U(135, 412)
    todo += [(('pill', 'LT'), 'Aim (hold)', gx, 70.0, 'R'), (('pill', 'LB'), 'Ashley: follow / wait', gx, 89.0, 'R')]
    line('SH', [(gx, 95.0), (gx, LB[1])]); line('SH', [(gx, LT[1]), LT], LT); line('SH', [(gx, LB[1]), LB], LB)
    # top centre: [View] Controls; down through the top strip (between the jack and the vents), along under L1 to View
    V = U(320, 467 - 15); vx = U(760, 0)[0]; yr = U(0, 435)[1]
    todo.append((('sys', 'view'), 'Controls', vx, 70.0, 'R'))
    line('VIEW', [(vx, 70.0 + PH), (vx, yr), (V[0], yr), V], V)
    # above, right: While aiming - Fire [R2], straight down onto R2's top face
    R2 = U(1785, 305); todo.append((('pill', 'RT'), 'While aiming - Fire', R2[0], 70.0, 'L'))
    line('RT', [(R2[0], 76.0), R2], R2)
    # below, left: Move / aim, straight up to the left stick; the D-pad rows as a column under the D-pad
    yb = 238.0
    LS = U(395, 545 + 6.6 / KD); todo.append((('stick',), 'Move / aim', LS[0], yb, 'R'))
    line('LS', [(LS[0], yb - PH - 0.5), LS], LS)
    DP = U(222, 512 + 7.2 / KD + 2); bx = DP[0] - PH - 5
    for i, (g_, lab) in enumerate(grp.DP_ROWS):
        y = yb + (i + 1) * L.STEP; todo.append((g_, lab, DP[0], y, 'R')); line('DP', [(bx, y), (DP[0] - PH - 0.5, y)])
    line('DP', [(bx, yb + L.STEP), (bx, yb + 3 * L.STEP)]); line('DP', [(DP[0], yb + L.STEP - PH - 0.5), DP], DP)
    # below, right: the four face rows as a column under the face cluster (label then glyph), one line up to A
    A = U(1777, 553 + 3.1 / KD + 9); bf = A[0] + PH + 5
    for i, (g_, lab) in enumerate(grp.FACE_ROWS):
        y = yb + i * L.STEP; todo.append((g_, lab, A[0], y, 'L')); line('FACE', [(A[0] + PH + 0.5, y), (bf, y)])
    line('FACE', [(bf, yb), (bf, yb + 3 * L.STEP)]); line('FACE', [(A[0], yb - PH - 0.5), A], A)
    bad = L.crossings(lines); L.draw_lines(s, lines)
    ext = []
    for g_, lab, x, y, side in todo:
        hw = grp.row(s, 'deck', g_, lab, x, y, side)
        ext.append((x - hw - 4 - L.tw(lab), x + hw + 4 + L.tw(lab)) if side == 'R' else (x - hw - 4 - L.tw(lab), x + hw))
    print('deck-large text x', round(min(e[0] for e in ext), 1), round(max(e[1] for e in ext), 1), 'drawing x',
          round(U(131, 0)[0], 1), round(U(1876, 0)[0], 1), 'bottom', round(U(0, 851)[1] + 2.4 * f, 1))
    return bad

def install_big():
    prev = L.controller_picture
    def cp(s, dev, title='Controller'):
        return deck_picture(s, title) if dev == 'deck' else prev(s, dev, title)
    L.controller_picture = cp
