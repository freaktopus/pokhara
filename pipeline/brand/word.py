"""The wordmark, drawn with one flat pen (pen.py): POKHARA. build.py writes it out."""
from pen import *
D = 31 # the pen's angle: cut the Devanagari way, so a stroke rising to the right swells
CAP = 100

def clean(g, fill=1.6, soft=.35):
    """What ink does: tight inner corners fill a little, points lose their needle."""
    g = g.buffer(fill, join_style=1, quad_segs=12).buffer(-fill, join_style=1, quad_segs=12)
    return g.buffer(-soft, join_style=1, quad_segs=8).buffer(soft, join_style=1, quad_segs=8)

def letters(W, T):
    s = lambda d, w=W, t=T, deg=D, w1=None: stroke(d, w, t, deg, w1)
    stem = lambda x: s(f'M{x} 6.5 L{x} 93.5')
    def A(): return unary_union([s('M9 94 L40.5 6'), s('M40.5 6 L72.5 94', W, T + 1), s('M22 69.5 L60 69.5', W * .72, T)])
    def P(): return unary_union([stem(14), s('M14 6.5 C38 5 63 10 63 32 C63 54 40 62.5 14 57.6', W - 1, T + 1)])
    def O(): return s('M45 6.5 C8 6.5 8 93.5 45 93.5 C82 93.5 82 6.5 45 6.5', W - 1, T + 2)
    def K(): return unary_union([stem(14), s('M66 7 C52 26 36 42 17 54', W - 1, T + 2), s('M31 45 C42 58 54 77 68 93', W, T + 4)])
    def H(): return unary_union([stem(14), stem(66), s('M14 50 L66 50', W * .8, T + 1)])
    def R(): return unary_union([stem(14), s('M14 6.5 C38 5 61 9.5 61 29.5 C61 49 40 56.5 14 52.4', W - 1, T + 1), s('M35 56 C44 66 54.5 80 66 93', W, T + 4)])
    return [clean(f()) for f in (P, O, K, H, A, R, A)]

def gap(a, b, deep=20):
    """The white between two letters as the eye weighs it: row by row, but a deep bay counts only so far."""
    x0, x1 = a.bounds[2], b.bounds[0]
    tot = n = 0
    for y in np.arange(6, 96, 2.5):
        ln = lambda g: g.intersection(box(-999, y, 999, y + .01)).bounds
        l, r = ln(a), ln(b)
        right = l[2] if l else x0 - deep
        left = r[0] if r else x1 + deep
        tot += min(deep, x0 - right) + min(deep, left - x1); n += 1
    return tot / n

def latin(W=22, T=5.5, air=15.5):
    """The seven letters, west to east, set so every gap holds the same white."""
    out, edge = [], None
    for g in letters(W, T):
        g = affinity.translate(g, -g.bounds[0], 0)
        if out:
            a = out[-1]
            g = affinity.translate(g, a.bounds[2] + air - gap(a, g), 0)
            while a.distance(g) < 5: g = affinity.translate(g, .25, 0)
        out.append(g)
    return out, out[-1].bounds[2]
