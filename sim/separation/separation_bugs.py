#!/usr/bin/env python3
"""Plants one bug at a time in the judge, builds it, and prints the goals that fail.

It edits src/lib.rt of this worktree and puts it back. Run it with no argument for all bugs, or with a part of a bug's
name. Each bug has to compile with stock Rust, so none is caught for a typing mistake, and to fail the tests there, so
its claim is really false. The build has to refuse it with an open goal, or with an answer in proofs/ that no longer
proves its goal. It exits with 1 if a bug gets through, or if a harmless change is refused."""

import pathlib
import re
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
CODE = HERE / "src/lib.rt"

PUSH = "found.push((first, second));"
# The bug, the text to replace, which is there once, and what replaces it.
BUGS = [
    ("too close at exactly the limit on the map", "(north as u128) < square", "(north as u128) <= square"),
    ("too close at exactly 1,000 ft", "abs_diff(other.altitude) < VERT", "abs_diff(other.altitude) <= VERT"),
    ("near on the map or in height is enough", "other) && one.altitude", "other) || one.altitude"),
    ("the vertical limit is 1,001 ft", "u32 = 1_000;", "u32 = 1_001;"),
    ("3 NM is a metre short", "u32 = 5_556;", "u32 = 5_555;"),
    ("5 NM is a metre long", "u32 = 9_260;", "u32 = 9_261;"),
    ("2.5 NM is in statute miles", "u32 = 4_630;", "u32 = 4_023;"),
    ("the difference in i32 can overflow", "one.x.abs_diff(other.x)", "(one.x - other.x).unsigned_abs()"),
    ("the difference in i32 wraps", "one.x.abs_diff(other.x)", "one.x.wrapping_sub(other.x).unsigned_abs()"),
    ("the squares are added in u64", "east as u128 + (north as u128) < square(limit) as u128",
     "east + north < square(limit)"),
    ("the square is multiplied in u32", "number as u64 * number as u64", "(number * number) as u64"),
    ("y is compared with x", "one.y.abs_diff(other.y)", "one.y.abs_diff(other.x)"),
    ("the distance on the map is only along x", "square(one.y.abs_diff(other.y))", "square(one.y.abs_diff(one.y))"),
    ("only the higher aircraft is judged", "one.altitude.abs_diff(other.altitude) < VERTICAL_LIMIT",
     "one.altitude.saturating_sub(other.altitude) < 1_000"),
    ("the last pair is skipped", "0..aircraft.len()", "0..aircraft.len().saturating_sub(2)"),
    ("the last aircraft is skipped in each row", "first + 1..aircraft.len()", "first + 1..aircraft.len() - 1"),
    ("a pair is given twice", PUSH, PUSH + " " + PUSH),
    ("each pair is given both ways", "first + 1..aircraft.len()", "0..aircraft.len()"),
    ("an aircraft conflicts with itself", "first + 1..aircraft.len()", "first..aircraft.len()"),
    ("the higher index comes first", PUSH, "found.push((second, first));"),
    ("the pairs come in the opposite order", PUSH, "found.insert(0, (first, second));"),
    ("a row ends at its first conflict", PUSH, PUSH + " break;"),
    ("an index runs out of the slice", "aircraft[second])", "aircraft[second + 1])"),
    ("the wake categories are swapped", "match (ahead, behind)", "match (behind, ahead)"),
    ("Medium and Light are swapped behind a Super", "(WakeCategory::Super, WakeCategory::Medium) => Some(12_964)",
     "(WakeCategory::Super, WakeCategory::Medium) => Some(14_816)"),
    ("a wake counts only within 1,000 ft", "Some(limit) => is_near(", "Some(limit) => too_close("),
    ("a pair without a limit is in the wake", "None => false", "None => true"),
    ("Heavy behind Heavy has no limit", "        (WakeCategory::Heavy, WakeCategory::Heavy) => Some(7_408),\n", ""),
]

# The same behaviour in other words, which has to build. So a bug isn't caught just because the text changed.
HARMLESS = [
    ("the difference is taken the other way round", "one.x.abs_diff(other.x)", "other.x.abs_diff(one.x)"),
    ("the limit is on the left", "one.altitude.abs_diff(other.altitude) < VERTICAL_LIMIT",
     "VERTICAL_LIMIT > one.altitude.abs_diff(other.altitude)"),
]


def build():
    done = subprocess.run(["tools/rbuild", "build", "//sim/separation"], cwd=ROOT, capture_output=True, text=True)
    return done.returncode, done.stdout + done.stderr


def in_stock_rust():
    """Whether it compiles, and whether it passes the tests."""
    with tempfile.TemporaryDirectory() as folder:
        subprocess.run([HERE / "stock.py", folder], check=True)
        compiles = subprocess.run(["rustc", "--edition=2024", "--test", "-Awarnings", "-Copt-level=1",
                                   "-Cdebug-assertions=on", "stock.rs", "-o", "run"], cwd=folder).returncode == 0
        return compiles, compiles and subprocess.run([folder + "/run"], capture_output=True).returncode == 0


def planted(old, new):
    text = CODE.read_text()
    assert text.count(old) == 1, f"not there once: {old}"
    try:
        CODE.write_text(text.replace(old, new))
        return *in_stock_rust(), *build()
    finally:
        CODE.write_text(text)


def main():
    wanted = sys.argv[1] if len(sys.argv) > 1 else ""
    wrong = 0
    for bug, old, new in BUGS:
        if wanted not in bug:
            continue
        compiles, passes, code, output = planted(old, new)
        # An open goal, or an answer in proofs/ that no longer proves its claim.
        reasons = list(dict.fromkeys(re.findall(r"^error: .*|^ *--> .*|^    goal [^:]*", output, re.M)))
        is_refused = code != 0 and any("goal" in line or "/proofs/" in line for line in reasons)
        is_caught = compiles and not passes and is_refused
        print(f"{'caught' if is_caught else 'WRONG '}  {bug}")
        wrong += not is_caught
        for line in reasons:
            print("        " + line.strip()[:200])
    for change, old, new in HARMLESS:
        if wanted not in change:
            continue
        _, passes, code, _ = planted(old, new)
        print(f"{'builds' if passes and code == 0 else 'WRONG '}  harmless: {change}")
        wrong += not passes or code != 0
    clean, _ = build()
    print("the clean crate", "FAILS" if clean else "builds")
    sys.exit(wrong > 0 or clean != 0)


main()
