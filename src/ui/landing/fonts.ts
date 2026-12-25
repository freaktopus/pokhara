// The display face (docs/design/seven-stars.md): place names, numerals and Play, large only. Every sentence stays in
// the reader's own system face.
import url from '../fonts/yatra-one.woff2?url';

/** Fetches Yatra One before it is first shown, so the name it's for doesn't change shape in front of anyone. */
export async function fetchFont(): Promise<void> {
  const face = new FontFace('Yatra One', `url(${url})`, { display: 'swap' });
  document.fonts.add(face);
  await face.load().catch(() => {}); // the system face stands in
}
