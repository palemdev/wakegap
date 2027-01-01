# What the scripts beside this file agree on. They read it with `source`, in the repository's top folder.
trailbrake=${TRAILBRAKE:-/home/pat/Projects/trailbrake}
# They aren't in the repository. docs/VOICES.md
voices=voices/pilots.voices
[ -e "$voices" ] || { echo "release: there is no $voices" >&2; exit 1; }
# WAKEGAP_VERSION is for the Mac, whose app joins a release that is already out.
version="alpha $(git show -s --format=%cs) $(git rev-parse --short HEAD)"
[ -z "$(git status --porcelain)" ] || version="$version, changed"
version=${WAKEGAP_VERSION:-$version}

readme() { # START NEED DATA LOG
    python3 -I - "$version" "$@" <<'END'
import sys
text = open("tools/release/README.txt").read()
for name, value in zip(("VERSION", "@START@", "@NEED@", "@DATA@", "@LOG@"), sys.argv[1:]):
    text = text.replace(name, value)
sys.stdout.write(text)
END
}
