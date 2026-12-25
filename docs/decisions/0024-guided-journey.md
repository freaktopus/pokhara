# 0024: Saptara is a guided journey through Nepal

- **Status:** Superseded by [0025](0025-open-world-no-longer-developed.md)
- **Date:** 2026-12-22
- **Supersedes:** [0018](0018-open-world-sandbox.md)

## Context
The open world of 0018 asked for whole cities of equal detail and for fighting, police and weapons. The owner now wants a walkthrough with a storyline that takes everyone to Nepal's famous places, steered by the player's own choices, with riding, flying and the small games kept as parts of it.

## Decision
- **A story of seven pages, one for each province**, from Grandmother's notebook. Pokhara comes first.
- **Choices steer it.** Each leans to people, mountains or stories; the lean and what was done change who says what, what is offered next and how it ends. No choice is wrong, a lost game counts as played, nothing ends the story.
- **The story is data** (`content/story/`), walked by a pure function (`src/core/story/graph.ts`). A test walks every path. It touches the engine only through what the page already uses.
- **One clear next step**, and "Take me there" from anywhere.
- **People talk in a living city.** The ride isn't paused during a scene: a paused engine draws nothing, so it could neither turn the camera to the speaker nor move the water behind them. Only the player's controls are put down.
- **The computer says it is the computer** when it plays in place of a person.
- **Only the progress is kept**, on the player's own device: the step, the choices, the facts they left behind. Nothing is sent.
- **Few places, each as it really is.** Nothing is built where the path doesn't pass or look.

## Consequences
- No weapons, fighting, police or wanted level. The rules for religious sites stand: they are looked at, never played in.
- After a chapter, and beside its goals, Pokhara stays open to ride.
- Every line needs both languages, and a native speaker's review before it ships.

## Alternatives considered
- **Whole cities with the story on top:** six more cities of Pokhara's size, and the open world the owner no longer wants.
- **Pictures and choices, little 3D:** quick, but throws away riding and flying, the best part today.
