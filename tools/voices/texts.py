"""What each pilot's voice records, as texts for the speech service.

  tools/voices/texts.py FOLDER    writes the texts there, and the names of the pieces for the game's tests

Each piece is a sentence or a part of one, and the game joins them: instruction, airline, number. The digits of a number
stay together and come after English words, since a voice that has just said a German name says the next digits in German,
and digits alone sound thin.
"""
DIGITS = "zero one two three four five six seven eight nine".split()
TEENS = "ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty".split()
AIRLINES = {"MWE": "Möwe", "FLK": "Falke", "KRA": "Kranich", "DOL": "Dohle", "ELS": "Elster", "RAB": "Raabe", "SPZ": "Spatz", "MIL": "Milan"}
BEFORE_NUMBER = "Going around"
LAST_NUMBER = 360
AT_ONCE = 60


def digits(number):
    return " ".join(DIGITS[int(digit)] for digit in f"{number:03}")


def cardinal(number):
    return DIGITS[number] if number < 10 else TEENS[number - 10]
FILLER = "one two three"  # stands where the game puts something else, and is thrown away
RUNWAY = "runway two four"

# Pieces that something follows, by their names in the game's file.
LEADS = {
    "hello": "Hello",
    "heading": "Heading",
    "speed": "Speed",
    "approach": f"Cleared I L S approach {RUNWAY}",
    "take-off": f"Cleared for take-off {RUNWAY}",
    "land": f"Cleared to land {RUNWAY}",
    "line-up": f"Lining up {RUNWAY}",
    "taxi": "Taxiing",
    "hold": "Holding position",
    "around": "Going around",
    "airborne": "Airborne, climbing to",
    "unable.heading": "Unable, there is no such heading",
    "unable.low": "Unable, that is too low",
    "unable.high": "Unable, that is too high",
    "unable.slow": "Unable, that is too slow for us",
    "unable.fast": "Unable, that is too fast for us",
    "unable.glide": "Unable, we're on the glide path",
    "unable.landing": "Unable, we're landing",
    "unable.ground": "Unable, we're on the ground",
    "unable.waiting": "Unable, we're not waiting at the runway",
    "unable.approach": "Unable, we're not on an approach",
    "unable.taxi": "Unable, we're not taxiing",
    "unable.taking-off": "Unable, we're taking off",
}
LEADS |= {f"feet.{n}000": f"{cardinal(n)} thousand feet".capitalize() for n in range(2, 13)}
LEADS |= {f"thousand.{n}": f"{cardinal(n)} thousand".capitalize() for n in range(2, 12)}
LEADS |= {f"hundred.{n}": f"{cardinal(n)} hundred feet".capitalize() for n in range(1, 10)}

# Pieces that end a call.
TAILS = {
    "ready": f"ready at {RUNWAY}",
    "vacated": f"{RUNWAY} vacated",
    "established": f"established I L S {RUNWAY}",
    "around.high": "going around, we're too high",
    "around.occupied": "going around, the runway is occupied",
    "around.uncleared": "going around, no clearance to land",
}
TAILS |= {f"stand.{n}": f"stand {cardinal(n)}, ready for push-back" for n in range(1, 14)}


def recordings():
    """By name: whether it is in English only, and its sentences as (first part, its piece, second part, its piece).
    A part whose piece is None is thrown away."""
    result = {}
    for first in range(1, LAST_NUMBER + 1, AT_ONCE):
        numbers = range(first, min(first + AT_ONCE, LAST_NUMBER + 1))
        result[f"numbers-{first:03}"] = True, [(BEFORE_NUMBER, None, digits(n), f"number.{n:03}") for n in numbers]
    leads = [(text, piece, FILLER, None) for piece, text in LEADS.items()]
    result["leads-1"], result["leads-2"] = (True, leads[:26]), (True, leads[26:])
    result["tails"] = True, [(FILLER.capitalize(), None, text, piece) for piece, text in TAILS.items()]
    result["airlines"] = False, [(name, f"airline.{code}", FILLER, None) for code, name in AIRLINES.items()]
    return result


def pieces():
    """The names of all pieces of a voice, in order."""
    return sorted(piece for _, sentences in recordings().values() for _, first, _, second in sentences for piece in (first, second) if piece)


def text(sentences):
    return "\n\n".join(f"{first}, ... {second}." for first, _, second, _ in sentences)


if __name__ == "__main__":
    import pathlib
    import sys

    folder = pathlib.Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    total = 0
    for name, (is_english, sentences) in recordings().items():
        (folder / f"{name}.txt").write_text(text(sentences) + "\n")
        total += len(text(sentences))
        print(f"{name}: {len(sentences)} sentences, {len(text(sentences))} characters, {'en' if is_english else 'no language'}")
    names = pathlib.Path(__file__).parents[2] / "game/sounds/src/all/pieces.txt"
    names.write_text("\n".join(pieces()) + "\n")
    print(f"{total} characters for each voice")
