import { Color, ShaderMaterial, Vector3, Vector4, type Texture } from 'three';

/** The map's look: Nepal as a relief model at dusk. The last sun lies along its ridges; all round it is in shade. */

/** Vertical exaggeration, everywhere: hills read as hills from far away, and it stays one number. */
export const EXAG = 2.5;

/** The last sun, low in the west-south-west: long light across the hills brings out the relief. */
export const SUN = new Vector3(-0.8, 0.36, 0.44).normalize();

/** What distance fades into: the plum of the dusk behind the map (landing.css, .stage). */
export const HAZE = new Color(0x1b1426);

/** Shared GLSL: hashing, value noise and distance haze. */
export const GLSL_COMMON = /* glsl */ `
  uniform vec3 uHaze;
  uniform float uFogNear;
  uniform float uFogFar;
  float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
  float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p), u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + 1.0), u.x), u.y);
  }
  vec3 haze(vec3 col, vec3 world) {
    return mix(col, uHaze, smoothstep(uFogNear, uFogFar, distance(cameraPosition, world)) * 0.6);
  }`;

/**
 * Relief: a factor on every height. The country view shows Nepal at full exaggeration (EXAG); over a city it eases
 * down so a near, low view can hold both the city and the Himalaya behind it. Shared by all the map's materials.
 */
export const relief = { uRelief: { value: 1 } };

/**
 * The map's land: satellite imagery (ESA WorldCover 2021 Sentinel-2 composite) over the terrain, taken as what the
 * land is made of and lit afresh: warm where the low sun lies along it, violet in the shade, with the baked shadows of
 * the mountains. Outside Nepal only the sky lights the land. The province mask (r: id × 32, g: distance to a border,
 * b: inside Nepal) draws the borders and turns up the light on the province in hand.
 * All patches share `mapUniforms`; each has its own tile texture and the part of it (uUvRect) it shows.
 */
export const mapUniforms = {
  ...relief,
  uMask: { value: null as Texture | null },
  uMaskSize: { value: [1, 1] },
  uMaskBounds: { value: new Vector4() }, // x0, z0, x1, z1 of the mask in km
  uHover: { value: new Float32Array(8) },
  uFocus: { value: 0 },
  uLine: { value: 2 },
  uRegion: { value: new Vector4(0, 0, 1, 1) }, // centre x, z and half-size (km) of the imagery's square
  uHaze: { value: HAZE },
  uFogNear: { value: 500 },
  uFogFar: { value: 3000 },
};

export function imageryMaterial(map: Texture, uvRect: Vector4) {
  return new ShaderMaterial({
    vertexShader: /* glsl */ `
      uniform float uRelief;
      uniform vec4 uUvRect;
      attribute float aShadow;
      varying vec2 vUv;
      varying vec3 vWorld;
      varying vec3 vNormal;
      varying float vShadow;
      void main() {
        vUv = uUvRect.xy + uv * uUvRect.zw;
        vWorld = position;
        vNormal = normal;
        vShadow = aShadow;
        gl_Position = projectionMatrix * viewMatrix * vec4(position.x, position.y * uRelief, position.z, 1.0);
      }`,
    fragmentShader: /* glsl */ `
      ${GLSL_COMMON}
      uniform sampler2D uMap;
      uniform vec4 uUvRect;
      uniform sampler2D uMask;
      uniform vec2 uMaskSize;
      uniform vec4 uMaskBounds;
      uniform float uHover[8];
      uniform float uFocus;
      uniform float uLine;
      uniform vec4 uRegion;
      varying vec2 vUv;
      varying vec3 vWorld;
      varying vec3 vNormal;
      varying float vShadow;
      void main() {
        // A light unsharp mask: Sentinel-2's 10 m pixels are soft, and this brings out ridges and field edges.
        vec2 px = uUvRect.zw / 512.0;
        vec3 col = texture2D(uMap, vUv).rgb;
        vec3 blur = (texture2D(uMap, vUv + vec2(px.x, 0.0)).rgb + texture2D(uMap, vUv - vec2(px.x, 0.0)).rgb
          + texture2D(uMap, vUv + vec2(0.0, px.y)).rgb + texture2D(uMap, vUv - vec2(0.0, px.y)).rgb) * 0.25;
        col = clamp(col + (col - blur) * 0.7, 0.0, 1.0);
        float grey = dot(col, vec3(0.3, 0.59, 0.11));
        float snow = smoothstep(0.30, 0.62, grey);
        vec2 mu = (vWorld.xz - uMaskBounds.xy) / (uMaskBounds.zw - uMaskBounds.xy);
        bool onMask = all(greaterThanEqual(mu, vec2(0.0))) && all(lessThanEqual(mu, vec2(1.0)));
        vec3 m = onMask ? texture2D(uMask, mu).rgb : vec3(0.0);
        float inside = smoothstep(0.42, 0.58, m.b);
        int id = onMask ? int(texelFetch(uMask, ivec2(mu * uMaskSize), 0).r * 255.0 / 32.0 + 0.5) : 0;
        float hand = uHover[id] * inside; // the province pointed at or chosen

        vec3 n = normalize(vNormal);
        float ndl = dot(n, normalize(vec3(${SUN.x.toFixed(3)}, ${SUN.y.toFixed(3)}, ${SUN.z.toFixed(3)})));
        float sun = smoothstep(0.10, 0.92, ndl) * mix(0.10, 1.0, vShadow);
        // What the land is made of, its own noon light taken down: snow stays snow, forest stays dark.
        vec3 land = mix(mix(vec3(grey), col, 0.5) * vec3(1.10, 0.98, 0.90), vec3(0.94, 0.92, 0.95) * (0.62 + 0.5 * grey), snow);
        vec3 shade = land * mix(vec3(0.19, 0.165, 0.29), vec3(0.30, 0.27, 0.44), snow) * (0.62 + 0.38 * n.y);
        vec3 last = land * mix(vec3(1.75, 1.02, 0.74), vec3(1.42, 0.72, 0.55), snow) * sun;
        float height = clamp(vWorld.y / 18.0, 0.0, 1.0); // the valleys lose the sun first
        vec3 nepal = shade * (1.3 + 0.5 * hand) + last * (1.05 + 0.6 * height) * (1.0 + 0.5 * hand);
        nepal /= 1.0 + 0.55 * nepal; // snow keeps its shape in the light
        vec3 around = vec3(0.0070, 0.0056, 0.0100) + shade * 0.12; // nearly the ground colour: this map is of Nepal
        // Nepal lies like a model on a table: a soft shadow round its edge.
        if (onMask && inside < 0.99) {
          vec2 r = 9.0 / (uMaskBounds.zw - uMaskBounds.xy);
          float near = 0.0;
          for (int k = 0; k < 8; k++) {
            float a = float(k) * 0.785398;
            near += texture2D(uMask, mu + vec2(cos(a), sin(a)) * r).b + texture2D(uMask, mu + vec2(cos(a), sin(a)) * r * 0.45).b;
          }
          around *= 1.0 - 0.055 * near;
        }
        col = mix(around, nepal * (1.0 - 0.22 * uFocus * (1.0 - hand)), inside);
        float dist = m.g * 255.0 / 32.0; // mask pixels to the nearest border
        float line = (1.0 - smoothstep(uLine * 0.32, uLine * 0.75, dist)) * (onMask ? 1.0 : 0.0);
        col = mix(col, vec3(0.90, 0.80, 0.76), line * (0.34 + 0.4 * hand));
        // Distance, and the imagery's own outer edge, go into the dusk.
        vec2 away = abs(vWorld.xz - uRegion.xy) / uRegion.zw;
        float fade = max(0.55 * smoothstep(uFogNear, uFogFar, distance(cameraPosition, vWorld)), smoothstep(0.70, 0.98, max(away.x, away.y)));
        gl_FragColor = vec4(mix(col, uHaze, fade), 1.0);
        #include <colorspace_fragment>
      }`,
    uniforms: { ...mapUniforms, uMap: { value: map }, uUvRect: { value: uvRect } },
  });
}

/**
 * Baked-colour geometry (walls, models, buildings, trees, clouds). `aBase` is where a piece stands and
 * `aBase.w` its size, so a whole group can grow, shrink or rise from uniforms alone.
 */
export function bakedMaterial(options: { scaled?: boolean; instanced?: boolean; transparent?: boolean } = {}) {
  const { scaled = false, instanced = false } = options;
  return new ShaderMaterial({
    vertexColors: true,
    transparent: options.transparent ?? false,
    vertexShader: /* glsl */ `
      ${scaled ? 'attribute vec4 aBase; attribute float aShow;' : ''}
      uniform float uScale;
      uniform float uRise;
      uniform float uRelief;
      varying vec3 vColor;
      varying vec3 vWorld;
      void main() {
        vColor = color;
        vec3 p = position;
        p.y *= uRelief;
        // aShow: the largest scale a piece still shows at (hidden while zoomed further out than that).
        // Relief lowers where a piece stands, not how tall it is.
        ${scaled ? 'p = vec3(aBase.x, aBase.y * uRelief, aBase.z) + vec3(position.x, position.y * uRise, position.z) * aBase.w * uScale * step(uScale, aShow);' : ''}
        ${instanced ? 'p = (instanceMatrix * vec4(position * uScale, 1.0)).xyz; p.y *= uRelief; vColor *= instanceColor;' : ''}
        vWorld = p;
        gl_Position = projectionMatrix * viewMatrix * vec4(p, 1.0);
      }`,
    fragmentShader: /* glsl */ `
      ${GLSL_COMMON}
      uniform float uOpacity;
      varying vec3 vColor;
      varying vec3 vWorld;
      void main() {
        gl_FragColor = vec4(haze(vColor, vWorld), uOpacity);
        #include <colorspace_fragment>
      }`,
    uniforms: {
      ...relief,
      uScale: { value: 1 },
      uRise: { value: 1 },
      uOpacity: { value: 1 },
      uHaze: { value: HAZE },
      uFogNear: { value: 500 },
      uFogFar: { value: 3000 },
    },
  });
}

/** Rivers and lakes: flat ribbons whose width follows the zoom, so they stay crisp from any height. */
export function ribbonMaterial() {
  return new ShaderMaterial({
    vertexColors: true,
    vertexShader: /* glsl */ `
      attribute vec3 aSide; // xz: offset to the ribbon's edge per km of width; y: width factor
      uniform float uWidth;
      uniform float uLift;
      uniform float uRelief;
      varying vec3 vColor;
      varying vec3 vWorld;
      void main() {
        vColor = color;
        vec3 p = position;
        p.xz += aSide.xz * aSide.y * uWidth;
        p.y = p.y * uRelief + uLift;
        vWorld = p;
        gl_Position = projectionMatrix * viewMatrix * vec4(p, 1.0);
      }`,
    fragmentShader: /* glsl */ `
      ${GLSL_COMMON}
      varying vec3 vColor;
      varying vec3 vWorld;
      void main() {
        // Thin lines lose their colour to haze fast, so they take only part of it.
        gl_FragColor = vec4(mix(vColor, haze(vColor, vWorld), 0.4), 1.0);
        #include <colorspace_fragment>
      }`,
    uniforms: { ...relief, uWidth: { value: 1 }, uLift: { value: 0.1 }, uHaze: { value: HAZE }, uFogNear: { value: 500 }, uFogFar: { value: 3000 } },
    polygonOffset: true,
    polygonOffsetFactor: -2,
    polygonOffsetUnits: -4,
  });
}

/** Every material above takes the same haze uniforms; set them once per frame. */
export function setHaze(material: ShaderMaterial, near: number, far: number) {
  material.uniforms.uFogNear.value = near;
  material.uniforms.uFogFar.value = far;
}
