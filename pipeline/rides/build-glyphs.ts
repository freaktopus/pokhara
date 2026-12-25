// The Devanagari on Saptara's number plates and taxi signs, as a small grey sheet the engine paints plates with
// (engine/rides/src/paint.rs): node pipeline/rides/build-glyphs.ts
// Sixteen 32 × 40 glyphs in a row (the digits, then the letters plates use: ग Gandaki, प private two-wheeler,
// च private car, ज taxi, ख bus, क lorry), and under them the two words on a taxi's roof. Needs the Noto Sans
// Devanagari font (OFL 1.1) installed. The plates themselves are invented: their lot, ९९, was never issued.
import { writeFileSync } from 'node:fs';
import sharp from 'sharp';

const GLYPHS = [...'०१२३४५६७८९गपचजखक'];
const [W, H] = [32, 40];
const text = (s: string, x: number, y: number, size: number, width: number, font = 'Noto Sans Devanagari') =>
  `<text x="${x}" y="${y}" font-family="${font}" font-weight="700" font-size="${size}" text-anchor="middle" fill="#fff" ${width ? `textLength="${width}" lengthAdjust="spacingAndGlyphs"` : ''}>${s}</text>`;
const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${GLYPHS.length * W}" height="${H * 2}"><rect width="100%" height="100%" fill="#000"/>
${GLYPHS.map((g, i) => text(g, (i + 0.5) * W, 33, 37, 0)).join('\n')}
${text('TAXI', 128, H + 33, 38, 0, 'Barlow Condensed, Noto Sans')}
${text('ट्याक्सी', 384, H + 31, 32, 0)}</svg>`;
const { data, info } = await sharp(Buffer.from(svg)).greyscale().raw().toBuffer({ resolveWithObject: true });
if (info.channels !== 1) throw new Error(`expected one channel, got ${info.channels}`);
writeFileSync(new URL('../../engine/rides/src/glyphs.bin', import.meta.url), data);
if (process.argv[2]) await sharp(data, { raw: { width: info.width, height: info.height, channels: 1 } }).png().toFile(process.argv[2]);
console.log(`${info.width} × ${info.height}, ${data.length} bytes`);
