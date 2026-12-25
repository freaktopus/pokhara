import re, math
import numpy as np
from shapely.geometry import MultiPoint, Polygon, box
from shapely.ops import unary_union
from shapely import affinity
def curve(d, n=80):
    """SVG-ish path (M L C Q, absolute) -> list of polylines"""
    t=re.findall(r'[MLCQ]|-?\d+\.?\d*',d); out=[];i=0;cmd=None;cur=None;p=None
    def pt():
        nonlocal i; v=(float(t[i]),float(t[i+1])); i+=2; return np.array(v)
    while i<len(t):
        if t[i] in 'MLCQ': cmd=t[i]; i+=1
        if cmd=='M': p=pt(); cur=[p]; out.append(cur); cmd='L'
        elif cmd=='L':
            q=pt(); cur.extend(p+(q-p)*k/6 for k in range(1,7)); p=q
        elif cmd=='Q':
            a=pt();b=pt();cur.extend((1-s)**2*p+2*s*(1-s)*a+s*s*b for s in np.linspace(0,1,n+1)[1:]);p=b
        else:
            a=pt();b=pt();c=pt();cur.extend((1-s)**3*p+3*s*(1-s)**2*a+3*s*s*(1-s)*b+s**3*c for s in np.linspace(0,1,n+1)[1:]);p=c
    return out
def nib(w,t,deg):
    a=math.radians(deg);u=np.array([math.cos(a),math.sin(a)])*w/2;v=np.array([-math.sin(a),math.cos(a)])*t/2
    return [u+v,u-v,-u-v,-u+v]
def stroke(d,w=22,t=6,deg=45,w1=None):
    """Sweep a flat nib along a path; w -> w1 lets pressure swell."""
    parts=[]
    for line in curve(d):
        L=len(line)
        for k in range(L-1):
            a=w+(0 if w1 is None else (w1-w)*k/(L-1)); b=w+(0 if w1 is None else (w1-w)*(k+1)/(L-1))
            parts.append(MultiPoint([line[k]+q for q in nib(a,t,deg)]+[line[k+1]+q for q in nib(b,t,deg)]).convex_hull)
    return unary_union(parts)
def pen(d,at):
    """A stroke whose pen turns and presses as it goes: at(s) gives (width, thickness, angle) at s = 0..1 of its length."""
    parts=[]
    for line in curve(d):
        run=np.cumsum([0]+[float(np.linalg.norm(b-a)) for a,b in zip(line,line[1:])]);run/=run[-1]
        parts+=[MultiPoint([a+q for q in nib(*at(s))]+[b+q for q in nib(*at(t))]).convex_hull for a,b,s,t in zip(line,line[1:],run,run[1:])]
    return unary_union(parts)
def dot(x,y,r): return Polygon([(x,y-r),(x+r,y),(x,y+r),(x-r,y)])
def path(g,p=2):
    geoms=getattr(g,'geoms',[g]);o=[]
    for q in geoms:
        if q.is_empty or q.geom_type!='Polygon': continue
        for ring in [q.exterior,*q.interiors]:
            c=list(ring.simplify(0.012).coords)[:-1]
            o.append('M'+'L'.join(f'{x:.{p}f} {y:.{p}f}' for x,y in c)+'Z')
    return ''.join(o)
