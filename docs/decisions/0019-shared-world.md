# 0019: Saptara is a shared world for all ages, on our own Rust server

- **Status:** Accepted
- **Date:** 2026-11-27
- **Changes:** [0018](0018-open-world-sandbox.md) (combat, crime and police are dropped; multiplayer moves from "last" to now)

## Context
The maintainer wants Saptara to become a persistent, shared virtual world grounded in real Nepal: players on the same server see and meet each other, walk around together, chat, play location-based multiplayer activities and compete for points and in-game rupees. Planes fly only from airports. Decided on 2026-11-27: it is for everyone, kids included; combat is dropped; servers run locally for now; players sign in with a username and password.

## Decision
- **All ages, safe chat.** Players talk by choosing ready-made phrases (`content/phrases.json`, Nepali and English) and emotes. No typed chat. Player names pass a character rule and a word filter.
- **No weapons, crime or police.** Fun comes from exploring, minigames, races, flying and meeting people. Religious sites stay calm (rule 12).
- **Worlds.** One server process hosts several named worlds (`content/worlds.json`); a player picks one and meets whoever is in it.
- **Our own server, in Rust** (`engine/server`), sharing `engine/sim` with the game. WebSocket with JSON messages (`docs/specs/shared-world.md`). It relays poses, phrases and emotes, and it alone keeps accounts, rupees and scores (SQLite), checking every score against plausible bounds so the browser can't simply award itself rupees. It runs on the developer's machine for now; hosting comes later.
- **Accounts:** username and password (Argon2 hashes), a session token, rupees and best scores stored on the server.
- **Planes from airports only.** Flying your own plane or riding as a passenger starts at an airport; a crash puts you back at the airport you left from.

## Consequences
- New server-side dependencies (tokio, tokio-tungstenite, serde, serde_json, rusqlite with bundled SQLite, argon2), native only: nothing is added to the browser download.
- Positions are relayed, not authoritative: someone could fake where they stand, but not their rupees. Good enough among friends; revisit before public servers.
- Safe chat limits what people can say; that is the point for an all-ages world.

## Alternatives considered
- **Typed chat for 13+ / both modes:** livelier, but needs moderation and age checks.
- **Cloudflare Durable Objects:** no machine to run, but TypeScript only, so no shared Rust logic.
- **Guest-only play with rupees in the browser:** trivial to fake.
