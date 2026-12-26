// The credits page of the ride's menu (menu.ts). Only OpenStreetMap asks to be seen beside a map (its attribution
// guidelines); the others ask to be named, with their licence, where people can find it. Every asset is in CREDITS.md.

interface Credit {
  what: Readonly<Record<'en' | 'ne', string>>;
  /** In the owner's own words where the licence gives them: not translated. */
  who: string;
  licence: string;
  url: string;
}

// Nepali strings: please have a native speaker review changes.
export const CREDITS: readonly Credit[] = [
  { what: { en: 'Streets, water and buildings', ne: 'सडक, पानी र भवन' }, who: '© OpenStreetMap contributors.', licence: 'ODbL 1.0', url: 'https://www.openstreetmap.org/copyright' },
  { what: { en: 'More buildings and their heights', ne: 'थप भवन र तिनको उचाइ' }, who: 'Overture Maps Foundation, Google Open Buildings, Microsoft.', licence: 'ODbL 1.0', url: 'https://docs.overturemaps.org/attribution/' },
  {
    what: { en: 'Hills and mountains', ne: 'डाँडा र हिमाल' },
    who: 'Produced using Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018 provided under COPERNICUS by the European Union and ESA; all rights reserved. The organisations in charge of the Copernicus programme by law or by delegation do not incur any liability for any use of the Copernicus WorldDEM-30.',
    licence: 'Copernicus DEM',
    url: 'https://dataspace.copernicus.eu/explore-data/data-collections/copernicus-contributing-missions/collections-description/COP-DEM',
  },
  { what: { en: 'Colours of the land', ne: 'जमिनको रङ' }, who: '© ESA WorldCover project 2021 / Contains modified Copernicus Sentinel data (2021) processed by ESA WorldCover consortium. Colours adjusted.', licence: 'CC BY 4.0', url: 'https://creativecommons.org/licenses/by/4.0/' },
  { what: { en: 'Voice by Ampixa: the host and the street (AI-generated speech)', ne: 'आवाज: Ampixa, स्वागत गर्ने र सडकका मानिस (AI ले बनाएको)' }, who: 'Ampixa Nepali TTS; characters altered from a sample of OpenSLR 43, Google.', licence: 'CC BY-SA 4.0', url: 'https://creativecommons.org/licenses/by-sa/4.0/' },
  { what: { en: 'People, sounds, surfaces, plants and letters', ne: 'मानिस, ध्वनि, सतह, बिरुवा र अक्षर' }, who: 'Everyone whose work is in here, with each licence:', licence: 'CREDITS.md', url: 'https://github.com/freaktopus/pokhara/blob/main/CREDITS.md' },
];
