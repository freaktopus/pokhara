import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync, rmSync, statSync } from 'node:fs';
import { defineConfig } from 'vitest/config';

const ENGINE = 'public/engine/saptara_bg.wasm';
const PIECE = 1 << 20; // about 250 kB compressed

// The engine is shipped in pieces, each named by the whole engine's content, so a connection that breaks costs one
// piece and never the lot, and a page can't be given another build's engine from a cache (src/core/load.ts).
export default defineConfig(({ command }) => {
  const wasm = command === 'build' && existsSync(ENGINE) ? readFileSync(ENGINE) : new Uint8Array(0);
  const name = createHash('sha256').update(wasm).digest('hex').slice(0, 12);
  const pieces = Array.from({ length: Math.ceil(wasm.length / PIECE) }, (_, k) => ({ file: `engine/${name}-${k}.wasm`, bytes: wasm.subarray(k * PIECE, (k + 1) * PIECE) }));
  let dist = '';
  return {
    // Relative asset paths so the build can be hosted from any folder or CDN.
    base: './',
    // three.js alone is ~600 kB minified; the real download budget is checked by pipeline/budgets/landing-size.mjs.
    build: { target: 'es2022', chunkSizeWarningLimit: 900 },
    define: {
      __ENGINE__: JSON.stringify(pieces.map((p) => p.file)),
      // Bytes in each file a game waits for, so its loading bar shows what has really arrived.
      __BYTES__: JSON.stringify({
        ...Object.fromEntries(pieces.map((p) => [p.file, p.bytes.length])),
        ...Object.fromEntries(readdirSync('public/landing').filter((f) => /-(osm\.json|height\.png|cover\.webp)$/.test(f)).map((f) => [`landing/${f}`, statSync(`public/landing/${f}`).size])),
        ...Object.fromEntries(['people/people.bin', 'people/people.webp', 'people/relief.webp', 'people/faces.webp'].map((f) => [f, statSync(`public/${f}`).size])),
        ...Object.fromEntries(readdirSync('public/textures').map((f) => [`textures/${f}`, statSync(`public/textures/${f}`).size])),
      }),
    },
    plugins: [
      {
        name: 'engine-pieces',
        apply: 'build',
        configResolved: (c) => void (dist = c.build.outDir),
        generateBundle() {
          for (const p of pieces) this.emitFile({ type: 'asset', fileName: p.file, source: p.bytes });
        },
        closeBundle: () => void (pieces.length && rmSync(`${dist}/engine/saptara_bg.wasm`, { force: true })),
      },
    ],
    test: { include: ['tests/unit/**/*.test.ts'] },
  };
});
