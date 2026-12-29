#!/usr/bin/python3 -I
"""Writes the judge as stock Rust can compile it: the same code, without contracts and marks.

    stock.py FOLDER     writes FOLDER/stock.rs, and the tests beside it
    stock.py --test     compiles that with stock Rust in a temporary folder and runs the tests

So a build with stock Rust runs the code that was proved. It stops if anything is left that only Rattle knows.
"""
import re
import subprocess
import sys
import tempfile
from pathlib import Path

SOURCE = Path(__file__).resolve().parent / "src"
# What has a body in braces and goes away with it.
CLAUSES = re.compile(r"^[ \t]*ensures\b[^{\n]*\{", re.M)
LINES = re.compile(r"^(?:#\[total\]|#!\[targets\(.*\)\]\n)\n", re.M)
ONLY_RATTLE = re.compile(r"\b(?:ghost|requires|ensures|Model|prove!|specs)\b|#\[total\]|#!\[targets|derive\(Drop\)")


def without_contracts(text):
    while found := CLAUSES.search(text):
        depth, at = 1, found.end()
        while depth:
            depth += {"{": 1, "}": -1}.get(text[at], 0)
            at += 1
        text = text[:found.start()] + text[at:].removeprefix("\n")
    # The brace of a body stands alone after a contract.
    text = re.sub(r"\n\{\n", " {\n", LINES.sub("", text))
    if left := ONLY_RATTLE.search(re.sub(r"//.*", "", text)):
        sys.exit(f"stock.py: lib.rt has `{left.group()}`, which stock Rust doesn't know")
    return text


def write(folder):
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "stock.rs").write_text(without_contracts((SOURCE / "lib.rt").read_text()))
    (folder / "tests.rs").write_text((SOURCE / "tests.rs").read_text())


def test():
    with tempfile.TemporaryDirectory() as name:
        write(Path(name))
        # With the checks of overflow, and without them.
        for flags in (["-Copt-level=1", "-Cdebug-assertions=on"], ["-Copt-level=3"]):
            subprocess.run(["rustc", "--edition=2024", "--test", "-Dwarnings", *flags, "stock.rs", "-o", "run"],
                           cwd=name, check=True)
            subprocess.run([name + "/run"], check=True)


if len(sys.argv) != 2:
    sys.exit(__doc__)
if sys.argv[1] == "--test":
    test()
else:
    write(Path(sys.argv[1]))
