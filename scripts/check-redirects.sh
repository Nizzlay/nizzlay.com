#!/usr/bin/env bash
# Fails when the staged changes would stop a page's URL from working: a page
# that was deleted, renamed, or given another path or slug, and whose old URL
# isn't in the `aliases` of any page. Visitors and search engines would get a
# 404 instead of a redirect (used by the pre-commit hook, as its first step).
#
# For each deleted, renamed or modified content file, the old URL comes from
# HEAD's version (scripts/page-url.sh) and the new one from the index's. When
# they differ, the old URL must be in the `aliases` of some content file in the
# index (compared without slashes at either end).
#
# Avoids bash 4 features, so it runs under the bash macOS ships.
#
# Usage: scripts/check-redirects.sh

set -uo pipefail
cd "$(dirname "$0")/.." || exit 1

changes=$(git -c core.quotePath=false diff --cached -M --name-status -- 'content/*.md') || exit 1
[ -n "$changes" ] || exit 0

tab=$(printf '\t')
old_urls=""   # lines of "<old url>\t<old path>" that moved
while IFS="$tab" read -r status old new; do
    case "$status" in
        D*|M*) new="$old" ;;
        R*) ;;
        *) continue ;;
    esac
    old_url=$(git -c core.quotePath=false show "HEAD:$old" 2>/dev/null | scripts/page-url.sh "$old")
    [ -n "$old_url" ] || continue
    new_url=""
    case "$status" in
        D*) ;;
        *) new_url=$(git -c core.quotePath=false show ":$new" 2>/dev/null | scripts/page-url.sh "$new") ;;
    esac
    [ "$old_url" = "$new_url" ] && continue
    old_urls="$old_urls$old_url$tab$old
"
done <<EOF2
$changes
EOF2

[ -n "$old_urls" ] || exit 0

# Every alias in the index, one per line, without slashes at either end.
aliases=$(git -c core.quotePath=false ls-files -- 'content/*.md' | while IFS= read -r f; do
    git -c core.quotePath=false show ":$f" 2>/dev/null | awk '
        /^\+\+\+[[:space:]]*$/ { n++; if (n == 2) exit; next }
        n != 1 { next }
        /^aliases[[:space:]]*=/ { inside = 1 }
        inside { print }
        inside && /\]/ { inside = 0 }
    ' | grep -o '"[^"]*"' | tr -d '"' | sed -e 's|^/*||' -e 's|/*$||'
done)

status=0
while IFS="$tab" read -r url from; do
    [ -n "$url" ] || continue
    trimmed=$(printf '%s' "$url" | sed -e 's|^/*||' -e 's|/*$||')
    if ! printf '%s\n' "$aliases" | grep -qxF -- "$trimmed"; then
        echo "check-redirects: $url (from $from) would stop working; add it to a page's aliases"
        status=1
    fi
done <<EOF2
$old_urls
EOF2
exit $status
