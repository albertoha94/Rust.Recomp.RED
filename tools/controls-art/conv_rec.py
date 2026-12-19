"""The shape recorder of RE4's conv.py (Recomp.RE4/tools/controls-art), as a module: records an Svg drawing
(lib2) as rects, rounded rects, circles, polygons and labels, and writes them as Rust tables. gen_red.py rs uses it."""
import re, math
import lib2 as L

# ---------------------------------------------------------------- geometry
def area(p): return sum(p[i][0] * p[(i + 1) % len(p)][1] - p[(i + 1) % len(p)][0] * p[i][1] for i in range(len(p))) / 2
def ccw(p): return p if area(p) > 0 else p[::-1]
def cross(o, a, b): return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
def inside_tri(p, a, b, c):
    return cross(a, b, p) >= -1e-9 and cross(b, c, p) >= -1e-9 and cross(c, a, p) >= -1e-9
def dedupe(p):
    out = []
    for q in p:
        if not out or abs(q[0] - out[-1][0]) > 1e-6 or abs(q[1] - out[-1][1]) > 1e-6: out.append(q)
    if len(out) > 1 and abs(out[0][0] - out[-1][0]) < 1e-6 and abs(out[0][1] - out[-1][1]) < 1e-6: out.pop()
    return out
def triangulate(p):
    p = ccw(dedupe(p)); idx = list(range(len(p))); tris = []; guard = 0
    while len(idx) > 3 and guard < 10000:
        guard += 1; found = False
        for i in range(len(idx)):
            a, b, c = idx[i - 1], idx[i], idx[(i + 1) % len(idx)]
            if cross(p[a], p[b], p[c]) <= 1e-9: continue
            if any(inside_tri(p[j], p[a], p[b], p[c]) for j in idx if j not in (a, b, c)): continue
            tris.append((p[a], p[b], p[c])); idx.pop(i); found = True; break
        if not found:  # degenerate: drop the flattest vertex
            i = min(range(len(idx)), key=lambda i: abs(cross(p[idx[i - 1]], p[idx[i]], p[idx[(i + 1) % len(idx)]])))
            idx.pop(i)
    if len(idx) == 3: tris.append(tuple(p[i] for i in idx))
    return tris
def clip_convex(subj, clip):
    """Sutherland-Hodgman: subj (convex or not) against a convex ccw clip polygon."""
    out = list(subj)
    for i in range(len(clip)):
        a, b = clip[i], clip[(i + 1) % len(clip)]; inp = out; out = []
        if not inp: break
        for j in range(len(inp)):
            p, q = inp[j], inp[(j + 1) % len(inp)]
            pi, qi = cross(a, b, p) >= 0, cross(a, b, q) >= 0
            if pi: out.append(p)
            if pi != qi:
                dp, dq = cross(a, b, p), cross(a, b, q); t = dp / (dp - dq)
                out.append((p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t))
    return out
def intersect(poly, clip):
    """poly ∩ clip (both simple, any shape) as convex pieces."""
    ta = triangulate(poly); tb = [ccw(list(t)) for t in triangulate(clip)]; pieces = []
    for t in ta:
        for c in tb:
            r = dedupe(clip_convex(ccw(list(t)), c))
            if len(r) >= 3 and abs(area(r)) > 1e-4: pieces.append(r)
    return pieces

# ---------------------------------------------------------------- recorder
def rgba(c, a=1.0): return (c[0], c[1], c[2], (c[3] if len(c) > 3 else 1.0) * a)
def lerp(a, b, t): return tuple(a[i] + (b[i] - a[i]) * t for i in range(4))
CSS = re.compile(r'rgba\((\d+),(\d+),(\d+),([\d.]+)\)')
def parse_css(t):
    m = CSS.match(t); return (int(m[1]) / 255, int(m[2]) / 255, int(m[3]) / 255, float(m[4]))

class Rec(L.Svg):
    def __init__(s):
        super().__init__(); s.out = []; s.stack = []; s.grads = {}
    # transform of the innermost translate/scale group
    def tf(s):
        tx, ty, k = 0.0, 0.0, 1.0
        for g in s.stack:
            if g[0] == 'tf': tx, ty, k = tx + g[1] * k, ty + g[2] * k, k * g[3]
        return tx, ty, k
    def P(s, p): tx, ty, k = s.tf(); return (tx + p[0] * k, ty + p[1] * k)
    def K(s, v): return v * s.tf()[2]
    def clips(s): return [g[1] for g in s.stack if g[0] == 'clip']
    def grad(s, top, bot, a=1.0):
        u = super().grad(top, bot, a); s.grads[u] = (rgba(top, a), rgba(bot, a)); return u
    def emit_poly(s, pts, top, bot):
        pts = [s.P(p) for p in pts]; cl = s.clips()
        if not cl: s.out.append(('P', pts, top, bot)); return
        y0 = min(p[1] for p in pts); y1 = max(p[1] for p in pts)
        pieces = [pts]
        for c in cl: pieces = [q for p in pieces for q in intersect(p, c)]
        for q in pieces:
            a = min(p[1] for p in q); b = max(p[1] for p in q); f = lambda y: (y - y0) / (y1 - y0) if y1 > y0 else 0
            s.out.append(('P', q, lerp(top, bot, f(a)), lerp(top, bot, f(b))))
    def rect(s, r, c, a=1.0):
        if r[2] <= 0 or r[3] <= 0: return
        assert not s.clips(); x, y = s.P(r[:2]); s.out.append(('R', [x, y, s.K(r[2]), s.K(r[3])], rgba(c, a)))
    def rr(s, r, rad, top, bot=None, a=1.0):
        assert not s.clips(); x, y = s.P(r[:2]); bot = top if bot is None else bot
        s.out.append(('RR', [x, y, s.K(r[2]), s.K(r[3])], s.K(rad), rgba(top, a), rgba(bot, a)))
    def circ(s, c, r, col, a=1.0):
        assert not s.clips(); s.out.append(('C', s.P(c), s.K(r), rgba(col, a)))
    def poly(s, pts, top, bot=None, a=1.0):
        bot = top if bot is None else bot; s.emit_poly(pts, rgba(top, a), rgba(bot, a))
    def frame(s, r, c, t):
        for q in ([r[0], r[1], r[2], t], [r[0], r[1] + r[3] - t, r[2], t], [r[0], r[1], t, r[3]], [r[0] + r[2] - t, r[1], t, r[3]]): s.rect(q, c)
    def img(s, href, x, y, w, h):
        fn = href.split('/')[-1]
        for ch, v in L.CAPS.items():
            if v[0] == fn:
                size = v[3] * h / (v[2] / 2); c = s.P((x + w / 2, y + h / 2)); sz = s.K(size)
                s.out.append(('T', ch[-1], c[0], c[1], 0.0, sz, rgba(L.ACCENT_HI), 1)); return
        raise Exception('image ' + href)
    def raw(s, t):
        if t.startswith('<g clip-path'):
            i = re.search(r'#(cl\d+)', t)[1]
            d = [x for x in s.defs if f'id="{i}"' in x][0]
            pts = [tuple(map(float, q.split(','))) for q in re.search(r'points="([^"]+)"', d)[1].split()]
            s.stack.append(('clip', [s.P(p) for p in pts]))
        elif t.startswith('<g transform'):
            m = re.search(r'translate\(([-\d.]+),([-\d.]+)\) scale\(([-\d.]+)\)', t)
            s.stack.append(('tf', float(m[1]), float(m[2]), float(m[3])))
        elif t == '</g>': s.stack.pop()
        elif t.startswith('<polyline'):
            pts = [tuple(map(float, q.split(','))) for q in re.search(r'points="([^"]+)"', t)[1].split()]
            col = parse_css(re.search(r'stroke="([^"]+)"', t)[1]); w = float(re.search(r'stroke-width="([\d.]+)"', t)[1])
            for a, b in zip(pts, pts[1:]):
                dx, dy = b[0] - a[0], b[1] - a[1]; l = math.hypot(dx, dy) or 1; nx, ny = -dy / l * w / 2, dx / l * w / 2
                ex, ey = dx / l * w / 2, dy / l * w / 2   # round caps approximated by extending the ends
                q = [(a[0] - ex + nx, a[1] - ey + ny), (b[0] + ex + nx, b[1] + ey + ny), (b[0] + ex - nx, b[1] + ey - ny), (a[0] - ex - nx, a[1] - ey - ny)]
                s.emit_poly(q, col, col)
        elif t.startswith('<circle'):
            g = lambda n: float(re.search(n + r'="([-\d.]+)"', t)[1])
            u = re.search(r'fill="(url\(#g\d+\))"', t)[1]; top, bot = s.grads[u]; c = s.P((g('cx'), g('cy'))); r = s.K(g('r'))
            s.out.append(('RR', [c[0] - r, c[1] - r, 2 * r, 2 * r], r, top, bot))
        elif t.startswith('<rect') and 'fill="#' in t: pass
        else: raise Exception('raw ' + t[:60])

# ---------------------------------------------------------------- output
def f(v): return f'{v:.2f}'
def col(c): return '[' + ', '.join(f'{v:.3f}' for v in c) + ']'
def unloop(p):
    """Cuts out the small loops a shrunk outline makes at sharp corners (two edges a few points
    apart that cross): the points between go, the crossing stays."""
    def hit(a, b, c, d):
        d1, d2, d3, d4 = cross(a, b, c), cross(a, b, d), cross(c, d, a), cross(c, d, b)
        if d1 * d2 < 0 and d3 * d4 < 0:
            t = d3 / (d3 - d4); return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
    again = True
    while again:
        again = False; n = len(p)
        for i in range(n):
            for j in range(i + 2, min(i + 12, n)):
                if i == 0 and j == n - 1: continue
                x = hit(p[i], p[(i + 1) % n], p[j], p[(j + 1) % n])
                if x: p = p[:i + 1] + [x] + p[j + 1:]; again = True; break
            if again: break
    return p
def tidy(pts):
    """Points as written (2 decimals), without repeats or straight corners."""
    p = unloop(list(pts))
    p = dedupe([(round(x, 2), round(y, 2)) for x, y in p]); changed = True
    while changed and len(p) >= 3:
        changed = False
        for i in range(len(p)):
            if abs(cross(p[i - 1], p[i], p[(i + 1) % len(p)])) < 1e-3: p.pop(i); changed = True; break
    return p if len(p) >= 3 and abs(area(p)) > 0.01 else None
def rust(name, items, doc):
    lines = [f'/// {doc}', f'pub const {name}: &[Art] = &[']
    for it in items:
        if it[0] == 'P':
            q = tidy(it[1])
            if q is None: continue
            it = ('P', q, it[2], it[3])
        k = it[0]
        if k == 'R': lines.append(f'    R([{", ".join(f(v) for v in it[1])}], {col(it[2])}),')
        elif k == 'RR': lines.append(f'    RR([{", ".join(f(v) for v in it[1])}], {f(it[2])}, {col(it[3])}, {col(it[4])}),')
        elif k == 'C': lines.append(f'    C(({f(it[1][0])}, {f(it[1][1])}), {f(it[2])}, {col(it[3])}),')
        elif k == 'P': lines.append(f'    P(&[{", ".join(f"({f(x)}, {f(y)})" for x, y in it[1])}], {col(it[2])}, {col(it[3])}),')
        elif k == 'T': lines.append(f'    T({it[1]!r}, ({f(it[2])}, {f(it[3])}), {f(it[4])}, {f(it[5])}, {col(it[6])}, {it[7]}),'.replace("'", '"'))
    lines.append('];'); return '\n'.join(lines)

HEADER = '''//! The controls pictures, scheme icons and glyphs per device, as shape tables: generated from the
//! approved mock (build/mock/controls, 2026-12-07) by tools/controls-art/conv.py. Don't edit by
//! hand: change the generator and run it again.
#![cfg_attr(rustfmt, rustfmt_skip)]

/// One shape: R rect (x, y, w, h), RGBA; RR rounded rect, radius, RGBA top and bottom; C circle,
/// centre, radius, RGBA; P polygon, RGBA top and bottom; T text: left end and centre line, width
/// it had in the mock, size, RGBA, alignment (0 left, 1 centre, 2 right: on the mock's box).
pub enum Art {
    R([f32; 4], [f32; 4]),
    RR([f32; 4], f32, [f32; 4], [f32; 4]),
    C((f32, f32), f32, [f32; 4]),
    P(&'static [(f32, f32)], [f32; 4], [f32; 4]),
    T(&'static str, (f32, f32), f32, f32, [f32; 4], u8),
}
use Art::*;

'''
