# Working in this repository

Wakegap is an air traffic control game with its own engine, written in Rattle. [docs/PLAN.md](docs/PLAN.md) has the plan. The engine was copied from Trailbrake, in `/home/pat/Projects/trailbrake`, at commit `20df81e6`, so its `docs/CONVENTIONS.md` explains the copied packages and the traps in Rattle. Read its parts "Quantities", "Determinism", "Adding a package" and "Traps in Rattle" before you write code.

## Building

- Build, prove and test with `tools/rbuild`, never with `bazel`. It is Trailbrake's own queue, since both games share this PC's memory. `tools/rbuild --help` explains it.
- `tools/check` proves, builds and tests everything. Run it before each commit.
- Rattle lives in `/home/pat/Projects/rattle-toolchain/rattle`. Never rebuild or change it.
- Before you write Rattle, read [.claude/skills/rattle/SKILL.md](.claude/skills/rattle/SKILL.md), and [.claude/skills/antt/SKILL.md](.claude/skills/antt/SKILL.md) before any proof.
- Never get a proof to pass by weakening a contract, strengthening a `requires`, or adding `proved = False`, `unproved` or `axioms`. If a claim can't be proved, say which goal is open and why.

## The owner's desktop

Never open a window or play a sound on it. Run whatever opens a window or uses the graphics card as `tools/offscreen COMMAND`, with `SDL_AUDIO_DRIVER=dummy`.

**What the owner should test** is installed as an app for them: `tools/install-test WORDS -- OPTION...`, with options that open it right in what is to be tested. Then name the app, and say what to look at.

## Rules of the code

- **Axes and units:** x is east, y north, z up, in m, m/s, radians and seconds, as `f64`. This differs from a car's axes in Trailbrake. A heading is clockwise from north, and only `sim/flight` turns it into axes. Knots, feet, miles and degrees exist at the edges: in files, in instructions and on the screen.
- **Time** in the simulation is a count of ticks of 50 ms, never a sum of seconds.
- **The simulation** in `sim/` reads no clock, no file and no random numbers, and never depends on the screen side. The seed comes in as data. Use `elementary::sin` and its like, not the methods of `f64`, so that stock Rust gives the same bits.
- **What the player types and what comes from a file** may be anything, and never ends the program.
- Names are whole words in British English.

## Changes to the copied engine

A fix that Trailbrake needs too is worth telling the owner. To see what has changed since the copy: `git diff "$(git log --format=%h --grep='^Copy the engine' -1)" -- backend types text game sim net`.
