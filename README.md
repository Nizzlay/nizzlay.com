<p align="center">
    <a href="https://www.getzola.org/">
        <img src="https://img.shields.io/badge/powered_by-Zola-brightgreen?style=flat-square&labelColor=202b2d&color=087e96" alt="Built with Zola"></a>
    <a href="https://github.com/welpo/tabi">
        <img src="https://img.shields.io/badge/theme-tabi-0?style=flat-square&labelColor=202b2d&color=087e96" alt="tabi theme"></a>
    <a href="https://welpo.github.io/tabi/blog/mastering-tabi-settings/">
        <img src="https://img.shields.io/badge/docs-here-0?style=flat-square&labelColor=202b2d&color=087e96" alt="Documentation"></a>
</p>

# tabi start

Start blogging in minutes with [Zola](https://www.getzola.org/) and [tabi](https://github.com/welpo/tabi).

![Screenshot of tabi theme](https://cdn.jsdelivr.net/gh/welpo/tabi@main/light_dark_screenshot.png)

## Quick start

1. On the top right of this page, click "Use this template" → "Create a new repository"
2. Replace placeholders in `content/_index.md` and in the first four lines of `config.toml`
3. Save your profile photo to `static/img/profile.svg` (or change the path to your image in `content/_index.md`)
4. Start writing in `content/blog/`. See `content/blog/hello.md` for an example

> [!TIP]
> Take a look through `config.toml` to customise further (set up [social links](https://welpo.github.io/tabi/blog/mastering-tabi-settings/#social-media-icons), your [email](https://welpo.github.io/tabi/blog/mastering-tabi-settings/#encoded-email)…). The [Mastering tabi Settings](https://welpo.github.io/tabi/blog/mastering-tabi-settings/) guide has more details.

## File structure

```tree
├── config.toml              # Site configuration
├── content/
│   ├── _index.md            # Home page
│   ├── archive/             # Archive page
│   │   └── _index.md        # Archive page section
│   ├── blog/                # Blog posts
│   │   ├── hello.md         # Sample post
│   │   └── _index.md        # Blog section configuration
│   └── projects/            # Projects page
│       ├── cool_project.md  # Sample project
│       └── _index.md        # Projects section configuration
│── static/
│   └── img/
│       └── profile.svg      # Profile picture (home page, h-card, favicon)
└── themes/
    └── tabi/                # tabi theme
```

## Local development

1. [Install Zola](https://www.getzola.org/documentation/getting-started/installation/)
2. Clone your repository
3. Run `git submodule update --init --recursive`
4. Run `zola serve --extra-watch-path data`. Without `--extra-watch-path`, it doesn't notice changes to `data/` (the video thumbnails, see `scripts/video-thumbnails.sh`, and the stats below) until you restart it.
   - The stats page's commits and most popular pages are in `data/*.csv`, which the pre-commit hook updates on every commit with `tools/stats-data` (built with Rust: `brew install rust`). It reads the GoatCounter API key from `GOATCOUNTER_API_KEY` or the Keychain (`security add-generic-password -U -a nizzlay.com -s goatcounter-api-key -w`, which asks for the key). A missing or wrong key stops the commit; offline, the commit goes through with the most popular pages from last time. To update them without committing, run `cargo run --release --manifest-path tools/stats-data/Cargo.toml`.
   - The pre-commit hook's last step builds the site and runs the SEO check (see "SEO check").
   - The pre-commit hook compresses committed images and makes AVIF/WebP versions of PNGs and JPEGs, kept only when smaller (see `templates/components/image.html`). Images wider than 900 px also get an 800 px copy (`foo-800w.jpg`, made by `scripts/image-variants.sh`) for standard screens, served through `srcset` with an 800 px slot, just under the 808 px article column, so standard screens pick the copy.
   - The pre-commit hook keeps the `updated` date of edited posts and standalone pages (`content/pages/`) in sync with the file's last modified time, to the minute (`"2026-12-21T15:54"`; see `scripts/post-dates.sh`). Posts edited on their publish day get none. To commit an edit without it counting as an update (a new meta description, say), run `KEEP_DATES=1 git commit ...`.
5. Visit http://127.0.0.1:1111. You should see [this](https://tabi-start.pages.dev/).

## Deployment

Refer to the [Zola documentation](https://www.getzola.org/documentation/deployment/overview/):

- [AWS S3 Bucket](https://www.getzola.org/documentation/deployment/aws-s3/)
- [Cloudflare Pages](https://www.getzola.org/documentation/deployment/cloudflare-pages/)
- [Codeberg Pages](https://www.getzola.org/documentation/deployment/codeberg-pages/)
- [Docker image](https://www.getzola.org/documentation/deployment/docker-image/)
- [Edgio](https://www.getzola.org/documentation/deployment/edgio/)
- [Fly.io](https://www.getzola.org/documentation/deployment/flyio/)
- [GitHub Pages](https://www.getzola.org/documentation/deployment/github-pages/)
- [GitLab Pages](https://www.getzola.org/documentation/deployment/gitlab-pages/)
- [Netlify](https://www.getzola.org/documentation/deployment/netlify/)
- [Sourcehut Pages](https://www.getzola.org/documentation/deployment/sourcehut/)
- [Vercel](https://www.getzola.org/documentation/deployment/vercel/)
- [Zeabur](https://www.getzola.org/documentation/deployment/zeabur/)

### Pre-compressed files

The publish workflow uploads brotli (quality 11) and zopfli gzip copies of every
text file to `_br/` and `_gz/` in the bucket, under the original paths and with
`Content-Encoding` set. A file that compression doesn't make smaller (a few
tiny ones) gets a copy of the original there instead, without
`Content-Encoding`. The CloudFront Function in
[`cloudfront/precompressed.js`](cloudfront/precompressed.js) serves them,
based on the viewer's `Accept-Encoding`, and adds `Vary: Accept-Encoding` to
their responses. It's attached to the distribution's default behaviour as both
the viewer request and the viewer response function, and set up by hand:

```bash
aws cloudfront create-function --name precompressed \
  --function-config Comment="Serve pre-compressed copies",Runtime=cloudfront-js-2.0 \
  --function-code fileb://cloudfront/precompressed.js
aws cloudfront publish-function --name precompressed --if-match <ETag>
```

Then add it under *Function associations → Viewer request* and *Viewer
response* in the default behaviour. After changing the function, run
`update-function`, then `test-function` with the events in `cloudfront/test/`
(it prints the function's output), and `publish-function`. If the extension
list changes, update `COMPRESSIBLE` in both the function and
`.github/workflows/publish.yml`.

Only attach the function once a deploy has uploaded `_br/` and `_gz/`;
otherwise it points every page at files that don't exist yet.

### Security headers

CloudFront adds these response headers, from the policy in
[`cloudfront/response-headers-policy.json`](cloudfront/response-headers-policy.json).
It keeps what the managed *CORS-and-SecurityHeadersPolicy* sent and adds
stronger headers:

- `Strict-Transport-Security: max-age=63072000; includeSubDomains; preload`
  makes browsers use HTTPS only, for two years, on every subdomain too.
- `Referrer-Policy: strict-origin-when-cross-origin` sends other sites only the
  origin, never the path. The same policy is in a `<meta>` tag, because some
  checkers only read the DOM.
- `X-Content-Type-Options: nosniff` stops browsers guessing a file's type.
- `X-Frame-Options: SAMEORIGIN` keeps other sites from framing the pages.
- `X-XSS-Protection: 0` turns off the old XSS filter. The managed policy's
  `1; mode=block` is deprecated, and OWASP recommends 0, because the filter
  itself could be abused.
- `Cross-Origin-Opener-Policy: same-origin` cuts the link between a page and
  any cross-origin window it opens or is opened from.
- `Permissions-Policy` switches off camera, microphone, geolocation, payment,
  usb, serial, hid, bluetooth and midi. Fullscreen, autoplay, encrypted-media,
  picture-in-picture, the motion sensors and clipboard-write are left alone,
  because the YouTube and Vimeo embeds use them. (Chrome no longer knows
  `browsing-topics` and warns about it in the console, so it isn't listed.)
- CORS allows `*` for simple GET and HEAD requests, like the managed policy.
- S3's `Server: AmazonS3` header is removed. CloudFront then adds its own
  `Server: CloudFront`, which can't be removed: a CloudFront Function deleting
  it in the viewer response was tried (23 Dec 2026), and CloudFront adds it
  back afterwards.

The policy, `nizzlay-security-headers` (`c9d9e536-f0cc-405f-9acd-141134d3ac4b`),
is attached to both distributions: nizzlay.com, and the one for www and
`*.nizzlay.com`. The JSON is the source of truth and is applied by hand, like
the CloudFront Function. To change it, get the current ETag, then update:

```bash
aws cloudfront get-response-headers-policy-config --id c9d9e536-f0cc-405f-9acd-141134d3ac4b
aws cloudfront update-response-headers-policy --id c9d9e536-f0cc-405f-9acd-141134d3ac4b --if-match <etag> \
  --response-headers-policy-config file://cloudfront/response-headers-policy.json
```

The HSTS header carries `preload`, so the domain can be submitted for HSTS
preload at <https://hstspreload.org>. Once browsers ship it, undoing that takes
months, and every subdomain must keep working over HTTPS.

The Content-Security-Policy stays a `<meta>` tag, which is identical on every
page. A header copy would go stale whenever tabi changes an inline-style hash,
and the two policies would then block each other's styles.

### DNS CAA

The domain's CAA records, in
[`route53/caa.json`](route53/caa.json), tell certificate authorities which of
them may issue certificates for nizzlay.com and its subdomains:

- `0 issue "amazon.com"`: Amazon (ACM), for the CloudFront certificates of
  nizzlay.com and `*.nizzlay.com`, which renew automatically;
- `0 issue "letsencrypt.org"`: Let's Encrypt, for `stats.nizzlay.com`, a CNAME
  to GoatCounter, which gets its certificate there. GoatCounter's own CAA
  record covers it today, as CAs follow the CNAME, but without one they'd fall
  back to these;
- `0 issuewild "amazon.com"`: only Amazon may issue a wildcard.

A new service on a subdomain that gets its certificate from another CA needs
that CA added here first. The DNS is in Route 53, and the JSON is applied by
hand:

```bash
aws route53 change-resource-record-sets --hosted-zone-id Z00126951P0PVEPWAVHFS \
  --change-batch file://route53/caa.json
```

### Redirects

Zola writes each `aliases` entry as an HTML page that redirects with JavaScript,
which S3 serves with a 200. After the syncs, `scripts/deploy.sh` uploads every
alias again with `--website-redirect`, so S3's website endpoint answers with a
301. [`scripts/aliases.sh`](scripts/aliases.sh) lists them (Zola's, plus the
hand-made `static/changelog/`). The `_br/` and `_gz/` copies get the redirect too,
because that's where the CloudFront Function sends the request. The 207
uploads run in parallel, 2 per CPU: starting the AWS CLI is CPU-bound (about
0.5 s per call), so one at a time took 110 s and 16 at a time 18 s, and more
than 2 per CPU gains nothing. To check:

```bash
curl -sI https://nizzlay.com/over/   # HTTP/2 301, location: https://nizzlay.com/about/
```

### IndexNow

After a successful publish, `.github/workflows/IndexNow.yml` submits the
sitemap's URLs to IndexNow (Bing, Yandex and others) with
[bojieyang/indexnow-action](https://github.com/bojieyang/indexnow-action). The
action only submits URLs by their `<lastmod>`, those from the last 2 days
(`since: 2`, as a `lastmod` that's only a date counts from midnight), and skips
the ones without. So every URL in the sitemap needs one; the SEO check fails
when one is missing or malformed:

- a page or post: its `updated` (a date and time), or else its `date`. A page
  without a `date` (such as `content/pages/now.md`) needs an `updated`, which
  the pre-commit hook sets, for a new page as well as an edited one
  (`scripts/post-dates.sh`);
- the home page and `/blog/`: the date of the newest post;
- `/stats/`: the date the stats were generated (`data/stats.csv`), which the
  pre-commit hook updates on every commit.

These come from `templates/sitemap.xml`, see `scripts/template-overrides.sh`.

### Redirect guard

The pre-commit hook's first step, [`scripts/check-redirects.sh`](scripts/check-redirects.sh),
stops a commit that would break a page's URL: a page or post that is deleted,
renamed, or given another `path` or `slug`, while its old URL isn't in the
`aliases` of any page. The URL of a file comes from
[`scripts/page-url.sh`](scripts/page-url.sh). Fix it by adding the old URL to a
page's `aliases`. For a page that should really be gone, commit with
`--no-verify`.

## SEO check

[`tools/seo-check`](tools/seo-check) checks the built site for what the Ahrefs
site audit flags, so a regression stops the commit instead of showing up in the
next audit. It reads the HTML of a built site and prints one line per problem, then
`OK: <n> pages` (the indexable pages: not aliases, `noindex` pages or the 404)
or the number of problems, and exits 1 if there are any:

```bash
scripts/check-site.sh
```

The script builds the site into a temporary directory (not `public/`) and checks
that. The pre-commit hook runs it as its last step, on the whole working folder,
untracked pages included; `draft = true` keeps a page out. CI doesn't run it, so
tabi and GoatCounter update pull requests aren't checked on GitHub. After
merging one, pull with `git pull --recurse-submodules` (or set
`git config submodule.recurse true`), so the next commit checks the site against
the new tabi. It checks that:

- `og:type` is `article` for articles, `profile` for the page named by
  `profile_page` in `config.toml`, and `website` for everything else. An
  article is a post (`/blog/<slug>/`) or any other page with a `date`, so a
  dated standalone page is one too;
- articles have the `article:*` Open Graph fields (published and modified time,
  author, section, tags), the profile page has `profile:*`, and no other page
  has either;
- every JSON-LD block parses, an article has one `BlogPosting`, the home page the
  `WebSite` and its author (a `Person`), and `/about/` a `ProfilePage`. Every
  other page has exactly one block, of type `WebPage`, `ContactPage`,
  `AboutPage` or `CollectionPage`, whose `@id` and `url` are the page's
  canonical URL, whose `name` is its `og:title`, whose `isPartOf` is the
  `WebSite` (`https://nizzlay.com/#website`) and whose `description` is the
  meta description, when there is one;
- `og:title` is the page's title as `<title>` shows it: `<title>` without the
  site's name (`og:site_name`) and the separator next to it, whichever end of
  `<title>` they are on and whatever the separator. The home page's is the site's
  name. A section or tag is so shared as "Blog" or "Twitter", not as "Nizzlay".
  The header's `og_title` mirrors tabi's `partials/title.html`;
- an article's `BlogPosting` `image` is the same as its `og:image`;
- a page has exactly one `<h1>`;
- a meta description, when there is one, is 110 to 160 characters;
- every `<img>` has a non-empty `alt`;
- every URL in `sitemap.xml` has a `<lastmod>` (see IndexNow above);
- every page has a social media card (see below): `og:image` is a PNG or JPEG
  of the site, 1200×630 and at most 300 KB, `twitter:card` is
  `summary_large_image`, the alt texts are the page's title;
- robots is `max-image-preview:large`, or `noindex, follow` for a noindex page.

Those fields and the JSON-LD come from `templates/tabi/extend_head.html`, which
reads the names from `[extra.hcard]` and the `mastodon` and `linkedin` entries of
`socials` in `config.toml`. A post's modified time is its visible "Updated on"
date. A standalone page is a `WebPage` unless its front matter sets a
schema.org type, as `content/pages/hello.md` does:

```toml
[extra]
schema_type = "ContactPage"
```

Sections (such as `/blog/`), `/tags/` and each tag's page are always a
`CollectionPage`. The 404 page has no JSON-LD.

To add a check, write a function in `tools/seo-check/src/checks.rs`, list it in
`PAGE_CHECKS` or `SITE_CHECKS`, and add a unit test next to it.

## HTML validation

The same script, `scripts/check-site.sh`, also validates every page of the build
with the W3C checker, [vnu](https://validator.github.io/validator/) (`brew
install vnu`), errors only. On 23 Dec 2026 it found two tabi bugs on every post,
which is why it's in the hook. Its info warnings, such as the CSP note on
JSON-LD data blocks, are ignored. Errors read like
`"blog/x/index.html":21.1169-21.1205: error: ...`. Without vnu, the hook skips
this check with a note on stderr.

## Social media cards

Each page has its own card for link previews on social media (`og:image`; tabi
points `twitter:image` at the same file). [`tools/social-cards`](tools/social-cards)
renders them without a browser. A card is a 1200×630 image on the site's dark
background:

- on the left, the page's first image, cropped to a square with rounded
  corners. That's the first Markdown image, `image` shortcode or YouTube/Vimeo
  video (its thumbnail from `data/videos.toml`), skipping remote images and
  code. A page without one gets the profile picture;
- on the right, the title in Inter Bold, wrapped to at most 5 lines and ending
  in "…" when it's longer. The home page's title is the site's `title` from
  `config.toml`;
- under a title of at most 2 lines, the page's `description` from its front
  matter, in grey Inter Regular, wrapped to at most 6 lines (also ending in
  "…"). A longer title leaves no room for it. The title and description are
  centred together above the footer;
- at the bottom right, an orange bar and "Nizzlay.com" in orange.

Emoji are drawn in colour, from Noto Color Emoji.

The size suits every platform: Facebook, LinkedIn, X, Discord and WhatsApp show
1.91:1 uncropped, Slack crops it to 2:1 and LinkedIn clips the edges, so the
image and text stay 60 px from every edge. WhatsApp only shows a large preview
for an image under 300 KB, so no card is bigger than that. A card is a JPEG when
its image is a photo (a JPEG source, which includes video thumbnails), and a
PNG otherwise: PNG keeps text and drawings sharp, while a photo in a PNG can
pass 300 KB. A PNG that's still over 300 KB becomes a JPEG, and a JPEG's quality
goes down from 80, in steps of 5 to no lower than 60, until it fits. (WebP isn't
an option, as WhatsApp doesn't show it.)

The tool saves a card as `static/img/social_cards/<name>.png` or `.jpg` (named
after the page's path under `content/`, such as `blog_<slug>`, `pages_now`, or
`index` and `blog` for the home page and the blog), deletes the card in the
other format if there is one, and sets `social_media_card` under `[extra]` in
the page's front matter. It skips drafts and pages with `render = false`. The
fonts are in `tools/social-cards/fonts/` (both under the SIL Open Font License)
and built into the binary, so a card looks the same on any machine. A title or
description with a character neither font has is an error, so no card shows a
blank box.

To make one page's card, pass its file. After a change to the design
(`tools/social-cards/src/layout.rs`), make every card again with `--all`:

```bash
cargo build --release --quiet --manifest-path tools/social-cards/Cargo.toml
tools/social-cards/target/release/social-cards --all
```

It prints each card it wrote, and each page it rewrote (one whose front matter
already names its card isn't printed, so the hook doesn't stage it and
commit any edits of it you left unstaged), and exits 1, naming the page and the
problem, when a card can't be made. The same page always gives the same bytes,
so a card that didn't change doesn't show up in `git status`.

`--all` reports 3 expected errors and exits 1, for now: three posts
(`project-templates-omnifocus.md`, `spreker-bij-share-your-next.md` and
`webinar-de-meerwaarde-van-luiheid-bij-de-online-business-school.md`) have
YouTube videos without a thumbnail in `data/videos.toml`, so their cards can't
be made. Those posts have no card, and use the blog's. `--all` stops at each
of them before writing it, so there is nothing to undo, and the cards of every
other page are written either way.

The pre-commit hook makes the card of every post and page in a commit, and
commits the cards and the front matter changes with it. It doesn't compress
them, as the tool does that itself. `seo-check` checks every page's card: a
PNG or JPEG of exactly 1200×630 and at most 300 KB, `twitter:card` set to
`summary_large_image`, alt texts, and `max-image-preview:large` for robots so
Google may show it large. Tag pages and the 404 page use the home page's card
(`social_media_card` in `config.toml`).

## Updating tabi

### Automated updates

This template includes a [GitHub Action workflow](https://github.com/welpo/tabi-start/blob/main/.github/workflows/update-tabi.yml) that checks for tabi theme updates weekly and creates a PR when updates are available.

#### Setting up permissions

The automated updates require proper GitHub Actions permissions:

1. Go to your repository's Settings → Actions → General
2. Scroll down to "Workflow permissions"
3. Enable "Allow GitHub Actions to create and approve pull requests"
4. Save changes

<details>
<summary>How automated updates work (click to read)</summary>

- Every Monday at midnight (UTC), the workflow checks for new tabi versions
- If an update is found, it creates a PR with:
  - Detailed changelog
  - Links to relevant commits and PRs
  - The exact changes being made
- It runs the Test build workflow. If the build fails, you'll receive an email notification. **Verify the site works locally before merging the PR**
- You can review and merge these updates at your convenience

</details>

### Manual updates

```bash
git submodule update --remote themes/tabi
```

## Updating GoatCounter's script

The site serves its own copy of GoatCounter's `count.js`, in
`static/js/count.js`, so pages don't load it from gc.zgo.at. Every Monday,
[`update-goatcounter.yml`](.github/workflows/update-goatcounter.yml) compares
it with GoatCounter's current one and opens a pull request when it changed. It
uses the same permission as the tabi updates above. The copy in `static/js/`
stays GoatCounter's original, which is what that comparison needs; the publish
workflow minifies the built copy (with the pinned esbuild 0.28.2), keeping its
two comment lines with the license notice. To update it by hand:

```bash
curl -fsS -o static/js/count.js https://gc.zgo.at/count.js
```

## Support

- [tabi documentation](https://welpo.github.io/tabi/)
- [Zola documentation](https://www.getzola.org/documentation/getting-started/overview/)

> [!TIP]
> How was your experience with this template?
>
> Share your thoughts in this [tabi discussion](https://github.com/welpo/tabi/discussions/440) or [report any issues](https://github.com/welpo/tabi/issues/new?&labels=bug&template=2_bug_report.yml) you find! Thank you 🙇🏼‍♂️
