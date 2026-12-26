# 0023: A two-wheeler that leans, on springs, with grip to lose

- **Status:** Accepted
- **Date:** 2026-12-22

## Context
The scooter turned its heading straight from the stick, sat glued to the terrain and gripped the same everywhere. It has to feel like a machine on a surface, and a ten-year-old must still ride it without falling over. A physics engine (0005) would bring about 1 MB of WebAssembly and a bike that needs a balancing controller before it can stand.

## Decision
Our own model in `engine/sim/src/scooter.rs`, 60 ticks a second, pure and repeatable:

- **Lean makes the turn.** The stick asks for a sideways push; the machine leans over for it as a damped spring would (about 0.4 s, slower at speed), and turn rate = g·tan(lean)/speed. Below walking pace the handlebar steers. Tipping in turns the bars the other way for a moment.
- **Two springs** (`spring.rs`), one a wheel, each carrying its share of the weight. Braking and pulling throw weight between them, so it dives and squats, and a wheel with no weight on it has no grip. Both can leave the ground.
- **One grip for each tyre**, shared between braking and turning (a friction circle), by surface and wetness (`surface.rs`).
- **The rider helps.** The model never leans further than the ground holds and eases the front brake before it locks. The rear brake is the player's: on dirt or in the wet it locks, the tail comes round, and letting go or steering into it brings it back. It never falls over.
- **An engine** (`motor.rs`): torque by revs through a belt drive, so revs, pull, engine braking and top speed belong together.
- **Speed breakers** lie on some lanes, placed from the road data by one function that the wheels and the drawing both use.

It is a 110 cc automatic, as it looks. The engine sound can follow its revs.

## Consequences
- Fast corners are wider than before: about 14 m in radius at 40 km/h, 32 m at 60 (since 0026 about 9 and 20: it turns 1.6 times as fast as its lean alone would). Players brake for corners. Top speed rises from 61 to about 80 km/h.
- 50 km/h to a stand is about 15 m dry; wet and dirt are clearly longer. Tests hold these numbers.
- The model is tuned by hand and checked against the textbook relations above, not against a measured scooter.
- The car (`car.rs`) uses the same springs, surfaces and engine: four springs, tyres that push by how far they point off their way, front-wheel drive, and a handbrake on Space that locks the rear. The driver helps here too: never more steering than the tyres can use, into a slide by themselves, brakes that don't lock. 50 km/h to a stand is about 12 m dry.
- Beginners get help from the rider's hands (`hands.rs`): with a house wall ahead that the present bend won't miss, they ease off, brake if they must and turn toward the open side; below 3 m/s they do nothing. Nosed up to a wall with the throttle held, a ride comes round and runs along it. With the handbrake pulled the car is all the player's.

## Alternatives considered
- **Rapier:** more download, and the riding feel would still have to be written.
- **A full tyre-slip bicycle model:** truer at the limit, but it falls over; keeping a child upright takes more code than the slide above.
