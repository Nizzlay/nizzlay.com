#!/usr/bin/env bash
# Writes a column-width copy of every PNG or JPEG wider than 900 px, so
# standard screens don't download more than they show: the article column is
# 808 px wide (tabi's 1000 px layout minus 2 * 6rem), and a browser scales a
# wider image down. foo.jpg gets foo-800w.jpg, 800 px wide with the same aspect
# ratio. The `image` component (templates/components/image.html) serves it
# through `srcset` (with a 800 px slot, just under the column, so that standard
# screens pick the copy), and high-density screens still get the full-size
# image.
#
# A copy is rewritten every time, so an edited original gets a fresh one.
# Narrower images, other formats and copies themselves (-800w) are skipped
# silently. Prints the path of each copy it writes, so the pre-commit hook can
# compress and commit them. Fails, naming the file, when a copy can't be made.
#
# Uses sips, which comes with macOS.
#
# Usage: scripts/image-variants.sh [file ...]

set -uo pipefail

min_width=900
copy_width=800
failed=0

for file in "$@"; do
    case "$file" in
        *-800w.*) continue ;;
        *.[Pp][Nn][Gg]|*.[Jj][Pp][Gg]|*.[Jj][Pp][Ee][Gg]) ;;
        *) continue ;;
    esac
    [ -f "$file" ] || continue

    width=$(sips -g pixelWidth "$file" 2>/dev/null | awk '/pixelWidth/ { print $2 }')
    case "$width" in
        ''|*[!0-9]*)
            echo "image-variants: can't read the width of $file" >&2
            failed=1
            continue
            ;;
    esac
    [ "$width" -gt "$min_width" ] || continue

    copy="${file%.*}-${copy_width}w.${file##*.}"
    if sips --resampleWidth "$copy_width" "$file" --out "$copy" >/dev/null 2>&1 && [ -s "$copy" ]; then
        echo "$copy"
    else
        rm -f -- "$copy"
        echo "image-variants: failed to make a copy of $file" >&2
        failed=1
    fi
done

exit "$failed"
