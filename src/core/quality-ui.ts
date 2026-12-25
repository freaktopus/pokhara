import './quality-ui.css';
import { LEVELS, quality, type Level } from './quality';

// The graphics setting as the player sees it: plain on purpose, and free to be moved or restyled. What a choice does
// is in quality.ts; this file only shows `quality.level` and calls `quality.set`.

type Lang = 'en' | 'ne';

// Nepali strings: please have a native speaker review changes.
export const QUALITY_TEXT: Record<Lang, Record<Level | 'quality' | 'slow' | 'open' | 'close', string>> = {
  en: { quality: 'Graphics', high: 'High', medium: 'Medium', low: 'Low', slow: 'Running slowly? You can choose Low in Settings.', open: 'Settings', close: 'Close' },
  ne: { quality: 'ग्राफिक्स', high: 'उच्च', medium: 'मध्यम', low: 'न्यून', slow: 'ढिलो चल्यो? सेटिङमा “न्यून” छान्न सक्नुहुन्छ।', open: 'सेटिङ', close: 'बन्द गर्नुहोस्' },
};

let rows = 0; // each row's radios are a group of their own

/** The settings row that picks the quality: on the front page's settings and in the ride's. */
export function qualityRow(): { el: HTMLElement; words: (lang: Lang) => void } {
  const el = document.createElement('div');
  el.className = 'setting';
  el.setAttribute('role', 'radiogroup');
  const name = document.createElement('span');
  const levels = document.createElement('span');
  levels.className = 'quality-levels';
  const group = `quality-${rows++}`;
  const picks = LEVELS.map((level) => {
    const input = Object.assign(document.createElement('input'), { type: 'radio', name: group, value: level });
    const word = document.createElement('span');
    const label = document.createElement('label');
    label.append(input, word);
    input.addEventListener('change', () => quality.set(level));
    levels.append(label);
    return { level, input, word };
  });
  const sync = () => picks.forEach((p) => (p.input.checked = p.level === quality.level));
  quality.onChange(sync);
  sync();
  el.append(name, levels);
  return {
    el,
    words(lang) {
      name.textContent = QUALITY_TEXT[lang].quality;
      el.setAttribute('aria-label', QUALITY_TEXT[lang].quality);
      for (const p of picks) p.word.textContent = QUALITY_TEXT[lang][p.level];
    },
  };
}

/** One quiet line for a ride that stays slow. `open` shows the settings; `done` hands the keys back to the ride. */
export function createSlowNote(open: () => void, done: () => void): { el: HTMLElement; slow: () => void; words: (lang: Lang) => void } {
  const el = document.createElement('div');
  el.className = 'game-slow gloss';
  el.hidden = true;
  el.innerHTML = '<p role="status"></p><button type="button"></button><button type="button">×</button>';
  const [settings, close] = el.querySelectorAll('button');
  settings.onclick = () => {
    el.hidden = true;
    open();
  };
  close.onclick = () => {
    el.hidden = true;
    done();
  };
  return {
    el,
    slow: () => (el.hidden = false),
    words(lang) {
      const w = QUALITY_TEXT[lang];
      el.querySelector('p')!.textContent = w.slow;
      settings.textContent = w.open;
      close.setAttribute('aria-label', w.close);
    },
  };
}
