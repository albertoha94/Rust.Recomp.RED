"""Keyboard and mouse picture with leader lines: vertical lines to tiers above / below the keys,
horizontal lines to the sides (Esc / Tab to the left, the mouse to the right), and Shift's
combinations in a bracketed block under Shift."""
import lib2 as L
from lib2 import ACCENT, ACCENT_HI, STEP

# key: (x, y, w) in drawing units, pitch 20, key 18
KEYS = {'Esc': (0, 0, 22), 'F1': (108, 0, 18), 'Tab': (0, 21, 24), 'Q': (26, 21, 18), 'W': (46, 21, 18), 'E': (66, 21, 18),
        'R': (86, 21, 18), 'A': (32, 42, 18), 'S': (52, 42, 18), 'D': (72, 42, 18), 'F': (92, 42, 18),
        'Shift': (0, 63, 38), 'Space': (112, 63, 38)}
KH = 18
MOUSE = (164, 4, 30, 50)

def keyboard_picture(s, k=0.9, ox=None, oy=128.0):
    L.panel(s, 'Keyboard and mouse')
    W = 194
    ox = 238 - W * k / 2 if ox is None else ox
    T = lambda p: (ox + p[0] * k, oy + p[1] * k)
    for name, (x, y, w) in KEYS.items():
        X, Y = T((x, y)); L.keycap(s, name, [X, Y, w * k, KH * k], (12.0 if len(name) == 1 else 10.0) * k)
    mx, my, mw, mh = MOUSE; X, Y = T((mx, my)); L.mouse(s, [X, Y, mw * k, mh * k], None)
    top = lambda n: T((KEYS[n][0] + KEYS[n][2] / 2, KEYS[n][1] - 0.5))
    bot = lambda n: T((KEYS[n][0] + KEYS[n][2] / 2, KEYS[n][1] + KH + 0.5))
    lines = []; labels = []  # labels: (text, x, y, align)
    kb_top = oy; kb_bot = T((0, 63 + KH))[1]
    # top tiers: the leftmost line is the tallest; each label runs to the right of its line's end
    for i, (n, lab) in enumerate([('Q', 'Ashley: follow / wait'), ('E', 'Action / Pick up'), ('R', 'Reload'), ('F1', 'Controls')]):
        p = top(n); ty = kb_top - 10 - (3 - i) * 13
        lines.append({'name': n, 'grp': n, 'pts': [p, (p[0], ty), (p[0] + 3, ty)], 'end': p}); labels.append((lab, p[0] + 5, ty, 'l'))
    # bottom tiers: the rightmost line is the shortest
    bus_y = kb_bot + 10 + 2 * 13
    for i, (n, lab) in enumerate([('Space', 'Fire'), ('F', 'Knife / Put away')]):
        p = bot(n); ty = kb_bot + 10 + i * 13
        lines.append({'name': n, 'grp': n, 'pts': [p, (p[0], ty), (p[0] + 3, ty)], 'end': p}); labels.append((lab, p[0] + 5, ty, 'l'))
    # W A S D: a bus under A S D (W sits right above S)
    xa = bot('A')[0]; xd = bot('D')[0]
    for n in ('A', 'S', 'D'):
        p = bot(n); lines.append({'name': 'MOVE' + n, 'grp': 'MOVE', 'pts': [p, (p[0], bus_y)], 'end': p})
    lines.append({'name': 'MOVE', 'grp': 'MOVE', 'pts': [(xa, bus_y), (xd + 3, bus_y)]}); labels.append(('Move / aim', xd + 5, bus_y, 'l'))
    # W joins the bus: down from W into the gap between the rows, left to the A | S gap, then down to the bus
    w = bot('W'); gy = T((0, 40.5))[1]; gx = T((51, 0))[0]
    lines.append({'name': 'MOVEW', 'grp': 'MOVE', 'pts': [w, (w[0], gy), (gx, gy), (gx, bus_y)], 'end': w})
    # left: Esc and Tab join one line to "Inventory / Map"
    xl = ox - 7
    esc = T((-0.5, 9)); tab = T((-0.5, 21 + 9)); xj = esc[0] - 4
    lines.append({'name': 'INV', 'grp': 'INV', 'pts': [esc, (xj, esc[1]), (xj, tab[1])], 'end': esc})
    lines.append({'name': 'INV2', 'grp': 'INV', 'pts': [tab, (xl, tab[1])], 'end': tab})
    labels.append(('Inventory / Map', xl - 2, tab[1], 'r'))
    # Shift: its line goes down and becomes the bracket of the three combinations
    sp = bot('Shift'); rows = [('S', 'Turn around'), ('AD', 'Aiming - Dodge'), ('WS', 'Aiming - Step fwd / back')]
    y0 = kb_bot + 10 + STEP
    head_y = y0 - STEP
    labels.append(('With Shift:', sp[0] - 3, head_y, 'r'))
    ys = [y0 + i * STEP for i in range(3)]
    lines.append({'name': 'SHIFT', 'grp': 'SHIFT', 'pts': [sp, (sp[0], ys[-1])], 'end': sp})
    for (key, lab), y in zip(rows, ys):
        kw = L.key_w(key); kx = sp[0] - 3 - kw
        L.keycap(s, key, [kx, y - 7, kw, 14])
        lines.append({'name': 'SHIFT' + key, 'grp': 'SHIFT', 'pts': [(kx + kw, y), (sp[0], y)]})
        labels.append((lab, kx - 4, y, 'r'))
    # mouse, to the right column
    rmb = T((mx + mw + 0.5, my + 12)); lmb = T((mx + 7, my - 0.5)); mv = T((mx + mw / 2, my + mh + 0.5))
    xr = rmb[0] + 10  # room for a visible line from the right button to its row
    ly = kb_top - 10; wy = ly; ly = wy - STEP                       # wheel on the old LMB tier, LMB one tier above
    lines.append({'name': 'RMB', 'grp': 'RMB', 'pts': [rmb, (xr, rmb[1])], 'end': rmb})
    lines.append({'name': 'LMB', 'grp': 'LMB', 'pts': [lmb, (lmb[0], ly), (xr, ly)], 'end': lmb})
    wh = T((mx + mw / 2, my + 1)); wt = T((mx + mw / 2, my - 0.5))
    lines.append({'name': 'WHL', 'grp': 'WHL', 'pts': [wt, (wt[0], wy), (xr, wy)], 'end': wh})
    my_ = mv[1] + 8
    lines.append({'name': 'MV', 'grp': 'MV', 'pts': [mv, (mv[0], my_), (xr, my_)], 'end': mv})
    for lab, y, b in (('While aiming - Fire', ly, 'L'), ('Scope - Zoom', wy, 'W'), ('Aim (hold)', rmb[1], 'R'),
                      ('While aiming - Aim', my_, 'M')):
        L.mouse_prompt(s, (xr + 2 + 10, y), b); labels.append((lab, xr + 2 + 20 + 4, y, 'l'))
    bad = L.crossings(lines)
    L.draw_lines(s, lines)
    ext = []
    for lab, x, y, al in labels:
        x0 = x - (L.tw(lab) if al == 'r' else 0); L.text(s, lab, x0, y); ext.append((x0, x0 + L.tw(lab)))
    print('kbd text x', round(min(e[0] for e in ext), 1), round(max(e[1] for e in ext), 1))
    return bad
