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
    # base.html's second edit: until tabi merges welpo/tabi#746 (remove it
    # then), the 404 page gets tabi's noindex tag, as nothing set is_404.
    'base.html'
    's|<html lang="{{ lang }}"|<html lang="{{ page?.extra?.lang \| default(value=lang) }}"|
s|^{%- if not paginator is defined -%}{%- set paginator = {} -%}{%- endif -%}$|&{%- set is_404 = not current_path is defined -%}|'
    'atom.xml'
    's|<entry xml:lang="{{ page.lang }}">|<entry xml:lang="{{ page.extra.lang \| default(value=page.lang) }}">|'
    # 1. tabi declares every favicon as a PNG; the site's is an SVG
    #    (img/profile.svg). Cache-busted like the banner and h-card, which use
    #    the same file.
    # 2. tabi loads the code highlighting stylesheet on every page; only load it
    #    on pages that have a highlighted code block.
    # 3. and 4. Until tabi merges welpo/tabi#749 (remove these two edits
    #    then): a page without a description gets no meta description, rather
    #    than its summary cut off with "…" or the site's description, which
    #    gave ~100 pages the same one, in English on Dutch posts too. Search
    #    engines write a snippet from the page instead. The site's description
    #    is still the home page's, when content/_index.md has none.
    # 5. Until tabi merges welpo/tabi#726 (remove this edit then, with
    #    base.html's first edit and atom.xml's): og:locale follows a post's
    #    `[extra] lang` too, like <html lang>, so a Dutch post's is nl_NL, not
    #    en_GB.
    # 6. Until tabi merges welpo/tabi#744 (remove this edit then): the home
    #    page's og:type is website, not article.
    # 7. Until tabi merges welpo/tabi#747 (remove this edit then, with the
    #    sitemap.xml ones): pages and sections with `[extra] noindex = true`,
    #    and the taxonomy pages in config.toml's noindex_page_types, get the
    #    noindex robots tag.
    'partials/header.html'
    's|<link rel="icon" type="image/png" href="{{ get_url(path=config.extra.favicon) }}"/>|<link rel="icon" type="{% if config.extra.favicon is ending_with(pat=".svg") %}image/svg+xml{% else %}image/png{% endif %}" href="{{ get_url(path=config.extra.favicon, cachebust=true) }}"/>|
s|{%- set stylesheets = \[...stylesheets, "giallo.css"\] -%}|{%- if (page?.content \| default(value="")) is containing(pat="giallo z-code") or (section?.content \| default(value="")) is containing(pat="giallo z-code") -%}{%- set stylesheets = [...stylesheets, "giallo.css"] -%}{%- endif -%}|
/^    {%- elif page.summary %}$/,/og:description" content="{{ page.summary/d
s|^    {%- else %}$|    {%- elif section and section.relative_path is starting_with(pat="_index.") %}|
s|<meta property="og:locale" content="{{< translate key="date_locale" default="en_GB" />}}" />|{%- set page_lang = page?.extra?.lang \| default(value=lang) -%}{%- set locale_strings = language_strings -%}{%- if page_lang != lang -%}{%- set locale_strings = load_data(path="i18n/" ~ page_lang ~ ".toml", required=false) or load_data(path="themes/tabi/i18n/" ~ page_lang ~ ".toml", required=false) or {} -%}{%- endif -%}<meta property="og:locale" content="{{< translate key="date_locale" default="en_GB" language_strings={locale_strings} />}}" />|
s|<meta property="og:type" content="article" />|<meta property="og:type" content="{% if section and section.relative_path is starting_with(pat="_index.") %}website{% else %}article{% endif %}" />|
s|^    {% if is_404 %}$|    {%- set noindex_page_types = config.extra.noindex_page_types \| default(value=[]) -%}{%- set noindex = is_404 or page?.extra?.noindex or section?.extra?.noindex -%}{%- if term?.name -%}{%- set noindex = noindex or "taxonomy_single" in noindex_page_types or (taxonomy.name ~ "/single") in noindex_page_types -%}{%- elif taxonomy?.name -%}{%- set noindex = noindex or "taxonomy_list" in noindex_page_types or (taxonomy.name ~ "/list") in noindex_page_types -%}{%- endif %}{% if noindex %}|'
    # Until tabi merges welpo/tabi#747 (remove these three then): the sitemap
    # leaves out the pages partials/header.html marks noindex. Taxonomy pages
    # and paginated pages have no `extra` in it, so they're found by permalink.
    'sitemap.xml'
    's|type="text/xsl"?>$|&{%- set noindex_page_types = config.extra.noindex_page_types \| default(value=[]) -%}{%- set noindex_lists = [] -%}{%- set noindex_term_prefixes = [] -%}{%- set taxonomies_by_lang = [[config.default_language, config.taxonomies]] -%}{%- for code, language in config.languages -%}{%- set_global taxonomies_by_lang = [...taxonomies_by_lang, [code, language.taxonomies]] -%}{%- endfor -%}{%- for lang_taxonomies in taxonomies_by_lang -%}{%- for taxonomy in lang_taxonomies[1] -%}{%- set noindex_list = "taxonomy_list" in noindex_page_types or (taxonomy.name ~ "/list") in noindex_page_types -%}{%- set noindex_terms = "taxonomy_single" in noindex_page_types or (taxonomy.name ~ "/single") in noindex_page_types -%}{%- if noindex_list or noindex_terms -%}{%- set taxonomy_permalink = get_taxonomy(kind=taxonomy.name, lang=lang_taxonomies[0]) -%}{%- set taxonomy_permalink = taxonomy_permalink.permalink -%}{%- if noindex_list -%}{%- set_global noindex_lists = [...noindex_lists, taxonomy_permalink] -%}{%- endif -%}{%- if noindex_terms -%}{%- set_global noindex_term_prefixes = [...noindex_term_prefixes, taxonomy_permalink] -%}{%- endif -%}{%- endif -%}{%- endfor -%}{%- endfor -%}{%- set noindex_sections = [] %}|
s|^    {%- for sitemap_entry in entries %}$|&{%- set permalink = sitemap_entry.permalink -%}{%- set_global exclude = permalink in noindex_lists -%}{%- if sitemap_entry.extra?.noindex -%}{%- set_global exclude = true -%}{%- set_global noindex_sections = [...noindex_sections, permalink] -%}{%- elif sitemap_entry.extra is none -%}{%- for prefix in noindex_term_prefixes -%}{%- if permalink is starting_with(pat=prefix) and permalink != prefix -%}{%- set_global exclude = true -%}{%- endif -%}{%- endfor -%}{%- for prefix in noindex_sections -%}{%- if permalink is starting_with(pat=prefix) and permalink \| replace(from=prefix, to="") is matching(pat="^[^/]+/[0-9]+/$") -%}{%- set_global exclude = true -%}{%- endif -%}{%- endfor -%}{%- endif -%}{%- if not exclude %}|
s|^    {%- endfor %}$|    {%- endif %}{%- endfor %}|'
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
    # Until tabi merges welpo/tabi#735 and #736 (remove these two then, and
    # page_header.html's first edit):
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
    # 1. Until tabi merges welpo/tabi#736: the feed icon, as above.
    # 2. to 4., and main_page_posts_list.html below: until tabi merges
    #    welpo/tabi#743 (remove these then). The home page has one <h1>, the
    #    banner's title: page_header gets a heading_level, and "Latest posts"
    #    below the banner is an <h2>. It looks the same, as .section-title
    #    sets its size, weight and margins.
    'components/page_header.html'
    's|<img loading="lazy" alt="feed"|<img loading="lazy" decoding="async" alt="feed"|
s|show_feed_icon = false) %}|show_feed_icon = false, heading_level = 1) %}|
s|<h1 class="title-container section-title bottom-divider">|<h{{ heading_level }} class="title-container section-title bottom-divider">|
s|</h1>|</h{{ heading_level }}>|'
    'partials/main_page_posts_list.html'
    's|{{< page_header title={section.title} />}}|{%- set heading_level = 1 -%}{%- if section?.extra?.header -%}{%- set heading_level = 2 -%}{%- endif -%}{{< page_header title={section.title} heading_level={heading_level} />}}|'
    # 1. script-src allows the speculation rules (config.toml's
    #    extra.speculation_rules, which templates/tabi/extend_body.html puts on
    #    every page) by the hash of their text, so it can't go out of date.
    # 2. GoatCounter's script comes from this site (see analytics.html below),
    #    so script-src doesn't allow gc.zgo.at. Its counting endpoint stays in
    #    connect-src.
    'partials/content_security_policy.html'
    's|{#- Initialise a base connect-src directive -#}|{%- if config.extra.speculation_rules -%}{%- set script_src = script_src ~ " '\''sha256-" ~ get_hash(literal=config.extra.speculation_rules, sha_type=256, base64=true) ~ "'\''" -%}{%- endif -%}&|
/{%- set script_src = script_src ~ " gc\.zgo\.at" -%}/d'
    # GoatCounter's script is a copy in static/js/count.js, so pages don't
    # connect to gc.zgo.at for it; the page views still go to GoatCounter.
    # .github/workflows/update-goatcounter.yml opens a pull request when
    # GoatCounter changes it. Cache-busted, as scripts are cached for a year.
    'partials/analytics.html'
    's|src="https://gc.zgo.at/count.js"|src="{{ get_url(path="js/count.js", cachebust=true) }}"|'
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
