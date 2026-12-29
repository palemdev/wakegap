# Trial: the judge

**It passes.** All five claims are proved, for any input, with nothing assumed. Code: [sim/separation](../../sim/separation). The rules to read are in its [specs/Lib.antt](../../sim/separation/specs/Lib.antt).

| Condition | Result |
|---|---|
| `tools/rbuild build //sim/separation` proves it | Yes, in about 7 s |
| No `axioms`, `unproved`, `proved = False` or `requires` | None |
| At most 5 lines of contract and proof for each line of code | 4.0: 222 lines (9 in the code, 51 specs, 162 proofs) for 56 lines of code |
| Every planted bug is refused | 26 of 26, and 2 harmless changes build |
| Tests | 9 pass, in Rattle and in stock Rust, with and without overflow checks |
| Stock Rust gives the same answers | On 1,000,000 random pairs and 3,000 random groups of up to 24 aircraft, beside a judge in `i128` |

What is proved:

1. `too_close` is true exactly if `TooClose` holds, which is stated over unbounded integers.
2. It is symmetric: its contract says the same with the aircraft swapped.
3. `conflicts` gives exactly the pairs i < j that are too close, each before the next, so none twice.
4. `wake_limit` is the table, and the three radar limits are 3, 5 and 2.5 NM.
5. Every function is `#[total]`.

## Planted bugs

`separation_bugs.py` plants each one, and takes 2 to 5 minutes. Each compiles with stock Rust and fails the tests there, so it is a real bug and no typing mistake.

- **`too_close`, 14:** `<=` on the map, `<=` in height, `||` for `&&`, `i32` that overflows, `i32` that wraps, squares added in `u64`, a square in `u32`, y compared with x, y left out, only the higher aircraft judged, and four wrong constants
- **`conflicts`, 9:** the last pair skipped, the last aircraft skipped, a pair twice, each pair both ways, an aircraft with itself, the higher index first, the opposite order, a row that ends at its first conflict, an index out of the slice
- **`wake_limit`, 3:** categories swapped, a wrong distance, a missing row

In `too_close` and `wake_limit` the build names the open goal or the wrong constant. In `conflicts` it mostly points into the written proof, which no longer fits. Two of those messages are only about a missing name: the opposite order and the row that ends early. With the name put right, the first fails on the order itself. I didn't adapt the proof for the second.

## What surprised me

- `too_close` and `wake_limit` needed no written proof at all. All 162 lines are for the limits and the two loops of `conflicts`.
- Squares of `i32` differences don't fit when added in `u64`. The sum needs `u128`.

## What it doesn't cover

- `conflicts` takes one limit for all pairs and knows nothing of wake. Who is ahead is up to the caller. The table was compared by hand with the text of ICAO Doc 4444.
- `tools/check` runs `stock.py --test`, but nothing runs `separation_bugs.py` by itself. Windows and Mac were not tried.
