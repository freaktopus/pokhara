"""The mark: the Devanagari seven (sapta) in one stroke of the pen, its eye the star (tara), a cut square."""
from pen import *

def eye(x, y, r, k=1.12): return Polygon([(x, y - r * k), (x + r, y), (x, y + r * k), (x - r, y)])

def seven(w=24, t=6, star=11, gap=3.4):
    """The seven and its star. Small sizes ask for a heavier pen and a bigger star (build.py)."""
    g = stroke('M17 13 C15 48 26 88 54 88 C84 88 92 60 88 38 C85 16 60 8 50 26 C42 42 52 60 80 54', w, t, 45)
    e = eye(67, 39, star)
    g = unary_union([Polygon(q.exterior) for q in getattr(g, 'geoms', [g])])
    return g.difference(e.buffer(gap, join_style=2)), e
