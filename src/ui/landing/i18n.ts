import type { Lang } from './data';

const en = {
  name: 'Pokhara',
  title: 'Pokhara: an open world by the lake',
  play: 'Play',
  loading: 'Loading {percent}%',
  almost: 'Almost ready',
  toMap: 'Map of Nepal',
  toLake: 'Back to the lake',
  settings: 'Settings',
  sound: 'Sound',
  hear: '♪ Tap for sound',
  music: 'Music',
  effects: 'Effects',
  meet: 'Sign in to ride with others',
  pokhara: 'Pokhara',
  lakeside: 'Lakeside',
  place: '{city}, Nepal',
  daybreak: 'Getting {city} ready, {percent}%',
  held: 'You set off as soon as it is ready, {percent}%',
  loadingMap: 'Unrolling the map of Nepal…',
  mapLabel: 'The seven provinces of Nepal, west to east',
  openHere: 'Open: {city}',
  inProvince: '{province} Province. {about}',
  rideIn: 'Go down to {city}',
  startElsewhere: 'Start somewhere else',
  back: 'Back to Nepal',
  photo: 'Photo',
  creditsLabel: 'Credits',
  credits: 'Voice: Ampixa (AI-generated speech). Imagery: ESA WorldCover 2021, Copernicus Sentinel-2. Heights: Copernicus, SRTM. Map data: USGS, Survey Department of Nepal, © OpenStreetMap contributors',
  error: "Couldn't load {city}. Check your connection and try again.",
  mapError: "Couldn't load the map. Check your connection and try again.",
  retry: 'Try again',
  close: 'Close',
};

// Nepali strings: please have a native speaker review changes.
const ne: Record<keyof typeof en, string> = {
  name: 'पोखरा',
  title: 'पोखरा: तालको छेउको खुला संसार',
  play: 'खेलौँ',
  loading: 'तयार हुँदैछ {percent}%',
  almost: 'लगभग तयार',
  toMap: 'नेपालको नक्सा',
  toLake: 'तालमा फर्कौँ',
  settings: 'सेटिङ',
  sound: 'आवाज',
  hear: '♪ आवाज सुन्न थिच्नुहोस्',
  music: 'सङ्गीत',
  effects: 'प्रभाव ध्वनि',
  meet: 'अरूसँग घुम्न साइन इन गर्नुहोस्',
  pokhara: 'पोखरा',
  lakeside: 'लेकसाइड',
  place: '{city}, नेपाल',
  daybreak: '{city}मा उज्यालो हुँदैछ, {percent}%',
  held: 'उज्यालो हुनेबित्तिकै निस्किन्छौँ, {percent}%',
  loadingMap: 'नेपालको नक्सा खुल्दैछ…',
  mapLabel: 'पश्चिमदेखि पूर्वसम्म नेपालका सात प्रदेश',
  openHere: 'खुला: {city}',
  inProvince: '{province} प्रदेश। {about}',
  rideIn: '{city} झरौँ',
  startElsewhere: 'अर्कै ठाउँबाट सुरु गरौँ',
  back: 'नेपालमा फर्कनुहोस्',
  photo: 'तस्बिर',
  creditsLabel: 'श्रेय',
  credits: 'आवाज: Ampixa (AI ले बनाएको)। भू-उपग्रह चित्र: ESA WorldCover 2021, Copernicus Sentinel-2। उचाइ: Copernicus, SRTM। नक्सा तथ्याङ्क: USGS, नापी विभाग, © OpenStreetMap योगदानकर्ता',
  error: '{city} लोड हुन सकेन। इन्टरनेट जडान जाँचेर फेरि प्रयास गर्नुहोस्।',
  mapError: 'नक्सा लोड हुन सकेन। इन्टरनेट जडान जाँचेर फेरि प्रयास गर्नुहोस्।',
  retry: 'फेरि प्रयास गर्नुहोस्',
  close: 'बन्द गर्नुहोस्',
};

export type StringKey = keyof typeof en;
export const STRINGS: Record<Lang, Record<StringKey, string>> = { en, ne };

export function t(lang: Lang, key: StringKey, vars: Record<string, string> = {}): string {
  return STRINGS[lang][key].replace(/\{(\w+)\}/g, (_, k: string) => vars[k] ?? '');
}

/** A number in the reader's own numerals. */
export const digits = (lang: Lang, n: number | string): string => (lang === 'ne' ? String(n).replace(/\d/g, (d) => '०१२३४५६७८९'[Number(d)]) : String(n));
