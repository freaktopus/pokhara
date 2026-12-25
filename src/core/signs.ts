// Shop signs for the game's streets (spec realistic-lakeside): flex boards with invented business names in
// English and Nepali, painted with the system's fonts into one atlas the engine maps onto signboards
// (engine/game/src/city.rs, `SIGN_COLS` × `SIGN_ROWS`, the last `HOTEL_SIGNS` boards naming hotels). No real brands
// (AGENTS.md rule 12): every name here is made up.

/** The atlas layout the engine reads: columns, rows, and how many boards at the end name hotels. */
export const ATLAS = { cols: 2, rows: 16, hotels: 8 };
const W = 512;
const H = 128;

export interface Board {
  en: string;
  ne?: string;
  /** A second line: what they sell. */
  line?: string;
  bg: string;
  fg: string;
}

const SHOPS: Board[] = [
  { en: 'Phewa Breeze Café', line: 'Coffee · Bakery · Free Wi-Fi', bg: '#5a3a22', fg: '#f6e7c8' },
  { en: 'Himali Grocery', ne: 'हिमाली किराना पसल', bg: '#c8161d', fg: '#ffffff' },
  { en: 'Taal Kinar Momo Ghar', ne: 'ताल किनार मःम घर', line: 'Momo · Thukpa · Chowmein', bg: '#f4c20d', fg: '#b3121b' },
  { en: 'Ridge & River Trek Gear', line: 'Jackets · Boots · Sleeping Bags · Rent & Sale', bg: '#123f8c', fg: '#ffffff' },
  { en: 'Dhungedhara Money Exchange', ne: 'ढुङ्गेधारा मनी एक्सचेन्ज', bg: '#0e6b3a', fg: '#ffe066' },
  { en: 'Nilo Aakash Travels', ne: 'नीलो आकाश ट्राभल्स', line: 'Bus · Flight · Trekking Permits', bg: '#ffffff', fg: '#1446a0' },
  { en: 'Kaski Pashmina House', line: 'Pashmina · Singing Bowls · Thangka', bg: '#6d0f1d', fg: '#f2d27a' },
  { en: 'Bhanchha Ghar Restaurant', ne: 'भान्छा घर', line: 'Nepali · Continental · Indian', bg: '#e8661c', fg: '#ffffff' },
  { en: 'Saptara Thakali Kitchen', ne: 'सप्तारा थकाली भान्छा', bg: '#1d1d1d', fg: '#f4c20d' },
  { en: 'Shree Laligurans Hardware', ne: 'श्री लालीगुराँस हार्डवेयर', bg: '#1b5fbf', fg: '#ffffff' },
  { en: 'Seti Gandaki Pharmacy', ne: 'सेती गण्डकी फार्मेसी', line: 'Medicines · Surgical', bg: '#0f8a4a', fg: '#ffffff' },
  { en: 'Juju Dhau Sweets', ne: 'जुजु धौ मिठाई पसल', bg: '#fff3d6', fg: '#a3141b' },
  { en: 'Lekali Bakery Café', line: 'Cinnamon Rolls · Apple Pie', bg: '#f0e2c4', fg: '#5a2d12' },
  { en: 'Tal Paani Boating', line: 'Boats for Hire · Hourly', bg: '#0a7fb8', fg: '#ffffff' },
  { en: 'Sky Ridge Paragliding', line: 'Tandem Flights from Sarangkot', bg: '#ffd400', fg: '#0b3d91' },
  { en: 'Gurung Cyber & Photocopy', ne: 'गुरुङ साइबर', bg: '#d6dde4', fg: '#1d3b6a' },
  { en: 'Mustang Apple Juice Corner', line: 'Fresh Juice · Lassi · Smoothies', bg: '#8cc63f', fg: '#1b3b12' },
  { en: 'Fewa Fresh Mart', ne: 'फेवा फ्रेस मार्ट', bg: '#e21f26', fg: '#ffe600' },
  { en: 'Rhododendron Book Shop', line: 'New & Used Books · Maps', bg: '#7a1f3d', fg: '#ffffff' },
  { en: 'Dhaka Topi Tailors', ne: 'ढाका टोपी टेलर्स', bg: '#ffffff', fg: '#c8161d' },
  { en: 'Pokhreli Sekuwa Corner', ne: 'पोखरेली सेकुवा कर्नर', bg: '#3b1d0f', fg: '#ff9f1c' },
  { en: 'Aama Ko Khaja Ghar', ne: 'आमाको खाजा घर', bg: '#f7941d', fg: '#3b1d0f' },
  { en: 'Himal Rafting & Kayak', line: 'Seti · Kali Gandaki · Trishuli', bg: '#00539b', fg: '#ffd400' },
  { en: 'Lakeside Laundry', line: 'Wash · Dry Clean · Same Day', bg: '#e9f4fb', fg: '#0a5c99' },
];

export const HOTELS: Board[] = [
  { en: 'Hotel Fewa Dhunga', ne: 'होटल फेवा ढुङ्गा', bg: '#0b3d91', fg: '#ffffff' },
  { en: 'Hotel Himali Sagun', ne: 'होटल हिमाली सगुन', bg: '#ffffff', fg: '#8a1020' },
  { en: 'Kaskikot View Guest House', bg: '#1f6b3a', fg: '#ffffff' },
  { en: 'Hotel Silver Paani', bg: '#2b2b2b', fg: '#e8e8e8' },
  { en: 'Lekh Lodge', ne: 'लेख लज', bg: '#c8161d', fg: '#ffffff' },
  { en: 'Hotel Talbari', ne: 'होटल तालबारी', bg: '#f4c20d', fg: '#1d1d1d' },
  { en: 'Hotel Simal Chhaya', bg: '#ffffff', fg: '#0b3d91' },
  { en: 'Mountain Lap Guest House', bg: '#7a1f3d', fg: '#fce9b6' },
];

/** Every board in atlas order, row by row: shops first, hotels last. */
export const BOARDS = [...SHOPS, ...HOTELS];

export const LATIN = '"Arial Black", "Helvetica Neue", Arial, "Liberation Sans", sans-serif';
export const DEVANAGARI = '"Noto Sans Devanagari", "Nirmala UI", "Kohinoor Devanagari", "Devanagari Sangam MN", Mangal, sans-serif';

/** Draws `text` centred at `y`, as big as `size` px but shrunk to fit `width`. */
export function fit(g: CanvasRenderingContext2D, text: string, x: number, y: number, width: number, size: number, family: string, weight = 'bold'): void {
  g.font = `${weight} ${size}px ${family}`;
  const w = g.measureText(text).width;
  if (w > width) g.font = `${weight} ${Math.floor((size * width) / w)}px ${family}`;
  g.fillText(text, x, y);
}

function board(g: CanvasRenderingContext2D, b: Board, hotel: boolean): void {
  // Printed flex: a flat colour with a faint sheen, a thin frame, the name, and a line of what they sell.
  g.fillStyle = b.bg;
  g.fillRect(0, 0, W, H);
  const sheen = g.createLinearGradient(0, 0, 0, H);
  sheen.addColorStop(0, 'rgba(255,255,255,0.12)');
  sheen.addColorStop(1, 'rgba(0,0,0,0.12)');
  g.fillStyle = sheen;
  g.fillRect(0, 0, W, H);
  g.strokeStyle = b.fg;
  g.globalAlpha = 0.6;
  g.lineWidth = 3;
  g.strokeRect(7, 7, W - 14, H - 14);
  g.globalAlpha = 1;
  g.fillStyle = b.fg;
  g.textAlign = 'center';
  g.textBaseline = 'middle';
  const second = b.ne ?? b.line;
  if (!second) {
    fit(g, hotel ? b.en.toUpperCase() : b.en, W / 2, H / 2 + 2, W - 40, 62, LATIN);
  } else if (b.ne) {
    fit(g, b.ne, W / 2, 46, W - 40, 50, DEVANAGARI);
    fit(g, hotel ? b.en.toUpperCase() : b.en, W / 2, 98, W - 60, 28, LATIN);
  } else {
    fit(g, b.en, W / 2, 50, W - 40, 50, LATIN);
    g.fillRect(40, 80, W - 80, 2);
    fit(g, second, W / 2, 102, W - 60, 22, LATIN, '600');
  }
}

/** The atlas as RGBA bytes, rows from the top, or null where a canvas can't be had. */
export function paintSigns(): { rgba: Uint8Array; width: number; height: number } | null {
  const canvas = document.createElement('canvas');
  canvas.width = ATLAS.cols * W;
  canvas.height = ATLAS.rows * H;
  const g = canvas.getContext('2d', { willReadFrequently: true });
  if (!g) return null;
  BOARDS.forEach((b, k) => {
    g.save();
    g.translate((k % ATLAS.cols) * W, Math.floor(k / ATLAS.cols) * H);
    board(g, b, k >= SHOPS.length);
    g.restore();
  });
  const data = g.getImageData(0, 0, canvas.width, canvas.height).data;
  return { rgba: new Uint8Array(data.buffer, data.byteOffset, data.byteLength), width: canvas.width, height: canvas.height };
}
