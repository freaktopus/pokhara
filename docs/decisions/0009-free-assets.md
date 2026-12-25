# 0009: Assets must be free to use; credit-only licences are fine

- **Status:** Accepted (decided by the maintainer)
- **Date:** 2026-11-22

## Context
Saptara is open source and built by many contributors, so every asset has to be one we may use, change and share. Licences with extra conditions (share-alike, non-commercial, no-derivatives) would limit how the game and its assets can be remixed. Licences that only ask for credit cost us a line in the credits.

## Decision
- **Third-party assets** (art, models, textures, fonts, sounds, images) must be free to use and to change. Allowed:
  - CC0 and public domain
  - licences that only ask for credit, such as CC BY and CC BY-IGO
  - SIL OFL for fonts
- **Not allowed:** share-alike (CC BY-SA), non-commercial (NC), no-derivatives (ND), paid or "editorial use only" licences, and anything with unclear terms.
- **Credit:** every third-party asset is listed in CREDITS.md with its author, source link and licence, and also shown in-game where the licence asks for it. The landing page links to CREDITS.md.
- **Derivatives:** deriving new assets from free ones is welcome. A derived asset keeps the original's licence and credit.
- **Photos:** must be taken by the contributor who adds them.
- **Our own work:** original art, models, photos and audio are released as CC0 1.0.
- **Map data:** OpenStreetMap (ODbL) and the Survey Department boundaries via OCHA HDX (CC BY-IGO) follow their own licences and attribution, like any data source.

## Consequences
- There are far more assets to choose from than with CC0 alone, as long as CREDITS.md stays complete.
- The landing page uses system fonts. Mukta (OFL) would be allowed, but every desktop OS already has a Devanagari face, and skipping it saves about 240 kB of download.
- Anyone can reuse a contributor's original work without conditions.

## Alternatives considered
- **CC0 only:** simplest, but it rules out many good CC BY assets.
- **Also allow CC BY-SA:** more assets again, but share-alike would bind every file we derive from them.
