// The way from the page to the street, shown while the engine starts. Starting it holds the page's own thread for
// seconds at a time, so the scene here is one still picture, and everything that moves in it moves by CSS transforms
// alone: the browser's compositor carries on with those whatever the page is doing.

const BIRD = '<svg class="veil-bird" viewBox="0 0 40 16"><path d="M1 9C8 1 15 2 20 9C25 2 32 1 39 9C32 5 25 6 20 13C15 6 8 5 1 9Z"/></svg>';

// A small twin-propeller aeroplane on its way to the airport, too far to read a name on.
const PLANE = '<svg class="life-plane" viewBox="0 0 120 40"><path fill="#f4f6f8" d="M4 21C10 16 22 15 34 15L88 15 104 3 111 3 107 17 113 20C108 24 96 26 84 26L26 26C14 26 5 25 4 21Z"/><path fill="#aab4c2" d="M6 23C22 26 60 24 112 20 106 25 96 26 84 26L26 26C14 26 7 25 6 23Z"/><path fill="#d9dee6" d="M44 13L70 13 66 17 48 17Z"/><path fill="#c3cbd6" d="M36 17C40 14 54 14 60 18 54 22 40 22 36 20Z"/><path fill="#3b4658" d="M9 18L15 16.500 17 19 9 20Z"/><path stroke="#4b5668" stroke-width="1.400" stroke-dasharray="1.600 2.400" d="M24 19H34M62 19H88"/><path stroke="#8d97a6" stroke-width="1" opacity=".6" d="M35 9V28"/></svg>';
/** What lives in the sky over the page and the way in: two flocks of birds, and now and then the aeroplane. */
const SKY_LIFE = `<div class="sky-life" aria-hidden="true"><div class="life-flock">${BIRD.repeat(5)}</div><div class="life-flock is-far">${BIRD.repeat(4)}</div><div class="life-fly">${PLANE}</div></div>`;

/** The place from the air, in daylight, closer and closer; mist, birds and the aeroplane go by. */
export function paintVeil(scene: HTMLElement): void {
  scene.innerHTML = `<div class="veil-push"></div><div class="veil-mist"></div><div class="veil-mist is-near"></div>${SKY_LIFE}`;
}
