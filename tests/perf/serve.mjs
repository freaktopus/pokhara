// Serves a built page the way the public host does (gzip for text and WASM, partial downloads, ETags), and badly on
// request, for tests of slow and broken connections: serve('dist', { rate: 50_000, latency: 400, cut: (path, n) => … }).
import { createHash } from 'node:crypto';
import { readFileSync, statSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, join, normalize } from 'node:path';
import { gzipSync } from 'node:zlib';

const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.wasm': 'application/wasm', '.svg': 'image/svg+xml', '.png': 'image/png', '.webp': 'image/webp', '.jpg': 'image/jpeg', '.ogg': 'audio/ogg', '.mp3': 'audio/mpeg', '.m4a': 'audio/mp4', '.woff2': 'font/woff2', '.woff': 'font/woff' };
const PACKED = new Set(['.html', '.js', '.css', '.json', '.wasm', '.svg']);

/**
 * `rate`: bytes a second for the whole connection, `latency`: ms before each answer. `cut(path, n)` returns after how
 * many bytes to break off the `n`th download of a file (0-based), or undefined to let it through.
 */
export async function serve(dir, { port = 0, rate = Infinity, latency = 0, cut } = {}) {
  const files = new Map(), asked = new Map();
  const options = { rate, latency, cut };
  const read = (path) => {
    let f = files.get(path);
    if (!f) {
      const body = readFileSync(path), ext = extname(path);
      files.set(path, (f = { body, gz: PACKED.has(ext) ? gzipSync(body, { level: 6 }) : null, type: TYPES[ext] ?? 'application/octet-stream', tag: createHash('sha1').update(body).digest('hex').slice(0, 16) }));
    }
    return f;
  };
  let free = 0; // when the (slow) line is free again
  const log = [];
  const server = createServer(async (req, res) => {
    const path = decodeURIComponent(new URL(req.url, 'http://x').pathname);
    let file = join(dir, normalize(path));
    let f;
    try {
      if (statSync(file).isDirectory()) file = join(file, 'index.html');
      f = read(file);
    } catch {
      res.writeHead(404).end();
      return;
    }
    if (options.latency) await new Promise((r) => setTimeout(r, options.latency));
    const range = /^bytes=(\d+)-(\d*)$/.exec(req.headers.range ?? '');
    const zip = !range && f.gz && /gzip/.test(req.headers['accept-encoding'] ?? '');
    const head = { 'content-type': f.type, etag: `${zip ? 'W/' : ''}"${f.tag}"`, 'cache-control': 'max-age=600', 'accept-ranges': 'bytes', vary: 'accept-encoding' };
    if (req.headers['if-none-match']?.includes(f.tag)) {
      res.writeHead(304, head).end();
      return;
    }
    let body = zip ? f.gz : f.body;
    if (range) {
      const from = Number(range[1]), to = range[2] ? Number(range[2]) : body.length - 1;
      head['content-range'] = `bytes ${from}-${to}/${body.length}`;
      body = body.subarray(from, to + 1);
    } else if (zip) head['content-encoding'] = 'gzip';
    const n = asked.get(path) ?? 0;
    asked.set(path, n + 1);
    const stop = options.cut?.(path, n);
    res.writeHead(range ? 206 : 200, { ...head, 'content-length': body.length });
    const entry = { path, bytes: 0 };
    log.push(entry);
    // In pieces when the line is slow or about to break; whole otherwise.
    const piece = Number.isFinite(options.rate) || stop !== undefined ? 8192 : body.length || 1;
    for (let at = 0; at < body.length && !res.destroyed; at += piece) {
      if (stop !== undefined && at >= stop) {
        res.destroy();
        return;
      }
      const chunk = body.subarray(at, at + piece);
      if (Number.isFinite(options.rate)) {
        const now = performance.now();
        free = Math.max(free, now) + (1000 * chunk.length) / options.rate;
        if (free > now + 1) await new Promise((r) => setTimeout(r, free - now));
      }
      entry.bytes += chunk.length;
      if (!res.write(chunk) && !res.destroyed) await new Promise((r) => (res.once('drain', r), res.once('close', r)));
    }
    res.end();
  });
  await new Promise((r) => server.listen(port, '127.0.0.1', r));
  return { url: `http://localhost:${server.address().port}/`, port: server.address().port, options, log, close: () => (server.closeAllConnections(), new Promise((r) => server.close(r))) };
}

if (import.meta.main) {
  const [dir = 'dist', port = '4180'] = process.argv.slice(2);
  console.log((await serve(dir, { port: Number(port) })).url);
}
