# Seven stars: the direction

**Status:** the page (title, map, word, mark) is built; the ride's screens follow. Tokens are the first block of `:root` in `src/ui/landing/landing.css`. Settings live in the top right corner, under the same gear, everywhere.

**The feeling, in one sentence:** you wake before everyone else, by still water, and the day begins for you.

*Sapta* is seven, *tara* is star. The word SAPTARA has seven letters, Nepal has seven provinces, and read west to east the open one, Gandaki, is the fourth: the T, in the middle. The word itself is the map of what is open.

## Who is here, and what the first ten seconds owe them

| Who | What they should feel |
| --- | --- |
| A teenager in Pokhara, on an old laptop | "That is *our* mountain, and it looks like the big games." Pride, then speed: it plays now. |
| A Nepali abroad | The lake at dawn, their own script at full size. A catch in the throat before a button. |
| A parent with a child | Calm, safe, no shouting. The child can find the one thing to press. |
| A stranger who has never heard of Pokhara | "Wait, was that water?" One surprise, then a wish to stand there. |

## What we take from the study (principles only)

- A title picture should state the whole idea without words, and may be worth sitting with before anything is asked.
- The move from title to play should be one unbroken shot.
- An interface shows what helps now, then leaves. Showing the way in the world or along a path beats a crowded frame.
- Painted mountain panoramas put lowland at the feet and peaks at the horizon, and bend the truth to be clearer.
- Relief is modelled by light: warm on the faces that see the sun, cool in shadow, and least contrast in the lowest valleys.
- In a paubha the eyes are painted last; that is when the picture comes alive. So the one accent arrives last.
- Dhaka weaving builds its pattern from the structure of the cloth. Ornament that is not structure is trim.

## Composition: the lake that was the sky

1. Stars. Something dark blocks some of them. It could be letters, upside down.
2. A star falls and lands: rings spread. It was never the sky, it was Phewa.
3. The camera lifts. The first light touches Machhapuchhre's tip and runs down the real ridges, by each slope's true angle to the sun. That is the download. The word stands behind the mountain and catches the same light.
4. A boat crosses, small. Then, last, one thing to press.

One focal point at each moment, extreme scale (a word the width of the range, a person the height of a letter's serif), and two thirds of the frame kept quiet.

## Structure: things hang from a line

Devanagari letters hang from a headline. So do our names, bearings, lists and choices. The line and every plate is cut at the angle of the reed pen that draws the wordmark (31°), and finished in the gloss (below). There are no cards. In the ride, the headline is the compass: places hang from it where they really are.

## The mark

The Devanagari seven, ७, in one stroke of the pen, holding a star as its eye. The star is a dot of the same pen, a cut square. Lit means open, ready or here. In Devanagari text a dot above a letter changes how it is read, so the star never floats over the Nepali wordmark.

## Colour: "First light"

Sampled from photographs of dawn above Pokhara, defined in OKLCH, about 80 parts ground, 15 ink, 5 accent.

| Role | Value | Why |
| --- | --- | --- |
| Ground | `oklch(.185 .012 305)` | The hills before the sun: almost black, with plum in it, not navy |
| Surface | `oklch(.265 .018 320)` | The same shade where some light reaches |
| Ink | `oklch(.945 .014 60)` | Snow that has seen the sun |
| Quiet ink | `oklch(.78 .022 350)` | Snow in shade |
| Laliguras | `#b5143a` (`--laliguras`) | The body of the one main action, under the gloss: the rhododendron in full flower |
| Rhododendron | `oklch(.77 .128 25)` | A small lit mark or an alert, on a dark ground (`--accent`) |
| Marigold | `oklch(.77 .128 78)` | Rewards and rupees |
| Lake | `oklch(.77 .128 195)` | Water, travel, the map |
| Terrace | `oklch(.77 .128 145)` | Done, friends |
| Warning | `oklch(.88 .13 98)` | Far from the accent for every kind of colour vision, always with a word |

The last four are one set: the same lightness and strength, so none shouts over another, and since they are alike in grey a word or a shape always says it too. Each has at least 8:1 on the ground. The page itself is about 60 parts scene, 30 lake teal and 10 accent, and it ends in morning light, never in the dark.

Over the ride, small text always sits on a solid plate: bare ink fails on a noon sky in every palette we tried.

Photographs sampled (Wikimedia Commons, not shipped): Phewa Lake-Pokhara 05 and Sarankot sunrise (4), CC BY-SA 4.0; Pokhara-Sarangkot-08-Morgendaemmerung-2015-gje and -16-Machhapuchhre-Fishtail-2015-gje, CC BY-SA 4.0; Phewa Lake Pokhara Lakeside, CC BY-SA 4.0; Phewa Lake (फेवा ताल) Sunset View 2158, CC BY-SA 4.0; Sarangkot,Pokhara,Nepal, CC BY 4.0.

## Finish: the gloss

The owner asked on 22 December for everything to be glossy and professional. This replaces the older rule against gradients, highlights and glows. The finish is lacquer over a deep colour, lit from above: one bright line along the top edge, a soft highlight falling from it, the colour at its fullest behind the words, a darker foot with a little light bounced back, and a shadow under the whole.

It is one system in `landing.css`; don't make a second one.

| Piece | Use |
| --- | --- |
| `.gloss` | On the shape that is painted, whatever its cut (`clip-path`) or radius. Dark plum: panels, plates, ordinary controls |
| `.gloss.is-main` | Laliguras red with ivory words: the one main action of a screen |
| `filter: var(--gloss-cast)` | The shadow. It goes on the *parent*, because a cut shape clips its own. Not on something that moves every frame |
| `--gloss-body` | The colour under the lacquer. Set it for another colour, and keep it deep: `--gloss-ink` needs 4.5:1 on it in every state |
| `--gloss-shine` | How much light it catches, 0 to 1. States change only this |
| `--gloss-ink` | The words on it |

States come with the class, when the control (`button`, `a`, `label`) is the glossy shape or its direct parent: **hover** catches more light, **press** turns away from it and sinks, **disabled** (`disabled` or `aria-disabled="true"`) goes grey and matt. A control may also rise 2 px on hover and sink 2 px on press. **Focus** stays the ivory line with a dark edge, following the cut. With reduced motion the light changes at once.

Example: `<button class="enter-play"><span class="gloss is-main">Play</span></button>`, with the cut on the span and the cast on the button.

The highlight never reaches further than 5 rem, so a tall panel has it only at its head. On `.is-main` it ends above the middle (`--gloss-reach`), so the words keep 4.5:1 at rest, on hover and pressed: keep them in the middle of the shape. A cut control needs the inner span, or its focus ring is clipped away.

## Type

The wordmarks are drawn, not set: one flat pen cut the Devanagari way, so strokes rising to the right swell in both scripts and the Latin has a Nepali accent. Place names and numerals: Yatra One, whose pen agrees. Every sentence: the reader's system face, with Nepali set larger and more open.

## Motion

Weight and intent. Anticipate (the star brightens), act fast, settle slowly. Light moves like the sun, one way. From dawn to full morning takes the front page two and a half seconds. Nothing loops for decoration except water. With reduced motion the sunrise is a still that steps with the download.

## Sound

Silent until a gesture. Then the lake, close; one paddle; the first bird as the tip lights; the ghantee once, when Play appears.

## Never

See-through glass behind text. Pill buttons. Gradient text. A second kind of gloss, or a glow that is not light falling on something. Small capitals as labels. Trim made of flags or weave. Three equal boxes. A spinner. Two accents in one view. Nepali as a caption under English. A second question before the first ride.
