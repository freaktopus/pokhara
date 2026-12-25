// Checks that every station in content/radio.json still streams: an MP3 stream must send audio frames, an HLS
// playlist must lead to a segment that downloads. Run: node pipeline/radio/check-streams.mjs (exit 1 if one fails).
import { readFile } from 'node:fs/promises';

const { stations } = JSON.parse(await readFile(new URL('../../content/radio.json', import.meta.url), 'utf8'));
const headers = { 'user-agent': 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Safari/537.36' };

/** The first `max` bytes of a URL (a live stream never ends), its final URL and content type. */
async function head(url, max = 32768) {
  const res = await fetch(url, { headers, signal: AbortSignal.timeout(10000) });
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  const reader = res.body.getReader();
  const parts = [];
  let size = 0;
  while (size < max) {
    const { done, value } = await reader.read();
    if (done) break;
    parts.push(value);
    size += value.length;
  }
  await reader.cancel();
  return { bytes: Buffer.concat(parts), url: res.url, type: res.headers.get('content-type') ?? '' };
}

/** MPEG audio frame headers (11 sync bits) in a row: real audio, not an error page. */
function mpegFrames(b) {
  let n = 0;
  for (let i = 0; i + 1 < b.length; i++) if (b[i] === 0xff && (b[i + 1] & 0xe0) === 0xe0) n++;
  return n;
}

/** Follows an HLS playlist down to its first media segment. */
async function hls(url, depth = 0) {
  const { bytes, url: at } = await head(url, 65536);
  const text = bytes.toString('utf8');
  if (!text.startsWith('#EXTM3U')) throw new Error('not an HLS playlist');
  const next = text.split('\n').map((l) => l.trim()).find((l) => l && !l.startsWith('#'));
  if (!next) throw new Error('empty playlist');
  const ref = new URL(next, at).href;
  if (text.includes('#EXT-X-STREAM-INF') && depth < 2) return hls(ref, depth + 1);
  const seg = await head(ref, 4096);
  return `segment ${seg.bytes.length} B (${seg.type || 'no type'})`;
}

let failed = 0;
for (const s of stations) {
  try {
    let what;
    if (s.stream.includes('.m3u8')) what = `HLS, ${await hls(s.stream)}`;
    else {
      const { bytes, type } = await head(s.stream);
      if (!type.startsWith('audio/')) throw new Error(`content type ${type || 'missing'}`);
      if (mpegFrames(bytes) < 4) throw new Error('no audio frames');
      what = `${type}, ${bytes.length} B`;
    }
    console.log(`ok    ${s.id}: ${what}`);
  } catch (err) {
    failed++;
    console.log(`FAIL  ${s.id}: ${err instanceof Error ? err.message : err}`);
  }
}
process.exit(failed ? 1 : 0);
