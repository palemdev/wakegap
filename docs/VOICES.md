# The pilots' voices

A pilot reads back what you say, calls in and refuses, in one of three voices, and keeps it for the whole shift: David (British), Otto (German) and Isla (Australian). The voices are made by ElevenLabs and were approved by the owner on 2026-12-30.

**The recordings aren't in this repository,** which is public, and `voices/` is ignored by Git. The owner's plan lets us use them in a game, but we haven't asked ElevenLabs whether the files may lie around by themselves. So they are only on the owner's PC, and inside the releases. Without them the game clicks for each call, as before, and all tests pass.

| File | What it is |
|---|---|
| `tools/voices/texts.py` | What a voice has to record, and the names of the pieces |
| `tools/voices/cut.py` | Cuts a recording into its pieces, in the pauses |
| `tools/voices/pack.py` | Makes `voices/pilots.voices` from `voices/recordings`, and says what the file looks like |
| `game/sounds/src/all/voices.rs` | Reads that file, and says which pieces make a call |
| `game/sounds/src/all/radio.rs` | Plays one call after the other, with the noise of the radio |
| `game/sounds/lab` | Writes the radio of a shift to a WAV file, to listen to |

## How a call is made

"Heading 135, five thousand feet, Kranich 151" is `heading`, `number.135`, `feet.5000`, `airline.KRA` and `number.151`. A voice has 440 pieces: every number from 001 to 360, eight airlines, and the phrases.

- **Flights have numbers from 100 to 359,** so that one set of numbers does for headings, speeds and flights.
- **Whatever has no piece isn't said,** such as 4,550 ft. Then it clicks.
- **The runway's name is in the phrases.** Another airport needs new ones, and until then its pilots only click.
- **When time runs fast,** at most two calls wait for the one on the air, and none for longer than 7 s. The oldest are dropped.

## Another voice

It takes about 7,900 credits, and ten recordings with the model `eleven_v4`.

1. `tools/voices/texts.py FOLDER` writes the ten texts. Record each in one go, with the language set to English, but `airlines` without a language.
2. Save them as `voices/recordings/NAME-PART.mp3`.
3. `tools/voices/pack.py voices/recordings voices/pilots.voices david otto isla NAME`. It names what is doubtful. Where it cuts wrongly, a file `NAME-PART.cuts` says where those pieces are. Listen for words that weren't in the text: Isla said "seven thousand feet" where only "seven thousand" was asked for.
4. Let somebody listen who can hear. An AI that can't must not judge it by numbers. GPT Astra can.

What went wrong at first:

- **Numbers after a German name turn German:** "drei" instead of "three". So they are recorded in English sentences, and the names apart.
- **Digits recorded one by one sound thin and chopped.** So the three digits stay together.
- **Quiet sounds at a word's end get lost,** such as the "ch" of Kranich, if the limit for silence is too high.
