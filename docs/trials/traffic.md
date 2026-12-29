# Trial: aircraft that fly, without a window

Done on 2026-12-29 with `sim/flight` and `towerlab`. **All pass conditions are met.** Other builds kept the PC busy (load 52), so the times are on the high side.

| Condition | Result |
|---|---|
| Verdict without an assumption | Pass: `tools/verdict.py`, all 8 lines. It does fail `//towerlab:towerlab_fast`, which has no proof. |
| 60 aircraft, a step in at most 70 µs | Pass: median 8.6 µs and 99th percentile 14.6 to 17.7 µs in three runs. Stock Rust: 7.8 and 12.9 µs |
| Turn at 220 kt and 25°: 1.51 NM within 1% | Pass: 1.512 NM |
| 318 ft for each NM | Pass: 318.2 to 318.5 ft |
| Within 50 ft of the glide path, calm and 20 kt across | Pass: 24.8 and 24.4 ft at worst, both as the descent begins |
| Within 0.1 NM of the localiser, calm and 20 kt across | Pass: 0.000 and 0.008 NM |
| 4 NM apart at 140 kt: 103 s, within 2 s | Pass: 102.8 s |
| Overshoot at most 50 ft and 2° | Pass: none, in 144 changes of altitude and 384 turns |
| Touchdown 300 to 600 m past the threshold | Pass: 377 to 464 m, in 64 approaches |
| Stops on 2,500 m | Pass: after 1,993 m at most |
| Mad targets, winds and states | Pass: 14.4 million steps, 2,966 broken states repaired, none left broken |
| Two runs give the same hash | Pass, at each of 60 minutes |
| Stock Rust gives the same | Pass: `sim/stock.sh` compares the 60 hashes. The output of `checks` and `track` is the same too. |

**Planted mistakes,** each noticed by `checks`: wind with the wrong sign (5 lines fail), a turn to the right that goes left (4), a glide path of 3.5° (6). They were planted in a copy outside of the repository, built with stock Rust.

## How to read the numbers

- "Established" begins when the aircraft has sunk by 20 ft. It starts to push over a little before that, still below the path.
- 140 kt indicated is more over the ground higher up. In the pair, both fly the airspeed that gives 140 kt halfway along the 4 NM, and are 4 NM apart as the first one passes the threshold.
- The intercepts start at 25° or more. At 10°, the first version of that check, 20 kt of wind kept some aircraft from reaching the localiser in time.

## What surprised me

- The limit on the angle of an intercept has to be on the heading. On the path over the ground, a crosswind refused aircraft that came in at a correct 45°.
- An aircraft told "right 355" while a hair past 355 would fly a full circle. So the state remembers which heading it has already reached.
- Without a flare the glide path meets the ground at 291 m, which is outside of the window.
- A constant made of another crate's types needs `const_eval = True` in the Bazel rule. Whoever uses `flight` in a table will meet this.
- Under load, single steps took up to 10 ms, since the system gave the core to others. The median and the 99th percentile hardly show it.

## Not done

No go-around: an aircraft that is too high stays level along the localiser and flies on. There is no ground height, gust or wind by altitude.
