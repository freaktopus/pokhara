"""Draws the brand: python pipeline/brand/build.py (needs numpy and shapely)

  public/brand/pokhara-logo.svg                        the wordmark
  public/brand/pokhara-mark.svg                        its P, for the tab
"""
import json, os
from word import *

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..')
INK, GROUND = '#f4ebe4', '#141117'
W = 21  # the pen's width

def svg(vb, inner, label):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{" ".join(f"{v:g}" for v in vb)}" role="img" aria-label="{label}">{inner}</svg>\n'
def save(name, text): open(os.path.join(ROOT, name), 'w', encoding='utf8').write(text)

letters_, lw = latin(W)
latin_all = unary_union(letters_)
def logo(name, g, vb, back=''): save(f'public/brand/{name}.svg', svg(vb, f'{back}<path fill="{INK}" fill-rule="evenodd" d="{path(g, 1)}"/>', 'Pokhara'))
x0, y0, x1, y1 = latin_all.bounds
logo('pokhara-logo', latin_all, (round(x0) - 2, round(y0) - 2, round(x1 - x0) + 4, round(y1 - y0) + 4))
x0, y0, x1, y1 = letters_[0].bounds # P, for the tab
logo('pokhara-mark', affinity.translate(letters_[0], 60 - (x0 + x1) / 2, 60 - (y0 + y1) / 2), (-10, -10, 140, 140), f'<path fill="{GROUND}" d="M-10 -10h140v140h-140z"/>')
