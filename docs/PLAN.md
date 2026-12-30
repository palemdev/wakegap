# Plan: an air traffic control game in Rattle

Status: approved by the owner on 2026-12-29, who also gave the go for M0 that day. A concept picture of the main screen is in [concept.html](concept.html).

## Overview

You are the controller of one airport. You bring aircraft in on the radar, clear them to land and take off from the tower, and keep them apart. It is a realistic simulation, with its own engine, flight model, pilots and radio, written in Rattle like Trailbrake.

1. **Radar first, tower second, at the same airport.** The radar is playable soonest and needs no 3D models. The tower then uses Trailbrake's 3D engine. In the end, one player works both, or two share them.
2. **Start from Trailbrake's engine.** About 21,600 of its lines carry over nearly unchanged, and another 26,300 need adapting. The flight, the pilots, the airport and the judge are new.
3. **Every way to give an order makes the same `Instruction`.** Mouse, typed command, voice and a second player all go through it. So replays, tests and co-op come from one mechanism.
4. **A scripted controller plays every shift in the tests.** It shows that a shift can be solved, and gives the player a result to beat.
5. **Prove the judge correct.** "Were these two too close?" is a short, exact rule, so it suits Rattle better than anything in a racing game.

## 1. The game

**A shift** lasts 20 to 60 minutes. Aircraft appear at the edge of the airspace or at the gates, by a timetable with a seed. You give headings, heights, speeds and clearances. Pilots read them back, take a moment, and sometimes say that they can't. At the end you see what went wrong and how much delay you caused.

**What makes it hard** is real: a light aircraft behind a heavy one needs 6 NM, a gap on final closes because the one in front slows down, the wind turns and with it the runway, and a departure wants the gap that you made for an arrival.

**Three ways to give an order,** all from M1 or prepared for in it:

| Way | Example | From |
|---|---|---|
| Mouse | Drag a heading out of the aircraft, turn the wheel for its height | M1 |
| Typed | `MWE308 L270 ILS` | M1 |
| Voice | "Möwe 308, turn left heading 270, cleared ILS approach runway 24" | M3, if its trial passes |

**The rules are the real ones,** from ICAO Doc 4444, simplified only where a comment says so:

| Rule | Value |
|---|---|
| Apart on the radar | 3 NM or 1,000 ft (5 NM where the radar is worse) |
| Wake, behind a super | heavy 5, medium 7, light 8 NM |
| Wake, behind a heavy | heavy 4, medium 5, light 6 NM |
| Wake, behind a medium | light 5 NM |

**Airport, airlines and aircraft are made up,** like Trailbrake's cars and tracks. They may be inspired by real ones.

**What others do.** Figures are from search results and not checked on the live pages.

| Game | How it is received | What we take from it |
|---|---|---|
| Tower! Simulator 3 | About 500 of 730 reviews are positive. Reviewers complain about bugs, voice recognition and a missing tutorial. | Voice must never be the only way, and the first shift has to teach |
| Endless ATC | About 96% positive, with nothing but a radar | The radar alone is a good game |
| Mini Airways | Very positive, simple and quick | Orders by dragging work well |

I found no game that joins a good radar, a good tower and dependable pilots. That is a gap in a short search, not a market study.

**Not in the plan:** flying an aircraft yourself, managing an airline or building the airport, real airports, and airspace beyond about 40 NM.

## 2. What comes from Trailbrake

Counted at `ecc66e67`, without tests. Trailbrake has 136,000 such lines.

| Part | Lines | Packages |
|---|---|---|
| Nearly unchanged | 21,600 | `backend` (window, Vulkan, sound, VR), `canvas`, `menu`, `curtain`, `store`, `day`, `model`, `text`, `math`, `elementary`, `codec`, `net/link` |
| To adapt | 26,300 | `view`, `scenery`, `audio`, `session`, `settings`, `starting`, `net/wire`, `net/host`, `net/guest` |
| Stays behind | 88,000 | Car physics, tracks, laps, races, steering wheels |

Its tools come along too: the build queue, the invisible desktop for tests, picture comparison, test versions in the app launcher, and the builds for Windows, the Mac and the browser.

**Copy it, don't share it.** The new repository starts with a copy of these packages and notes the commit.

| Way | For | Against |
|---|---|---|
| **A copy (recommended)** | Trailbrake's open branches aren't disturbed, and each game can change its engine | A fix has to be carried over by hand |
| A shared engine repository | Each fix once | Moves files under about ten open Trailbrake branches. A changed signature proves both games again. |
| One repository for both | Simplest builds | Ties a private experiment to a public, released game |

Once both games are stable, what is still the same in both can become a shared engine.

**One real gap:** Trailbrake draws upright rectangles and lines one pixel wide. A radar needs smooth lines, arcs and turned symbols by the thousand. That is a new drawing call in the C backend, and one of the trials in M0.

## 3. Stack

As in Trailbrake:

- **Language:** Rattle at the same commit, `3237c1496`, in its Rust dialect. Small parts are in plain Rattle with contracts.
- **Build:** Bazel through `tools/rbuild`. Linux has proofs. Windows, the Mac and the browser use stock Rust without them.
- **Platform:** our own C backend over SDL3 and Vulkan 1.3. No other third-party code runs in the game.
- **Data:** airports, aircraft and shifts are text files in Trailbrake's format.

## 4. Architecture

```
mouse / keys / voice / other player / scripted controller
        └─> Instruction ─> pilot ─> autopilot ─> flight ─> Snapshot ─┬─> radar, 3D view, strips, sound
                            (reads back, waits, refuses)             └─> judge ─> report
```

- **The simulation is a pure library.** `step(state, instructions)` moves everything on by 50 ms. It knows no clock, no file and no picture.
- **Faster time is more steps,** never longer ones: 1, 2, 4 and 8 times. A shift gives the same result at any speed.
- **A recording is the seed and the instructions** with their ticks. A whole shift is a few kilobytes and replays to the last bit.
- **The player sees the radar's picture, the judge sees the truth.** The radar turns once in 4 s, so what it shows is a little old, as in reality.
- **Threads and hand-over** as in Trailbrake: the simulation publishes its last two states, and the picture blends them.

| New package | Does | Trailbrake's counterpart |
|---|---|---|
| `sim/flight` | Moves an aircraft: climb, turn, speed, wind, landing, roll-out | `sim/chassis`, `sim/tyre` |
| `sim/pilot` | Reads back, waits, flies the approach, goes around, refuses | `sim/driver` |
| `sim/airport` | Runways, taxiways, gates, fixes, ground height | `sim/track` |
| `sim/ground` | Taxiing, queues, crossing | none |
| `sim/traffic` | The timetable, from a seed | `sim/race` |
| `sim/separation` | The judge | `sim/stewards` |
| `sim/instruction` | What can be said, and reading it from text | `ControlInput` |
| `sim/controller` | The scripted controller | `sim/racecraft` |
| `game/scope`, `game/strips`, `game/radio` | The radar, the flight strips, the radio | `game/hud` |
| `towerlab` | Plays shifts without a window and measures them | `simlab` |

## 5. What is proved

| Level | What | Claim |
|---|---|---|
| Correct | `separation` | It reports two aircraft exactly when they are closer than the rule allows, for all positions, rounded to whole metres and feet |
| Correct | `occupancy`, the runway's state | Never cleared for two aircraft at once without the judge reporting it, and it reports nothing else. Only lining up behind one that rolls out or takes off is allowed together |
| Correct | `codec`, copied | As in Trailbrake |
| Memory-safe | Everything else in Rattle | No memory corruption and no data races |
| Assumed | The C backend | Nothing |

The judge uses whole numbers, since proofs about floats were 14 to 28 lines for each line of code in Trailbrake's trial. Its lap clock is the best comparison: 399 lines of code took about 1,000 of contracts and proof.

**What this doesn't say:** that aircraft fly realistically or that a shift is fun. Tests and your own play show that.

## 6. How we know that it works

| Test | Pass |
|---|---|
| Turn | At 220 kt and 25° of bank without wind, the radius is 1.51 NM, within 1% |
| Glide path | 3° is 318 ft for each NM. An aircraft on the ILS stays within 50 ft of it. |
| Spacing | Two aircraft 4 NM apart at 140 kt over the ground land 103 s apart, within 2 s |
| Wake | Every pair of categories, at the limit and 1 m either side |
| Order to effect | Each instruction gives the read-back and the change that its table says, also twice or in conflict with the last |
| Any input | Random text and random instructions never stop the program |
| Determinism | Rattle and stock Rust give the same bits, at each speed of time |
| Speed | Two hours with 60 aircraft take at most 10 s on one core |
| Each shipped shift | The scripted controller finishes it on 20 seeds without two aircraft too close |

These limits are first proposals.

## 7. Milestones

| | Goal | Done when |
|---|---|---|
| M0 | Foundations: copied engine, builds beside Trailbrake's, three trials | The trials pass and you say go |
| M1a | First shift: one runway, about 8 arrivals, radar and mouse | You have landed them |
| M1b | The whole approach: departures, wake, wind, high ground, typed orders, timetable, report, scripted controller | The tests of section 6 pass |
| M1c | Feel | You want to play another shift |
| M2 | The tower in 3D: airport, aircraft models, take-off and landing clearances, taxiing, night, rain and fog | You run one hour of radar and tower together |
| M3 | Radio: pilots with voices, then speaking to them | You run a shift without touching the mouse, or we drop voice input |
| M4 | Co-op: one on the radar, one in the tower | Two people finish a shift over the internet |
| M5 | More airports, emergencies, a career, the tower in VR | To be planned |

**Pace.** Trailbrake went from its first commit to its first drive in 3 h 18 min on 23 December, with many agents side by side. M0 has less to find out here, since Rattle and the backend are known to work. So a first shift on the radar within a day of the go is realistic. I have no basis yet for dates of M2 and later.

### M0

1. Create the repository, copy the packages, and get an empty window with a menu.
2. Make `tools/rbuild` serve both games through one queue. It looks as if it can already, but nobody has tried it.
3. Run three trials side by side:

| Trial | Pass |
|---|---|
| Radar drawing | 5,000 smooth lines and 60 labels in at most 1 ms on the RTX 3080, and readable at 1920x1080 |
| Traffic without a window | 60 aircraft on made-up routes, with a verdict, nothing assumed, at most 70 µs a step |
| The judge | Proved, with every planted bug refused, and at most 5 lines of proof for each line of code |

If only the proof fails, the judge gets tests in its place and the game goes on.

### M1

**M1a is built** (2026-12-30), and the owner approved it that day. It differs from the plan above in this: `sim/instruction` is a part of `sim/pilot`, `sim/airport`, `sim/traffic` and the judge's use are in `sim/shift`, and `game/strips` and `game/radio` are in `game/desk`. The shift runs on the thread that draws. One agent built it, not three.

**M1b is built** (2026-12-30), and the owner approved it that day. The tests of section 6 pass. It differs from the plan in this:

- **The runway's state isn't proved** (section 5). A test shows that there are never two aircraft on it, since pilots wait at the runway until it is free, or go around. The proof belongs to M2, where the tower clears aircraft onto it, and M2b has it.
- **Which rule applies to two aircraft** is decided by code that is only tested. What is proved is the distances: too close, and in the wake.
- **The runway in use doesn't change,** though the wind turns.
- **Recordings** are the orders with their ticks in memory. Nothing saves them to a file yet.
- The timetable, the files of airports, aircraft and shifts, and their use of the judge are in `sim/shift`. The game picks one of the 20 tested seeds.

**M1c is built** (2026-12-30), and the owner said to go on that day. It has warnings a minute ahead, the gaps on final, sounds, a rating whose best result is kept, and a harder shift, Rush hour.

M1a is a thin slice through everything, by three agents: `flight` with `pilot`, the radar with the mouse, and the program itself. You play it before any interface is fixed. After that, one agent works on each package, as in Trailbrake's M1b.

### M2

M2 comes in three steps, each of which the owner tries before the next:

| | Goal | Done when |
|---|---|---|
| M2a | Look out of the tower: the airport, the land and the aircraft in 3D by day, with binoculars, and all orders from there | You have watched your own arrivals land |
| M2b | The ground: clearances to land, taxiing between stands and runway, and the runway's state, proved | You run arrivals, departures and the ground together |
| M2c | Night, rain and fog | You run one hour of radar and tower together |

**M2a is built** and approved (2026-12-30). `game/tower` has all of it as plain shapes made by code, and changes nothing in the shift. What moves on the ground beyond the shift's own aircraft is only a picture until M2b: the queue at the runway, the way to a stand, and those who are parked. A departure appears at the end of the queue.

**The models have more detail** since after M2b, approved (2026-12-30): airframes with windows, doors, bent wing tips, engines, flaps that go out for the approach, spoilers and landing gear, the names of eight airlines, jointed bridges, and vehicles, masts and signs on the apron. All of it is still made by code. The vehicles stand still.

**M2b is built** and approved (2026-12-30). The new shift "Tower and ground" has it, and the four before it run exactly as they did. It differs from the plan in this:

- **What is proved** is the list of who may use the runway, in `sim/occupancy`. Which entry an aircraft gets, from what it was told and where it is, is decided by code in `sim/shift` that is only tested.
- **Stands and exits** are chosen by the game, not by the player.
- **Taxiing** is one way along one taxiway, so nobody ever meets head-on or crosses the runway. Pilots keep their distance themselves. A day with 626 aircraft has a longest standstill of 132 s, and the limit in the test is 600 s.

**M2c is built** and approved (2026-12-30). There are two new shifts, "Rain at night" and "Morning fog". The five before them run exactly as they did, but the time of day now moves on from 15:00.

- **Weather is part of a shift's file:** the hour at which it starts, and rows with the visibility and the rain. Between the rows it changes evenly.
- **What it changes in the game:** a soaked runway takes 35 % of the braking. Below 1,000 m of visibility the last look at the runway is at 2 NM instead of 1,000 m, until one can see 1,300 m again, and never changes for somebody within 3 NM.
- **What it doesn't have:** thunderstorms to fly around, gusts, ice, clouds to fly through, and airports closed by weather. These numbers are a game's, not a manual's.
- **Lamps** are a new material of the engine, `Beacon`, which Trailbrake doesn't have. By day an image takes as long as before, and at night about half of that, since the sun has no shadows then.

## 8. Voices

- **Pilots' voices** are recorded pieces, such as digits and phrases in several voices, that the game joins together. Our own radio effect with its narrow band and noise hides the joins. They come from a speech service, in three voices, which the owner approved in the game on 2026-12-30 and which are enough for now. [VOICES.md](VOICES.md) has the details.
- **Understanding you** is the riskiest part. The language is small: call signs, digits and some forty phrases. So a small recogniser of our own may do, trained beforehand and run in Rattle. It gets a trial with a limit before anything is built on it.
- **An existing recogniser** such as whisper.cpp would be easier, but breaks the rule of nothing but SDL3 and Vulkan.

## 9. Risks

| Risk | Answer |
|---|---|
| It is correct but no fun | You play in M1a, before the rest is built. 3D comes only after the radar is good. |
| Two games on one PC. `/home` has 30 GB free of 464, and Trailbrake's caches take 137. | Share its queue and its cache. Free some 40 GB before M0, a rough guess from Trailbrake's three build trees of 15 to 23 GB, and with your yes for what goes. |
| The scripted controller is hard to write | Start with fixed routes and speeds alone. If it can't solve a shift, a recorded one of yours is the test. |
| Taxiing jams | It is in M2, alone, with tests that run a day of traffic and look for aircraft that stand still |
| A fix in one engine is missing in the other | A list of copied packages with their commit, and a tool that shows what has changed since |
| Rattle is an unmaintained research preview | As in Trailbrake: everything also compiles with stock Rust |

## 10. Decisions

Decided by the owner on 2026-12-29:

- **The realistic radar first, then the tower** at the same airport.
- **The name is Wakegap:** the space that has to stay behind a heavy aircraft, so that its wake doesn't upset the next one. It took the place of Holdshort, which is a scheduling product for flight schools and close to two games.
- **As proposed:** a copy of Trailbrake's engine, a private GitHub repository, a made-up airport and airlines, and voice only in M3. The repository is public since 2026-12-30.

The first release on itch.io was on 2026-12-30, at the owner's word. Before it, neither Steam, the App Store, Google Play nor itch.io had a game of this name, and TMview, the trademark search of the EU's office, had no entry that contains it. That isn't a lawyer's search.

## Sources

- Trailbrake: `docs/PLAN.md`, `docs/SPIKES.md`, `docs/CONVENTIONS.md`, `docs/spikes/`, and its history, read on 2026-12-29
- [ICAO Doc 4444](https://www.bazl.admin.ch/dam/it/sd-web/jMIWMg9YgaoW/icao_doc_4444_airtrafficmanagement.pdf), 8.7.3, for the distances
- [Tower! Simulator 3, reviews](https://www.wasdland.com/game/tower-simulator-3-2176130) and [a critic](https://moviesgamesandtech.com/?p=279029), [Endless ATC](https://store.steampowered.com/app/666610), [Mini Airways](https://store.steampowered.com/app/2289650/)
