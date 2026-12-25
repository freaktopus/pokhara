# In the ride: the gear, the keys and the chart

**Status:** the settings, pause, key and credits pages, the map and the family of plates and buttons are built. Still to come: the first five minutes. Colours, type, the 31° cut and the gloss come from [Seven stars](seven-stars.md); the code is `src/core/menu.ts`, `keys.ts`, `map.ts`, `chart.ts` and `places.ts`.

## Where things are, and why

- **Top right, always:** the gear. In the ride and in every page that opens over it, in the same spot. It opens the settings; Esc opens the pause page, which leads to them too. While a page is open the gear is a cross and closes it: one way out, where the way in was. Beside it hang the other things to do: the passport, the scores, talking.
- **Bottom left:** the chart under a lens. It turns with you, so left on it is left on the road. Press it, or M, and it opens into the whole city, north up. OpenStreetMap's credit stands under it; every other source is named in full under Settings, Credits.
- **Bottom right:** the speed.
- **The middle and the bottom are empty.** A key is named once, when it first matters, and never again after it is used. F1 or ? shows every key, the ones for what you are driving first.

## Five tasks

Counted as clicks and key presses, from riding to done.

| Task | Before | Now |
| --- | --- | --- |
| Open the settings | 1, graphics only; sound was on the front page | 1, all of them |
| Find the horn's key | 0, in a row of up to nine hints that never left; other keys were listed nowhere | 1 (F1), every key |
| Go to Sarangkot | 2 | 2 with the quick choice; by name M, /, a few letters, Enter, Enter |
| Set a waypoint | 3 | 2 (M, right click or long press); 3 with the place's card |
| Change the language | leave the ride, switch, come back in and load again | 2, and the ride goes on where it was |

## What each decision rests on

Only pages that were opened and read are listed. *Judgement* means no source was found or read.

| Decision | Because | Source |
| --- | --- | --- |
| No key does anything while typing | Single-letter shortcuts must not fire from speech or typing | WCAG 2.2, 2.1.4 Character Key Shortcuts |
| Gear and close in one place on every page; keys always under F1 and ? | Help belongs in the same relative place on each page | WCAG 2.2, 3.2.6 Consistent Help |
| One hint when it first matters, instead of a row or a tour | Tutorials up front interrupt, are soon forgotten and do not make people faster; help pulled at the moment of need does | nngroup.com, Onboarding Tutorials vs. Contextual Help |
| Empty middle and foot of the screen | Needless elements slow people down | nngroup.com, Minimize Cognitive Load |
| Every key stays in a list that can be opened any time | Players return after weeks and need the controls again | gameaccessibilityguidelines.com, full list |
| Words beside the icons, except the gear, which has a name on hover and for screen readers | Few icons are understood without a label | nngroup.com, Icon Usability |
| Targets of 44 px or more | A finger is not a mouse | WCAG 2.2, 2.5.5 Target Size (Enhanced) |
| "Leave the ride", not "Back to Nepal" | A label has to say what happens; the rider is already in Nepal | Judgement |
| Only OpenStreetMap's credit in view, the rest in the menu and CREDITS.md | A game may credit in its view and on a credits page; the other licences ask for the notice, not for a place | osmfoundation.org, Attribution Guidelines; CC BY 4.0, 3(a)(2); the Copernicus WorldDEM-30 licence |
| Every press shows and sounds at once | Under 0.1 s feels like one's own doing | nngroup.com, Response Times: The 3 Important Limits |
| Radar turns with you, full map stays north up | Turning matches the view ahead; a fixed north helps you learn the place | ntrs.nasa.gov/citations/19910046677 (abstract) |
| Lowlands pale and nearly without shading, relief strong only on slopes | Names and roads sit on the lowlands and must stay readable | Patterson and Jenny, Cartographic Perspectives 69 |
| Signs differ by shape as well as colour; names on the map itself, not in a key | People who see fewer colours cannot match a colour to a legend | jfly.uni-koeln.de/color |
| Signs, route and friends at least 3:1 on the paper, all with a light or dark edge | Graphics needed to understand must stand out | WCAG 2.2, 1.4.11 Non-text Contrast |
| Buttons for closer, further and "where am I", and arrow keys to move | Not everyone can drag | WCAG 2.2, 2.5.7 Dragging Movements |
| Down arrow goes from the search into the list, Enter takes the first | What keyboard and screen reader users expect of a search with a list | ARIA Authoring Practices, Combobox |
| Openings do not move when the system asks for less motion | Movement can make people ill | WCAG 2.2, 2.3.3 Animation from Interactions |
| Search forgives spelling (Phewa, Fewa; Sarangkot, Sarankot) and takes both scripts | Nepali has no single Latin spelling | Judgement |
| A place not yet found shows a ring and its riddle, never its name | Finding it is the game | Judgement |
| Map opens out of the radar, the sheet out of the gear | It says where it came from and where it goes back to | Judgement |
| A paper map in daylight colours; the radar dimmed at night | A thing to hang on a wall, which must not dazzle in a dark street | Judgement |

## One family of shapes

| Shape | For | Drawn as |
| --- | --- | --- |
| Plate with a slanted end | Something that is so: the hour, who is here, the speed, a message | `.gloss`, the end cut at the pen's angle |
| Plate with a clipped corner | A button that is always there: the gear, the passport, scores, talk, the map's tools | `.gloss` |
| Sheet under a line | A panel: menu, talk, scores, airport, sign-in, a place's game | `.gloss` with little shine, 3 px of ivory along the top |
| Words under a line | A second choice; the line is drawn as you reach | no plate |
| Red plate | The one main action of a sheet, or the throttle under the thumb | `.gloss.is-main` |
| Round plate | A thumb's button | `.gloss` |
| Key | A key to press | `kbd` |

The passport's slip is a leaf of its own paper, cut and hung in the same way.

## Every transition

With reduced motion each is instant. Closing is faster than opening, and the ride goes on at once.

| From | To | Time | Easing | Behind it |
| --- | --- | --- | --- | --- |
| Gear, Esc or F1 | Sheet, a circle out of the gear | 260 ms | `(0.22, 0.8, 0.24, 1)` | the ride pauses |
| Sheet | Ride, back into the gear | 150 ms | ease-in | the ride goes on at the start |
| One page of the sheet | Another | none | | |
| Radar or M | Full map, a circle out of the radar | 320 ms | `(0.2, 0.7, 0.2, 1)` | the ride pauses, the city is painted |
| Full map | Ride, back into the radar | 200 ms | `(0.5, 0, 0.8, 0.4)` | the ride goes on at the start |
| A place in the list | Its spot on the map | 320 ms | cubic out | the painted map slides, then is drawn sharp |
| Go there now | The place | 220 ms to dark, then as long as the place takes | ease | the streets there are built |

## Colours by job

Marigold: what you were given (rupees, stamps). Teal: water, travel, the map. Rhododendron: the one alert, and the way to go. Terrace green: friends and done. On the dark ground they measure 10.1, 9.5, 8.0 and 9.9 to 1. On paper, darker ones: ink 12.7, quiet names 5.3, route 5.3, friends 5.3, water names 4.7 on water. No one of them says anything alone: the route is a line, friends are ringed dots with names, the waypoint is a flag.
