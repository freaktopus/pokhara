import { MapControls } from 'three/addons/controls/MapControls.js';
import { Group, LinearFilter, PerspectiveCamera, Ray, Scene, Spherical, Vector2, Vector3, WebGLRenderer, type ShaderMaterial } from 'three';
import { ASSETS, dataTexture, HeightGrid, readPixels, sunShadow, type Features, type TerrainManifest } from './assets';
import { buildCity, type CityLayers } from './city';
import type { Province } from './data';
import { project } from './projection';
import { EXAG, imageryMaterial, mapUniforms, relief, setHaze, SUN } from './style';
import { createTiles, type TileIndex } from './tiles';
import type { Flight, Insets, MapView } from './view';
import { createCityShow, type Place } from './cityshow';
import { waterways } from './world';

const HOME_FOV = 32, CITY_FOV = 42; // a slightly wider lens over a city takes in the mountains behind it
const CITY_RELIEF = 0.5; // over a city, heights ease to half the country's exaggeration (1.25× real)
const HOME_ZOOM = 0.62; // the country view zooms in to this share of its distance, and no further (nor out at all)

function smoothstep(a: number, b: number, x: number) {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
}

export interface TerrainView extends MapView {
  readonly camera: PerspectiveCamera;
  groundAt(x: number, z: number): number;
}

/**
 * The 3D map: satellite imagery tiles on real terrain (see tiles.ts), Nepal bright and its neighbours dimmed, with
 * province borders, lit like a relief model at dusk. Drag to move and scroll to zoom over the country; a city is
 * reached only by a flight, and holds still.
 */
export async function createTerrainView(
  canvas: HTMLCanvasElement,
  manifest: TerrainManifest,
  files: { height: Blob; mask: Blob; features: Blob; context: Blob; tiles: TileIndex },
  provinces: readonly Province[],
  progress: (share: number) => void,
): Promise<TerrainView> {
  // Throws when WebGL2 is unavailable; the caller falls back to the 2D map.
  const renderer = new WebGLRenderer({ canvas, antialias: true, alpha: true, powerPreference: 'high-performance' });
  renderer.setClearColor(0x000000, 0);
  const scene = new Scene();
  const camera = new PerspectiveCamera(HOME_FOV, 1, 0.5, 6000);

  const [maskTex, heightPixels, maskPixels, contextPixels, features] = await Promise.all([
    dataTexture(files.mask),
    readPixels(files.height),
    readPixels(files.mask),
    readPixels(files.context),
    files.features.text().then((t) => JSON.parse(t) as Features),
  ]);
  maskTex.generateMipmaps = false;
  maskTex.minFilter = LinearFilter;
  maskTex.magFilter = LinearFilter;
  const grid = HeightGrid.fromRegion(manifest.country, heightPixels);
  const context = HeightGrid.fromRegion(manifest.context, contextPixels);
  const provinceIds = new Uint8Array(maskPixels.width * maskPixels.height);
  for (let k = 0; k < provinceIds.length; k++) provinceIds[k] = Math.round(maskPixels.data[k * 4] / 32);
  const [gx0, gz0, gx1, gz1] = grid.bounds;
  const provinceAt = (x: number, z: number) => {
    const i = Math.floor(((x - gx0) / (gx1 - gx0)) * maskPixels.width);
    const j = Math.floor(((z - gz0) / (gz1 - gz0)) * maskPixels.height);
    if (i < 0 || j < 0 || i >= maskPixels.width || j >= maskPixels.height) return -1;
    const id = provinceIds[j * maskPixels.width + i];
    return id >= 1 && id <= provinces.length ? id - 1 : -1;
  };

  // Heights: a city's sharp terrain, else the country's, else the coarse region's, blended where they meet.
  const cities = new Map<string, CityLayers>();
  const loading = new Map<string, Promise<void>>();
  const edgeWeight = (g: HeightGrid, x: number, z: number, band: number) => {
    const [x0, z0, x1, z1] = g.bounds;
    return smoothstep(0, band, Math.min(x - x0, x1 - x, z - z0, z1 - z));
  };
  const landAt = (x: number, z: number, g: HeightGrid, c: HeightGrid) => {
    const w = edgeWeight(g, x, z, 25);
    return w >= 1 ? g.at(x, z) : w <= 0 ? c.at(x, z) : c.at(x, z) * (1 - w) + g.at(x, z) * w;
  };
  const groundAt = (x: number, z: number) => {
    let h = landAt(x, z, grid, context);
    for (const city of cities.values()) {
      const w = edgeWeight(city.grid, x, z, 1.5);
      if (w > 0) h = h * (1 - w) + city.grid.at(x, z) * w;
    }
    return h * EXAG;
  };
  // Sun shadows, baked once from the height grids (the mountains cast them; the imagery doesn't have them).
  const asGrid = (g: HeightGrid) => new HeightGrid(sunShadow(g, SUN, EXAG).map((v) => v * 1000), g.width, g.height, g.bounds);
  const countryShadow = asGrid(grid), contextShadow = asGrid(context);
  const shadowAt = (x: number, z: number) => landAt(x, z, countryShadow, contextShadow);

  mapUniforms.uMask.value = maskTex;
  mapUniforms.uMaskSize.value = [maskPixels.width, maskPixels.height];
  mapUniforms.uMaskBounds.value.set(gx0, gz0, gx1, gz1);
  {
    // The imagery's square (tiles.json), whose edge the land fades out toward.
    const { origin, span } = files.tiles;
    mapUniforms.uRegion.value.set(origin[0] + span / 2, origin[1] + span / 2, span / 2, span / 2);
  }

  let onUpdate = () => {};
  const tiles = createTiles(files.tiles, ASSETS, EXAG, groundAt, shadowAt, imageryMaterial, renderer, () => onUpdate());
  const land = new Group();
  const water = waterways(features, (x, z) => grid.at(x, z) * EXAG);
  scene.add(land, water);
  const river = water.material as ShaderMaterial;

  // Over the country: drag to move, scroll to zoom toward the cursor. A city view holds still.
  const controls = new MapControls(camera, canvas);
  controls.enableDamping = true;
  controls.dampingFactor = 0.2; // a short glide, not a long slide
  controls.panSpeed = 0.7;
  controls.enableRotate = false;
  controls.screenSpacePanning = false;
  controls.zoomToCursor = true;
  const target = controls.target;

  // Framing: fit an area into the part of the screen the interface leaves free, from an angle that suits the
  // screen's shape (flatter on wide screens, more from above on tall ones, so Nepal's long shape fits either way).
  const [nx0, nz0] = project(80.05, 30.47);
  const [nx1, nz1] = project(88.2, 26.35);
  const home = { target: new Vector3(), distance: 1000 };
  const spherical = new Spherical();
  const offset = new Vector3();
  const placeAt = (at: Vector3, distance: number, polar: number, azimuth: number) => {
    spherical.set(distance, polar, azimuth);
    offset.setFromSpherical(spherical);
    camera.position.copy(at).add(offset);
    camera.lookAt(at);
    camera.updateMatrixWorld();
  };
  const ndc = new Vector3();
  let width = 1, height = 1;
  let insets: Insets = { left: 0, right: 0, top: 0, bottom: 0 };
  const homePolar = () => (camera.aspect >= 1.25 ? 0.62 : camera.aspect >= 0.85 ? 0.52 : 0.4);
  function fit(x0: number, z0: number, x1: number, z1: number, polar: number, pad: number) {
    // Measure with the home lens, then put the camera back where it was (this can run mid-flight or over a city).
    const saved = { position: camera.position.clone(), quaternion: camera.quaternion.clone(), fov: camera.fov };
    camera.fov = HOME_FOV;
    camera.updateProjectionMatrix();
    const left = -1 + (2 * insets.left) / width + pad, right = 1 - (2 * insets.right) / width - pad;
    const top = 1 - (2 * insets.top) / height - pad, bottom = -1 + (2 * insets.bottom) / height + pad;
    const corners = [x0, x1].flatMap((x) => [z0, z1].map((z) => new Vector3(x, groundAt(x, z) * 0.3, z)));
    const at = new Vector3((x0 + x1) / 2, 0, (z0 + z1) / 2);
    let distance = Math.max(x1 - x0, z1 - z0) * 1.5;
    for (let k = 0; k < 10; k++) {
      placeAt(at, distance, polar, 0);
      let a = Infinity, b = -Infinity, c = Infinity, d = -Infinity;
      for (const corner of corners) {
        ndc.copy(corner).project(camera);
        a = Math.min(a, ndc.x);
        b = Math.max(b, ndc.x);
        c = Math.min(c, ndc.y);
        d = Math.max(d, ndc.y);
      }
      const halfH = Math.tan((camera.fov * Math.PI) / 360) * distance;
      at.x += ((a + b) / 2 - (left + right) / 2) * halfH * camera.aspect;
      at.z -= (((c + d) / 2 - (bottom + top) / 2) * halfH) / Math.cos(polar);
      distance *= Math.max((b - a) / (right - left), (d - c) / (top - bottom));
    }
    camera.position.copy(saved.position);
    camera.quaternion.copy(saved.quaternion);
    camera.fov = saved.fov;
    camera.updateProjectionMatrix();
    camera.updateMatrixWorld();
    return { target: at, distance };
  }
  const fitHome = () => {
    const f = fit(nx0, nz0, nx1, nz1, homePolar(), 0.05); // Nepal fills most of the free screen, with a little setting around it
    home.target.copy(f.target);
    home.distance = f.distance;
    controls.maxDistance = home.distance;
    controls.minDistance = home.distance * HOME_ZOOM;
  };

  // The country view zooms in a little toward the cursor, and only then can it be dragged, as far as the zoom
  // allows: zoomed out, it holds the whole country in frame.
  const clampView = () => {
    const room = Math.max(0, 1 - camera.position.distanceTo(target) / home.distance);
    const reach = [((nx1 - nx0) / 2) * room * 1.6, ((nz1 - nz0) / 2) * room * 1.6];
    const cx = Math.min(home.target.x + reach[0], Math.max(home.target.x - reach[0], target.x));
    const cz = Math.min(home.target.z + reach[1], Math.max(home.target.z - reach[1], target.z));
    const dx = target.x - cx, dz = target.z - cz;
    target.x -= dx;
    target.z -= dz;
    camera.position.x -= dx;
    camera.position.z -= dz;
    // Hold the camera's height relative to the land under the target.
    const lift = groundAt(target.x, target.z) * relief.uRelief.value - target.y;
    target.y += lift * 0.35;
    camera.position.y += lift * 0.35;
  };

  let flight: { t: number; dur: number; from: [Vector3, Spherical]; to: [Vector3, Spherical]; relief: [number, number]; fov: [number, number]; done: () => void } | null = null;
  const ease = (k: number) => (k < 0.5 ? 4 * k * k * k : 1 - (-2 * k + 2) ** 3 / 2);
  const currentSpherical = () => new Spherical().setFromVector3(offset.copy(camera.position).sub(target));
  // The flight that frames an area (a province): a little more from the side than the country view.
  const areaFlight = (x0: number, z0: number, x1: number, z1: number): Flight => {
    const polar = Math.min(0.95, homePolar() + 0.14);
    const f = fit(x0, z0, x1, z1, polar, 0.06);
    return { x: f.target.x, z: f.target.z, distance: f.distance, polar, kind: 'area' };
  };

  // Where the camera is (or is flying to): the country view, a framed area (a province), or a city.
  let place: 'home' | 'area' | 'city' = 'home';
  let atCity = false;
  // The country view gets full sharpness; a city view, with the detailed city and its live scene, a little less.
  const setQuality = () => {
    const ratio = Math.min(window.devicePixelRatio || 1, atCity ? 1.5 : 2);
    if (renderer.getPixelRatio() !== ratio) renderer.setPixelRatio(ratio);
    renderer.setSize(width, height, false);
  };

  const ray = new Ray();
  const probe = new Vector3();
  const v = new Vector3();
  const buffer = new Vector2();
  // The sharpest heights loaded (a tile's own grid), else the coarse terrain: pins and picking sit on what's drawn.
  const heightAt = (x: number, z: number) => (tiles.heightAt(x, z) ?? groundAt(x, z)) * relief.uRelief.value;
  // The live scene over a city while its loading screen is up (cityshow.ts).
  const show = createCityShow(scene, heightAt);

  await tiles.preload(2, (done, total) => progress(done / total));

  // After `rest`, or a graphics driver that restarted: three.js uploads everything again as it draws.
  canvas.addEventListener('webglcontextrestored', () => onUpdate());
  let resting = false;

  const view: TerrainView = {
    kind: '3d',
    camera,
    groundAt,
    set onUpdate(fn: () => void) {
      onUpdate = fn;
    },
    distance: () => camera.position.distanceTo(target),
    toScreen(x, z, out, lift = 0) {
      v.set(x, heightAt(x, z) + lift * relief.uRelief.value, z).project(camera);
      out.x = ((v.x + 1) / 2) * width;
      out.y = ((1 - v.y) / 2) * height;
      return v.z < 1 && Math.abs(v.x) < 1.15 && Math.abs(v.y) < 1.15;
    },
    pick(px, py) {
      // March along the view ray until it dips under the terrain, then refine.
      ray.origin.copy(camera.position);
      ray.direction.set((px / width) * 2 - 1, 1 - (py / height) * 2, 0.5).unproject(camera).sub(ray.origin).normalize();
      if (ray.direction.y >= 0) return -1;
      let t = Math.max(0, (ray.origin.y - 9 * EXAG) / -ray.direction.y);
      let prev = t;
      for (let i = 0; i < 600; i++) {
        ray.at(t, probe);
        if (probe.y <= heightAt(probe.x, probe.z)) {
          for (let k = 0; k < 8; k++) {
            const mid = (prev + t) / 2;
            ray.at(mid, probe);
            if (probe.y <= heightAt(probe.x, probe.z)) t = mid;
            else prev = mid;
          }
          ray.at(t, probe);
          return provinceAt(probe.x, probe.z);
        }
        prev = t;
        t += Math.max(0.05, t * 0.004);
        if (probe.y < -15) break;
      }
      return -1;
    },
    draw(hover, dt) {
      let busy = false;
      if (flight) {
        flight.t += dt;
        const k = ease(Math.min(1, flight.t / flight.dur));
        const [a, b] = [flight.from[1], flight.to[1]];
        const radius = Math.exp(Math.log(a.radius) + (Math.log(b.radius) - Math.log(a.radius)) * k);
        // Move the look-at point in step with the zoom: flying in, it settles on the city early and the city
        // stays in view; flying out, it leaves the city only once the camera is high.
        const f = Math.abs(b.radius - a.radius) > 1e-6 ? (radius - a.radius) / (b.radius - a.radius) : k;
        target.lerpVectors(flight.from[0], flight.to[0], f);
        relief.uRelief.value = flight.relief[0] + (flight.relief[1] - flight.relief[0]) * k;
        camera.fov = flight.fov[0] + (flight.fov[1] - flight.fov[0]) * k;
        placeAt(target, radius, a.phi + (b.phi - a.phi) * k, a.theta + (b.theta - a.theta) * k);
        if (k >= 1) {
          const done = flight.done;
          flight = null;
          controls.enabled = place === 'home';
          done();
        }
        busy = true;
      } else if (controls.enabled) {
        busy = controls.update(dt) || busy;
        clampView();
      }
      const distance = camera.position.distanceTo(target);
      camera.near = Math.max(0.05, distance / 2000);
      camera.far = Math.max(3000, distance * 6);
      camera.updateProjectionMatrix();

      let focus = 0;
      for (let i = 0; i < provinces.length; i++) {
        mapUniforms.uHover.value[i + 1] = hover[i];
        focus = Math.max(focus, hover[i]);
      }
      mapUniforms.uFocus.value = focus;
      mapUniforms.uLine.value = Math.min(2.2, Math.max(0.6, distance * 0.0021));
      const wide = smoothstep(30, 600, distance);
      const fog: [number, number] = [distance * (1.7 - 0.55 * wide), distance * (4.2 - 1.8 * wide)];
      mapUniforms.uFogNear.value = fog[0];
      mapUniforms.uFogFar.value = fog[1];
      setHaze(river, fog[0], fog[1]);
      // Rivers keep a steady width on screen.
      river.uniforms.uWidth.value = Math.min(3, Math.max(0.006, distance * 0.0016));
      river.uniforms.uLift.value = distance * 0.0016;
      busy = show.update(dt) || busy;

      land.children = tiles.select(camera, renderer.getDrawingBufferSize(buffer).y, relief.uRelief.value);
      renderer.render(scene, camera);
      return busy;
    },
    startShow(id: string, places: Place[], at: { x: number; z: number }) {
      show.start(id, places, at);
      onUpdate();
    },
    showFocus(out) {
      const f = show.focus();
      if (!f) return null;
      v.copy(f.at).project(camera);
      out.x = ((v.x + 1) / 2) * width;
      out.y = ((1 - v.y) / 2) * height;
      return { index: f.index, reveal: f.reveal, ahead: v.z < 1 };
    },
    get showing() {
      return show.showing;
    },
    flyTo(to: Flight, instant) {
      place = to.kind ?? (to.distance < 50 ? 'city' : 'area');
      if (place !== 'city') show.stop();
      atCity = place === 'city';
      const shape: [number, number] = atCity ? [CITY_RELIEF, CITY_FOV] : [1, HOME_FOV];
      const dest = new Vector3(to.x, groundAt(to.x, to.z) * shape[0], to.z);
      const sph = new Spherical(to.distance, to.polar, to.azimuth ?? 0);
      setQuality();
      if (instant) {
        relief.uRelief.value = shape[0];
        camera.fov = shape[1];
        target.copy(dest);
        placeAt(target, sph.radius, sph.phi, sph.theta);
        controls.enabled = place === 'home';
        return Promise.resolve();
      }
      controls.enabled = false;
      // Ask for the destination's tiles now, so the land sharpens as the camera comes down onto it.
      const ahead = camera.clone();
      ahead.fov = shape[1];
      ahead.updateProjectionMatrix();
      spherical.set(sph.radius, sph.phi, sph.theta);
      ahead.position.copy(dest).add(offset.setFromSpherical(spherical));
      ahead.lookAt(dest);
      ahead.updateMatrixWorld();
      tiles.select(ahead, renderer.getDrawingBufferSize(buffer).y, shape[0], 'request');
      return new Promise((done) => {
        const from = currentSpherical();
        const span = Math.abs(Math.log(from.radius / sph.radius));
        flight = { t: 0, dur: 2.2 + Math.min(1.8, span * 0.42), from: [target.clone(), from], to: [dest, sph], relief: [relief.uRelief.value, shape[0]], fov: [camera.fov, shape[1]], done };
      });
    },
    home(instant) {
      return view.flyTo({ x: home.target.x, z: home.target.z, distance: home.distance, polar: homePolar(), kind: 'home' }, instant);
    },
    frameArea(x0, z0, x1, z1, instant) {
      return view.flyTo(areaFlight(x0, z0, x1, z1), instant);
    },
    async prefetch(flights) {
      // For each view the page can fly to, list the tiles it would show, then fetch them in quiet moments.
      const px = renderer.getDrawingBufferSize(buffer).y;
      for (const to of flights) {
        const f = 'area' in to ? areaFlight(...to.area) : to;
        const city = f.kind === 'city' || f.distance < 50;
        const ahead = camera.clone();
        ahead.fov = city ? CITY_FOV : HOME_FOV;
        ahead.updateProjectionMatrix();
        const at = new Vector3(f.x, groundAt(f.x, f.z) * (city ? CITY_RELIEF : 1), f.z);
        spherical.set(f.distance, f.polar, f.azimuth ?? 0);
        ahead.position.copy(at).add(new Vector3().setFromSpherical(spherical));
        ahead.lookAt(at);
        ahead.updateMatrixWorld();
        tiles.select(ahead, px, city ? CITY_RELIEF : 1, 'prefetch');
      }
      await tiles.prefetch();
    },
    async loadCity(id) {
      if (cities.has(id)) return;
      let pending = loading.get(id);
      if (!pending) {
        const asset = manifest.cities[id];
        if (!asset) throw new Error(`No terrain for city ${id}`);
        pending = buildCity(asset, ASSETS).then((layers) => {
          cities.set(id, layers);
          tiles.invalidate(...layers.grid.bounds); // the land there now follows the city's sharper terrain
          onUpdate();
        });
        pending.catch(() => loading.delete(id));
        loading.set(id, pending);
      }
      return pending;
    },
    resize(w, h, free) {
      width = Math.max(1, w);
      height = Math.max(1, h);
      if (free) insets = free;
      setQuality();
      camera.aspect = width / height;
      camera.updateProjectionMatrix();
      fitHome();
      if (place === 'home' && !flight) void view.home(true); // the country view reframes with the window
    },
    rest() {
      if (resting) return;
      resting = true;
      show.stop();
      land.children = [];
      tiles.release();
      renderer.forceContextLoss(); // frees every buffer and texture at once, and the canvas's own
    },
    wake() {
      if (!resting) return;
      resting = false;
      renderer.forceContextRestore();
    },
    stats() {
      return { calls: renderer.info.render.calls, triangles: renderer.info.render.triangles };
    },
  };
  return view;
}
