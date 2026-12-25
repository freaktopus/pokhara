"""Fetches a city's satellite building data for build-cities.ts (ADR 0020), into pipeline/.cache/buildings/:

  <city>-overture.json  Overture Maps buildings in the box (ODbL 1.0): id, outline, sources
  <city>-heights.bin    Google Open Buildings 2.5D Temporal, 2023 (CC BY 4.0 or ODbL 1.0; we use ODbL): building
                        height and presence on a 2 m grid in the map projection (src/ui/landing/projection.ts)

Usage (Python 3.11+, outside the npm toolchain; downloads ~200 MB, reads S3 and Google Cloud anonymously):
  python -m venv venv && venv/bin/pip install duckdb==2.0.1 numpy==2.5.5 rasterio==1.5.2 pyproj==3.8.0
  venv/bin/python -I pipeline/landing-map/fetch-buildings.py pokhara 83.935 28.175 84.035 28.275 44
Arguments: city, west, south, east, north, UTM zone (north). Downloaded files are data: nothing in them runs.
"""
import json
import pathlib
import sys
import urllib.request

import duckdb
import numpy as np
import rasterio
from pyproj import Transformer
from rasterio.windows import Window

OVERTURE = "2026-11-18.0"
GOOGLE = "https://storage.googleapis.com/open-buildings-temporal-data"
YEAR = "2023_06_30"
LON0, LAT0 = 84.1, 28.4  # the map projection's centre (projection.ts)
KX, KZ = 111.32 * np.cos(np.radians(LAT0)) * 1000, 110.57 * 1000  # metres per degree
STEP = 2.0  # metres between height samples: the data's own resolution is about 4 m
MARGIN = 0.01  # degrees of extra ground around the box

city, (w, s, e, n), zone = sys.argv[1], map(float, sys.argv[2:6]), int(sys.argv[6])
w, s, e, n = w - MARGIN, s - MARGIN, e + MARGIN, n + MARGIN
out = pathlib.Path(__file__).resolve().parent.parent / ".cache" / "buildings"
out.mkdir(parents=True, exist_ok=True)

# Overture: outlines and where each came from.
con = duckdb.connect()
for ext in ("httpfs", "spatial"):
    con.execute(f"INSTALL {ext}; LOAD {ext};")
con.execute("SET s3_region='us-west-2';")
rows = con.execute(
    f"""SELECT id, ST_AsGeoJSON(geometry), list_transform(sources, lambda x: x.dataset)
    FROM read_parquet('s3://overturemaps-us-west-2/release/{OVERTURE}/theme=buildings/type=building/*', hive_partitioning=1)
    WHERE bbox.xmin < ? AND bbox.xmax > ? AND bbox.ymin < ? AND bbox.ymax > ?""",
    [e, w, n, s],
).fetchall()
feats = [dict(id=r[0], geometry=json.loads(r[1]), sources=r[2]) for r in rows]
(out / f"{city}-overture.json").write_text(json.dumps(feats))
print(len(feats), "Overture buildings")

# Google 2.5D: the tiles over the box, from the UTM zone's manifests, read at their 2 m overview.
epsg = f"EPSG:326{zone:02d}"
to_utm = Transformer.from_crs("EPSG:4326", epsg, always_xy=True)
corners = [to_utm.transform(x, y) for x in (w, e) for y in (s, n)]
E0, E1 = min(c[0] for c in corners), max(c[0] for c in corners)
N0, N1 = min(c[1] for c in corners), max(c[1] for c in corners)
names, token = [], ""
while True:
    q = f"https://storage.googleapis.com/storage/v1/b/open-buildings-temporal-data/o?prefix=v1/manifests/&fields=items(name),nextPageToken&maxResults=5000{token}"
    page = json.load(urllib.request.urlopen(q))
    names += [i["name"] for i in page.get("items", []) if i["name"].endswith(f"_EPSG_326{zone:02d}_{YEAR}.json")]
    if "nextPageToken" not in page:
        break
    token = "&pageToken=" + page["nextPageToken"]
urls = []
for name in names:
    m = json.load(urllib.request.urlopen(f"{GOOGLE}/{name}"))
    prefix = m["uriPrefix"].replace("gs://open-buildings-temporal-data", GOOGLE)
    for ts in m["tilesets"]:
        for src in ts["sources"]:
            a, d = src["affineTransform"], src["dimensions"]
            x0, y1 = a["translateX"], a["translateY"]
            x1, y0 = x0 + d["width"] * a["scaleX"], y1 + d["height"] * a["scaleY"]
            if x0 < E1 and x1 > E0 and y0 < N1 and y1 > N0:
                urls += [prefix + u for u in src["uris"]]
print(len(urls), "Google tiles")
x0, x1 = (w - LON0) * KX, (e - LON0) * KX
z0, z1 = -(n - LAT0) * KZ, -(s - LAT0) * KZ
cols, nrows = int((x1 - x0) / STEP), int((z1 - z0) / STEP)
xs = x0 + (np.arange(cols) + 0.5) * STEP
height = np.zeros((nrows, cols), np.uint8)
presence = np.zeros((nrows, cols), np.uint8)
# GDAL lists these files' overviews smallest first: the second largest (index 12 of 14) is 4x down, 2 m pixels.
srcs = [rasterio.open("/vsicurl/" + u, overview_level=12) for u in urls]
for r0 in range(0, nrows, 400):
    zs = z0 + (np.arange(r0, min(nrows, r0 + 400)) + 0.5) * STEP
    X, Z = np.meshgrid(xs, zs)
    E, N = to_utm.transform(X / KX + LON0, LAT0 - Z / KZ)
    hb, pb = np.zeros(X.shape, np.float32), np.zeros(X.shape, np.float32)
    for r in srcs:
        t = r.transform
        c, q = np.floor((E - t.c) / t.a).astype(np.int64), np.floor((N - t.f) / t.e).astype(np.int64)
        ok = (c >= 0) & (c < r.width) & (q >= 0) & (q < r.height)
        if not ok.any():
            continue
        c0, q0 = c[ok].min(), q[ok].min()
        win = Window(c0, q0, c[ok].max() - c0 + 1, q[ok].max() - q0 + 1)
        hb[ok] = r.read(2, window=win)[q[ok] - q0, c[ok] - c0]  # bands: fractional count, height, presence
        pb[ok] = r.read(3, window=win)[q[ok] - q0, c[ok] - c0]
    height[r0 : r0 + 400] = np.where(hb > 0, np.clip(np.round(hb * 4), 1, 255), 0)
    presence[r0 : r0 + 400] = np.clip(np.round(np.maximum(pb, 0) * 255), 0, 255)
head = dict(x0=x0, z0=z0, step=STEP, columns=cols, rows=nrows, about=f"Google Open Buildings 2.5D Temporal {YEAR[:4]}: height (0.25 m units) then presence (0..255)")
with open(out / f"{city}-heights.bin", "wb") as f:
    f.write((json.dumps(head) + "\n").encode())
    f.write(height.tobytes())
    f.write(presence.tobytes())
print(cols, "x", nrows, "height samples")
