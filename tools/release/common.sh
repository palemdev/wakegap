# What the scripts beside this file agree on. They read it with `source`, in the repository's top folder.
trailbrake=${TRAILBRAKE:-/home/pat/Projects/trailbrake}
version="alpha $(git show -s --format=%cs) $(git rev-parse --short HEAD)"
[ -z "$(git status --porcelain)" ] || version="$version, changed"

readme() { # START NEED DATA LOG
    python3 -I - "$version" "$@" <<'END'
import sys
text = open("tools/release/README.txt").read()
for name, value in zip(("VERSION", "@START@", "@NEED@", "@DATA@", "@LOG@"), sys.argv[1:]):
    text = text.replace(name, value)
sys.stdout.write(text)
END
}
