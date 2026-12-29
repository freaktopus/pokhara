# Contributing

> **No further progress or upgrades will happen in this repository.** All future updates happen at **[play-nepal.vercel.app](https://play-nepal.vercel.app)**. Issues and pull requests may go unanswered: fork it and make it yours. What follows is how work was done while it was active.

Thanks for helping build Nepal's open world. This page explains how work moves through the project, so you can always tell what's happening, what's decided and what's free to pick up.

## Where to find things

| You want to know… | Look at |
| --- | --- |
| What Saptara is and the overall plan | [README.md](README.md) |
| What's done, in progress and next | [ROADMAP.md](ROADMAP.md) |
| What a feature must do | [docs/specs/](docs/specs/) |
| Why something is built a certain way | [docs/decisions/](docs/decisions/) |
| What changed recently | [docs/devlog/](docs/devlog/) |
| Rules for AI agents writing code | [AGENTS.md](AGENTS.md) |
| Something to work on | Issues labelled `good first issue` or `help wanted` |

## The workflow

Every change, big or small, follows these steps. Small changes can move through them quickly, but none of them get skipped.

### 1. Discuss: open an issue
Use one of the issue templates: **Feature**, **Bug** or **Tole content**. Say what you want and why. Check existing issues and decision notes first.

### 2. Decide: write a decision note (only when needed)
You need one if the change:
- changes the architecture or how modules talk to each other
- adds a new dependency
- changes a design pillar, a quality tier or a performance budget

Copy [docs/decisions/0000-template.md](docs/decisions/0000-template.md) to the next number, fill it in with status **Proposed**, and open a PR with only that note. It becomes **Accepted** when a maintainer merges it. Notes are never deleted. When one is replaced, mark it **Superseded by NNNN**.

### 3. Plan: make the issue buildable
Before anyone builds, the issue needs:
- a **Done when** list of checks someone else could verify
- a milestone (M0, M1, …)
- labels (see below)

When you start working on it, comment on the issue so nobody else does the same work.

> **For now:** while Saptara is pre-alpha, the maintainer commits straight to `main` and CI is paused. Run `npm test`, `npm run test:e2e` and `npm run budget` locally before pushing. After a change to what the game draws or downloads, also run `node tests/perf/weight.mjs` on the built page: under a minute, it says PASS or FAIL and names the heaviest things. Outside contributors still open a PR.

### 4. Build: one feature, one branch, one PR
- Run the game with `npm install`, `npm run engine:build` and `npm run dev` (Node 26 or newer, plus Rust and `wasm-bindgen-cli`). See the README for the setup and test commands.
- Branch names: `type/short-description`, for example `feat/scooter-controller`, `fix/chunk-seam`, `content/lakeside-tags`, `docs/adr-skyline`.
- Keep PRs small. If it's growing, split it.
- AI agents must follow [AGENTS.md](AGENTS.md).

### 5. Verify: show it works
Every PR uses the [PR template](.github/pull_request_template.md) and includes:
- passing unit tests and budget checks (CI runs them)
- Playwright screenshots from the standard spots for any visual change
- a note if you tested on the reference laptop

### 6. Review and merge
- At least one human review. Reviewers check the "Done when" list, the screenshots and the budgets.
- Squash-merge, with a commit title in [Conventional Commits](https://www.conventionalcommits.org) style: `feat(world): stream chunks around player`.
- The PR description says `Closes #123` so the issue closes itself.

### 7. Record: keep the trail up to date
- Tick the item in [ROADMAP.md](ROADMAP.md) in the same PR.
- Every push that passes CI updates the [live preview](https://github.com/freaktopus/pokhara).
- For anything players or contributors would care about, add a short note in `docs/devlog/YYYY-MM-DD-topic.md`: what changed, a screenshot, and what's next.

## Labels

| Label | Meaning |
| --- | --- |
| `type:feature`, `type:bug`, `type:content`, `type:decision`, `type:docs` | What kind of work it is |
| `area:core`, `area:world`, `area:buildings`, `area:render`, `area:physics`, `area:vehicles`, `area:traffic`, `area:missions`, `area:events`, `area:audio`, `area:ui`, `area:pipeline`, `area:debug` | Which module it touches |
| `tier:low`, `tier:medium`, `tier:high`, `tier:ultra` | Which quality tier it affects |
| `tole:<name>` | Content for one neighborhood, e.g. `tole:lakeside` |
| `good first issue` | Small, well-described, a good start |
| `help wanted` | Nobody's on it yet |
| `blocked` | Waiting on something; the issue says what |

## Content rules (for everyone)

- No real brand or business names. Shop signs use invented names.
- Nothing from any existing game: no assets, names, logos, fonts or trade dress, and no references to one.
- No data we can't redistribute.
- Blur faces and vehicle number plates in photos.
- No violence or chaos at temples, stupas or other religious sites.
- Third-party assets must be free to use: CC0, public domain, or a licence that only asks for credit (CC BY, SIL OFL for fonts). No share-alike, non-commercial or no-derivatives licences. Credit each one in [CREDITS.md](CREDITS.md) with its author, link and licence.
- Photos must be your own.

## Licensing of contributions

By contributing, you agree that your code is released under the [MIT license](LICENSE) (the final code licence is still open), and your own art, models, photos, audio and content under CC0 1.0. Anything derived from a third-party asset keeps that asset's licence and credit.
