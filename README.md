# Wakegap

A realistic air traffic control game with its own engine, to be written in [Rattle](https://github.com/anthropics/rattle). You guide aircraft in on the radar and run the tower of one airport.

**Status:** three shifts can be played on the radar, with the mouse or typed orders. In the last one, arrivals and departures share a runway between high ground, with wind and with the wake of heavy aircraft. Sound, the tower and voices are still missing. [docs/PLAN.md](docs/PLAN.md) has the plan, [docs/trials](docs/trials) what was tried first, and [docs/concept.html](docs/concept.html) a drawing of the main screen.

## Playing

```
tools/rbuild build //game //backend:shaders
bazel-bin/game/game bazel-bin/backend/shaders
```

`tools/install-test "Both Ways" -- --shift 2` installs it as an app of its own instead, "Wakegap Test Both Ways", which opens right in that shift. `tools/install-test` alone explains the rest.

| To | Do |
|---|---|
| Give a heading | Drag from an aircraft |
| Change its height | Turn the wheel over it |
| Change its speed | Click it, then use the panel |
| Clear it for the ILS | Press I, or use the panel |
| Clear it for take-off | Click it in the list and press T |
| Type orders | Enter, then for example `MWE308 L270 A40 S180 ILS`, and Enter again |
| Stop time, or make it run 1, 2, 4 or 8 times as fast | Space, or 1 to 4 |
| Zoom | Turn the wheel beside all aircraft |
| Cover the screen | F11 |

Keep any two 3 NM or 1,000 ft apart. An aircraft catches the localiser if it flies towards it at 45 degrees or less, and the glide path only from below: 3,000 ft is right from 9 miles out. Who is still too high 1.5 miles before the runway, or finds it occupied, goes around.

Typed orders are `H`, `L` or `R` with a heading, `A` with a height (`A40` is 4,000 ft), `S` with a speed, `ILS`, and `GO` for take-off. A number alone is enough of a call sign, and without one the orders go to the chosen aircraft.

Behind heavy aircraft the distance is greater, from 4 to 8 NM by [ICAO's table](docs/PLAN.md), and after a heavy take-off the next aircraft waits for up to 3 minutes, which the list counts down. The radar marks them with H and S, and light ones with L. A departure leaves by its gate at 8,000 ft or more. Nobody may fly lower over high ground than the number on it.

The shifts, the airport and the aircraft are text files in [sim/shift/src/all/content](sim/shift/src/all/content). `bazel-bin/towerlab/towerlab shifts` has the scripted controller play each of them with 20 seeds.

The engine began as a copy of parts of [Trailbrake](https://github.com/palemdev/trailbrake).
