#!/usr/bin/env bash
# Prints the URL path a Markdown file under content/ is served at, so the
# pre-commit hook can tell when a change would move a page (see
# scripts/check-redirects.sh). The file's content is read from stdin, so it
# works on any version of the file (git show HEAD:<file> | scripts/page-url.sh <file>).
#
# Prints nothing for a file that isn't a page on the site: one outside
# content/, with `render = false` or `draft = true`, and content/pages/_index.md
# (the folder for standalone pages, which has no page of its own). Rules, in order:
#   - an _index.md: its directory (content/_index.md is /, content/blog/_index.md
#     is /blog/);
#   - a `path`: /<path>/, without slashes at either end;
#   - otherwise its `slug`, or else its file name without .md, slugified, in
#     its section's directory (content/blog/x.md is /blog/x/).
# Slugifying: strip accents, transliterate to ASCII, lowercase, each run of
# characters other than a-z0-9 becomes one "-", no "-" at either end. Accents
# are stripped first (NFD decomposition, dropping the combining marks), because
# macOS's iconv turns "e with grave" into "`e", which would give "cr-eme"
# instead of Zola's "creme". iconv still handles ss, ae and the like.
#
# Avoids bash 4 features, so it runs under the bash macOS ships.
#
# Usage: scripts/page-url.sh content/blog/post.md < content/blog/post.md

set -uo pipefail

file="${1:-}"
case "$file" in
    content/pages/_index.md) cat >/dev/null; exit 0 ;;
    content/*.md) ;;
    *) cat >/dev/null; exit 0 ;;
esac

# The top-level front matter keys: the lines between the +++ fences, up to the
# first [table].
front=$(awk '
    /^\+\+\+[[:space:]]*$/ { n++; if (n == 2) exit; next }
    n == 1 && /^\[/ { exit }
    n == 1 { print }
')

# The string or boolean value of a top-level key.
value() {
    printf '%s\n' "$front" | sed -n "s/^$1[[:space:]]*=[[:space:]]*//p" | head -n 1 \
        | sed -e 's/[[:space:]]*$//' -e 's/^"\(.*\)"$/\1/' -e "s/^'\(.*\)'\$/\1/"
}

slugify() {
    printf '%s' "$1" | perl -CS -MUnicode::Normalize -pe '$_ = NFD($_); s/\p{Mn}//g' \
        | iconv -f UTF-8 -t ASCII//TRANSLIT 2>/dev/null | tr '[:upper:]' '[:lower:]' \
        | sed -e 's/[^a-z0-9][^a-z0-9]*/-/g' -e 's/^-//' -e 's/-$//'
}

[ "$(value render)" = "false" ] && exit 0
[ "$(value draft)" = "true" ] && exit 0

dir=$(dirname "${file#content}")
[ "$dir" = "." ] && dir=/
dir="${dir%/}/"

name=$(basename "$file")
if [ "$name" = "_index.md" ]; then
    printf '%s\n' "$dir"
    exit 0
fi

path=$(value path | sed -e 's|^/*||' -e 's|/*$||')
if [ -n "$path" ]; then
    printf '/%s/\n' "$path"
    exit 0
fi

slug=$(value slug)
[ -n "$slug" ] || slug="${name%.md}"
printf '%s%s/\n' "$dir" "$(slugify "$slug")"
