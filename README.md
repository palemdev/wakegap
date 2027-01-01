# Wakegap

A realistic air traffic control game with its own engine, to be written in [Rattle](https://github.com/anthropics/rattle). You guide aircraft in on the radar and run the tower of one airport.

**Status:** seven shifts can be played, with the mouse or typed orders. In the later ones, arrivals and departures share a runway between high ground, with wind and with the wake of heavy aircraft. From the tower you can watch them land and take off in 3D, and in the last three shifts you also clear them to land and guide them between stand and runway, by day, on a rainy night and in fog. The pilots answer with voices of their own, by a radio. [docs/PLAN.md](docs/PLAN.md) has the plan, [docs/trials](docs/trials) what was tried first, and [docs/concept.html](docs/concept.html) a drawing of the main screen.

## Playing

Players get it from [strikeside.itch.io/wakegap](https://strikeside.itch.io/wakegap), and [docs/ITCH.md](docs/ITCH.md) says how a release is made. It is there for Windows, Linux and Macs with Apple's processor. From the source:

```
tools/rbuild build //game //backend:shaders
bazel-bin/game/game bazel-bin/backend/shaders
```

`tools/install-test "Rush Hour" -- --shift 3` installs it as an app of its own instead, "Wakegap Test Rush Hour", which opens right in that shift. `tools/install-test` alone explains the rest. With `--after 1180` the computer plays the first 1,180 seconds, and `--tower` begins with the view out of the tower.

| To | Do |
|---|---|
| Give a heading | Drag from an aircraft |
| Change its height | Turn the wheel over it |
| Change its speed | Click it, then use the panel |
| Clear it for the ILS | Press I, or use the panel |
| Clear it for take-off | Click it in the list and press T |
| Clear it to land, or have it go around | L, or A (only with the tower) |
| Have it line up on the runway and wait | U (only with the tower) |
| Let it taxi, or hold | G, or H (only with the tower) |
| Choose the next one that waits for you | N (only with the tower) |
| Type orders | Enter, then for example `MWE308 L270 A40 S180 ILS`, and Enter again |
| Stop time, or make it run 1, 2, 4 or 8 times as fast | Space, or 1 to 4 |
| Look out of the tower, or go back to the radar | V |
| Look around from the tower | Drag, and turn the wheel for the binoculars |
| Follow the chosen aircraft with them | F |
| Zoom | Turn the wheel beside all aircraft |
| Turn the sound off or on | M |
| Cover the screen | F11 |

Keep any two 3 NM or 1,000 ft apart. An aircraft catches the localiser if it flies towards it at 45 degrees or less, and the glide path only from below: 3,000 ft is right from 9 miles out. Who is still too high 1.5 miles before the runway, or finds it occupied, goes around.

Typed orders are `H`, `L` or `R` with a heading, `A` with a height (`A40` is 4,000 ft), `S` with a speed, `ILS`, and `GO` for take-off. With the tower there are also `LAND`, `AROUND`, `LINEUP`, `TAXI` and `HOLD`. A number alone is enough of a call sign, and without one the orders go to the chosen aircraft.

Behind heavy aircraft the distance is greater, from 4 to 8 NM by [ICAO's table](docs/PLAN.md), and after a heavy take-off the next aircraft waits for up to 3 minutes, which the list counts down. The radar marks them with H and S, and light ones with L. A departure leaves by its gate at 8,000 ft or more. Nobody may fly lower over high ground than the number on it.

The radar looks a minute ahead: a dashed amber line joins two aircraft that will get too close if nobody acts. Between two on final, it says how many miles there are and how many there have to be: `5.2 / 5`. A departure in the list shows how far out the next arrival is.

The view out of the tower shows the same shift, and the panel with the orders stays beside it. In the first four shifts, aircraft that taxi there are only a picture: the shift is done with them once they have slowed down.

Time of day and weather are at the top of the panel. On a wet runway aircraft take longer to slow down. Once one sees less than 1,000 m, the runway has to be free, and the next aircraft cleared, when it is 2 NM away instead of 1,000 m, or it goes around.

In the fifth, "Tower and ground", they are real, and nobody lands, takes off or taxis from a stand without your word. Who has no clearance to land goes around. The panel says who has the runway. You may let one line up behind another that rolls out or takes off, but any other two on the runway at once are a mistake, "Runway given twice", from the moment you say it.

After a shift you get a rating: 1 if nobody left the wrong way, 2 if also nothing went wrong and nobody went around, and 3 if the mean delay was also no longer than the computer's. The best one of each shift and the sound setting are kept in `~/.local/share/wakegap/results.txt`, or in the folder of `--data`.

The shifts, the airport and the aircraft are text files in [sim/shift/src/all/content](sim/shift/src/all/content). `bazel-bin/towerlab/towerlab shifts` has the scripted controller play each of them with 20 seeds.

The engine began as a copy of parts of [Trailbrake](https://github.com/palemdev/trailbrake).
