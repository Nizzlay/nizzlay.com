#!/usr/bin/env bash
# Site copies of tabi templates that need a small change, kept as "tabi's file
# plus a sed edit" so they can follow tabi updates:
#
#   scripts/template-overrides.sh check    fail if a copy differs from tabi + edit
#   scripts/template-overrides.sh update   regenerate the copies from tabi
#
# `check` runs in the test build, so a tabi update PR shows when a copy is out
# of date (or when tabi changed the line the edit applies to).

set -euo pipefail
cd "$(dirname "$0")/.."

# Template path (relative to templates/) and the sed edits applied to tabi's
# copy, one per line; each must still change tabi's file.
# The first two use a post's `[extra] lang` (e.g. "nl" for Dutch posts) for its
# language metadata, while the rest of the site stays in the default language.
OVERRIDES=(
    'base.html'
    's|<html lang="{{ lang }}"|<html lang="{{ page?.extra?.lang \| default(value=lang) }}"|'
    'atom.xml'
    's|<entry xml:lang="{{ page.lang }}">|<entry xml:lang="{{ page.extra.lang \| default(value=page.lang) }}">|'
    # 1. tabi declares every favicon as a PNG; the site's is an SVG
    #    (img/profile.svg). Cache-busted like the banner and h-card, which use
    #    the same file.
    # 2. tabi loads the code highlighting stylesheet on every page; only load it
    #    on pages that have a highlighted code block.
    # 3. Until tabi merges welpo/tabi#744 (remove this edit then): the home
    #    page's og:type is website, not article.
    'partials/header.html'
    's|<link rel="icon" type="image/png" href="{{ get_url(path=config.extra.favicon) }}"/>|<link rel="icon" type="{% if config.extra.favicon is ending_with(pat=".svg") %}image/svg+xml{% else %}image/png{% endif %}" href="{{ get_url(path=config.extra.favicon, cachebust=true) }}"/>|
s|{%- set stylesheets = \[...stylesheets, "giallo.css"\] -%}|{%- if (page?.content \| default(value="")) is containing(pat="giallo z-code") or (section?.content \| default(value="")) is containing(pat="giallo z-code") -%}{%- set stylesheets = [...stylesheets, "giallo.css"] -%}{%- endif -%}|
s|<meta property="og:type" content="article" />|<meta property="og:type" content="{% if section and section.relative_path is starting_with(pat="_index.") %}website{% else %}article{% endif %}" />|'
    # 1. Tag pages list their posts as an archive (by year, titles only), like
    #    the blog archive, instead of with summaries. Keeps tabi's header and
    #    feed icon. See templates/components/tag_archive.html.
    # 2. Until tabi merges welpo/tabi#741 (remove these two edits then): the
    #    page's content is in a <main>, like archive.html and tags/list.html
    #    below.
    'tags/single.html'
    's|{{< list_posts posts={term.pages} max={max} />}}|{{< tag_archive term={term} />}}|
s|^{% block main_content %}$|{% block main_content %}<main>|
s|^{% endblock main_content %}$|</main>{% endblock main_content %}|'
    # Until tabi merges welpo/tabi#741 (remove these two then): the blog
    # archive has no <main>, so screen reader users can't jump to its content.
    'archive.html'
    's|^{% block main_content %}$|{% block main_content %}<main>|
s|^{% endblock main_content %}$|</main>{% endblock main_content %}|'
    # 1. Until tabi merges welpo/tabi#741 (remove these two edits then): the
    #    tag list is in a <main>, like archive.html above.
    # 2. No space inside the tag links, so their underline (sass/custom.scss)
    #    stops at the tag's name.
    'tags/list.html'
    's|^{% block main_content %}$|{% block main_content %}<main>|
s|^{% endblock main_content %}$|</main>{% endblock main_content %}|
s|{{ term.name }} </a>|{{- term.name -}}</a>|'
    # Until tabi merges welpo/tabi#740 (remove this then): a post's
    # microformats URL is a <data> element instead of an empty link, which
    # screen readers announce as a link without a name.
    'page.html'
    's|<a class="u-url u-uid" href="{{ page.permalink \| safe }}"></a>|<data class="u-url u-uid" value="{{ page.permalink \| safe }}"></data>|'
    # Until tabi merges welpo/tabi#735 and #736 (remove these three then):
    # 1. <small> only allows inline content, so it moves from around the
    #    footer menu and credits into each menu item and the copyright
    #    paragraph, which loses its nested <p>. The footer styles in
    #    sass/custom.scss keep the line heights the same.
    # 2. The feed, email and social icons are decoded asynchronously.
    'partials/footer.html'
    '/^                <small>$/d
/^                <\/small>$/d
s|<a class="nav-links no-hover-padding" href="{{ url }}">|<small><a class="nav-links no-hover-padding" href="{{ url }}">|
/<a class="nav-links no-hover-padding" href="{{ url }}">/,/<\/a>/s|</a>|</a></small>|
s|^            <small>$|            {% include "partials/copyright.html" %}<small>|
/^                {% include "partials\/copyright.html" %}$/d
s|<img loading="lazy" alt=|<img loading="lazy" decoding="async" alt=|'
    'partials/copyright.html'
    's#<p>{{ copyright #<p><small>{{ copyright #
s#| markdown | safe }}</p>#| markdown(inline=true) | safe }}</small></p>#'
    'components/page_header.html'
    's|<img loading="lazy" alt="feed"|<img loading="lazy" decoding="async" alt="feed"|'
)

mode="${1:-check}"
status=0
for ((i = 0; i < ${#OVERRIDES[@]}; i += 2)); do
    file="${OVERRIDES[i]}" edits="${OVERRIDES[i + 1]}"
    theme="themes/tabi/templates/$file" site="templates/$file"

    sed_args=() stale=0
    while IFS= read -r edit; do
        if [ "$(sed -e "$edit" "$theme")" = "$(cat "$theme")" ]; then
            echo "$file: an edit no longer applies to tabi's template; update OVERRIDES: $edit" >&2
            stale=1
        fi
        sed_args+=(-e "$edit")
    done <<< "$edits"
    expected=$(sed "${sed_args[@]}" "$theme")

    if [ "$stale" = 1 ]; then
        status=1
    elif [ "$mode" = update ]; then
        mkdir -p "$(dirname "$site")"
        printf '%s\n' "$expected" > "$site"
        echo "$file: updated"
    elif ! diff -u --label "tabi + edit" --label "$site" <(printf '%s\n' "$expected") "$site"; then
        echo "$file: out of date; run scripts/template-overrides.sh update" >&2
        status=1
    fi
done
exit "$status"
