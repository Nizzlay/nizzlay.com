#!/usr/bin/env bash
# Builds the site into a temporary directory and runs two checks on that one
# build, so a regression stops the commit instead of waiting for the next audit:
#   1. the SEO check (see tools/seo-check and the README's "SEO check");
#   2. the W3C HTML checker, vnu (see the README's "HTML validation"). It reports
#      errors only: its info warnings, such as the CSP note on JSON-LD data
#      blocks or "Section lacks heading", are left out on purpose. Without vnu
#      installed, this check is skipped with a note.
# Both checks run even when the first fails, so a commit shows every problem at
# once. It builds the working folder, so untracked pages count too; a page
# marked `draft = true` is left out. It never touches public/, so a build you're
# looking at stays as it is. The pre-commit hook runs it as its last step.
#
# Avoids bash 4 features, so it runs under the bash macOS ships.
#
# Usage: scripts/check-site.sh

set -uo pipefail
cd "$(dirname "$0")/.."

# Git GUIs may not have Homebrew on the PATH.
zola_bin=$(command -v zola || echo /opt/homebrew/bin/zola)
cargo_bin=$(command -v cargo || echo /opt/homebrew/bin/cargo)
vnu_bin=$(command -v vnu || echo /opt/homebrew/bin/vnu)
if [ ! -x "$zola_bin" ]; then
    echo "zola isn't installed (brew install zola)" >&2
    exit 1
fi
if [ ! -x "$cargo_bin" ]; then
    echo "cargo isn't installed (brew install rust)" >&2
    exit 1
fi

dir=$(mktemp -d) || exit 1
trap 'rm -rf -- "$dir"' EXIT

# zola's normal output is hidden; its errors are shown when the build fails.
if ! output=$("$zola_bin" build --output-dir "$dir" --force 2>&1); then
    printf '%s\n' "$output" >&2
    exit 1
fi

"$cargo_bin" build --release --quiet --manifest-path tools/seo-check/Cargo.toml || exit 1

status=0
tools/seo-check/target/release/seo-check "$dir" || status=1

if [ -x "$vnu_bin" ]; then
    # Errors name the file inside the build, without the temporary directory.
    if vnu_output=$("$vnu_bin" --skip-non-html --errors-only --format gnu "$dir" 2>&1); then
        count=$(find "$dir" -name '*.html' | wc -l | tr -d ' ')
        echo "Valid HTML: $count files"
    else
        printf '%s\n' "$vnu_output" | sed -e "s|file:$dir/||g" -e "s|$dir/||g" >&2
        status=1
    fi
else
    echo "vnu isn't installed (brew install vnu), so the HTML wasn't validated" >&2
fi

exit "$status"
