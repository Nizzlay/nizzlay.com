#!/usr/bin/env bash
# Downloads the thumbnails of the click-to-load videos (see
# templates/components/video.html): for every `youtube` and `vimeo` component
# in the given Markdown files (all of content/ without arguments), the video's
# thumbnail, unless it's there already.
#
#   YouTube: maxresdefault.jpg (1280x720), or for older videos sddefault.jpg or
#   hqdefault.jpg. Those are 4:3, so a 16:9 video's has black bars; they're
#   cropped off, using the video's size from YouTube's oEmbed API.
#   Vimeo: the thumbnail_url from Vimeo's oEmbed API, up to 1280 wide.
#
# A thumbnail is named after its video's title, for search engines: "Eneco
# eRadiator" gets static/video/eneco-eradiator.jpg. data/videos.toml records
# each video's title and thumbnail, by service and id, for the component. A
# video keeps its thumbnail's name when its title changes.
#
# Prints the path of every thumbnail the files use, new or not, and of
# data/videos.toml, so the pre-commit hook can commit them. Fails when a
# thumbnail can't be downloaded: when YouTube or Vimeo can't be reached, or
# the video is gone or can't be embedded. (Without a thumbnail, the video
# still plays, but its placeholder is a black box.)
#
# Uses curl, sips and perl, which come with macOS.
#
# Usage: scripts/video-thumbnails.sh [post.md ...]

set -uo pipefail
cd "$(dirname "$0")/.." || exit 1

dir=static/video
videos_file=data/videos.toml
failed=0

# The thumbnail being downloaded, and its video's oEmbed data; removed if the
# script stops halfway.
tmp=""
json=""
trap 'rm -f -- ${tmp:+"$tmp"} ${json:+"$json"}' EXIT

fail() {
    echo "video-thumbnails: $1" >&2
    failed=1
}

# Download URL $2 to the file $1, and print the HTTP status: 200 when it
# worked, 000 when the server couldn't be reached.
fetch() {
    curl -sL --max-time 30 -o "$1" -w '%{http_code}' -- "$2"
}

# Download $service's oEmbed data for video $id from URL $1 to $json.
oembed() {
    local status
    status=$(fetch "$json" "$1")
    case "$status" in
        200) return 0 ;;
        000) fail "couldn't reach $service for video $id (offline?)" ;;
        *)   fail "$service says video $id is gone, private or can't be embedded (HTTP $status)" ;;
    esac
    return 1
}

# The number or string "$1" from the oEmbed data. YouTube's isn't always valid
# JSON (it can have unescaped quotes in its `html`), so these read the field
# directly instead of parsing it.
json_number() {
    sed -n "s/.*\"$1\":[[:space:]]*\([0-9][0-9]*\).*/\1/p" "$json" | head -n 1
}
json_string() {
    sed -n "s/.*\"$1\":[[:space:]]*\"\([^\"]*\)\".*/\1/p" "$json" | head -n 1 | sed 's|\\/|/|g'
}

# The video's title from the oEmbed data, as "name<TAB>title": the name in
# lowercase ASCII letters and digits with hyphens between the words, cut at a
# word to at most 60 characters ("Introducing OmmWriter Dāna" gets
# introducing-ommwriter-dana, "To-Don't List" to-dont-list), and the title
# escaped for a TOML string.
title_and_name() {
    perl -CSD -MJSON::PP -MUnicode::Normalize -0777 -ne '
        /"title"\s*:\s*("(?:\\.|[^"\\])*")/ or exit 1;
        my $title = JSON::PP->new->allow_nonref->decode($1);
        (my $name = NFKD($title)) =~ s/\p{Mn}//g;
        $name = lc $name;
        my %letters = ("\x{df}" => "ss", "\x{e6}" => "ae", "\x{153}" => "oe", "\x{f8}" => "o");
        $name =~ s/([\x{df}\x{e6}\x{153}\x{f8}])/$letters{$1}/g;
        $name =~ s/[\x27\x{2019}]//g;
        $name =~ s/[^a-z0-9]+/-/g;
        $name =~ s/^-+|-+$//g;
        if (length $name > 60) {
            (my $cut = substr($name, 0, 61)) =~ s/-?[^-]*$//;
            $name = $cut ne "" ? $cut : substr($name, 0, 60);
        }
        (my $toml = $title) =~ s/(["\\])/\\$1/g;
        $toml =~ s/([\x00-\x1f\x7f])/sprintf("\\u%04X", ord $1)/ge;
        print "$name\t$toml\n";
    ' "$json"
}

# The thumbnail's file name that data/videos.toml has for video "$1" (e.g.
# youtube-dQw4w9WgXcQ).
recorded() {
    [ -e "$videos_file" ] || return 0
    awk -v table="[\"$1\"]" '
        $0 == table { found = 1; next }
        /^\[/ { found = 0 }
        found && /^thumbnail = "/ { sub(/^thumbnail = "/, ""); sub(/"$/, ""); print; exit }
    ' "$videos_file"
}

# Whether a thumbnail is called "$1", or data/videos.toml has one by that name.
taken() {
    [ -e "$dir/$1" ] || { [ -e "$videos_file" ] && grep -qxF "thumbnail = \"$1\"" "$videos_file"; }
}

# sips's value for "$1" (pixelWidth, pixelHeight, format) of the image $2.
image_info() {
    sips -g "$1" "$2" | awk -v key="$1:" '$1 == key { print $2 }'
}

# Crop the image $1 to the shape of a $2 x $3 video, if it's off by more than
# a pixel, keeping the middle: this cuts off the black bars of a thumbnail in
# another shape than its video.
crop_to() {
    local width height new_width new_height
    width=$(image_info pixelWidth "$1")
    height=$(image_info pixelHeight "$1")
    new_height=$(((width * $3 + $2 / 2) / $2))
    new_width=$(((height * $2 + $3 / 2) / $3))
    if [ $((height - new_height)) -ge 2 ]; then
        sips -c "$new_height" "$width" "$1" >/dev/null
    elif [ $((width - new_width)) -ge 2 ]; then
        sips -c "$height" "$new_width" "$1" >/dev/null
    fi
}

# Download YouTube video $id's oEmbed data to $json.
youtube_oembed() {
    oembed "https://www.youtube.com/oembed?format=json&maxwidth=1280&maxheight=1280&url=https://www.youtube.com/watch?v=$id"
}

# Download YouTube video $id's thumbnail to $tmp.
youtube_thumbnail() {
    local width height size
    width=$(json_number width)
    height=$(json_number height)
    if [ -z "$width" ] || [ -z "$height" ]; then
        fail "couldn't read the size of YouTube video $id from its oEmbed data"
        return 1
    fi
    for size in maxresdefault sddefault hqdefault; do
        [ "$(fetch "$tmp" "https://i.ytimg.com/vi/$id/$size.jpg")" = 200 ] && break
        rm -f -- "$tmp"
    done
    if [ ! -s "$tmp" ]; then
        fail "couldn't download a thumbnail for YouTube video $id"
        return 1
    fi
    crop_to "$tmp" "$width" "$height" \
        || { fail "couldn't crop the thumbnail of YouTube video $id"; return 1; }
}

# Download Vimeo video $id's oEmbed data to $json.
vimeo_oembed() {
    oembed "https://vimeo.com/api/oembed.json?width=1280&url=https://vimeo.com/$id"
}

# Download Vimeo video $id's thumbnail to $tmp.
vimeo_thumbnail() {
    local url
    url=$(json_string thumbnail_url)
    if [ -z "$url" ]; then
        fail "Vimeo has no thumbnail for video $id"
        return 1
    fi
    if [ "$(fetch "$tmp" "$url")" != 200 ]; then
        fail "couldn't download the thumbnail of Vimeo video $id"
        return 1
    fi
}

# Download video $id's thumbnail as $dir/$name, and record it in
# data/videos.toml if it's new. Without a $name from data/videos.toml, it's
# named after the video's title.
download() {
    local new="" line title
    "${service_name}_oembed" || return 1
    if [ -z "$name" ]; then
        line=$(title_and_name) \
            || { fail "couldn't read the title of $service video $id from its oEmbed data"; return 1; }
        name=${line%%$'\t'*}
        title=${line#*$'\t'}
        # A title without Latin letters or digits, or one another video
        # already has, gets the id.
        if [ -z "$name" ]; then
            name="$key"
        elif taken "$name.jpg"; then
            name="$name-$id"
        fi
        name="$name.jpg"
        new=1
    fi
    "${service_name}_thumbnail" || return 1
    # Saved as JPEG whatever the server sent, for the .jpg name.
    if [ "$(image_info format "$tmp")" != jpeg ] && ! sips -s format jpeg "$tmp" >/dev/null; then
        fail "couldn't convert the thumbnail of $service video $id to JPEG"
        return 1
    fi
    mv -- "$tmp" "$dir/$name" || { fail "couldn't save $dir/$name"; return 1; }
    echo "video-thumbnails: downloaded $dir/$name" >&2
    if [ -n "$new" ]; then
        mkdir -p "$(dirname "$videos_file")"
        if [ ! -e "$videos_file" ]; then
            printf '%s\n' \
                "# The videos in posts, for templates/components/video.html: each video's" \
                "# title, and its thumbnail in static/video/. scripts/video-thumbnails.sh adds" \
                "# them when it downloads a thumbnail. A title can be changed here; it's the" \
                "# label of the video's play button, unless the post gives one." \
                > "$videos_file"
        fi
        printf '\n["%s"]\ntitle = "%s"\nthumbnail = "%s"\n' "$key" "$title" "$name" >> "$videos_file" \
            || { fail "couldn't add $key to $videos_file"; return 1; }
    fi
}

# "service id" for every video, once. Components whose id is an expression
# instead of a literal are skipped.
pattern='\{\{<[[:space:]]*(youtube|vimeo)[[:space:]][^}]*'
if [ $# -eq 0 ]; then
    calls=$(grep -rhoE --include='*.md' "$pattern" content)
else
    calls=$(grep -hoE "$pattern" -- "$@")
fi
videos=$(printf '%s\n' "$calls" \
    | sed -nE "s/^\{\{<[[:space:]]*(youtube|vimeo)[[:space:]].*id=[\"']([^\"']+)[\"'].*/\1 \2/p" \
    | sort -u)

while read -r service_name id; do
    [ -n "$service_name" ] || continue
    key="$service_name-$id"
    name=$(recorded "$key")
    if [ -z "$name" ] || [ ! -e "$dir/$name" ]; then
        case "$service_name" in
            youtube) service=YouTube ;;
            vimeo)   service=Vimeo ;;
        esac
        mkdir -p "$dir"
        tmp="$dir/$key.tmp.jpg"
        json="$dir/$key.tmp.json"
        download
        rm -f -- "$tmp" "$json"
        tmp="" json=""
    fi
    [ -n "$name" ] && [ -e "$dir/$name" ] && echo "$dir/$name"
done <<< "$videos"

[ -n "$videos" ] && [ -e "$videos_file" ] && echo "$videos_file"
exit "$failed"
