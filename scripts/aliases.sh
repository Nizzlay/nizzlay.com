#!/usr/bin/env bash
# Lists the alias pages of a built site: the redirect pages Zola writes for
# `aliases` in front matter, and hand-made ones such as static/changelog. Each
# has <title>Redirect</title> and a meta refresh to its target. Prints one line
# per page, "<path relative to the site dir>\t<target URL>", for scripts/deploy.sh,
# which uploads them with S3's --website-redirect so they answer with a real 301.
#
# Zola minifies its pages (attributes in either order, the refresh inside
# <noscript>); the hand-made ones don't, so the target is whatever follows
# "url=" up to the closing quote. _br/ and _gz/ (the pre-compressed copies) are
# skipped. A redirect page with no parseable target is reported on stderr (naming
# the file) and the exit status is 1, after every parseable alias is printed.
# Avoids bash 4 features, so it runs under the bash macOS ships.
#
# Usage: scripts/aliases.sh <site-dir>

set -uo pipefail

[ $# -eq 1 ] && [ -d "$1" ] || { echo "Usage: $0 <site-dir>" >&2; exit 1; }
cd "$1" || exit 1

tab=$(printf '\t')
bad=$(mktemp)   # the loop runs in a subshell; this file records a failure
rm -f "$bad"
find . \( -path ./_br -o -path ./_gz \) -prune -o -name '*.html' -type f -print |
    sed 's|^\./||' | LC_ALL=C sort |
    while IFS= read -r f; do
        grep -q '<title>Redirect</title>' "$f" || continue
        target=$(sed -n 's/.*content="0; *url=\([^"]*\)".*/\1/p' "$f" | head -n 1)
        if [ -n "$target" ]; then
            printf '%s%s%s\n' "$f" "$tab" "$target"
        else
            echo "aliases.sh: $f is a redirect page but has no parseable target" >&2
            : > "$bad"
        fi
    done
[ ! -e "$bad" ]
status=$?
rm -f "$bad"
exit $status
