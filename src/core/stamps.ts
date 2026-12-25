// The passport's stamps, each cut for its own place: SVG in one ink, drawn like a linocut (solid ink with white cuts,
// which the ink filter below turns into bare paper, whatever lies behind). A small set of tools does it all:
// k fills with ink, w cuts it away, l draws a line of ink, c cuts a line, en and ne set the lettering. Every
// drawing has its own outline too, which the book shows in pencil until the stamp is there.

export interface Names {
  en: string;
  ne: string;
}
interface Art {
  /** The rubber's size in stamp units (a unit is about 0.09 rem in the book). */
  size: [number, number];
  ink: Ink;
  /** The outline of the rubber: what the empty place in the book shows. */
  edge: string;
  draw(n: Names, date?: string): string;
}

export const INKS = { indigo: '#28396b', madder: '#9b2d2a', forest: '#2c5a3c', sepia: '#3a2a22', teal: '#17606a', violet: '#573a78', ochre: '#8d5a14' };
type Ink = keyof typeof INKS;

const k = (d: string) => `<path d="${d}"/>`;
const w = (d: string) => `<path d="${d}" fill="#fff"/>`;
const l = (d: string, width = 2) => `<path d="${d}" fill="none" stroke="currentColor" stroke-width="${width}" stroke-linecap="round" stroke-linejoin="round"/>`;
const c = (d: string, width = 1.6) => `<path d="${d}" fill="none" stroke="#fff" stroke-width="${width}" stroke-linecap="round" stroke-linejoin="round"/>`;
const flip = (axis: number, inner: string) => `<g transform="matrix(1 0 0 -1 0 ${2 * axis})">${inner}</g>`;
const mirror = (axis: number, inner: string) => `<g transform="matrix(-1 0 0 1 ${2 * axis} 0)">${inner}</g>`;
const at = (x: number, y: number, turn: number, inner: string, scale = 1) => `<g transform="translate(${x} ${y}) rotate(${turn}) scale(${scale})">${inner}</g>`;
/** Straight lettering, centred on `x`; `cut` sets it in paper-white on solid ink. */
const en = (x: number, y: number, size: number, s: string, cut = false, track = 0.08) =>
  `<text x="${x}" y="${y}" class="s-en" font-size="${size}" letter-spacing="${track}em"${cut ? ' fill="#fff"' : ''}>${s.toUpperCase()}</text>`;
const ne = (x: number, y: number, size: number, s: string, cut = false) => `<text x="${x}" y="${y}" class="s-ne" font-size="${size}"${cut ? ' fill="#fff"' : ''}>${s}</text>`;

const pagoda =
  l('M80 20V34', 2.4) + k('M76.500 26a3.500 3.500 0 1 0 7 0a3.500 3.500 0 1 0-7 0Z') +
  k('M80 32L104 52L110 60Q80 52 50 60L56 52Z') + k('M65 57H95V68H65Z') + c('M71 60V68M77 59V68M83 59V68M89 60V68', 1.4) +
  k('M80 60L118 82L127 92Q80 81 33 92L42 82Z') + c('M58 77L49 85M69 71L63 83M80 67V82M91 71L97 83M102 77L111 85', 1.1) +
  k('M54 88H106V114H54Z') + w('M61 114V101Q61 95 66 95T71 101V114ZM75 114V99Q75 92.500 80 92.500T85 99V114ZM89 114V101Q89 95 94 95T99 101V114Z') +
  k('M44 114H116V120H44Z');

export const STAMPS: Record<string, Art> = {
  // The two-roofed pagoda on its island, whole in the air and in pieces in the water.
  'tal-barahi': {
    size: [160, 224],
    ink: 'madder',
    edge: 'M80 4C126 4 156 50 156 112S126 220 80 220S4 174 4 112S34 4 80 4Z',
    draw: (n) =>
      pagoda +
      k('M15 121Q12 104 21 100Q19 88 29 87Q38 86 39 97Q48 101 45 121Z') + k('M145 121Q149 108 141 103Q143 90 133 88Q124 87 123 98Q114 103 117 121Z') +
      c('M27 120V103M27 109L22 105M27 112L33 107M133 120V104M133 111L138 107', 1.3) +
      k('M9 121H151Q149 126 145 127H15Q11 126 9 121Z') +
      flip(127, pagoda.replaceAll('M80 20V34', 'M80 24V34') + k('M15 121Q12 104 21 100Q19 88 29 87Q38 86 39 97Q48 101 45 121ZM145 121Q149 108 141 103Q143 90 133 88Q124 87 123 98Q114 103 117 121Z')) +
      c('M8 131Q30 128 52 131T100 131T152 130M8 138Q26 135 44 138T84 138T122 137T152 138M8 146Q34 143 58 146T112 146T152 145', 2.6) +
      c('M8 154Q30 151 50 154T96 154T150 154M12 162Q38 159 62 162T110 161T148 162M12 170Q30 167 54 170T104 170T146 169', 3.6) +
      w('M10 171H150V240H10Z') + l('M80 4C126 4 156 50 156 112S126 220 80 220S4 174 4 112S34 4 80 4Z', 3) + en(80, 187, 18, n.en, false, 0.04) + ne(80, 206, 17, n.ne),
  },
  // Water that falls into the ground: a black block, a white thread, a hole. Its other half is gupteshwor.
  'devis-falls': {
    size: [104, 216],
    ink: 'indigo',
    edge: 'M5 6L98 3L101 210L62 213L50 206L38 214L3 211Z',
    draw: (n) =>
      k('M5 6L98 3L101 210L62 213L50 206L38 214L3 211Z') +
      en(52, 24, 19, n.en.split(' ')[0], true, 0.03) + en(52, 42, 19, n.en.split(' ')[1] ?? '', true, 0.1) +
      w('M3 72L30 68Q48 66 60 74Q76 86 78 112L84 168Q70 178 52 178T24 170Q34 140 32 112Q31 94 18 90L3 92Z') +
      l('M6 79Q30 75 42 82T56 112M6 86Q26 82 36 92T44 122M52 78Q66 88 68 116L73 160M57 120L61 168M46 132Q45 150 40 168M38 116Q39 138 31 162M65 128L68 150M51 128L51 172', 2) +
      c('M82 82L96 88L88 98M88 112L97 118L91 130L98 138M12 104L22 112L14 124L23 134M9 144L18 150L11 160', 1.6) +
      // the hole it goes down, and nobody sees it again on this page
      k('M14 176Q14 164 54 166T94 178Q92 196 54 197T14 176Z') + c('M10 178Q12 198 54 201T97 180', 2.4) + c('M24 176Q30 186 54 188T84 178M36 175Q42 180 56 181T72 176', 1.8) +
      ne(52, 60, 15, n.ne, true),
  },
  // The stupa is the stamp: half a circle, two walks round it, thirteen rings on top.
  'peace-pagoda': {
    size: [216, 176],
    ink: 'sepia',
    edge: 'M108 4L116 46Q176 56 184 112H200V122H212V172H4V122H16V112H32Q40 56 100 46Z',
    draw: (n) =>
      k('M108 3L111 14H105ZM104 16H112L113 20H103ZM102.500 22H113.500L114 26H102ZM101.500 28H114.500L115 32H101ZM100.500 34H115.500L116 38H100ZM94 40H122V50H94Z') +
      k('M38 110Q38 52 108 50T178 110Z') +
      c('M50 104Q56 66 96 58M166 104Q160 66 120 58', 1.4) +
      w('M88 110V84Q88 64 108 62T128 84V110Z') + k('M92 110V86Q92 69 108 67T124 86V110Z') +
      // the Buddha in the front niche, seated
      w('M108 73a6 6.500 0 1 1-.1 0ZM98 107Q92 107 93 102Q95 98 100 98Q98 88 108 87T116 98Q121 98 123 102Q124 107 118 107Z') + l('M101 101Q108 97 115 101', 1.3) +
      w('M56 110V97Q56 90 61 90T66 97V110ZM150 110V97Q150 90 155 90T160 97V110Z') +
      k('M22 112H194V119H22Z') + c('M28 115.500H188', 1.2) +
      Array.from({ length: 21 }, (_, i) => k(`M${26 + i * 8} 120h3v8h-3Z`)).join('') +
      k('M8 129H208V136H8Z') +
      en(108, 153, 19, n.en, false, 0.03) + ne(108, 170, 15, n.ne),
  },
  // The slippery stone the bazaar is named after, and somebody finding out.
  chipledhunga: {
    size: [196, 150],
    ink: 'teal',
    edge: 'M22 118Q-2 88 24 58Q48 40 84 46Q140 34 172 62Q202 90 182 118Q160 146 98 145Q44 146 22 118Z',
    draw: (n) =>
      k('M22 118Q-2 88 24 58Q48 40 84 46Q140 34 172 62Q202 90 182 118Q160 146 98 145Q44 146 22 118Z') +
      c('M30 66Q54 50 86 55Q134 45 163 66', 2.2) + c('M176 84Q184 96 176 110M168 90Q173 98 168 106', 1.6) +
      c('M106 60Q124 56 140 62M112 66Q124 63 134 67', 1.4) +
      en(99, 95, 27, n.en, true, 0.02) + ne(99, 121, 23, n.ne, true) +
      c('M48 128Q98 138 150 127', 1.4) +
      // the slip: feet up, topi off, one sandal gone ahead
      k('M58 22a8 8 0 1 1 .1 0Z') + l('M62 27Q74 40 88 39', 9) + l('M88 38L106 26L122 30M88 40L104 36L124 14', 5.600) + l('M66 30L50 40M68 30L60 14L70 4', 4) +
      k('M118 8L130 9L128 15L120 17Z') +
      at(37, 6, -22, k('M0 1L15 0L13 9L2 9Z') + c('M3 5H13', 1.200)) + at(143, 10, 24, k('M0 0Q10-5 20 0Q23 5 17 7Q8 4 2 6Q-3 4 0 0Z') + c('M12 0L15 4M12 0L9 3', 1.200)) +
      l('M46 26L40 28M52 34L45 37M137 24Q142 26 145 31', 1.800),
  },
  // An immigration triangle for the old short runway, 04 at one end and 22 at the other.
  'airport-old': {
    size: [212, 186],
    ink: 'indigo',
    edge: 'M106 4Q113 4 117 11L207 168Q212 181 199 182H13Q0 181 5 168L95 11Q99 4 106 4Z',
    draw: (n) =>
      l('M106 4Q113 4 117 11L207 168Q212 181 199 182H13Q0 181 5 168L95 11Q99 4 106 4Z', 3.4) + l('M106 17L194 171H18Z', 1.3) +
      // a little high-winged plane, nose on, coming at you
      k('M40 88Q40 85 44 85L96 82H116L168 85Q172 85 172 88T168 91L116 92H96L44 91Q40 91 40 88Z') +
      k('M95 88Q95 76 106 76T117 88V104Q117 113 106 113T95 104Z') + w('M98 88Q99 81 105 81V89ZM114 88Q113 81 107 81V89Z') +
      k('M103 62H109V78H103ZM88 66Q88 64 106 63T124 66L123 69H89Z') +
      k('M68 88h11v9q0 5-5.500 5t-5.500-5ZM133 88h11v9q0 5-5.500 5t-5.500-5Z') + l('M73.500 84V112M138.500 84V112', 1.6) + w('M72 95h3v3h-3ZM137 95h3v3h-3Z') +
      l('M98 110L88 121M114 110L124 121M106 113V121', 2.6) + k('M84 119h7v8h-7ZM121 119h7v8h-7ZM103.500 120h5v8h-5Z') +
      w('M78 100L74 104Z') +
      // the runway under it
      l('M92 131L64 143M120 131L148 143', 1.6) + l('M106 131V134M106 137V141', 2.2) +
      en(37, 167, 13, '04', false, 0) + en(175, 167, 13, '22', false, 0) + en(106, 157, 16.500, n.en, false, 0) + ne(106, 170, 13, n.ne) + en(106, 54, 13, 'PKR', false, 0.02),
  },
  // Hang it upside down, like the residents.
  'bat-cave': {
    size: [236, 142],
    ink: 'sepia',
    edge: 'M118 138Q108 132 106 116Q92 126 84 108Q70 120 60 98Q42 106 34 82Q20 84 4 60Q34 40 56 14Q74 30 98 24Q104 6 118 6T138 24Q162 30 180 14Q202 40 232 60Q216 84 202 82Q194 106 176 98Q166 120 152 108Q144 126 130 116Q128 132 118 138Z',
    draw: (n) =>
      k('M118 138Q108 132 106 116Q92 126 84 108Q70 120 60 98Q42 106 34 82Q20 84 4 60Q34 40 56 14Q74 30 98 24Q104 6 118 6T138 24Q162 30 180 14Q202 40 232 60Q216 84 202 82Q194 106 176 98Q166 120 152 108Q144 126 130 116Q128 132 118 138Z') +
      c('M56 18Q50 30 46 40M44 68Q40 74 36 80M56 18Q59 28 60 40M61 68V96M57 18Q66 30 70 40M80 74Q84 90 85 106M180 18Q186 30 190 40M192 68Q196 74 200 80M180 18Q177 28 176 40M175 68V96M179 18Q170 30 166 40M156 74Q152 90 151 106', 1.5) +
      // feet gripping the ceiling, then the face the right way down
      l('M108 6V1M113 6V0M123 6V0M128 6V1', 2) + w('M104 112L99 129L112 122ZM132 112L137 129L124 122Z') + k('M106 114L103 124L110 120ZM130 114L133 124L126 120Z') +
      w('M111 111a3.200 3.200 0 1 1 .1 0ZM125 111a3.200 3.200 0 1 1 .1 0Z') + k('M111 109.500a1.400 1.400 0 1 1 .1 0ZM125 109.500a1.400 1.400 0 1 1 .1 0Z') + c('M113 118Q118 114 123 118M115 116.500V113.500M121 116.500V113.500', 1.500) +
      at(118, 58, 180, en(0, 3, 27, n.en, true, 0.1) + ne(0, 28, 17, n.ne, true)),
  },
  // A doonga is the stamp. The others wait behind it.
  'barahi-ghat': {
    size: [240, 128],
    ink: 'forest',
    edge: 'M4 46Q24 62 52 63H188Q216 61 236 38Q230 96 194 102H50Q12 98 4 46Z',
    draw: (n) =>
      k('M36 4Q50 14 70 15H150Q168 14 182 0Q180 30 160 34H60Q40 30 36 4Z') + k('M16 22Q36 37 62 38H170Q192 37 208 18Q206 54 180 60H46Q22 54 16 22Z') + c('M42 12Q54 21 72 21H148Q164 20 176 10M23 31Q40 44 64 45H168Q188 44 202 28M30 38Q46 46 64 46', 1.4) +
      c('M2 44Q24 60 52 61H188Q216 59 238 35', 4) + l('M214 4L150 72', 4) + k('M222-3Q230 0 226 10L212 22Q202 20 203 9L214-1Z') + c('M221 4L209 15', 1.4) +
      k('M4 46Q24 62 52 63H188Q216 61 236 38Q230 96 194 102H50Q12 98 4 46Z') + c('M12 58Q30 70 54 71H188Q212 70 229 54', 1.8) +
      c('M34 77V93M206 76V92', 1.4) + en(120, 86, 17, n.en, true, 0.1) + ne(120, 99, 13, n.ne, true) +
      l('M6 112Q20 107 34 112T62 112T90 112T118 112T146 112T174 112T202 112T232 112M30 121Q44 116 58 121T86 121T114 121M150 121Q164 116 178 121T206 121', 2.4),
  },
  // Three gates and one fish with opinions.
  'phewa-dam': {
    size: [204, 150],
    ink: 'indigo',
    edge: 'M4 44H200V64H192V142H12V64H4Z',
    draw: (n) =>
      l('M6 30Q18 25 30 30T54 30T78 30M126 30Q138 25 150 30T174 30T198 30', 2.4) +
      k('M84 42Q80 18 102 8Q124 18 120 42Z') + w('M94 22a3.600 3.600 0 1 1 .1 0ZM110 22a3.600 3.600 0 1 1 .1 0Z') + k('M94 19.500a1.500 1.500 0 1 1 .1 0ZM110 19.500a1.500 1.500 0 1 1 .1 0Z') + c('M97 33Q102 28 107 33', 1.8) + k('M84 34L74 40L83 42ZM120 34L130 40L121 42Z') +
      k('M4 44H200V64H192V142H12V64H4Z') + c('M10 54H194', 1.4) +
      w('M26 72H62V84H26ZM84 72H120V84H84ZM142 72H178V84H142Z') + l('M32 76H56M90 76H114M148 76H172M32 80H56M90 80H114M148 80H172', 1.4) +
      c('M44 72V58M102 72V58M160 72V58M39 59H49M97 59H107M155 59H165', 2) +
      en(102, 107, 21, n.en, true, 0.12) + ne(102, 128, 17, n.ne, true) + c('M20 136H184', 1.4),
  },
  // Forest down to the water, and one boat that made it across.
  'far-shore': {
    size: [228, 138],
    ink: 'forest',
    edge: 'M4 104V58Q-1 44 12 40Q12 26 26 27Q32 14 46 20Q54 26 52 32Q62 24 70 30Q68 10 86 6Q104 6 106 22Q104 30 110 32Q118 22 128 28Q132 14 148 14Q164 16 164 30Q172 22 182 30Q196 26 200 40Q216 38 220 50Q230 54 224 66V104Z',
    draw: (n) =>
      k('M4 104V58Q-1 44 12 40Q12 26 26 27Q32 14 46 20Q54 26 52 32Q62 24 70 30Q68 10 86 6Q104 6 106 22Q104 30 110 32Q118 22 128 28Q132 14 148 14Q164 16 164 30Q172 22 182 30Q196 26 200 40Q216 38 220 50Q230 54 224 66V104Z') +
      c('M28 58V44M28 50L20 43M28 52L36 45M88 52V24M88 38L77 29M88 42L99 31M88 32L82 25M146 54V32M146 44L136 36M146 46L156 38M196 60V50M196 56L189 50M12 48Q16 44 22 46M58 38Q64 34 70 38M112 40Q118 34 124 38M172 38Q178 34 184 38M206 48Q211 46 216 52', 1.5) +
      en(114, 77, 20, n.en, true, 0.08) + ne(114, 96, 15.500, n.ne, true) +
      l('M4 112H72M152 112H224M20 121H78M146 121H208M44 130H92M132 130H184', 2.200) +
      k('M80 110Q90 118 100 118H128Q140 117 149 108Q146 128 130 129H98Q84 127 80 110Z') + l('M102 116Q104 106 110 106T118 116', 1.800),
  },
  // One leg, no hurry.
  harpan: {
    size: [122, 232],
    ink: 'teal',
    edge: 'M8 6H114V226H8Z',
    draw: (n) =>
      l('M8 40V6H114V170M8 60V226H114V190', 2.600) +
      k('M66 30Q58 22 48 26Q42 29 41 34L14 42L42 41Q48 44 54 42Q62 50 50 64Q36 80 44 98Q54 118 84 126L104 140L96 120Q92 96 72 88Q58 82 62 70Q74 52 66 30Z') +
      l('M62 28Q76 24 86 32M60 31Q74 30 82 38', 1.800) + w('M50 33.500a2.200 2.200 0 1 1 .1 0Z') + c('M56 92Q66 104 86 112M54 100Q64 112 82 119M64 92Q78 98 90 112', 1.500) +
      l('M66 118L64 184M64 184L54 188M64 184L74 187', 2.800) + l('M72 120L82 142L68 150', 2.600) +
      l('M20 184Q22 150 16 122M26 184Q30 156 34 138M32 184Q36 168 46 158M98 184Q96 160 102 146M92 184Q90 170 84 160', 2) + k('M13 122Q12 108 17 102Q20 110 18 122ZM33 139Q34 128 39 124Q40 132 36 140Z') +
      l('M14 190Q30 186 46 190T78 190T108 190', 2.200) + en(61, 206, 15.500, n.en, false, 0.02) + ne(61, 221, 12.500, n.ne),
  },
  // Three decks of people photographing the same sunrise.
  sarangkot: {
    size: [196, 196],
    ink: 'madder',
    edge: 'M98 4L112 30L136 12L138 42L168 34L158 62L190 68L166 90V190H30V90L6 68L38 62L28 34L58 42L60 12L84 30Z',
    draw: (n) =>
      k('M98 4L104 34H92ZM136 12L124 42L114 36ZM168 34L144 58L136 50ZM190 68L160 76L156 66ZM60 12L82 36L72 42ZM28 34L60 50L52 58ZM6 68L40 66L36 76Z') +
      k('M42 104A56 56 0 0 1 154 104Z') +
      w('M62 78H134V84H130V101H140V108H136V125H146V132H142V154H54V132H50V125H60V108H56V101H66V84H62Z') +
      k('M66 80H130V83H66ZM60 104H136V107H60ZM54 128H142V131H54Z') + l('M70 82V154M126 82V154M64 106V154M132 106V154M70 107L98 128L126 107M70 154L98 131L126 154', 2) + l('M98 78V60M98 61L110 65L98 69', 1.800) +
      [78, 90, 106, 118].map((x) => k(`M${x} 74a3.200 3.200 0 1 1 .1 0ZM${x - 3.5} 75h7v6h-7Z`) + l(`M${x + 3} 76L${x + 6} 70`, 1.6)).join('') +
      [74, 88, 108, 122].map((x) => k(`M${x} 97a3.200 3.200 0 1 1 .1 0ZM${x - 3.5} 98h7v6h-7Z`) + l(`M${x + 3} 99L${x + 6} 93`, 1.6)).join('') +
      [70, 84, 112, 124].map((x) => k(`M${x} 121a3.200 3.200 0 1 1 .1 0ZM${x - 3.5} 122h7v6h-7Z`) + l(`M${x + 3} 123L${x + 6} 117`, 1.6)).join('') +
      k('M10 154Q56 148 98 152T186 154V160H10Z') + en(98, 177, 20, n.en, false, 0.12) + ne(98, 194, 16, n.ne),
  },
  // Shiva's trident with its little drum, over the valley. Nothing else needed.
  pumdikot: {
    size: [150, 226],
    ink: 'sepia',
    edge: 'M75 3Q88 22 82 48V62Q104 56 104 34L98 36L110 12L122 36L115 35Q116 74 82 80V150H146V196H82V222H68V196H4V150H68V80Q34 74 35 35L28 36L40 12L52 36L46 34Q46 56 68 62V48Q62 22 75 3Z',
    draw: (n) =>
      k('M75 3Q88 22 82 48V62Q104 56 104 34L98 36L110 12L122 36L115 35Q116 74 82 80V222H68V80Q34 74 35 35L28 36L40 12L52 36L46 34Q46 56 68 62V48Q62 22 75 3Z') + c('M75 12V58M75 84V148', 1.400) +
      k('M54 96L75 106L96 96V124L75 113L54 124Z') + c('M58 101V119M92 101V119', 1.400) + l('M75 106Q100 112 108 128M75 106Q50 112 42 128', 1.400) + k('M108 131a3.400 3.400 0 1 1 .1 0ZM42 131a3.400 3.400 0 1 1 .1 0Z') +
      k('M8 148L142 151L146 194L4 197Z') + en(75, 172, 23, n.en, true, 0.06) + ne(75, 190, 16, n.ne, true) +
      l('M20 212Q42 202 58 211M92 211Q108 202 130 212', 2),
  },
  // It used to be taller; the dotted part is what the repair took off.
  kahun: {
    size: [132, 214],
    ink: 'ochre',
    edge: 'M32 58H100V74H94L100 168H126V206H6V168H32L38 74H32Z',
    draw: (n) =>
      `<path d="M42 54L45 12H87L90 54M38 12H94M66 12V2" fill="none" stroke="currentColor" stroke-width="2" stroke-dasharray="1 5" stroke-linecap="round"/>` +
      k('M30 56H102V62H98V72H34V62H30Z') + c('M40 63V71M48 63V71M56 63V71M64 63V71M72 63V71M80 63V71M88 63V71', 1.800) +
      k('M39 74H93L100 164H32Z') + w('M59 84H73V98H59ZM58 108H74V123H58Z') + l('M66 84V98M59 91H73M66 108V123M58 115H74', 1.600) + w('M57 164V143Q57 133 66 133T75 143V164Z') + c('M46 80L42 158M86 80L90 158', 1.300) +
      l('M84 48L96 40L104 44L110 34', 1.800) + k('M4 166Q30 160 66 164T128 166V172H4Z') + en(66, 190, 20, n.en, false, 0.04) + ne(66, 208, 16, n.ne),
  },
  // A small king's seal: twenty-four kingdoms round the edge, this one filled in.
  kaskikot: {
    size: [184, 184],
    ink: 'madder',
    edge: 'M92 3A89 89 0 1 1 91.900 3Z',
    draw: (n) =>
      l('M92 3A89 89 0 1 1 91.900 3Z', 3.200) +
      Array.from({ length: 24 }, (_, i) => at(92, 92, i * 15, i ? l('M0-84L4-79L0-74L-4-79Z', 1.6) : k('M0-88L8-79L0-68L-8-79Z'))).join('') + l('M92 25A67 67 0 1 1 91.900 25Z', 1.600) +
      k('M44 96V66L52 64V72H58V60L66 58V70H72V48L80 45V54H88V44L98 46V58H104V68L114 66V60L122 62V74H128V84L140 82V96Z') +
      c('M50 80H66M72 86H90M60 90H70M96 78H112M116 88H130M82 64H96M74 74H84M100 90H110', 1.500) + l('M118 58Q122 46 134 46M124 51L130 56', 1.800) +
      en(92, 118, 20, n.en, false, 0.05) + ne(92, 137, 17, n.ne) + l('M70 145H114', 1.600),
  },
  // Its bell, and the white shrine rung out of it.
  bindhyabasini: {
    size: [156, 206],
    ink: 'madder',
    edge: 'M78 4Q90 4 90 16Q90 24 84 27Q122 34 124 84Q126 132 146 158Q150 170 136 172H92Q90 188 78 188T64 172H20Q6 170 10 158Q30 132 32 84Q34 34 72 27Q66 24 66 16Q66 4 78 4Z',
    draw: (n) =>
      l('M78 5Q89 5 89 16T78 27T67 16T78 5Z', 4) + k('M78 26Q124 28 124 84Q126 132 146 158Q150 170 136 172H20Q6 170 10 158Q30 132 32 84Q32 28 78 26Z') + k('M66 174H90Q90 190 78 190T66 174Z') +
      c('M18 158H138M30 150H126', 1.800) +
      w('M78 38L80 48Q94 62 95 88H100V94H96V112H60V94H56V88H61Q62 62 76 48Z') + l('M70 62V88M78 54V88M86 62V88', 1.500) + k('M73 112V101Q73 96 78 96T83 101V112Z') + w('M50 114H106V118H50ZM46 120H110V124H46Z') +
      en(78, 146, 14.500, n.en, true, 0.02) + ne(78, 205, 15, n.ne) + l('M4 60Q-1 76 4 92M152 60Q157 76 152 92', 2.400),
  },
  // A carved window in the old street. The cat has seen caravans.
  'old-bazaar': {
    size: [186, 204],
    ink: 'sepia',
    edge: 'M4 26L22 18H164L182 26V44H160V136H182V156L164 166H22L4 156V136H26V44H4Z',
    draw: (n) =>
      k('M4 26L22 18H164L182 26V44H4ZM4 136H182V156L164 166H22L4 156Z') + k('M26 44H160V136H26Z') +
      c('M14 34H172M12 145H174', 1.500) + c('M24 26L30 34L36 26L42 34L48 26L54 34L60 26L66 34L72 26L78 34L84 26L90 34L96 26L102 34L108 26L114 34L120 26L126 34L132 26L138 34L144 26L150 34L156 26L162 34', 1.300) +
      w('M42 52H144V128H42Z') +
      l('M42 64L54 52M42 80L70 52M42 96L86 52M42 112L102 52M42 128L118 52M58 128L134 52M74 128L144 58M90 128L144 74M106 128L144 90M122 128L144 106M138 128L144 122M144 64L132 52M144 80L116 52M144 96L100 52M144 112L84 52M144 128L68 52M128 128L52 52M112 128L42 58M96 128L42 74M80 128L42 90M64 128L42 106M48 128L42 122', 2.600) +
      w('M70 128V84Q70 66 93 66T116 84V128Z') + l('M70 128V84Q70 66 93 66T116 84V128', 3) +
      k('M80 128Q78 110 84 104L82 90L89 96H97L104 90L102 104Q108 110 106 128Z') + w('M89 103a2.200 2.200 0 1 1 .1 0ZM98 103a2.200 2.200 0 1 1 .1 0Z') + c('M91.500 108L93.500 110L95.500 108M86 107L78 105M86 109L79 110M101 107L109 105M101 109L108 110', 1.100) + l('M106 126Q120 130 118 140T124 152', 4) + c('M118 138Q117 146 121 151', 1) +
      en(93, 183, 18, n.en, false, 0.06) + ne(93, 201, 15.500, n.ne),
  },
  // Two metres wide, twenty deep. The bridge doesn't mention it.
  'seti-gorge': {
    size: [172, 212],
    ink: 'teal',
    edge: 'M4 38H168V206H4Z',
    draw: (n) =>
      k('M4 40H78L82 62L74 84L84 108L76 134L83 160L77 206H4ZM168 40H93L98 60L89 86L98 110L90 132L97 162L91 206H168Z') +
      k('M60 34H112V40H60Z') + l('M4 38H168', 3.400) + l('M56 38V28M68 38V28M80 38V28M92 38V28M104 38V28M116 38V28M54 28H118', 1.800) +
      l('M82 13a4 4 0 1 1 .1 0M96 13', 1) + k('M78 26a5 5 0 1 1 .1 0ZM98 26a5 5 0 1 1 .1 0Z') + w('M78 23a2 2 0 1 1 .1 0ZM98 23a2 2 0 1 1 .1 0Z') + l('M78 20H90L96 12M93 9L99 10', 3) + l('M85 17L87 6', 5) + k('M87 3a4.500 4.500 0 1 1 .1 0Z') +
      l('M86 46Q88 60 84 70M87 92Q92 106 87 118M84 140Q90 154 86 166M83 180Q88 190 84 204', 1.500) +
      c('M14 56H48M22 66H62M12 80H40M112 54H150M118 68H158M130 82H160M16 186H54M24 196H64M108 184H150M116 196H158', 1.500) +
      at(40, 128, -90, en(0, 4, 21, n.en.split(' ')[0], true, 0.1)) + at(132, 128, 90, en(0, 6, 21, n.en.split(' ')[1] ?? '', true, 0.1)) + at(62, 128, -90, ne(0, 2, 15, n.ne.split(' ')[0], true)) + at(111, 128, 90, ne(0, 2, 15, n.ne.split(' ')[1] ?? '', true)),
  },
  // One cross out of twenty-six, ribbon and all.
  'gurkha-museum': {
    size: [164, 192],
    ink: 'madder',
    edge: 'M20 4H144V16L138 20V68L92 82V92L112 88L108 108L148 96V160L108 148L118 190H46L56 148L16 160V96L56 108L52 88L72 92V82L26 68V20L20 16Z',
    draw: (n) =>
      k('M20 4H144V16H20ZM26 20H138V66L92 80H72L26 66Z') + en(82, 42, 17.500, n.en, true, 0.02) + ne(82, 60, 14.500, n.ne, true) + l('M74 80Q74 92 82 92T90 80', 3) +
      k('M58 88Q82 96 106 88Q100 104 98 120Q126 116 148 102Q142 128 148 154Q126 140 98 136Q100 160 108 176Q82 168 56 176Q64 160 66 136Q38 140 16 154Q22 128 16 102Q38 116 66 120Q64 104 58 88Z') +
      c('M64 94Q82 100 100 94M22 110Q26 128 22 146M142 110Q138 128 142 146M62 170Q82 163 102 170', 1.600) +
      w('M82 114A18 18 0 1 1 81.900 114Z') + en(82, 140, 20, '26', false, 0),
  },
  // Wings with their own maps on.
  'butterfly-museum': {
    size: [208, 184],
    ink: 'ochre',
    edge: 'M104 46Q118 12 158 6Q206 0 204 32Q200 66 166 80Q192 90 184 118Q172 150 138 140Q114 128 104 98Q94 128 70 140Q36 150 24 118Q16 90 42 80Q8 66 4 32Q2 0 50 6Q90 12 104 46Z',
    draw: (n) => {
      const wing =
        k('M107 52Q120 16 158 7Q206 0 204 32Q200 66 166 78Q132 84 107 72ZM108 78Q134 88 168 84Q190 94 183 118Q172 149 139 139Q114 126 108 78Z') +
        c('M112 58Q140 40 194 18M112 62Q150 58 192 50M112 66Q140 72 164 72M114 82Q140 108 150 134M113 82Q150 96 176 116', 1.500) +
        w('M176 26a8 8 0 1 1 .1 0ZM150 38a6 6 0 1 1 .1 0ZM150 100a8 8 0 1 1 .1 0Z') + k('M176 30a4 4 0 1 1 .1 0ZM150 104a4 4 0 1 1 .1 0Z') + c('M197 18Q199 36 186 50M166 90Q182 100 176 118Q170 134 152 136', 2.200);
      return wing + mirror(104, wing) + k('M104 36Q110 44 108 70Q108 108 104 122Q100 108 100 70Q98 44 104 36Z') + l('M103 38Q98 20 86 14M105 38Q110 20 122 14', 1.800) + k('M86 12a2.600 2.600 0 1 1 .1 0ZM122 12a2.600 2.600 0 1 1 .1 0Z') + en(104, 164, 18, n.en, false, 0.05) + ne(104, 182, 15.500, n.ne);
    },
  },
  // Up. Then up. Somebody has sat down halfway.
  bhadrakali: {
    size: [212, 190],
    ink: 'madder',
    edge: 'M4 186V170H28V152H52V134H76V116H100V98H124V80H140V44L172 14L204 44V80H208V186Z',
    draw: (n) =>
      k('M4 186V170H28V152H52V134H76V116H100V98H124V80H208V186Z') +
      c('M30 170H56M54 152H70M78 134H208M102 116H208M126 98H208', 1.300) +
      k('M172 12L206 46H138ZM146 48H198V80H146Z') + w('M165 80V63Q165 56 172 56T179 63V80Z') + c('M152 40H192M154 52V76M190 52V76', 1.500) + l('M172 12V3', 2.200) + l('M172 4L183 7L172 10', 1.600) +
      k('M91 97a7.500 7.500 0 1 1 .1 0Z') + l('M88 99L85 111H99L100 128', 6) + l('M88 101L101 106', 4) + l('M103 84L109 80M104 91H111', 1.800) +
      l('M16 158L20 166M40 140L44 148M64 122L68 130', 1.800) +
      en(134, 164, 23, n.en, true, 0.04) + ne(134, 183, 16, n.ne, true),
  },
  // Three prayer wheels, the middle one still going.
  matepani: {
    size: [190, 172],
    ink: 'madder',
    edge: 'M4 8H186V20H178V124H186V168H4V124H12V20H4Z',
    draw: (n) => {
      const wheel = (x: number) =>
        k(`M${x - 18} 40H${x + 18}V44H${x + 21}V100H${x + 18}V105H${x - 18}V100H${x - 21}V44H${x - 18}ZM${x - 10} 31H${x + 10}L${x + 16} 39H${x - 16}ZM${x - 2} 20H${x + 2}V32H${x - 2}ZM${x - 15} 107H${x + 15}L${x + 9} 114H${x - 9}ZM${x - 2} 112H${x + 2}V124H${x - 2}Z`) +
        c(`M${x - 20} 52Q${x} 57 ${x + 20} 52M${x - 20} 92Q${x} 97 ${x + 20} 92`, 1.800) + ne(x, 80, 20, 'ॐ', true);
      return k('M4 8H186V20H4Z') + c('M10 14H180', 1.400) + wheel(38) + wheel(95) + wheel(152) + l('M122 60Q128 74 122 88M66 60Q60 74 66 88', 1.800) + k('M4 124H186V130H4Z') + en(95, 150, 20, n.en, false, 0.08) + ne(95, 168, 16, n.ne);
    },
  },
  // The ball that beat the goalkeeper and is still travelling.
  stadium: {
    size: [212, 150],
    ink: 'forest',
    edge: 'M150 12A56 56 0 1 1 149.900 12Z',
    draw: (n) =>
      l('M150 12A56 56 0 1 1 149.900 12Z', 3) + k('M150 46L171 61L163 85H137L129 61ZM143 13L150 20L157 13Q150 11 143 13ZM96 60L104 62L106 76L95 80Q93 70 96 60ZM204 60L196 62L194 76L205 80Q207 70 204 60ZM118 112L125 107L137 113L136 122Q126 119 118 112ZM182 112L175 107L163 113L164 122Q174 119 182 112Z') +
      l('M150 46V20M171 61L196 62M163 85L175 107M137 85L125 107M129 61L104 62M150 20L171 22M150 20L129 22M106 76L118 98M194 76L182 98M137 113L150 118L163 113', 2) +
      l('M4 30H70M20 42H82M2 54H60M30 66H84M8 78H50M26 90H86M4 102H72', 2.600) + w('M0 46H88V92H0Z') + en(44, 66, 21, n.en.split(' ')[0], false, 0.02) + ne(44, 85, 16, n.ne.split(' ')[0]) + en(150, 144, 17, n.en.split(' ')[1] ?? '', false, 0.12) + ne(56, 144, 15, n.ne.split(' ').slice(1).join(' ')),
  },
  // The stone where the road from Kathmandu runs out of road.
  'prithvi-chowk': {
    size: [140, 196],
    ink: 'sepia',
    edge: 'M20 168V70Q20 6 70 6T120 70V168H136V190H4V168Z',
    draw: (n) =>
      k('M20 168V70Q20 6 70 6T120 70V76H20Z') + l('M21 76V168M119 76V168', 3) + en(70, 58, 38, '174', true, 0.02) + en(70, 27, 11, 'km', true, 0.1) +
      en(70, 96, 22, n.en.split(' ')[0], false, 0.04) + en(70, 116, 22, n.en.split(' ')[1] ?? '', false, 0.12) + ne(70, 138, 17.500, n.ne) + l('M40 146H100', 1.600) + l('M50 156L42 161L50 166M44 161H98', 2) +
      k('M4 168H136V174H4Z') + l('M10 180H34M44 184H82M94 180H130M8 168Q10 156 6 150M14 168Q18 158 22 156M130 168Q128 156 133 150', 2),
  },
  // The other half of devis-falls: put this one under it and the water carries on.
  gupteshwor: {
    size: [104, 160],
    ink: 'indigo',
    edge: 'M3 8L38 11L50 3L62 10L101 7L98 154L6 157Z',
    draw: (n) =>
      k('M3 8L38 11L50 3L62 10L101 7L98 154L6 157Z') +
      w('M45 6L50 3L56 7Q60 26 54 40Q58 50 62 54Q88 60 90 92V104H14V90Q16 60 42 54Q50 48 48 38Q42 24 45 6Z') +
      k('M24 72L28 60L33 86L37 58L42 70L46 56H49V74Q49 90 47 100H58Q55 88 55 74V56L60 76L64 58L70 92L74 64L80 78L84 70L92 82V50H12V82Z') +
      l('M52 60V98M50 40V58', 1.500) + l('M22 100Q36 96 50 100T82 99', 2) + k('M14 104H90V108H14Z') +
      en(52, 126, 17.500, n.en, true, 0) + ne(52, 146, 15.500, n.ne, true) + c('M12 20L20 26L14 34M92 22L84 30L91 38M14 42L22 46M90 48L82 50', 1.500),
  },
  // Size: large. Owner: not found.
  'mountain-museum': {
    size: [136, 224],
    ink: 'indigo',
    edge: 'M42 216Q14 206 22 168Q28 136 14 104Q4 72 30 60L112 52Q134 70 126 106Q116 134 118 168Q116 212 84 219Q60 222 42 216ZM22 30a15 18 0 1 1 .1 36ZM100 2a19 23 0 1 1 .1 46Z',
    draw: (n) =>
      k('M42 216Q14 206 22 168Q28 136 14 104Q4 72 30 60Q70 74 112 52Q134 70 126 106Q116 134 118 168Q116 212 84 219Q60 222 42 216Z') +
      k('M106 2Q126 4 125 26Q122 48 104 48Q88 46 88 26Q90 2 106 2ZM74 12Q86 14 85 32Q82 52 70 53Q58 50 60 32Q62 12 74 12ZM48 22Q58 24 57 40Q54 58 45 58Q34 56 36 40Q38 22 48 22ZM27 34Q35 36 34 48Q32 62 25 62Q16 60 17 48Q19 34 27 34ZM11 46Q17 48 16 58Q14 68 9 68Q2 66 3 58Q5 46 11 46Z') +
      c('M100 10Q110 8 116 16M68 19Q74 17 79 22M42 28Q47 26 52 31', 1.500) +
      c('M26 78Q64 90 118 70M26 200Q62 188 112 196M34 208Q66 198 104 206', 1.500) +
      en(70, 112, 19, n.en.split(' ')[0], true, 0.02) + en(70, 131, 19, n.en.split(' ')[1] ?? '', true, 0.06) + ne(70, 153, 15, n.ne.split(' ')[0], true) + ne(70, 171, 15, n.ne.split(' ').slice(1).join(' '), true) + c('M44 180H98M44 176V184M98 176V184', 1.500),
  },
  // A carpet, knot by knot, with the name woven in.
  'tashi-ling': {
    size: [222, 140],
    ink: 'madder',
    edge: 'M14 6H208V134H14Z',
    draw: (n) =>
      k('M14 6H208V134H14Z') + Array.from({ length: 17 }, (_, i) => l(`M12 ${10 + i * 7.5}H2M210 ${10 + i * 7.5}H220`, 1.8)).join('') +
      c('M22 14H200V126H22Z', 2) + c('M28 20H194V120H28Z', 1.200) +
      Array.from({ length: 11 }, (_, i) => c(`M${32 + i * 14.6} 26h7v6h-3.500v-3h-3.500ZM${32 + i * 14.6} 114h7v-6h-3.500v3h-3.500Z`, 1.300)).join('') +
      w('M111 36L128 48L145 44L141 56L164 70L141 84L145 96L128 92L111 104L94 92L77 96L81 84L58 70L81 56L77 44L94 48Z') +
      en(111, 69, 17, n.en, false, 0) + ne(111, 85, 13.500, n.ne) +
      w('M42 62L50 70L42 78L34 70ZM180 62L188 70L180 78L172 70Z') + k('M42 67L45 70L42 73L39 70ZM180 67L183 70L180 73L177 70Z') + c('M36 38L48 50M48 38L36 50M174 38L186 50M186 38L174 50M36 90L48 102M48 90L36 102M174 90L186 102M186 90L174 102', 1.600),
  },
  // Inside looking in: stone teeth and one torch.
  'mahendra-cave': {
    size: [204, 156],
    ink: 'sepia',
    edge: 'M10 150Q-6 104 24 60Q44 14 98 8Q158 2 184 52Q210 96 194 150Z',
    draw: (n) =>
      k('M10 150Q-6 104 24 60Q44 14 98 8Q158 2 184 52Q210 96 194 150Z') +
      w('M28 112Q24 86 42 70L48 90L54 60L62 82L70 54L77 100L84 52L92 70L99 44L110 58L116 50L124 74L132 54L140 96L148 60L155 82L162 70Q178 86 176 112L166 114L160 98L152 114L128 115L122 104L116 115H92L84 94L76 115L60 113L52 102L44 113Z') +
      k('M100 96.500a5.500 5.500 0 1 1 .1 0ZM95 97h10l2 19h-14Z') + l('M103 101L112 98', 3.200) + l('M117 96L130 84M118 98L136 96M117 101L131 107', 1.500) +
      en(102, 130, 17, n.en, true, 0.04) + ne(102, 145, 13.500, n.ne, true) + c('M34 44Q54 22 90 18M168 46Q176 56 180 68', 1.500),
  },
  // The sarangi he carried from house to house.
  sarangi: {
    size: [146, 246],
    ink: 'ochre',
    edge: 'M62 6H84V92Q110 96 108 118Q100 130 108 146Q124 176 104 200Q90 214 73 214T42 200Q22 176 38 146Q46 130 38 118Q36 96 62 92Z',
    draw: (n) =>
      k('M60 8Q58 2 66 3L73 7L80 3Q88 2 86 8V92Q111 95 108 118Q100 130 108 146Q124 176 104 200Q90 214 73 214T42 200Q22 176 38 146Q46 130 38 118Q35 95 60 92Z') +
      k('M48 16H60V22H48ZM48 34H60V40H48ZM86 25H98V31H86ZM86 43H98V49H86ZM46 14h4v10h-4ZM46 32h4v10h-4ZM96 23h4v10h-4ZM96 41h4v10h-4Z') +
      w('M46 152Q58 142 73 142T100 152Q112 176 98 194Q86 206 73 206T48 194Q34 176 46 152Z') + w('M48 104Q60 98 66 104L62 126Q52 126 48 116ZM98 104Q86 98 80 104L84 126Q94 126 98 116Z') +
      c('M69 20V100M73 20V100M77 20V100', 1) + l('M69 100V198M73 100V198M77 100V198', 1.100) + k('M60 170H86V175H60ZM64 196H82V202H64Z') +
      l('M8 176Q40 128 138 112', 2) + l('M6 180L140 116', 1.200) + k('M2 174l9 3l-3 8l-8-3ZM134 108l10 1l-1 9l-9 0Z') + l('M128 84V68L138 66V80', 1.800) + k('M125 87a4 3.200 0 1 1 .1 0ZM135 83a4 3.200 0 1 1 .1 0ZM18 124a4 3.200 0 1 1 .1 0Z') + l('M22 122V104L29 109', 1.800) +
      en(73, 226, 16, n.en, false, 0.02) + ne(73, 242, 13.500, n.ne),
  },
  // A sack from the potato fields. Heavier than it looks.
  hemja: {
    size: [160, 184],
    ink: 'ochre',
    edge: 'M52 8L68 16L80 6L94 16L108 8L100 36Q142 52 138 112Q140 150 128 168H30Q18 150 20 112Q18 52 60 36Z',
    draw: (n) =>
      k('M52 8L68 16L80 6L94 16L108 8L100 34H60ZM60 40H100Q142 54 138 112Q140 150 128 168H30Q18 150 20 112Q18 54 60 40Z') + l('M56 37H104M102 37Q116 38 118 50M104 36Q118 30 124 38', 2.600) +
      c('M62 46Q46 62 42 84M98 46Q114 62 118 82M74 46Q70 56 70 64M88 46Q90 56 90 62M34 152Q70 162 126 152', 1.500) +
      w('M34 82L126 78L128 130L32 134Z') + en(80, 107, 29, n.en, false, 0.04) + ne(80, 127, 19, n.ne) +
      k('M10 158Q0 164 4 174Q14 184 30 178Q42 170 34 160Q24 152 10 158ZM124 152Q110 158 116 172Q128 184 146 176Q160 168 152 156Q140 146 124 152ZM48 164Q38 170 44 178Q56 186 72 180Q78 170 68 164Q58 160 48 164Z') +
      c('M12 166L15 168M22 162L25 164M22 172L25 171M126 162L129 164M138 158L141 160M136 168L139 167M54 171L57 173M64 170L66 172M6 156Q18 148 34 158M112 160Q118 148 134 148', 1.800) + l('M142 150Q142 140 150 138Q150 146 143 150M140 150Q136 142 130 142', 1.800),
  },
  // The long new runway and the shadow of what just left it.
  'airport-new': {
    size: [260, 96],
    ink: 'indigo',
    edge: 'M4 10L256 4V86L4 92Z',
    draw: (n) =>
      k('M4 10L256 4V86L4 92Z') + c('M10 17L250 11M10 85L250 79', 1.500) +
      w('M14 26l14-.3v4l-14 .3ZM14 34l14-.3v4l-14 .3ZM14 42l14-.3v4l-14 .3ZM14 54l14-.3v4l-14 .3ZM14 62l14-.3v4l-14 .3ZM14 70l14-.3v4l-14 .3ZM232 21l14-.3v4l-14 .3ZM232 29l14-.3v4l-14 .3ZM232 37l14-.3v4l-14 .3ZM232 49l14-.3v4l-14 .3ZM232 57l14-.3v4l-14 .3ZM232 65l14-.3v4l-14 .3Z') +
      at(37, 50, 90, en(0, 5, 17, '12', true, 0)) + at(219, 45, -90, en(0, 6, 17, '30', true, 0)) +
      at(4, 3, 0, w('M190 18Q200 14 206 18L204 24L192 26L196 42L190 43L182 29L170 32L172 38L168 39L163 32L156 28L160 26L168 28L180 24L176 10L181 9Z')) +
      en(100, 42, 17, n.en.split(' ')[0], true, 0.1) + en(130, 62, 16.500, n.en.split(' ').slice(1).join(' '), true, 0.03) + ne(130, 78, 12.500, n.ne, true),
  },
  // The entry stamp: everybody gets one, even if they were born here.
  arrival: {
    size: [212, 140],
    ink: 'violet',
    edge: 'M14 4H198Q208 4 208 14V126Q208 136 198 136H14Q4 136 4 126V14Q4 4 14 4Z',
    draw: (n, date) =>
      l('M14 4H198Q208 4 208 14V126Q208 136 198 136H14Q4 136 4 126V14Q4 4 14 4Z', 3.400) + k('M11 11H201V41H11Z') + en(106, 34, 25, n.en, true, 0.14) +
      en(106, 74, 27, date ?? '', false, 0.06) + l('M16 52H196M16 83H140', 1.600) + ne(76, 108, 20, n.ne) + en(76, 126, 12, 'Pokhara · Nepal', false, 0.14) +
      // the shore road's door: a scooter through an open gate
      l('M154 128V94Q154 84 164 84H188Q198 84 198 94V128', 3) + l('M144 108H176M168 100L178 108L168 116', 4),
  },
  // Under a wing: these two wait until the wings are here.
  'wing-launch': {
    size: [206, 176],
    ink: 'madder',
    edge: 'M4 70Q20 8 103 6T202 70Q196 74 190 70Q168 36 103 34T16 70Q10 74 4 70Z',
    draw: (n) =>
      k('M4 70Q20 8 103 6T202 70Q196 74 190 70Q168 36 103 34T16 70Q10 74 4 70Z') + c('M22 38L31 50M42 22L50 40M66 12L71 35M90 7L92 33M116 7L114 33M140 12L135 35M164 22L156 40M184 38L175 50', 1.600) +
      l('M12 70L94 120M34 50L96 120M60 40L98 119M103 34L101 118M146 40L105 119M172 50L107 120M194 70L109 120', 1) + k('M101 121a6 6 0 1 1 .1 0Z') + l('M99 124L90 134L104 142L118 136', 6) + k('M84 122Q78 132 86 142L98 138L92 122Z') +
      k('M4 176L20 158L52 164L70 150L92 176Z') + en(148, 158, 22, n.en.split(' ')[0], false, 0.04) + ne(148, 175, 15, n.ne.split(' ')[0]),
  },
  'wing-landing': {
    size: [196, 132],
    ink: 'forest',
    edge: 'M20 8L30 10L150 24L186 40L148 52L32 56L20 58Z',
    draw: (n) =>
      l('M24 4V128', 3.600) + k('M26 10L58 14V52L26 56ZM68 15L100 19V50L68 52ZM110 20L138 24V48L110 50ZM146 26L186 40L146 47Z') + l('M10 128H190M40 128L44 118M50 128L52 121M170 128L166 119M180 128V120', 2) +
      en(110, 86, 21, n.en.split(' ')[0], false, 0.06) + ne(110, 107, 17, n.ne.split(' ')[0]),
  },
  // --- Moments: small hand-cut blocks without a word on them. The story beside them does the talking. ---
  // Machhapuchhre twice, joined at the water.
  mirror: {
    size: [116, 128],
    ink: 'violet',
    edge: 'M4 64L36 30L46 36L58 8L64 20L70 10L84 40L92 36L112 64L92 92L84 88L70 118L64 108L58 120L46 92L36 98Z',
    draw: () => {
      const peak = k('M4 62L36 30L46 37L58 7L64 20L71 9L84 41L92 36L112 62Z') + w('M58 12L63 24L70 14L78 36L70 30L66 42L60 32L52 42L50 32Z') + c('M24 50L36 40L42 52M88 46L100 58', 1.500);
      return peak + `<g opacity=".72">${flip(64, peak)}</g>` + c('M0 72H116M0 80H116M0 90H116M0 101H116M0 112H116', 2.200) + l('M0 64H116', 1.600);
    },
  },
  // Two banks, one line between them.
  crossing: {
    size: [148, 84],
    ink: 'teal',
    edge: 'M4 20H40V76H4ZM108 20H144V76H108ZM40 40H108V56H40Z',
    draw: () => k('M4 14Q24 8 32 24Q28 34 38 44Q30 58 36 76H4ZM144 10Q122 14 116 26Q122 38 110 50Q118 62 112 78H144Z') + c('M12 26L20 34M12 44L22 50M136 28L126 36M136 50L124 56', 2) + `<path d="M40 46Q58 30 74 46T108 44" fill="none" stroke="currentColor" stroke-width="2.600" stroke-dasharray="1 6" stroke-linecap="round"/>` + k('M60 60Q66 65 72 65H84Q91 65 97 58Q95 71 86 72H72Q63 71 60 60Z') + l('M78 65V54', 4) + k('M78 53a4 4 0 1 1 .1 0Z'),
  },
  'four-ghats': {
    size: [104, 104],
    ink: 'forest',
    edge: 'M52 4L100 52L52 100L4 52Z',
    draw: () => [0, 90, 180, 270].map((r) => at(52, 52, r, k('M0-48Q11-34 11-22Q11-12 6-6H-6Q-11-12-11-22Q-11-34 0-48Z') + c('M0-40V-12M-6-26H6M-6-17H6', 1.800))).join('') + w('M52 45a7 7 0 1 1-.1 0Z') + k('M52 49a3 3 0 1 1-.1 0Z'),
  },
  // Clockwise, as it should be.
  'island-kora': {
    size: [116, 116],
    ink: 'madder',
    edge: 'M58 4A54 54 0 1 1 57.900 4Z',
    draw: () => l('M58 9A49 49 0 1 1 16 33', 4) + k('M4 36L20 14L32 40Z') + k('M58 32L78 48L84 56H32L38 48ZM42 58H74V72H42ZM28 74H88Q86 84 74 84H42Q30 84 28 74Z') + w('M54 72V64Q54 60 58 60T62 64V72Z') + l('M58 32V25', 2.400) + k('M91 84Q97 88 103 86L112 74Q112 90 102 96Q94 96 91 84Z'),
  },
  'pagoda-kora': {
    size: [116, 104],
    ink: 'sepia',
    edge: 'M4 66Q4 40 58 40T112 66T58 98T4 66Z',
    draw: () => k('M58 6L62 24Q84 28 86 56H30Q32 28 54 24ZM24 58H92V64H24Z') + w('M52 56V44Q52 38 58 38T64 44V56Z') + [[14, 66, -30], [24, 80, -14], [42, 88, -4], [62, 90, 8], [80, 84, 18], [96, 74, 40]].map(([x, y, r]) => at(x, y, r + 90, k('M-3-5Q0-9 3-5Q4 0 2 4Q0 7-2 4Q-4 0-3-5Z'))).join(''),
  },
  // Three wheels, one feather.
  'soft-landing': {
    size: [140, 88],
    ink: 'indigo',
    edge: 'M4 30H136V84H4Z',
    draw: () => k('M10 34Q12 27 28 28L74 30L112 26L120 8H130L128 32Q126 42 104 46L40 48Q14 46 10 34ZM46 18H92V23H46Z') + l('M54 23V30M84 23V30M40 48L36 58M66 47V58', 2.600) + k('M36 57a5 5 0 1 1 .1 0ZM66 57a5 5 0 1 1 .1 0Z') + w('M22 34Q24 31 32 32V38H22Z') + l('M4 68H112', 2.400) + k('M136 56Q138 74 116 78Q100 80 88 86Q96 68 112 62Q124 60 136 56Z') + c('M94 82Q112 72 130 61M108 74L110 66M116 71L120 64', 1.400),
  },
  'all-rings': {
    size: [132, 96],
    ink: 'ochre',
    edge: 'M4 48A26 34 0 1 1 4 49Z',
    draw: () => [[28, 54, 22, 32, 5], [62, 46, 17, 25, 4], [90, 38, 12, 18, 3.4], [110, 31, 8, 12, 2.8], [124, 26, 5, 7, 2.2]].map(([x, y, a, b, s]) => l(`M${x} ${y - b}A${a} ${b} 0 1 1 ${x - 0.1} ${y - b}Z`, s)).join('') + `<g stroke="#fff" stroke-width="5" paint-order="stroke">${k('M0 90L22 66L12 58L18 54L32 60L44 49Q51 46 49 53L38 66L44 82L39 87L28 73Z')}</g>`,
  },
  // Low over the lake, wing-tips dry.
  kingfisher: {
    size: [148, 96],
    ink: 'teal',
    edge: 'M4 44L52 34L70 4L104 30L144 40L104 60L60 66Z',
    draw: () => k('M2 47L46 40Q50 28 64 30Q66 12 88 2Q92 18 86 32Q112 34 144 22Q128 42 104 50Q80 62 58 56Q48 54 46 46Z') + w('M56 37a3 3 0 1 1 .1 0Z') + c('M70 30Q76 20 84 14M76 32Q82 24 88 20M94 40Q112 40 126 34M92 45Q106 47 116 44M54 50Q62 54 74 52', 1.700) + l('M10 76Q26 70 42 76T74 76T106 76T138 76M34 88Q48 82 62 88T90 88T116 88', 2.600),
  },
  'long-climb': {
    size: [120, 132],
    ink: 'forest',
    edge: 'M4 128L60 6L116 128Z',
    draw: () => k('M60 4L118 128H2Z') + c('M20 124Q60 116 92 118Q108 114 84 106Q44 104 36 98Q30 90 62 88Q88 86 84 78Q74 72 56 72Q44 68 58 62Q74 58 70 52Q62 48 62 40', 4) + k('M60 46a4.500 4.500 0 1 1 .1 0Z') + w('M60 20L66 34H54Z') + l('M60 4V-2', 2.400),
  },
  // Nothing happening, on purpose.
  'still-minute': {
    size: [128, 96],
    ink: 'violet',
    edge: 'M4 88Q30 60 64 62T124 88Z',
    draw: () => k('M4 92Q30 62 66 62T124 92Z') + k('M57 43a9 9 0 1 1 .1 0ZM46 66Q42 46 56 44Q72 44 72 64Q86 62 90 70L46 72Z') + c('M52 58Q58 64 68 66', 1.600) + l('M84 34Q90 30 96 34T108 34M94 22Q100 18 106 22M92 46Q96 44 100 46', 2.200) + k('M14 76L20 60L26 76ZM100 78Q104 68 110 78Z'),
  },
  'slippery-jump': {
    size: [112, 128],
    ink: 'ochre',
    edge: 'M8 116Q4 98 30 94T84 94T104 116Q80 126 56 126T8 116Z',
    draw: () => k('M8 116Q4 98 30 95T84 95T104 116Q80 126 56 126T8 116Z') + c('M22 106Q50 98 88 104', 2) + k('M58 25a9.500 9.500 0 1 1 .1 0Z') + l('M58 28V48L42 60L34 52M58 48L74 58L84 50', 7) + l('M58 32L38 22M58 32L80 20', 5) + l('M36 80V72M56 82V70M76 80V72', 2.600),
  },
  // Palms together, outside the gate.
  namaste: {
    size: [96, 128],
    ink: 'madder',
    edge: 'M48 4Q58 6 60 40Q66 70 82 86L66 124H30L14 86Q30 70 36 40Q38 6 48 4Z',
    draw: () => k('M46.500 6Q38 8 36 42Q32 64 14 84L32 122H46.500ZM49.500 6Q58 8 60 42Q64 64 82 84L64 122H49.500Z') + c('M42 20V54M54 20V54M40 60Q38 76 32 86M56 60Q58 76 64 86M24 104L42 98M72 104L54 98', 1.700) + l('M22 34L12 28M20 48H8M74 34L84 28M76 48H88', 2.600),
  },
  // One hand up, and another one back.
  'wave-back': {
    size: [140, 116],
    ink: 'teal',
    edge: 'M6 50Q40 6 66 50V112H20ZM134 40Q100 2 74 44V104H120Z',
    draw: () => {
      const hand = k('M22 112V84Q12 74 8 58Q8 52 14 54L22 66V24Q23 18 28 24L30 52V14Q32 8 37 14L38 50V18Q41 12 45 18V52L49 28Q53 24 55 30L52 74Q50 84 48 88V112Z') + c('M24 74Q36 66 47 72M28 84Q34 80 38 84', 1.600);
      return at(4, 2, -8, hand) + `<g transform="translate(138 -6) rotate(8) scale(-.92 .92)">${hand}</g>` + l('M62 20Q68 14 74 20M60 8Q68 0 77 8', 2.600);
    },
  },
};

/**
 * A stamp's drawing as an SVG element's markup, `wear` (0–2) picking how the ink took. No hand presses evenly: a few
 * drops land beside it, and sometimes a corner of the block leaves its line. The name is always written next to it,
 * so a screen reader needs nothing from here.
 */
export function stampSvg(id: string, n: Names, wear = 0, date?: string): string {
  const a = STAMPS[id];
  const [W, H] = a.size;
  let seed = [...id].reduce((h, ch) => (h * 31 + ch.charCodeAt(0)) >>> 0, 7);
  const roll = () => ((seed = (seed * 1103515245 + 12345) >>> 0) >>> 8) / 0x1000000;
  let drops = '';
  for (let i = 0; i < 6; i++) {
    const side = roll() * 4, along = roll(), r = 0.5 + roll() * 1.1;
    const [x, y] = side < 1 ? [along * W, 1] : side < 2 ? [W + 1, along * H] : side < 3 ? [along * W, H + 1] : [0, along * H];
    drops += `<circle cx="${x.toFixed(1)}" cy="${y.toFixed(1)}" r="${r.toFixed(1)}"/>`;
  }
  const rim = roll() < 0.45 ? `<path d="M-2 ${H * 0.72}V${H + 2}H${W * 0.3}" fill="none" stroke="currentColor" stroke-width="1" stroke-dasharray="11 4 3 6" opacity=".5"/>` : '';
  return `<svg class="stamp" viewBox="-3 -3 ${W + 6} ${H + 6}" style="--w:${W};--h:${H};color:${INKS[a.ink]}" fill="currentColor" aria-hidden="true"><g filter="url(#stamp-ink-${wear % 3})">${a.draw(n, date)}${drops}${rim}</g></svg>`;
}

/** The empty place a stamp leaves in the book: its edge in pencil. */
export function edgeSvg(id: string): string {
  const [W, H] = STAMPS[id].size;
  return `<svg class="stamp-edge" viewBox="-3 -3 ${W + 6} ${H + 6}" style="--w:${W};--h:${H}" aria-hidden="true"><path d="${STAMPS[id].edge}"/></svg>`;
}

/**
 * How ink takes on paper: edges that wander a little, white cuts gone back to paper (their red, green and blue add up
 * to 3, no ink's to more than 1.05), ink squeezed out to the rims, thin patches, specks. Put once in the page.
 */
export const INK_FILTERS = `<svg class="stamp-filters" width="0" height="0" aria-hidden="true"><defs>${[3, 11, 27]
  .map(
    (seed, i) => `<filter id="stamp-ink-${i}" x="-4%" y="-4%" width="108%" height="108%" color-interpolation-filters="sRGB">
<feTurbulence type="fractalNoise" baseFrequency=".09" numOctaves="2" seed="${seed}" result="a"/>
<feDisplacementMap in="SourceGraphic" in2="a" scale="1.7" xChannelSelector="R" yChannelSelector="G"/>
<feColorMatrix type="matrix" values="1 0 0 0 0 0 1 0 0 0 0 0 1 0 0 -.51 -.51 -.51 1.53 0" result="b"/>
<feGaussianBlur in="b" stdDeviation="1.7" result="deep"/>
<feComposite in="b" in2="deep" operator="arithmetic" k1="-.34" k2="1.17" result="c"/>
<feTurbulence type="fractalNoise" baseFrequency=".55" numOctaves="2" seed="${seed + 1}" result="n"/>
<feColorMatrix in="n" type="matrix" values="0 0 0 0 1 0 0 0 0 1 0 0 0 0 1 0 -6 0 0 4.85" result="specks"/>
<feTurbulence type="fractalNoise" baseFrequency=".014" numOctaves="2" seed="${seed + 2}" result="m"/>
<feColorMatrix in="m" type="matrix" values="0 0 0 0 1 0 0 0 0 1 0 0 0 0 1 0 0 -2.1 0 2.05" result="thin"/>
<feComposite in="c" in2="specks" operator="in" result="d"/><feComposite in="d" in2="thin" operator="in"/></filter>`,
  )
  .join('')}</defs></svg>`;
