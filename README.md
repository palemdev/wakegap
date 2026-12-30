# Wakegap

A realistic air traffic control game with its own engine, to be written in [Rattle](https://github.com/anthropics/rattle). You guide aircraft in on the radar and run the tower of one airport.

**Status:** the first shift can be played. Eight aircraft want to land on one runway, and you guide them in on the radar with the mouse. Wake, wind, departures, typed orders and sound are still missing. [docs/PLAN.md](docs/PLAN.md) has the plan, [docs/trials](docs/trials) what was tried first, and [docs/concept.html](docs/concept.html) a drawing of the main screen.

## Playing

```
tools/rbuild build //game //backend:shaders
bazel-bin/game/game bazel-bin/backend/shaders
```

`tools/install-test "First Shift" -- --go` installs it as an app of its own instead, "Wakegap Test First Shift", which opens right in the shift. `tools/install-test` alone explains the rest.

| To | Do |
|---|---|
| Give a heading | Drag from an aircraft |
| Change its height | Turn the wheel over it |
| Change its speed | Click it, then use the panel |
| Clear it for the ILS | Press I, or use the panel |
| Stop time, or make it run 1, 2, 4 or 8 times as fast | Space, or 1 to 4 |
| Zoom | Turn the wheel beside all aircraft |
| Cover the screen | F11 |

Keep any two 3 NM or 1,000 ft apart. An aircraft catches the localiser if it flies towards it at 45 degrees or less, and the glide path only from below: 3,000 ft is right from 9 miles out. Who is still too high 1.5 miles before the runway, or finds it occupied, goes around.

The engine began as a copy of parts of [Trailbrake](https://github.com/palemdev/trailbrake).
