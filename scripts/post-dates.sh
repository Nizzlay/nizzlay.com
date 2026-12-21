#!/usr/bin/env bash
# Keeps the `updated` field of the given Markdown files in sync with their last
# modified date, so tabi's "Last updated" line stays accurate without editing it
# by hand (used by the pre-commit hook).
#
#   - A file with a `date` (a post): when it was last modified on another day
#     than it was published, `updated` becomes that day, in the quoting style of
#     `date`. A new field goes on the line below `date`. A file edited on its
#     publish day needs no `updated`.
#   - A file in content/pages/ without a `date` (a standalone page): `updated`
#     is its last modified day, as a new field below `title`. It has no publish
#     day to compare with, so it always gets one.
#   - Anything else (section indexes, other files) is left alone.
#
# Prints the path of every file it changed, so the hook can stage them. Set
# KEEP_DATES=1 on a commit to skip this (see .githooks/pre-commit).
#
# Avoids bash 4 features, so it runs under the bash macOS ships.
#
# Usage: scripts/post-dates.sh file.md ...

set -uo pipefail
cd "$(dirname "$0")/.." || exit 1

unquote() { sed -e 's/^[a-z]* = //' -e 's/[[:space:]]*$//' -e 's/^"//' -e 's/"$//'; }

status=0
for file in "$@"; do
    [ -f "$file" ] || continue
    case "$file" in
        *_index.md) continue ;;
    esac

    last_modified=$(date -r "$file" +'%Y-%m-%d')
    date_line=$(grep -m 1 '^date = ' "$file")
    # The field the new `updated` goes below, and its value's quoting style.
    if [ -n "$date_line" ]; then
        anchor='date'
        published=$(printf '%s\n' "$date_line" | unquote)
        # A `date` with a time (2026-10-22T14:37:45+02:00) is compared by day.
        published=${published:0:10}
        # A post edited on the day it was published needs no `updated` field.
        [ "$published" = "$last_modified" ] && continue
        case "$date_line" in
            *'"'*) new_value="\"$last_modified\"" ;;
            *)     new_value="$last_modified" ;;
        esac
    else
        case "$file" in
            content/pages/*.md) ;;
            *) continue ;;
        esac
        grep -q '^title = ' "$file" || continue
        anchor='title'
        new_value="\"$last_modified\""
    fi

    updated_line=$(grep -m 1 '^updated = ' "$file")
    if [ -n "$updated_line" ]; then
        # Already correct: leave the file untouched.
        [ "$(printf '%s\n' "$updated_line" | unquote)" = "$last_modified" ] && continue
        # Replace the existing field.
        awk -v v="$new_value" '
            BEGIN { done = 0 }
            /^updated = / && !done { print "updated = " v; done = 1; next }
            { print }
        ' "$file" > "$file.tmp" || { rm -f -- "$file.tmp"; echo "post-dates: failed to rewrite $file" >&2; status=1; continue; }
    else
        # Add it directly below `date` (or `title`).
        awk -v v="$new_value" -v a="$anchor" '
            BEGIN { done = 0; key = "^" a " = " }
            { print }
            $0 ~ key && !done { print "updated = " v; done = 1 }
        ' "$file" > "$file.tmp" || { rm -f -- "$file.tmp"; echo "post-dates: failed to rewrite $file" >&2; status=1; continue; }
    fi

    mv -- "$file.tmp" "$file" || { echo "post-dates: failed to replace $file" >&2; status=1; continue; }
    echo "$file"
done
exit $status
