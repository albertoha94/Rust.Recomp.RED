"""RE:D controls pictures from RE4's approved controls-art drawings (copied from Recomp.RE4/tools/controls-art,
user-approved 2026-12-07 / 12-10), recoloured to RE:D's palette, text in the port's Arial bold, rows for RE:D's
actions (mock build/review-2026-12-12/mocks page 4, approved 2026-12-12).
Gameplay keys only: keys a screen shows in its own action bar don't go here (the user's rule, 2026-12-15).
Usage: python gen_red.py svg <out dir>              the mock's SVGs (ctl_*.svg, icon_*.svg)
       python gen_red.py rs <tools/red-run/src/controls_art.rs>   the runner's shape tables"""
import sys, os
MODE, OUT = sys.argv[1], sys.argv[2]
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib2 as L
from PIL import ImageFont

# ---- RE:D palette (tools/red-run/src/palette.rs), set before the other modules import the names
P = dict(ACCENT=(0.47, 0.74, 0.74), ACCENT_HI=(0.70, 0.94, 0.93), INK=(0.03, 0.07, 0.07), FACE=(0.07, 0.16, 0.16),
         WHITE=(0.93, 0.95, 0.94), DIM=(0.27, 0.40, 0.40), BODY=(0.09, 0.17, 0.17), BODY_LOW=(0.05, 0.09, 0.09),
         WELL=(0.02, 0.05, 0.05), DEEP=(0.17, 0.30, 0.30), STICK_TOP=(0.62, 0.86, 0.86))
for k, v in P.items(): setattr(L, k, v)
L.DEEPI = L.mul(L.ACCENT, 0.7); L.HOLE = L.mul(L.ACCENT, 0.18)

# ---- text: the port's labels (Arial bold, capital = size / 2)
_F = ImageFont.truetype('C:/Windows/Fonts/arialbd.ttf', 1000)
em = lambda size: size * 0.5 / 0.716
def tw(text, size=12.0): return _F.getlength(text) / 1000 * em(size)
def text(s, t, x, cy, size=12.0, accent=False):
    col = L.ACCENT_HI if accent else L.WHITE
    t_ = t.replace('&', '&amp;').replace('<', '&lt;')
    s.raw(f'<text x="{x:.2f}" y="{cy + size * 0.25:.2f}" font-family="Arial" font-weight="bold" font-size="{em(size):.2f}" fill="{L.css(col)}">{t_}</text>')
    return x + tw(t, size)
L.tw = tw; L.text = text
def letter_at(s, c, ch, size=11.0):
    w = tw(ch, size); L.text(s, ch, c[0] - w / 2, c[1], size, True)
def face_prompt(s, dev, act, c):
    L.disc(s, c)
    if dev == 'ps5': L.ps_shape(s, L.PS_OF[act], c, 1.0)
    else: letter_at(s, c, act)
L.face_prompt = face_prompt
def stick_prompt(s, side, c):
    r = L.PROMPT / 2 + 0.5; s.circ(c, r, L.ACCENT_HI); s.circ(c, r - 1.2, L.INK); s.circ(c, r - 2.4, L.ACCENT); s.circ(c, r - 3.2, L.INK)
    letter_at(s, c, side, 9.0)
L.stick_prompt = stick_prompt
def pad_prompt(s, c):
    """the right trackpad (Steam Deck): the stick glyph's rings as rounded squares, with an R."""
    for d, rad, col in ((6.5, 3.0, L.ACCENT_HI), (5.4, 2.1, L.INK), (4.7, 1.5, L.ACCENT), (4.1, 1.1, L.INK)):
        s.rr([c[0] - d, c[1] - d, 2 * d, 2 * d], rad, col)
    letter_at(s, c, 'R', 9.0)
def panel(s, title):
    x, y, w, h = 40, 30, 400, 282
    s.rect([x, y, w, h], L.INK, 0.96); s.rect([x, y + h - 1, w, 1], L.ACCENT_HI); s.rect([x, y, w, 1], L.ACCENT_HI); s.rect([x + 16, 54, w - 32, 1], L.ACCENT_HI, 0.5)
    L.text(s, title, 240 - tw(title, 15) / 2, 44, 15)
L.panel = panel

import ps_ns, ps7, grp, d3, kbd2
grp.pad_prompt = pad_prompt
def ns_letter(s, c, L_, q): letter_at(s, c, L_, 9.0 * q / 0.5 if q < 1 else 9.0)
ps_ns.letter = ns_letter
d3.install()  # Xbox, Deck, Switch in their 3D view

# ---- RE:D rows
FIRE = 'While aiming - Fire/Slash'
STEP = L.STEP
# Each picture's drawing, labels and lines are moved as one group, to the middle of the panel under the title's line
# (x 40-440, y 55-311): points right, points down
import json as _j; MOVE = _j.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'move.json')))
def centred(s, dev): s.raw('<g transform="translate({:.2f},{:.2f}) scale(1.0000)">'.format(*MOVE[dev]))   # closed by s.raw('</g>')

SPOTS = {}   # per picture: how many of its first shapes are the drawing, and the places the player's own rows start from
def written(items):
    """How many of them conv_rec writes (it leaves out what is too small)."""
    return sum(it[0] != 'P' or R.tidy(it[1]) is not None for it in items)

def touching(lines, todo, buttons):
    """Lines that touch a glyph or a button of the drawing other than their own (2026-12-15: Reload's line ran into
    Interact's glyph, which `crossings` can't see). buttons: name -> (centre, radius); a line's `own`: its glyph and button."""
    def dist(p, a, b):
        dx, dy = b[0] - a[0], b[1] - a[1]; q = dx * dx + dy * dy
        k = max(0.0, min(1.0, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / q)) if q else 0.0
        return ((p[0] - a[0] - k * dx) ** 2 + (p[1] - a[1] - k * dy) ** 2) ** 0.5
    things = [(lab, (x, y), 10.0 if g[0] == 'pill' else L.PROMPT / 2) for g, lab, x, y, _ in todo]
    things += [(n, c, r) for n, (c, r) in buttons.items()]
    return [(l['grp'], n) for l in lines for n, c, r in things if n not in l['own']
            and min(dist(c, a, b) for a, b in zip(l['pts'], l['pts'][1:])) < r + 0.9]

def pad_picture(s, dev):
    """Every button its own line, from the button on the drawing to its own glyph (the user's rule, 2026-12-15)."""
    panel(s, 'Controller'); centred(s, dev)
    fn, cy = grp.DRAW[dev]; t = fn(s, 240.0, cy)
    # Points of the drawing in panel points: top / left / bottom / right face button and the right stick (centre,
    # radius), the left trigger's top
    if dev == 'ps5':
        T = L.Dev(240.0, cy, 0.9).T; (fx, fy), o, r = ps7.FACE7, ps7.FO7, ps7.FR7 * 0.9
        top, left, bot, right = T((fx, fy - o)), T((fx - o, fy)), T((fx, fy + o)), T((fx + o, fy))
        RS, rs, LT = T(ps7.STICKS7[1]), 9.6 * 0.9, T((-49.7, -47.0))
    elif dev == 'xbox':
        U = lambda x, y: (240.0 + (x - d3.XC) * d3.KX, cy + (y - d3.XY) * d3.KX); r = 21 * d3.KX
        top, left, bot, right = U(1130, 508), U(1083, 545), U(1125, 580), U(1170, 542); RS, rs, LT = U(1045, 625), 33 * d3.KX, U(804, 340)
    else:
        U = lambda x, y: (240.0 + (x - d3.SC) * d3.KS, cy + (y - d3.SY) * d3.KS); r = 13 * d3.KS
        top, left, bot, right = U(342, 250), U(311, 270), U(342, 290), U(373, 270); RS, rs, LT = U(284, 312), 21 * d3.KS, U(122, 142)
    buttons = {'top': (top, r), 'left': (left, r), 'bottom': (bot, r), 'right': (right, r), 'right stick': (RS, rs)}
    if hasattr(s, 'out'):
        SPOTS[dev] = dict(drawn=written(s.out), move_by=MOVE[dev], lt=t['LT'], lt_top=LT, lb=t['LB'], rt=t['RT'], rb=t['RB'], view=t['VIEW'], ls=t['LS'][1], ls_side=t['LS'][0] == 'side',
                          dp=t['DP'][1], dp_below=t['DP'][0] == 'below', bot=t['BOT'], face=[top, right, bot, left], face_r=r, rs=RS, rs_r=rs)
    lines, todo = [], []
    def line(g, pts, *own): lines.append({'name': g, 'grp': g, 'pts': pts, 'end': pts[-1], 'own': own})
    TOP = grp.TOP_Y; PH = L.PROMPT / 2
    # Aim: from its pill's right side down onto the trigger; Knife: from under its pill to the bumper
    LB = t['LB']; bx = max(min(t['LT'][0], LB[0]) - 9, 140.0)
    todo += [(('pill', 'LT'), 'Aim (hold)', bx, TOP, 'L'), (('pill', 'LB'), 'Use knife', bx, TOP + STEP, 'L')]
    line('LT', [(bx + 10, TOP), (LT[0], TOP), LT], 'Aim (hold)')
    line('LB', [(bx, TOP + STEP + 6), (bx, LB[1]), LB], 'Use knife')
    RT = t['RT']; gx = min(RT[0] + 9, 310.0)
    todo.append((('pill', 'RT'), FIRE, gx, TOP, 'R')); line('RT', [(gx, TOP + 6), (gx, RT[1]), RT], FIRE)
    V = t['VIEW']; todo.append((('sys', 'view'), 'Controls', V[0], TOP + STEP, 'R')); line('VIEW', [(V[0], TOP + STEP + PH), V], 'Controls')
    mode, Pt = t['LS']
    if mode == 'side':
        todo.append((('stick',), 'Move / aim', bx, Pt[1], 'L')); line('LS', [(bx + PH + 0.5, Pt[1]), Pt], 'Move / aim')
    else:  # from below (PS5)
        yb = t['BOT'] + 15; todo.append((('stick',), 'Move / aim', Pt[0], yb, 'R')); line('LS', [(Pt[0], yb - PH - 0.5), Pt], 'Move / aim')
    # Face column, clear of the body's outline: Phone (top button), Interact (the game's action icon: Cross, A; the
    # Switch's A is the right one), Reload (left button; its line leaves the button's underside and passes between the
    # right stick and the bottom button)
    gf = top[0] + r + {'xbox': 38, 'ps5': 39, 'switch': 44}[dev]; gl = gf - PH - 0.5
    act = right if dev == 'switch' else bot; ya = act[1]
    if dev == 'switch':  # out of the top button's top, so that the rows don't touch
        yp = ya - 17.5; line('PHONE', [(gl, yp), (top[0], yp), (top[0], top[1] - r)], 'Phone', 'top')
    else: yp = top[1]; line('PHONE', [(gl, yp), (top[0] + r, yp)], 'Phone', 'top')
    line('ACT', [(gl, ya), (act[0] + r, ya)], 'Interact', 'right' if dev == 'switch' else 'bottom')
    lx = left[0] + {'xbox': 1.8, 'ps5': 1.0, 'switch': 1.6}[dev]; pl = (lx, left[1] + (r * r - (lx - left[0]) ** 2) ** 0.5)
    if dev == 'ps5':  # under Cross, then down to its row outside the grip
        yr, yl, xj = ya + STEP, bot[1] + r + 3.0, gl - 4.0; line('RELOAD', [(gl, yr), (xj, yr), (xj, yl), (lx, yl), pl], 'Reload', 'left')
    else:
        yr = ya + (17.5 if dev == 'switch' else STEP); line('RELOAD', [(gl, yr), (lx, yr), pl], 'Reload', 'left')
    yb = t['BOT'] + 15; gd = 163.0 if dev == 'ps5' else 166.0; bxd = gd + PH + 5
    for i, (g_, lab) in enumerate(grp.DP_ROWS):
        y = yb + i * STEP; todo.append((g_, lab, gd, y, 'L')); line('DP', [(gd + PH + 0.5, y), (bxd, y)], lab)
    line('DP', [(bxd, yb), (bxd, yb + 2 * STEP)], *[l for _, l in grp.DP_ROWS])
    dm, DPt = t['DP']
    if dm == 'below':
        if DPt[0] > bxd + 1: line('DP', [(bxd, yb), (DPt[0], yb), DPt], *[l for _, l in grp.DP_ROWS])
        else: line('DP', [(bxd, yb), (bxd, yb - 8), (DPt[0], yb - 8), DPt], *[l for _, l in grp.DP_ROWS])
    else: line('DP', [(bxd, yb), (bxd, DPt[1]), DPt], *[l for _, l in grp.DP_ROWS])
    sw = dev == 'switch'
    todo += [(('face', 'X' if sw else 'Y'), 'Phone', gf, yp, 'R'), (('face', 'A'), 'Interact', gf, ya, 'R'), (('face', 'Y' if sw else 'X'), 'Reload', gf, yr, 'R')]
    print(dev, 'crossings', L.crossings(lines), 'touching', touching(lines, todo, buttons)); L.draw_lines(s, lines)
    ext = []
    for g_, lab, x, y, side in todo:
        hw = grp.row(s, dev, g_, lab, x, y, side)
        ext.append((x - hw - 4 - tw(lab)) if side == 'L' else (x + hw + 4 + tw(lab)))
    print(dev, 'text x', round(min(ext), 1), round(max(ext), 1))
    s.raw('</g>')

def deck_picture(s):
    panel(s, 'Controller'); centred(s, 'deck')
    cx, cy, f = 240.0, 168.0, 0.2 / d3.KD
    s.raw(f'<g transform="translate({cx:.2f},{cy:.2f}) scale({f:.4f})">'); d3.deck(s, 0.0, 0.0); s.raw('</g>')
    K = d3.KD * f; U = lambda x, y: (cx + (x - d3.DC) * K, cy + (y - d3.DY) * K)
    r = 3.1 * f
    buttons = {n: (U(*p), r) for n, p in (('Y', (1785, 487)), ('B', (1835, 517)), ('A', (1777, 553)), ('X', (1730, 520)))}
    buttons['right stick'] = (U(1610, 545), 6.6 * f)
    if hasattr(s, 'out'):   # (view: its line turns at view_turn; the Y button's leaves it at the top)
        SPOTS['deck'] = dict(drawn=written(s.out), move_by=MOVE['deck'], lt=U(222, 305), lt_top=U(760, 435), lb=U(135, 412), rt=U(1785, 305), rb=U(1872, 412), view=U(320, 452), ls=U(395, 545 + 6.6 / d3.KD), ls_side=False,
                             dp=U(222, 512 + 7.2 / d3.KD + 2), dp_below=True, bot=U(1003.5, 651.5)[1], face=[U(1785, 487), U(1835, 517), U(1777, 553), U(1730, 520)], face_r=r, rs=U(1615, 655), rs_r=0.0)
    lines, todo = [], []
    def line(g, pts, *own): lines.append({'name': g, 'grp': g, 'pts': pts, 'end': pts[-1], 'own': own})
    PH = L.PROMPT / 2
    # The knife over the aim, so each pill has its own line straight down
    gx = 54.0; LT = U(222, 305); LB = U(135, 412)
    todo += [(('pill', 'LB'), 'Use knife', gx, 70.0, 'R'), (('pill', 'LT'), 'Aim (hold)', LT[0], 89.0, 'R')]
    line('LB', [(gx, 76.0), (gx, LB[1]), LB], 'Use knife'); line('LT', [(LT[0], 95.0), LT], 'Aim (hold)')
    V = U(320, 467 - 15); vx = U(760, 0)[0]; yr = U(0, 435)[1]
    todo.append((('sys', 'view'), 'Controls', vx, 70.0, 'R')); line('VIEW', [(vx, 70.0 + PH), (vx, yr), (V[0], yr), V], 'Controls')
    R2 = U(1785, 305); todo.append((('pill', 'RT'), FIRE, R2[0], 70.0, 'L')); line('RT', [(R2[0], 76.0), R2], FIRE)
    yb = 238.0
    LS = U(395, 545 + 6.6 / d3.KD); todo.append((('stick',), 'Move / aim', LS[0], yb, 'R')); line('LS', [(LS[0], yb - PH - 0.5), LS], 'Move / aim')
    Y = U(1785, 487 - 3.1 / d3.KD); px = 372.0; jy = 137.3   # Phone [Y] under the R2 row, a line over R1, bent below it (on R1 it could not be seen), into Y's top
    todo.append((('face', 'Y'), 'Phone', px, 89.0, 'L')); line('PHONE', [(px, 89.0 + PH + 0.5), (px, jy), (Y[0], jy), Y], 'Phone', 'Y')
    # Reload [X] and Interact [A] under the drawing, each straight down from its button; Reload is the upper row, so
    # Interact's line passes right of it and no line meets a label
    X = U(1730, 520 + 3.4 / d3.KD); A = U(1777, 553 + 3.4 / d3.KD)
    TP = U(1615, 655); todo.append((('pad',), 'Aim (hold L2)', TP[0], yb, 'L')); line('TP', [(TP[0], yb - PH), TP], 'Aim (hold L2)')
    todo.append((('face', 'X'), 'Reload', X[0], yb + STEP, 'L')); line('RELOAD', [(X[0], yb + STEP - PH - 0.5), X], 'Reload', 'X')
    todo.append((('face', 'A'), 'Interact', A[0], yb + 2 * STEP, 'L')); line('ACT', [(A[0], yb + 2 * STEP - PH - 0.5), A], 'Interact', 'A')
    DP = U(222, 512 + 7.2 / d3.KD + 2); bxp = DP[0] - PH - 5
    for i, (g_, lab) in enumerate(grp.DP_ROWS):
        y = yb + (i + 1) * STEP; todo.append((g_, lab, DP[0], y, 'R')); line('DP', [(bxp, y), (DP[0] - PH - 0.5, y)], lab)
    line('DP', [(bxp, yb + STEP), (bxp, yb + 3 * STEP)], *[l for _, l in grp.DP_ROWS]); line('DP', [(DP[0], yb + STEP - PH - 0.5), DP], *[l for _, l in grp.DP_ROWS])
    print('deck crossings', L.crossings(lines), 'touching', touching(lines, todo, buttons)); L.draw_lines(s, lines)
    for g_, lab, x, y, side in todo: grp.row(s, 'deck', g_, lab, x, y, side)
    s.raw('</g>')

def keyboard_picture(s, k=0.9, oy=118.0):
    panel(s, 'Keyboard and mouse'); centred(s, 'kbd')
    KEYS = dict(kbd2.KEYS)   # Esc opens the phone too (the user, 2026-12-20)
    KH = kbd2.KH; W = 194; ox = 238 - W * k / 2 - 26
    T = lambda p: (ox + p[0] * k, oy + p[1] * k)
    for name, (x, y, w) in KEYS.items():
        X, Y = T((x, y)); L.keycap(s, name, [X, Y, w * k, KH * k], (12.0 if len(name) == 1 else 10.0) * k)
    mx, my, mw, mh = kbd2.MOUSE; X, Y = T((mx, my)); L.mouse(s, [X, Y, mw * k, mh * k], None)
    top = lambda n: T((KEYS[n][0] + KEYS[n][2] / 2, KEYS[n][1] - 0.5))
    bot = lambda n: T((KEYS[n][0] + KEYS[n][2] / 2, KEYS[n][1] + KH + 0.5))
    lines, labels = [], []
    kb_top = oy; kb_bot = T((0, 63 + KH))[1]
    p = top('F1'); ty = kb_top - 10
    lines.append({'name': 'F1', 'grp': 'F1', 'pts': [p, (p[0], ty), (p[0] + 3, ty)], 'end': p}); labels.append(('Controls', p[0] + 5, ty, 'l'))
    # Interact (the game's action icon; 2026-12-13) and Reload (2026-12-14): rows above Controls, the left key higher
    for n, lab, up in (('R', 'Reload', 23), ('E', 'Interact', 36)):
        p = top(n); ty = kb_top - up
        lines.append({'name': n, 'grp': n, 'pts': [p, (p[0], ty), (p[0] + 3, ty)], 'end': p}); labels.append((lab, p[0] + 5, ty, 'l'))
    bus_y = kb_bot + 10 + 2 * 13
    for i, (n, lab) in enumerate([('Space', FIRE), ('F', 'Use knife')]):
        p = bot(n); ty = kb_bot + 10 + i * 13
        lines.append({'name': n, 'grp': n, 'pts': [p, (p[0], ty), (p[0] + 3, ty)], 'end': p}); labels.append((lab, p[0] + 5, ty, 'l'))
    xa = bot('A')[0]; xd = bot('D')[0]
    for n in ('A', 'S', 'D'):
        p = bot(n); lines.append({'name': 'MOVE' + n, 'grp': 'MOVE', 'pts': [p, (p[0], bus_y)], 'end': p})
    lines.append({'name': 'MOVE', 'grp': 'MOVE', 'pts': [(xa, bus_y), (xd + 3, bus_y)]}); labels.append(('Move / aim', xd + 5, bus_y, 'l'))
    w = bot('W'); gy = T((0, 40.5))[1]; gx = T((51, 0))[0]
    lines.append({'name': 'MOVEW', 'grp': 'MOVE', 'pts': [w, (w[0], gy), (gx, gy), (gx, bus_y)], 'end': w})
    # Esc and Tab join one line to Phone (RE4's Esc / Tab join)
    xl = ox - 7; esc = T((-0.5, 9)); tab = T((-0.5, 21 + 9)); xj = esc[0] - 4
    lines.append({'name': 'ESC', 'grp': 'TAB', 'pts': [esc, (xj, esc[1]), (xj, tab[1])], 'end': esc})
    lines.append({'name': 'TAB', 'grp': 'TAB', 'pts': [tab, (xl, tab[1])], 'end': tab}); labels.append(('Phone', xl - 2, tab[1], 'r'))
    rmb = T((mx + mw + 0.5, my + 12)); lmb = T((mx + 7, my - 0.5)); mv = T((mx + mw / 2, my + mh + 0.5))
    xr = rmb[0] + 10; ly = kb_top - 10
    lines.append({'name': 'RMB', 'grp': 'RMB', 'pts': [rmb, (xr, rmb[1])], 'end': rmb})
    lines.append({'name': 'LMB', 'grp': 'LMB', 'pts': [lmb, (lmb[0], ly), (xr, ly)], 'end': lmb})
    my_ = mv[1] + 8
    lines.append({'name': 'MV', 'grp': 'MV', 'pts': [mv, (mv[0], my_), (xr, my_)], 'end': mv})
    for lab, y, b in ((FIRE, ly, 'L'), ('Aim (hold)', rmb[1], 'R'), ('While aiming - Aim', my_, 'M')):
        L.mouse_prompt(s, (xr + 2 + 10, y), b); labels.append((lab, xr + 2 + 20 + 4, y, 'l'))
    sp = bot('Shift'); rows = [('S', 'Turn around'), ('AD', 'Aiming - Dodge'), ('WS', 'Aiming - Step fwd / back')]
    y0 = bus_y + 2 * STEP; labels.append(('With Shift:', sp[0] + 5, y0 - STEP, 'l'))
    ys = [y0 + i * STEP for i in range(3)]
    lines.append({'name': 'SHIFT', 'grp': 'SHIFT', 'pts': [sp, (sp[0], ys[-1])], 'end': sp})
    for (key, lab), y in zip(rows, ys):
        kw = kbd2.L.key_w(key) if hasattr(kbd2.L, 'key_w') else L.key_w(key); kx = sp[0] + 3
        L.keycap(s, key, [kx, y - 7, kw, 14])
        lines.append({'name': 'SHIFT' + key, 'grp': 'SHIFT', 'pts': [(sp[0], y), (kx, y)]})
        labels.append((lab, kx + kw + 4, y, 'l'))
    print('kbd crossings', L.crossings(lines)); L.draw_lines(s, lines)
    ext = []
    for lab, x, y, al in labels:
        x0 = x - (tw(lab) if al == 'r' else 0); L.text(s, lab, x0, y); ext.append((x0, x0 + tw(lab)))
    print('kbd text x', round(min(e[0] for e in ext), 1), round(max(e[1] for e in ext), 1))
    s.raw('</g>')

import re
KEEP = {(242, 204, 64), (230, 76, 64), (102, 204, 76), (76, 140, 242)}  # Xbox face colours stay
def teal_rgb(r, g, b):
    """RE4's brown / orange shades -> RE:D teal of the same brightness (0..255 ints in and out)."""
    if (r, g, b) in KEEP or r <= b + 4: return (r, g, b)
    y = 0.3 * r + 0.59 * g + 0.11 * b
    k = y / (0.3 * 0.47 + 0.59 * 0.74 + 0.11 * 0.74) / 255
    return tuple(min(255, round(v * k * 255)) for v in (0.47, 0.74, 0.74))
def teal(m):
    t = teal_rgb(int(m.group(1)), int(m.group(2)), int(m.group(3)))
    return f'rgba({t[0]},{t[1]},{t[2]},{m.group(4)})'

PICTURES = [('kbd', keyboard_picture)] + [(d, (lambda s, d=d: pad_picture(s, d))) for d in ('xbox', 'ps5', 'switch')] + [('deck', deck_picture)]

if MODE == 'svg':
    def write(name, fn):
        s = L.Svg(); fn(s)
        svg = re.sub(r'rgba\((\d+),(\d+),(\d+),([\d.]+)\)', teal, s.svg('0 0 480 320', 480, 320))
        open(os.path.join(OUT, f'ctl_{name}.svg'), 'w', encoding='utf-8').write(svg)
        print('wrote', name)
    for name, fn in PICTURES: write(name, fn)
    for kind in ('kbd', 'xbox', 'ps5', 'switch', 'deck'):
        s = L.Svg(); L.ICONS[kind](s, (22, 15))
        open(os.path.join(OUT, f'icon_{kind}.svg'), 'w', encoding='utf-8').write(s.svg('0 0 44 30', 44, 30))
    sys.exit(0)

# ---------------------------------------------------------------- rs: record the drawings as shape tables
import conv_rec as R
def rec_text(s, t, x, cy, size=12.0, accent=False):
    import inspect
    f = inspect.currentframe().f_back; fn = f.f_code.co_name; loc = f.f_locals; w = tw(t, size)
    if fn in ('keycap', 'panel', 'letter_at'): al = 1
    elif fn == 'row': al = 2 if loc.get('side') == 'L' else 0
    elif fn == 'keyboard_picture': al = 2 if loc.get('al') == 'r' else 0
    else: al = 0
    c = s.P((x, cy)); s.out.append(('T', t, c[0], c[1], s.K(w), s.K(size), R.rgba(L.ACCENT_HI if accent else L.WHITE), al))
    return x + w
L.text = rec_text
def rec_panel(s, title): L.text(s, title, 240 - tw(title, 15) / 2, 44, 15)   # the panel itself: controls.rs
L.panel = rec_panel
def recolour(items):
    out = []
    for it in items:
        it = list(it)
        for j, v in enumerate(it):
            if isinstance(v, tuple) and len(v) == 4 and all(isinstance(q, float) or isinstance(q, int) for q in v) and j >= 2:
                r, g, b = teal_rgb(round(v[0] * 255), round(v[1] * 255), round(v[2] * 255))
                it[j] = (r / 255, g / 255, b / 255, v[3])
        out.append(tuple(it))
    return out
def rec(fn):
    s = R.Rec(); fn(s); assert not s.stack; return recolour(s.out)
parts = []
for name, fn in PICTURES:
    parts.append(R.rust({'kbd': 'KEYBOARD'}.get(name, name.upper()), rec(fn), f'The controls picture for {name}: drawing, leader lines, glyphs and labels (panel points).'))
def spots(dev):
    p = lambda q: f'({q[0]:.3f}, {q[1]:.3f})'
    v = [f'{k}: ' + ('[' + ', '.join(map(p, x)) + ']' if k == 'face' else str(x).lower() if isinstance(x, bool) else str(x) if k == 'drawn' else p(x) if isinstance(x, (tuple, list)) else f'{x:.3f}') for k, x in SPOTS[dev].items()]
    return f'/// The places of {dev}\'s drawing the player\'s own rows start from.\npub const {dev.upper()}_SPOTS: Spots = Spots {{ {", ".join(v)} }};'
for dev in ('xbox', 'ps5', 'switch', 'deck'): parts.append(spots(dev))
names = []
def row_glyph(name, fn):
    names.append(name); parts.append(R.rust('ROW_' + name.upper().replace(' ', '_'), rec(fn), f'The rows\' glyph {name}, centred.'))
for dev in ('xbox', 'ps5', 'switch', 'deck'):
    for n, g in ([(p, ('pill', p)) for p in ('LT', 'LB', 'RT', 'RB')] + [(p, ('face', p)) for p in ('A', 'B', 'X', 'Y')] + [('View', ('sys', 'view'))]):
        row_glyph(f'{dev} {n}', lambda s: grp.glyph(s, dev, g, (0.0, 0.0)))
for n, g in (('LS', ('stick', 'L')), ('RS', ('stick', 'R')), ('TP', ('pad',)), ('turn', grp.DP_ROWS[0][0]), ('dodges', grp.DP_ROWS[1][0]), ('steps', grp.DP_ROWS[2][0])):
    row_glyph(n, lambda s: grp.glyph(s, 'xbox', g, (0.0, 0.0)))
for n in ('L3', 'R3', 'L4', 'L5', 'R4', 'R5', 'P1', 'P2', 'P3', 'P4'): row_glyph(n, lambda s: L.pill(s, n, (0.0, 0.0)))
parts.append('/// The glyphs of the rows, by controller where they differ.\npub const ROW_GLYPHS: &[(&str, &[Art])] = &[\n' + ''.join(f'    ("{n}", ROW_{n.upper().replace(" ", "_")}),\n' for n in names) + '];')
for which in ('A', 'B', 'X', 'Y'):
    parts.append(R.rust(f'GLYPH_PS5_{which}', rec(lambda s: L.face_prompt(s, 'ps5', which, (0.0, 0.0))), f'The PS5 face button in slot {which}, centred.'))
for dev, which in (('ps5', 'view'), ('ps5', 'menu'), ('switch', 'view'), ('switch', 'menu')):
    parts.append(R.rust(f'GLYPH_{dev.upper()}_{which.upper()}', rec(lambda s: L.sys_prompt(s, dev, which, (0.0, 0.0))), f'The {dev} {which} button, centred.'))
for kind in ('ps5', 'switch', 'deck'):
    parts.append(R.rust(f'ICON_{kind.upper()}', rec(lambda s: L.ICONS[kind](s, (0.0, 0.0))), f'The {kind} scheme icon around its centre (points).'))
SPOTS_RS = '''/// A controller's drawing before it is moved by `move_by`: its first `drawn` shapes, and where its
/// buttons are (controls_rows.rs). `face`: the top, right, bottom and left button. On a Steam Deck
/// `lt_top` is where the line to View turns, `rs` the right trackpad, `bot` the screen's middle.
pub struct Spots {
    pub drawn: usize,
    pub move_by: (f32, f32),
    pub lt: (f32, f32),
    pub lt_top: (f32, f32),
    pub lb: (f32, f32),
    pub rt: (f32, f32),
    pub rb: (f32, f32),
    pub view: (f32, f32),
    pub ls: (f32, f32),
    pub ls_side: bool,
    pub dp: (f32, f32),
    pub dp_below: bool,
    pub bot: f32,
    pub face: [(f32, f32); 4],
    pub face_r: f32,
    pub rs: (f32, f32),
    pub rs_r: f32,
}

'''
hdr = R.HEADER.replace('approved\n//! mock (build/mock/controls, 2026-12-07) by tools/controls-art/conv.py', 'approved\n//! RE:D mock (2026-12-12; RE4\'s drawings) by tools/controls-art/gen_red.py rs')
open(OUT, 'w', encoding='utf-8', newline='\n').write(hdr + SPOTS_RS + '\n\n'.join(parts) + '\n')
print('ok', OUT)
