#!/usr/bin/env bash
# Upload public/ to S3 and invalidate CloudFront, with the AWS CLI (preinstalled
# on GitHub's runners) instead of a third-party action, so there is no Node
# runtime to be deprecated. Run by .github/workflows/publish.yml after the build
# and pre-compress steps; needs BUCKET and DISTRIBUTION_ID, plus the usual AWS
# credentials and region.

set -euo pipefail
cd "$(dirname "$0")/.."

# The alias list is read first, so that a failure in scripts/aliases.sh (or an
# alias page it can't parse) stops the deploy before anything is uploaded; a
# failure inside a `< <(...)` loop would be invisible to `set -e`, and the site
# would go out without its 301s. Used after the syncs, see below.
aliases=$(scripts/aliases.sh public)
[ -n "$aliases" ] || { echo "deploy.sh: no alias pages found in public/" >&2; exit 1; }

# Assets are either hash-busted by Zola (CSS/JS) or get a new filename when
# replaced, so they can be cached for a year, and `immutable` tells Firefox
# and Safari not to check them again when a page is reloaded. Everything else
# (HTML, feeds, robots.txt, the feed stylesheet…) keeps the same URL across
# deploys and gets a week, matched by whatever the first pass did not claim.
ASSETS=(js css svg ttf woff woff2 pdf png jpg jpeg JPG JPEG gif ico webp avif)
ASSET_CACHE='max-age=31536000, public, immutable'
OTHER_CACHE='max-age=604800, public'
include=() exclude=()
for ext in "${ASSETS[@]}"; do
    include+=(--include "*.$ext")
    exclude+=(--exclude "*.$ext")
done

# Sync public/ (or one of its compressed copies) to the bucket, with
# both cache lifetimes; extra arguments are passed to both passes, last,
# because later --include/--exclude filters win.
# --exclude '*.DS_Store' keeps macOS junk out if public/ was built locally.
sync() {
    local src="$1" dest="$2"; shift 2
    aws s3 sync "$src" "$dest" --delete --no-progress \
        --exclude '*' "${include[@]}" \
        --cache-control "$ASSET_CACHE" "$@"
    aws s3 sync "$src" "$dest" --delete --no-progress \
        "${exclude[@]}" --exclude '*.DS_Store' \
        --cache-control "$OTHER_CACHE" "$@"
}

# Compressed copies first, so the function never points at a copy
# that isn't there yet. Excluded paths are also kept out of --delete,
# so syncing the originals leaves _br/ and _gz/ alone, and syncing the
# copies leaves the uncompressed ones (see Pre-compress) alone.
for enc in br gz; do
    if [ "$enc" = br ]; then encoding=br; else encoding=gzip; fi
    skip=()
    while IFS= read -r f; do skip+=(--exclude "$f"); done < "uncompressed-$enc"
    sync "public/_$enc/" "s3://$BUCKET/_$enc" --content-encoding "$encoding" "${skip[@]}"

    while IFS= read -r f; do
        cache="$OTHER_CACHE"
        for ext in "${ASSETS[@]}"; do
            if [[ "$f" == *."$ext" ]]; then cache="$ASSET_CACHE"; fi
        done
        aws s3 cp "public/_$enc/$f" "s3://$BUCKET/_$enc/$f" --no-progress --cache-control "$cache"
    done < "uncompressed-$enc"
done
sync public/ "s3://$BUCKET" --exclude '_br/*' --exclude '_gz/*'

# Aliases (Zola's redirect pages and the hand-made static/changelog) are
# uploaded again with --website-redirect, which makes S3's website endpoint
# answer with a 301 to the target instead of serving the HTML redirect page.
# The CloudFront function rewrites /over/ to /_br/over/index.html or
# /_gz/over/index.html, so those keys need the redirect too, and the function
# stays as it is. The metadata is only set on upload, so this runs after the
# syncs (which would otherwise upload the files without it).
#
# The uploads run in parallel, 2 per CPU: 207 of them took 110 s one at a time
# and 18 s at 16 at a time (23 Dec 2026, 8 cores). Starting the AWS CLI is
# CPU-bound (about 0.5 s per call), so more than 2 per CPU gains nothing. The
# job list is built first, as NUL-separated records of source, key, target and
# content encoding ("none" for no encoding, as BSD and GNU xargs -0 differ on
# empty items). If an upload fails, xargs exits non-zero, which stops the
# script before the invalidation; aws prints its own error.
jobs=$(( $(getconf _NPROCESSORS_ONLN 2>/dev/null || echo 4) * 2 ))
export BUCKET OTHER_CACHE
tab=$(printf '\t')
{
    while IFS="$tab" read -r path target; do
        for dir in public public/_br public/_gz; do
            encoding=none
            case "$dir" in
                public/_br) encoding=br ;;
                public/_gz) encoding=gzip ;;
            esac
            if [ "$dir" != public ] && grep -qxF -- "$path" "uncompressed-${dir#public/_}"; then
                encoding=none
            fi
            key="${dir#public}/$path"
            printf '%s\0%s\0%s\0%s\0' "$dir/$path" "${key#/}" "$target" "$encoding"
        done
    done <<EOF
$aliases
EOF
} | xargs -0 -n 4 -P "$jobs" sh -c '
    if [ "$4" = none ]; then
        aws s3 cp "$1" "s3://$BUCKET/$2" --no-progress \
            --website-redirect "$3" --cache-control "$OTHER_CACHE"
    else
        aws s3 cp "$1" "s3://$BUCKET/$2" --no-progress \
            --website-redirect "$3" --cache-control "$OTHER_CACHE" --content-encoding "$4"
    fi' sh

aws cloudfront create-invalidation --distribution-id "$DISTRIBUTION_ID" --paths "/*"
