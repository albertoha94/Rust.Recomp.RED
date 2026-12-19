"""Grouped leader lines (the user's Xbox reference): one line per cluster.
TL: LT + LB pair, TC: Controls (View) [+ Move for the Deck], TR: RT, left: Move (L stick),
bottom left: the three D-pad actions, right: the four face buttons as one column."""
import math
import lib2 as L
from lib2 import (ACCENT, ACCENT_HI, INK, DIM, BODY, BODY_LOW, WELL, DEEP, PROMPT, STEP, smooth, mirror_half, grow,
                  stick, dpad, view_sym, menu_sym, Dev, XBOX_HALF)
import ps7, ps_ns
from ps_ns import S2, S2_HALF

TOP_Y = 80.0

# ---------------------------------------------------------------- drawings
def xbox(s, cx, cy):
    """Xbox One front, slightly from above: LT behind / above, LB in front, guide as a plain dim circle."""
    d = Dev(cx, cy, 0.95); k = d.k; T = d.T
    for side in (-1, 1):
        lt = [(35, -33), (36, -47), (39, -55), (44, -58.5), (49, -57), (53, -49), (55, -38), (55, -33)]  # upright trigger fins
        p = [T((x * side, y)) for x, y in lt]; s.poly(grow(p, 0.7), INK); s.poly(p, ACCENT, DEEP)            # LT / RT
    for side in (-1, 1):
        lb = [(22, -29), (32, -36.5), (54, -37), (63, -31), (66, -24.5), (60, -25.5), (52, -30.5), (36, -31.5), (24, -26)]  # bumper ledge
        p = [T((x * side, y)) for x, y in lb]; s.poly(grow(p, 0.7), INK); s.poly(p, ACCENT_HI, ACCENT)       # LB / RB
    o = [T(p) for p in smooth(mirror_half(XBOX_HALF), 5)]; s.poly(grow(o, 1.6), ACCENT_HI, ACCENT); s.poly(o, BODY, BODY_LOW)
    for p in [(-40, -9), (20, 12)]: s.circ(T(p), 11 * k, WELL); stick(s, T(p), 8.5 * k)
    s.circ(T((-20, 12)), 10.5 * k, WELL); dpad(s, T((-20, 12)), 8 * k, [True] * 4)
    for (x, y, c) in [(40, -19, (0.95, 0.80, 0.25)), (49, -9, (0.90, 0.30, 0.25)), (40, 1, (0.40, 0.80, 0.30)), (31, -9, (0.30, 0.55, 0.95))]:
        s.circ(T((x, y)), 5.4 * k, c); s.circ(T((x, y)), 4.2 * k, INK); s.circ(T((x, y)), 2.4 * k, c, 0.6)
    s.circ(T((0, -17)), 5.6 * k, DIM); s.circ(T((0, -17)), 4.4 * k, INK)                                   # guide: plain, dim
    for x, v in ((-12, True), (12, False)):
        c = T((x, -5)); s.circ(c, 3.6 * k, DIM); s.circ(c, 2.8 * k, INK); (view_sym if v else menu_sym)(s, c, 0.55)
    return dict(LT=T((-54.4, -46)), LB=T((-65.6, -26)), RT=T((54.4, -46)), VIEW=T((-12, -8.6)),
                LS=('side', T((-51, -9))), DP=('below', T((-20, 20))), FACE=T((54.4, -9)), BOT=cy + 49 * k, TOPD=cy - 48 * k)

# Steam Deck, front and slightly above (images/8.webp): px -> pt (x-1003.5)*KD, (y-590)*KD
KD = 0.112
DECK_HALF = [(1003.5, 372), (1600, 372), (1760, 378), (1840, 395), (1875, 444), (1876, 471), (1845, 653), (1810, 727),
             (1747, 782), (1627, 832), (1503, 851)]
DECK_R2 = [(1650, 380), (1700, 342), (1745, 326), (1785, 325), (1820, 340), (1842, 366), (1850, 392), (1650, 392)]
DECK_R1 = [(1612, 373), (1760, 368), (1832, 380), (1860, 402), (1852, 416), (1760, 408), (1622, 400)]
def deck(s, cx, cy):
    U = lambda x, y: (cx + (x - 1003.5) * KD, cy + (y - 590) * KD); M = lambda x, y: U(2007 - x, y)
    R = lambda x, y, w, h: [*U(x, y), w * KD, h * KD]
    for F in (U, M):
        p = [F(*q) for q in DECK_R2]; s.poly(grow(p, 0.7), INK); s.poly(p, ACCENT, DEEP)                    # L2 / R2 (behind)
    o = [U(*p) for p in smooth(mirror_half([(x - 1003.5, y) for x, y in DECK_HALF]), 4)]
    o = [(cx + x * KD, cy + (y - 590) * KD) for x, y in smooth(mirror_half([(x - 1003.5, y) for x, y in DECK_HALF]), 4)]
    s.poly(grow(o, 1.4), ACCENT_HI, ACCENT); s.poly(o, BODY, BODY_LOW)
    for F in (U, M):
        p = [F(*q) for q in DECK_R1]; s.poly(grow(p, 0.7), INK); s.poly(p, ACCENT_HI, ACCENT)               # L1 / R1 (front)
    v = R(845, 384, 320, 30); s.rr(v, 1.2, DIM); s.rr([v[0] + 0.5, v[1] + 0.5, v[2] - 1, v[3] - 1], 1, INK)  # vent strip (dim)
    for i in range(11): x = 860 + i * 27.5; X, Y = U(x, 389); s.rect([X, Y, 12 * KD, 20 * KD], DIM, 0.8)
    for x in (515, 580, 1460): s.circ(U(x, 400), 1.3, DIM)                                                  # top buttons (dim)
    sc = R(487, 452, 1033, 399); s.rr(sc, 2.5, DIM); s.rr([sc[0] + 0.7, sc[1] + 0.7, sc[2] - 1.4, sc[3] - 1.4], 2, WELL, (0.02, 0.012, 0.008))
    for x0 in (298, 1520):                                                                                  # trackpads (dim)
        r = R(x0, 592, 190, 112); s.rr(r, 2.2, DIM); s.rr([r[0] + 0.7, r[1] + 0.7, r[2] - 1.4, r[3] - 1.4], 1.8, INK)
    for x in (450, 1557):                                                                                   # STEAM / ... (plain, dim)
        c = U(x, 746); r = [c[0] - 4.2, c[1] - 1.5, 8.4, 3]; s.rr(r, 1.5, DIM); s.rr([r[0] + 0.6, r[1] + 0.6, r[2] - 1.2, r[3] - 1.2], 0.9, INK)
    s.circ(U(222, 512), 8.4, WELL); dpad(s, U(222, 512), 6.9, [True] * 4)
    for x in (395, 1610): s.circ(U(x, 545), 8.4, WELL); stick(s, U(x, 545), 6.2)
    for (x, y) in [(1785, 487), (1835, 517), (1777, 553), (1730, 520)]:
        c = U(x, y); s.circ(c, 3.0, ACCENT_HI); s.circ(c, 2.3, INK); s.circ(c, 1.1, ACCENT, 0.6)
    for x, f in ((320, view_sym), (1688, menu_sym)):
        c = U(x, 467); s.circ(c, 2.5, DIM); s.circ(c, 1.9, INK); f(s, c, 0.42)
    a = math.radians(-50); rim = (395 + math.cos(a) * 82, 545 + math.sin(a) * 82)
    return dict(LT=M(1835, 345), LB=M(1858, 404), RT=U(1835, 345), VIEW=U(320, 467 - 27),
                LS=('top', U(*rim)), DP=('col', U(222, 512 + 68)), FACE=U(1835 + 29, 517), FOFF=20, BOT=cy + (851 - 590) * KD,
                TOPD=cy + (323 - 590) * KD)

def ps5(s, cx, cy):
    t = ps7.ps5(s, cx, cy); T = Dev(cx, cy, 0.9).T
    sl = ps7.STICKS7[0]
    sr = ps7.STICKS7[1]
    return dict(LT=t['LT'][0], LB=t['LB'][0], RT=t['RT'][0], RB=T((67.0, -30.0)), VIEW=t['VIEW'], LS=('below', T((sl[0], sl[1] + 12.6))),
                RS=T((sr[0], sr[1] + 12.6)), DP=('up', t['DP'][0]), FACE=t['A'][0], FACE_X=t['B'][0][0], BOT=cy + 42.9 * 0.9,
                TOPD=cy - 48.5 * 0.9)

def switch(s, cx, cy):
    t = ps_ns.switch(s, cx, cy); T = Dev(cx, cy, 0.85).T
    dp = S2['dp']
    return dict(LT=t['LT'][0], LB=t['LB'][0], RT=t['RT'][0], VIEW=t['VIEW'], LS=('side', t['LS'][0]),
                DP=('below', T((dp[0], dp[1] + 11.5))), FACE=t['A'][0], BOT=cy + 57.8 * 0.85, TOPD=cy - 67 * 0.85)

DRAW = {'xbox': (xbox, 180.0), 'deck': (deck, 178.0), 'ps5': (ps5, 182.0), 'switch': (switch, 186.0)}

# ---------------------------------------------------------------- glyphs
def glyph(s, dev, g, c):
    kind = g[0]
    if kind == 'pill': L.pill(s, L.PILLS[dev][g[1]], c); return 10.0
    if kind == 'face': L.face_prompt(s, dev, g[1], c); return PROMPT / 2
    if kind == 'sys': L.sys_prompt(s, dev, g[1], c); return PROMPT / 2
    if kind == 'stick': L.stick_prompt(s, g[1] if len(g) > 1 else 'L', c); return PROMPT / 2 + 0.5
    if kind == 'pad': pad_prompt(s, c); return PROMPT / 2
    if kind == 'dpad': L.dpad(s, c, PROMPT / 2 + 0.5, g[1]); return PROMPT / 2 + 0.5

def row(s, dev, g, label, gx, y, side):
    hw = glyph(s, dev, g, (gx, y))
    if side == 'L': L.text(s, label, gx - hw - 4 - L.tw(label), y)
    else: L.text(s, label, gx + hw + 4, y)
    return hw

DP_ROWS = [(('dpad', [False, True, False, False]), 'Turn around'), (('dpad', [False, False, True, True]), 'Aiming - Dodge'),
           (('dpad', [True, True, False, False]), 'Aiming - Step fwd / back')]
FACE_ROWS = [(('face', 'A'), 'Action / Pick up'), (('face', 'X'), 'Reload'), (('face', 'Y'), 'Inventory / Map')]   # B: nothing in gameplay
# Switch 2 Pro (the user's decision 2026-12-10): reload on the printed Y, inventory / map on the printed X
FACE_ROWS_DEV = {'switch': [(('face', 'A'), 'Action / Pick up'), (('face', 'Y'), 'Reload'), (('face', 'X'), 'Inventory / Map')]}

def picture(s, dev, title='Controller'):
    L.panel(s, title)
    fn, cy = DRAW[dev]; cx = 240.0
    t = fn(s, cx, cy)
    lines = []; todo = []                                                         # rows drawn after the lines
    def line(grp, pts, end=None): lines.append({'name': grp + str(len(lines)), 'grp': grp, 'pts': pts, 'end': end})
    # top left: Aim (hold) [LT] over Ashley [LB]; one line from under the pair, a stub to each shoulder
    LT, LB = t['LT'], t['LB']; bx = max(min(LT[0], LB[0]) - 9, 140.0)
    todo += [(('pill', 'LT'), 'Aim (hold)', bx, TOP_Y, 'L'), (('pill', 'LB'), 'Knife / Put away', bx, TOP_Y + STEP, 'L')]
    yb_ = max(LT[1], LB[1]); line('SH', [(bx, TOP_Y + STEP + 6), (bx, yb_)])
    for p in (LT, LB): line('SH', [(bx, p[1]), p], p)
    # top right (mirror of the left pair): [RT] Fire / Slash over [RB] Ashley; one line from under the pair, a stub to each
    RT, RB = t['RT'], t['RB']; gx = min(max(RT[0], RB[0]) + 9, 340.0)
    todo += [(('pill', 'RT'), 'Fire (aiming) / Slash', gx, TOP_Y, 'R'), (('pill', 'RB'), 'Ashley: follow / wait', gx, TOP_Y + STEP, 'R')]
    line('SHR', [(gx, TOP_Y + STEP + 6), (gx, max(RT[1], RB[1]))])
    for p in (RT, RB): line('SHR', [(gx, p[1]), p], p)
    # top centre: [View] Controls, straight down
    V = t['VIEW']; todo.append((('sys', 'view'), 'Controls', V[0], TOP_Y, 'R')); line('VIEW', [(V[0], TOP_Y + PROMPT / 2), V], V)
    # left stick
    mode, P = t['LS']; g = ('stick',)
    if mode == 'side':
        gx = bx; todo.append((g, 'Move / aim', gx, P[1], 'L')); line('LS', [(gx + PROMPT / 2 + 0.5, P[1]), P], P)
    elif mode == 'top':
        y = TOP_Y + STEP; todo.append((g, 'Move / aim', P[0], y, 'R')); line('LS', [(P[0], y + PROMPT / 2 + 0.5), P], P)
    # D-pad: three rows under the drawing, glyphs in one column, a bracket on their right, one line to the D-pad
    yb = t['BOT'] + 15; gd = 163.0 if dev == 'ps5' else 166.0; bxd = gd + PROMPT / 2 + 5
    if t['DP'][0] == 'col':  # glyph column right under the D-pad: glyph then label, bracket on the left, line up from the first glyph
        P = t['DP'][1]; gd = P[0]; bxd = gd - PROMPT / 2 - 5
        for i, (g_, lab) in enumerate(DP_ROWS):
            y = yb + i * STEP; todo.append((g_, lab, gd, y, 'R')); line('DP', [(bxd, y), (gd - PROMPT / 2 - 0.5, y)])
        line('DP', [(bxd, yb), (bxd, yb + 2 * STEP)]); line('DP', [(gd, yb - PROMPT / 2 - 0.5), P], P)
    for i, (g_, lab) in (enumerate(DP_ROWS) if t['DP'][0] != 'col' else []):
        y = yb + i * STEP; todo.append((g_, lab, gd, y, 'L')); line('DP', [(gd + PROMPT / 2 + 0.5, y), (bxd, y)])
    if t['DP'][0] != 'col': line('DP', [(bxd, yb), (bxd, yb + 2 * STEP)])
    mode, P = t['DP']
    if mode == 'below':
        if P[0] > bxd + 1: line('DP', [(bxd, yb), (P[0], yb), P], P)
        else: line('DP', [(bxd, yb), (bxd, yb - 8), (P[0], yb - 8), P], P)
    elif mode == 'up':
        line('DP', [(bxd, yb), (bxd, P[1]), P], P)
    # left stick from below (PS5): its row sits on the D-pad rows' first line, right of the bracket
    mode, P = t['LS']
    if mode == 'below':
        todo.append((('stick',), 'Move / aim', P[0], yb + STEP, 'R')); line('LS', [(P[0], yb + STEP - PROMPT / 2 - 0.5), P], P)
    # right stick (new): its row under the drawing, glyph then label, one line straight up to the stick
    P = t['RS']; todo.append((('stick', 'R'), 'Scope - Zoom in / out', P[0], yb, 'R')); line('RS', [(P[0], yb - PROMPT / 2 - 0.5), P], P)
    # face buttons: one column on the right, a bracket on the glyphs' left, one line into the cluster
    rows = FACE_ROWS_DEV.get(dev, FACE_ROWS)
    F = t['FACE']; gf = t.get('FACE_X', F[0]) + t.get('FOFF', 24); bxf = gf - PROMPT / 2 - 5; n = len(rows)
    y0 = F[1] - (n - 1) / 2 * STEP
    for i, (g_, lab) in enumerate(rows):
        y = y0 + i * STEP; todo.append((g_, lab, gf, y, 'R')); line('FACE', [(bxf, y), (gf - PROMPT / 2 - 0.5, y)])
    line('FACE', [(bxf, y0), (bxf, y0 + (n - 1) * STEP)]); line('FACE', [(bxf, F[1]), F], F)
    bad = L.crossings(lines)
    L.draw_lines(s, lines)
    ext = []
    for g_, lab, gx, y, side in todo:
        hw = row(s, dev, g_, lab, gx, y, side)
        ext.append((gx - hw - 4 - L.tw(lab)) if side == 'L' else (gx + hw + 4 + L.tw(lab)))
    return bad, (round(min(ext), 1), round(max(ext), 1))

def install():
    def cp(s, dev, title='Controller'):
        bad, ext = picture(s, dev, title); print(dev, 'text x', ext); return bad
    L.controller_picture = cp
