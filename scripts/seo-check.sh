#!/usr/bin/env bash
# Builds the site into a temporary directory and runs the SEO check on it (see
# tools/seo-check and the README's "SEO check"), so a regression stops the
# commit instead of waiting for the next audit. It builds the working folder, so
# untracked pages count too; a page marked `draft = true` is left out. It never
# touches public/, so a build you're looking at stays as it is. The pre-commit
# hook runs it as its last step.
#
# Avoids bash 4 features, so it runs under the bash macOS ships.
#
# Usage: scripts/seo-check.sh

set -uo pipefail
cd "$(dirname "$0")/.."

# Git GUIs may not have Homebrew on the PATH.
zola_bin=$(command -v zola || echo /opt/homebrew/bin/zola)
cargo_bin=$(command -v cargo || echo /opt/homebrew/bin/cargo)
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
tools/seo-check/target/release/seo-check "$dir"
