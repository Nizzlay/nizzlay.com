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
    # 1. The favicon is cache-busted, like the banner and h-card, which use the
    #    same file (img/profile.svg).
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
    # 6. Until tabi merges welpo/tabi#747 (remove this edit then, with the
    #    sitemap.xml ones): pages and sections with `[extra] noindex = true`,
    #    and the taxonomy pages in config.toml's noindex_page_types, get the
    #    noindex robots tag.
    # 7. og:type is "profile" for the page config.toml's extra.profile_page
    #    names, "article" for pages with a date (posts), and "website" for
    #    the rest. tabi calls every page an article, including undated ones
    #    (/now/, /blog/), which Ahrefs reports as "article page missing
    #    machine-readable dates".
    # 8. Indexable pages get `max-image-preview:large`, the robots tag that
    #    lets Google show a page's card large, in Discover for example. It
    #    extends edit 6's noindex block with an else, so it goes with that
    #    one. Upstream: #29, after welpo/tabi#747.
    # 9. Until tabi merges upstream candidate 35 (remove this edit then):
    #    og:title is the title <title> shows, without the site's name, so
    #    sections and taxonomy pages (/blog/, /tags/, a tag) are shared as
    #    "Blog", "Tags", "Twitter", not as "Nizzlay". tabi's og:title is
    #    `page.title or config.title`, and only pages have a `page`. The
    #    cascade mirrors partials/title.html, source for source and in the same
    #    order: the home page (the site's name), a passed-in `title`, the
    #    section's title, the page's title, the tag's name, the taxonomy's
    #    name, else "404".
    #    The JSON-LD name follows og:title (upstream candidate 26).
    'partials/header.html'
    's|<link rel="icon" href="{{ get_url(path=config.extra.favicon) }}"/>|<link rel="icon" href="{{ get_url(path=config.extra.favicon, cachebust=true) }}"/>|
s|{%- set stylesheets = \[...stylesheets, "giallo.css"\] -%}|{%- if (page?.content \| default(value="")) is containing(pat="giallo z-code") or (section?.content \| default(value="")) is containing(pat="giallo z-code") -%}{%- set stylesheets = [...stylesheets, "giallo.css"] -%}{%- endif -%}|
/^    {%- elif page.summary %}$/,/og:description" content="{{ page.summary/d
s|^    {%- else %}$|    {%- elif section and section.relative_path is starting_with(pat="_index.") %}|
s|<meta property="og:locale" content="{{< translate key="date_locale" default="en_GB" />}}" />|{%- set page_lang = page?.extra?.lang \| default(value=lang) -%}{%- set locale_strings = language_strings -%}{%- if page_lang != lang -%}{%- set locale_strings = load_data(path="i18n/" ~ page_lang ~ ".toml", required=false) or load_data(path="themes/tabi/i18n/" ~ page_lang ~ ".toml", required=false) or {} -%}{%- endif -%}<meta property="og:locale" content="{{< translate key="date_locale" default="en_GB" language_strings={locale_strings} />}}" />|
s|^    {% if is_404 %}$|    {%- set noindex_page_types = config.extra.noindex_page_types \| default(value=[]) -%}{%- set noindex = is_404 or page?.extra?.noindex or section?.extra?.noindex -%}{%- if term?.name -%}{%- set noindex = noindex or "taxonomy_single" in noindex_page_types or (taxonomy.name ~ "/single") in noindex_page_types -%}{%- elif taxonomy?.name -%}{%- set noindex = noindex or "taxonomy_list" in noindex_page_types or (taxonomy.name ~ "/list") in noindex_page_types -%}{%- endif %}{% if noindex %}|
s|<meta property="og:type" content="{% if section and section.relative_path is starting_with(pat="_index.") %}website{% else %}article{% endif %}" />|<meta property="og:type" content="{% if page?.relative_path and page.relative_path == config.extra.profile_page %}profile{% elif page?.date %}article{% else %}website{% endif %}" />|
s|^        <meta name="robots" content="noindex, follow" />$|&{% else %}<meta name="robots" content="max-image-preview:large" />|
s|<meta property="og:title" content="{{ page.title or config.title }}" />|{%- set og_base = "/" -%}{%- if lang != config.default_language -%}{%- set og_base = "/" ~ lang ~ "/" -%}{%- endif -%}{%- set og_title = "404" -%}{%- if current_path and current_path == og_base -%}{%- set og_title = config.title -%}{%- elif title -%}{%- set og_title = title -%}{%- elif section.title -%}{%- set og_title = section.title -%}{%- elif page.title -%}{%- set og_title = page.title -%}{%- elif term.name -%}{%- set og_title = term.name -%}{%- elif taxonomy.name -%}{%- set og_title = language_strings[taxonomy.name] \| default(value=taxonomy.name) \| capitalize -%}{%- endif -%}<meta property="og:title" content="{{ og_title }}" />|'
    # Until tabi merges welpo/tabi#747 (remove these three then): the sitemap
    # leaves out the pages partials/header.html marks noindex. Taxonomy pages
    # and paginated pages have no `extra` in it, so they're found by permalink.
    'sitemap.xml'
    's|type="text/xsl"?>$|&{%- set noindex_page_types = config.extra.noindex_page_types \| default(value=[]) -%}{%- set noindex_lists = [] -%}{%- set noindex_term_prefixes = [] -%}{%- set taxonomies_by_lang = [[config.default_language, config.taxonomies]] -%}{%- for code, language in config.languages -%}{%- set_global taxonomies_by_lang = [...taxonomies_by_lang, [code, language.taxonomies]] -%}{%- endfor -%}{%- for lang_taxonomies in taxonomies_by_lang -%}{%- for taxonomy in lang_taxonomies[1] -%}{%- set noindex_list = "taxonomy_list" in noindex_page_types or (taxonomy.name ~ "/list") in noindex_page_types -%}{%- set noindex_terms = "taxonomy_single" in noindex_page_types or (taxonomy.name ~ "/single") in noindex_page_types -%}{%- if noindex_list or noindex_terms -%}{%- set taxonomy_permalink = get_taxonomy(kind=taxonomy.name, lang=lang_taxonomies[0]) -%}{%- set taxonomy_permalink = taxonomy_permalink.permalink -%}{%- if noindex_list -%}{%- set_global noindex_lists = [...noindex_lists, taxonomy_permalink] -%}{%- endif -%}{%- if noindex_terms -%}{%- set_global noindex_term_prefixes = [...noindex_term_prefixes, taxonomy_permalink] -%}{%- endif -%}{%- endif -%}{%- endfor -%}{%- endfor -%}{%- set noindex_sections = [] %}|
s|^    {%- for sitemap_entry in entries %}$|&{%- set permalink = sitemap_entry.permalink -%}{%- set_global exclude = permalink in noindex_lists -%}{%- if sitemap_entry.extra?.noindex -%}{%- set_global exclude = true -%}{%- set_global noindex_sections = [...noindex_sections, permalink] -%}{%- elif sitemap_entry.extra is none -%}{%- for prefix in noindex_term_prefixes -%}{%- if permalink is starting_with(pat=prefix) and permalink != prefix -%}{%- set_global exclude = true -%}{%- endif -%}{%- endfor -%}{%- for prefix in noindex_sections -%}{%- if permalink is starting_with(pat=prefix) and permalink \| replace(from=prefix, to="") is matching(pat="^[^/]+/[0-9]+/$") -%}{%- set_global exclude = true -%}{%- endif -%}{%- endfor -%}{%- endif -%}{%- if not exclude %}|
s|^    {%- endfor %}$|    {%- endif %}{%- endfor %}|
s|^<urlset .*>$|&{%- set blog_section = get_section(path="blog/_index.md") -%}{%- set newest_post = blog_section.pages \| first -%}{%- set newest_post_date = newest_post.date \| truncate(length=10, end="") -%}{%- set_global stats_generated = "" -%}{%- set stats_csv = load_data(path="data/stats.csv") -%}{%- for record in stats_csv.records -%}{%- if record[0] == "generated" -%}{%- set_global stats_generated = record[1] -%}{%- endif -%}{%- endfor -%}|
s|^        {%- if sitemap_entry.updated %}$|        {%- set_global lastmod = sitemap_entry.updated -%}{%- if sitemap_entry.permalink == get_url(path="/", trailing_slash=true) or sitemap_entry.permalink == get_url(path="blog/", trailing_slash=true) -%}{%- set_global lastmod = newest_post_date -%}{%- elif sitemap_entry.permalink == get_url(path="stats/", trailing_slash=true) -%}{%- set_global lastmod = stats_generated -%}{%- endif -%}{%- if lastmod %}|
s|<lastmod>{{ sitemap_entry.updated }}</lastmod>|<lastmod>{{ lastmod }}</lastmod>|'
    # The last three edits above give every URL a lastmod, because IndexNow's
    # action only submits URLs with a recent one.
    # 1. The home page and the blog section list posts, so they change when
    #    one is published: the date of the newest post (the section sorts by
    #    date, newest first). Until Zola merges #30 (remove the edits that
    #    set newest_post then).
    # 2. /stats/ always gets the date its numbers were generated, even when
    #    stats.md has an `updated`: the pre-commit hook regenerates them on
    #    every commit. Site-specific.
    # Tag pages list their posts as an archive (by year, titles only), like the
    # blog archive, instead of with summaries. Keeps tabi's header and feed
    # icon. See templates/components/tag_archive.html.
    'tags/single.html'
    's|{{< list_posts posts={term.pages} max={max} />}}|{{< tag_archive term={term} />}}|'
    # No space inside the tag links, so their underline (sass/custom.scss)
    # stops at the tag's name.
    'tags/list.html'
    's|{{ term.name }} </a>|{{- term.name -}}</a>|'
    # Until tabi merges upstream candidate 32 (remove this edit then): the
    # h-card block moves from inside <ul class="meta"> to right after it. A
    # <span> isn't allowed as a child of <ul>, so the page wasn't valid HTML.
    # The condition is the same and the block stays in the h-entry article, so
    # microformats parsers still find the post's author.
    'page.html'
    '/^            {%- if config.extra.hcard and config.extra.hcard.enable and/,/^            {%- endif -%}$/d
s|^        </ul>$|&{%- if config.extra.hcard and config.extra.hcard.enable and ( not author_list or author_list is containing(pat=config.author)) -%}{% include "partials/hcard_small.html" %}{%- endif -%}|'
    # Until tabi merges upstream candidate 33 (remove this edit then): the
    # <link rel="webmention"> goes out in <head>, from the site's
    # templates/tabi/extend_head.html, not here in <body>, where rel=webmention
    # isn't valid. The partial's comment said it belongs in the head.
    'partials/webmentions.html'
    '/^<link rel="webmention" /d
1s|^{# Incorporate webmention.io links and script into the page head.$|{# Incorporate webmention.io links and script into the page.|
s|^1. Provide the link to the webmention data in the at webmention.io.$|1. (The link to the webmention data at webmention.io goes in the page head.)|'
    # 1. script-src allows the speculation rules (config.toml's
    #    extra.speculation_rules, which templates/tabi/extend_body.html puts on
    #    every page) by the hash of their text, so it can't go out of date.
    # 2. GoatCounter's script comes from this site (see analytics.html below),
    #    so script-src doesn't allow gc.zgo.at. Its counting endpoint stays in
    #    connect-src.
    'partials/content_security_policy.html'
    's|^    {%- set connect_src = \["'\''self'\''"\] -%}$|&{%- if config.extra.speculation_rules -%}{%- set script_src = [...script_src, "'\''sha256-" ~ get_hash(literal=config.extra.speculation_rules, sha_type=256, base64=true) ~ "'\''"] -%}{%- endif -%}|
/{%- set script_src = \[\.\.\.script_src, "gc\.zgo\.at"\] -%}/d'
    # GoatCounter's script is a copy in static/js/count.js, so pages don't
    # connect to gc.zgo.at for it; the page views still go to GoatCounter.
    # .github/workflows/update-goatcounter.yml opens a pull request when
    # GoatCounter changes it. Cache-busted, as scripts are cached for a year.
    'partials/analytics.html'
    's|src="https://gc.zgo.at/count.js"|src="{{ get_url(path="js/count.js", cachebust=true) }}"|'
    # Until tabi merges upstream candidate 34 (remove these three edits then):
    # the profile images (the home banner, the home page's h-card and the
    # hidden h-card on posts) get decoding="async". sitespeed.io's Coach flags
    # images without a decoding hint, and decoding off the main thread keeps
    # the page responsive.
    'partials/home_banner.html'
    's|id="banner-home-img" src=|id="banner-home-img" decoding="async" src=|'
    'partials/hcard.html'
    's|^\( *\)class="u-photo"$|\1class="u-photo" decoding="async"|'
    'partials/hcard_small.html'
    's|class="u-photo" src=|class="u-photo" decoding="async" src=|'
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
