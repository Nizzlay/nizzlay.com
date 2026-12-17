//! Writes the numbers for the stats page (templates/stats.html) that Zola
//! can't work out itself, as CSV files in data/, which are committed:
//!
//! - data/commits.csv: commits per month, updating content (posts and pages,
//!   with their images) or tinkering with the website, and the automatic tabi
//!   updates. Merges aren't counted.
//! - data/popular.csv: GoatCounter's visitors per page, all time and per
//!   year: the 25 most visited pages of each.
//! - data/stats.csv: when these numbers are from, and the first commit's
//!   date.
//!
//! The pre-commit hook runs it with --pending, which counts the commit being
//! made too, and commits the files with it. GoatCounter needs an API key that
//! can read statistics, from GOATCOUNTER_API_KEY or else the Keychain:
//!
//!   security add-generic-password -U -a nizzlay.com -s goatcounter-api-key -w
//!
//! (which asks for the key). A missing or wrong key is an error, so it gets
//! fixed rather than missed, and so is a problem with the commits. When
//! GoatCounter can't be reached, the most popular pages stay as they were,
//! with a warning, so committing still works offline. Nothing is written
//! before it's all known.
//!
//! Uses git and curl, so it needs no HTTP or TLS library.
//!
//! Usage: cargo run --release --manifest-path tools/stats-data/Cargo.toml [-- --pending]

use serde_json::Value;
use std::collections::BTreeMap;
use std::env;
use std::fmt;
use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::thread::sleep;
use std::time::Duration;

const COMMITS_CSV: &str = "data/commits.csv";
const POPULAR_CSV: &str = "data/popular.csv";
const STATS_CSV: &str = "data/stats.csv";

/// How many pages data/popular.csv keeps per period. The stats page shows
/// the first that's a post, but the home page, the about page, the blog's
/// index and tag pages can come before it.
const TOP: usize = 25;

/// Where the Keychain keeps the GoatCounter API key.
const KEYCHAIN_ACCOUNT: &str = "nizzlay.com";
const KEYCHAIN_SERVICE: &str = "goatcounter-api-key";

/// Besides content/, a commit updating content only changes images (a post's
/// pictures, video thumbnails), the list of videos, and the files this
/// writes, which are in every commit.
const IMAGES: [&str; 7] = [".png", ".jpg", ".jpeg", ".gif", ".webp", ".avif", ".svg"];
const ALONG_WITH_CONTENT: [&str; 4] = ["data/videos.toml", COMMITS_CSV, POPULAR_CSV, STATS_CSV];

type Result<T> = std::result::Result<T, String>;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("stats-data: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let mut pending = false;
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "--pending" => pending = true,
            _ => {
                return Err(format!(
                    "unknown argument {arg:?}; usage: stats-data [--pending]"
                ))
            }
        }
    }
    let root = git(Path::new("."), &["rev-parse", "--show-toplevel"])?;
    let root = Path::new(root.trim());
    let now = Now::from_git(root)?;

    let commits = Commits::read(root, pending, now.date)?;
    let previous = read_csv(&root.join(STATS_CSV));
    let fetched_before = previous
        .iter()
        .find(|row| row.first().is_some_and(|name| name == "popular_fetched"))
        .and_then(|row| Date::parse(row.get(1)?));
    let popular_rows = match popular(root, now, commits.first.year, fetched_before) {
        Ok(rows) => Some(rows),
        Err(PopularError::Key(error)) => return Err(error),
        Err(PopularError::Other(error)) => {
            match fetched_before {
                Some(date) => eprintln!(
                    "stats-data: warning: couldn't update the most popular pages ({error}); keeping the ones from {date}"
                ),
                None => eprintln!(
                    "stats-data: warning: couldn't get the most popular pages ({error}); the stats page leaves them out"
                ),
            }
            None
        }
    };

    write_csv(
        &root.join(COMMITS_CSV),
        &["month", "content", "website", "automatic"],
        &commits.rows(now.date),
    )?;
    let popular_fetched = match popular_rows {
        Some(rows) => {
            write_csv(
                &root.join(POPULAR_CSV),
                &["period", "path", "visitors"],
                &rows,
            )?;
            Some(now.date)
        }
        None => fetched_before,
    };

    let mut stats = vec![
        vec!["generated".to_string(), now.date.to_string()],
        vec!["first_commit".to_string(), commits.first.to_string()],
    ];
    if let Some(date) = popular_fetched {
        stats.push(vec!["popular_fetched".to_string(), date.to_string()]);
    }
    write_csv(&root.join(STATS_CSV), &["name", "value"], &stats)?;

    let [content, website, automatic] = commits.totals();
    eprintln!(
        "stats-data: {} commits ({content} updating content, {website} tinkering with the website), {automatic} automatic; most popular pages from {}",
        content + website,
        popular_fetched.map_or("nowhere".to_string(), |date| date.to_string()),
    );
    Ok(())
}

// --- Dates ------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Date {
    year: i64,
    month: u32,
    day: u32,
}

impl Date {
    /// A date written as 2025-01-06.
    fn parse(text: &str) -> Option<Self> {
        let mut parts = text.trim().splitn(3, '-');
        Some(Self {
            year: parts.next()?.parse().ok()?,
            month: parts.next()?.parse().ok()?,
            day: parts.next()?.parse().ok()?,
        })
    }

    /// The date `days` days after 1 January 1970 (Howard Hinnant's
    /// civil_from_days).
    fn from_days(days: i64) -> Self {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        Self {
            year: yoe + era * 400 + i64::from(month <= 2),
            month,
            day,
        }
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[derive(Clone, Copy)]
struct Now {
    /// Today, in the time zone the commit is made in.
    date: Date,
    timestamp: i64,
}

impl Now {
    /// Now, from git, which knows the time zone ("Name <email> 1765900000
    /// +0100").
    fn from_git(root: &Path) -> Result<Self> {
        let ident = git(root, &["var", "GIT_COMMITTER_IDENT"])?;
        let mut fields = ident.split_whitespace().rev();
        let (zone, timestamp) = (
            fields.next().unwrap_or_default(),
            fields.next().unwrap_or_default(),
        );
        let bad = || format!("can't read the time from git ({:?})", ident.trim());
        let timestamp: i64 = timestamp.parse().map_err(|_| bad())?;
        if zone.len() != 5 {
            return Err(bad());
        }
        let hours: i64 = zone[1..3].parse().map_err(|_| bad())?;
        let minutes: i64 = zone[3..5].parse().map_err(|_| bad())?;
        let offset = (hours * 3_600 + minutes * 60) * if zone.starts_with('-') { -1 } else { 1 };
        Ok(Self {
            date: Date::from_days((timestamp + offset).div_euclid(86_400)),
            timestamp,
        })
    }

    /// The next whole hour, in UTC, as GoatCounter wants it.
    fn next_hour(&self) -> String {
        let time = (self.timestamp.div_euclid(3_600) + 1) * 3_600;
        let date = Date::from_days(time.div_euclid(86_400));
        format!("{date}T{:02}:00:00Z", time.rem_euclid(86_400) / 3_600)
    }
}

// --- Commits ----------------------------------------------------------------------

#[derive(Clone, Copy)]
enum Kind {
    Content,
    Website,
    Automatic,
}

struct Commits {
    first: Date,
    /// Commits per (year, month), counted per kind.
    months: BTreeMap<(i64, u32), [u64; 3]>,
}

impl Commits {
    /// Every commit but merges, and with `pending`, the one being made: the
    /// files staged for it, by its author, today.
    fn read(root: &Path, pending: bool, today: Date) -> Result<Self> {
        if git(root, &["rev-parse", "--is-shallow-repository"])?.trim() == "true" {
            return Err(
                "this is a shallow clone, and the commit counts need the whole history (git fetch --unshallow)"
                    .to_string(),
            );
        }
        let log = git(
            root,
            &[
                "log",
                "--no-merges",
                "--date=short",
                "--format=%x01%an%x09%ad",
                "--name-only",
            ],
        )?;
        let mut commits = Vec::new();
        for entry in log.split('\x01').skip(1) {
            let mut lines = entry.lines();
            let header = lines.next().unwrap_or_default();
            let (author, date) = header
                .split_once('\t')
                .ok_or_else(|| format!("can't read git log's {header:?}"))?;
            let date =
                Date::parse(date).ok_or_else(|| format!("can't read git log's date {date:?}"))?;
            let files: Vec<&str> = lines.filter(|line| !line.is_empty()).collect();
            commits.push((date, kind(author, &files)));
        }
        if pending {
            let files = git(root, &["diff", "--cached", "--name-only"])?;
            let ident = git(root, &["var", "GIT_AUTHOR_IDENT"])?;
            let author = ident.split(" <").next().unwrap_or_default();
            commits.push((today, kind(author, &files.lines().collect::<Vec<_>>())));
        }
        let first = commits
            .iter()
            .map(|(date, _)| *date)
            .min()
            .ok_or("there are no commits yet")?;
        let mut months = BTreeMap::new();
        for (date, kind) in commits {
            months.entry((date.year, date.month)).or_insert([0; 3])[kind as usize] += 1;
        }
        Ok(Self { first, months })
    }

    /// A row per month, from the first commit's to this one.
    fn rows(&self, today: Date) -> Vec<Vec<String>> {
        let last = self
            .months
            .keys()
            .next_back()
            .copied()
            .unwrap_or_default()
            .max((today.year, today.month));
        let (mut year, mut month) = (self.first.year, self.first.month);
        let mut rows = Vec::new();
        while (year, month) <= last {
            let [content, website, automatic] =
                self.months.get(&(year, month)).copied().unwrap_or_default();
            rows.push(vec![
                format!("{year:04}-{month:02}"),
                content.to_string(),
                website.to_string(),
                automatic.to_string(),
            ]);
            (year, month) = if month == 12 {
                (year + 1, 1)
            } else {
                (year, month + 1)
            };
        }
        rows
    }

    fn totals(&self) -> [u64; 3] {
        self.months.values().fold([0; 3], |sum, counts| {
            [sum[0] + counts[0], sum[1] + counts[1], sum[2] + counts[2]]
        })
    }
}

fn kind(author: &str, files: &[&str]) -> Kind {
    if author.ends_with("[bot]") {
        Kind::Automatic
    } else if is_content(files) {
        Kind::Content
    } else {
        Kind::Website
    }
}

fn is_content(files: &[&str]) -> bool {
    files.iter().any(|file| file.starts_with("content/"))
        && files.iter().all(|file| {
            file.starts_with("content/")
                || ALONG_WITH_CONTENT.contains(file)
                || (file.starts_with("static/")
                    && IMAGES.iter().any(|ext| file.to_lowercase().ends_with(ext)))
        })
}

// --- GoatCounter ------------------------------------------------------------------

/// Why the most popular pages couldn't be fetched.
enum PopularError {
    /// The API key is missing or wrong: an error, so it gets fixed.
    Key(String),
    /// Anything else, like GoatCounter being unreachable: a warning, as it
    /// may well work next time.
    Other(String),
}

impl From<String> for PopularError {
    fn from(error: String) -> Self {
        Self::Other(error)
    }
}

impl From<&str> for PopularError {
    fn from(error: &str) -> Self {
        Self::Other(error.to_string())
    }
}

/// How to store the key, for the errors about it.
fn key_help() -> String {
    format!(
        "set GOATCOUNTER_API_KEY, or put a key that can read statistics in the Keychain with \
         `security add-generic-password -U -a {KEYCHAIN_ACCOUNT} -s {KEYCHAIN_SERVICE} -w` (it asks for the key)"
    )
}

/// The GoatCounter API key: GOATCOUNTER_API_KEY, or else the Keychain's. It
/// comes from `security` on stdout, so it's never an argument.
fn api_key() -> Option<String> {
    if let Some(key) = env::var("GOATCOUNTER_API_KEY")
        .ok()
        .filter(|key| !key.is_empty())
    {
        return Some(key);
    }
    let output = Command::new("security")
        .args([
            "find-generic-password",
            "-a",
            KEYCHAIN_ACCOUNT,
            "-s",
            KEYCHAIN_SERVICE,
            "-w",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let key = String::from_utf8(output.stdout).ok()?.trim().to_string();
    (output.status.success() && !key.is_empty()).then_some(key)
}

/// Rows of (period, path, visitors): all time, then each year from this one
/// back to `first_year`. A year that was over when it was last fetched
/// doesn't change any more, so it's kept from data/popular.csv.
fn popular(
    root: &Path,
    now: Now,
    first_year: i64,
    fetched_before: Option<Date>,
) -> std::result::Result<Vec<Vec<String>>, PopularError> {
    let site =
        goatcounter_site(root).ok_or("config.toml has no GoatCounter in [extra.analytics]")?;
    let key = api_key().ok_or_else(|| {
        PopularError::Key(format!("there's no GoatCounter API key; {}", key_help()))
    })?;
    let old = read_csv(&root.join(POPULAR_CSV));
    let end = now.next_hour();
    let mut rows = Vec::new();
    push_top(
        &mut rows,
        "all",
        hits(&site, &key, &format!("{first_year}-01-01T00:00:00Z"), &end)?,
    );
    for year in (first_year..=now.date.year).rev() {
        let period = year.to_string();
        let kept: Vec<Vec<String>> = old
            .iter()
            .filter(|row| row.first() == Some(&period))
            .cloned()
            .collect();
        if year < now.date.year
            && fetched_before.is_some_and(|date| date.year > year)
            && !kept.is_empty()
        {
            rows.extend(kept);
        } else {
            let next_year = format!("{}-01-01T00:00:00Z", year + 1);
            let until = if next_year < end {
                next_year
            } else {
                end.clone()
            };
            push_top(
                &mut rows,
                &period,
                hits(&site, &key, &format!("{year}-01-01T00:00:00Z"), &until)?,
            );
        }
    }
    Ok(rows)
}

fn push_top(rows: &mut Vec<Vec<String>>, period: &str, hits: Vec<(String, u64)>) {
    for (path, visitors) in hits.into_iter().take(TOP) {
        rows.push(vec![period.to_string(), path, visitors.to_string()]);
    }
}

/// GoatCounter's address, from [extra.analytics] in config.toml.
fn goatcounter_site(root: &Path) -> Option<String> {
    let config = fs::read_to_string(root.join("config.toml")).ok()?;
    let mut in_section = false;
    let mut values = BTreeMap::new();
    for line in config.lines().map(str::trim) {
        if line.starts_with('[') {
            in_section = line == "[extra.analytics]";
        } else if in_section && !line.starts_with('#') {
            let Some((name, value)) = line.split_once('=') else {
                continue;
            };
            let Some(value) = value.trim().strip_prefix('"') else {
                continue;
            };
            let Some((value, _)) = value.split_once('"') else {
                continue;
            };
            values.insert(name.trim().to_string(), value.to_string());
        }
    }
    if values.get("service").map(String::as_str) != Some("goatcounter") {
        return None;
    }
    match values.get("self_hosted_url") {
        Some(url) if !url.is_empty() => Some(url.trim_end_matches('/').to_string()),
        _ => Some(format!("https://{}.goatcounter.com", values.get("id")?)),
    }
}

/// Visitors per page from `start` to `end`, most first: the 100 most visited
/// paths, combined by page.
fn hits(
    site: &str,
    key: &str,
    start: &str,
    end: &str,
) -> std::result::Result<Vec<(String, u64)>, PopularError> {
    let url = format!("{site}/api/v0/stats/hits?start={start}&end={end}&limit=100");
    let mut attempt = 0;
    let (status, body) = loop {
        attempt += 1;
        // GoatCounter allows 4 requests a second.
        sleep(Duration::from_millis(300));
        let (status, body) = curl(&url, key)?;
        if status == 429 && attempt < 3 {
            sleep(Duration::from_secs(1));
            continue;
        }
        break (status, body);
    };
    match status {
        200 => {}
        401 => {
            return Err(PopularError::Key(format!(
                "GoatCounter says the API key is wrong (HTTP 401); {}",
                key_help()
            )))
        }
        403 => {
            return Err(PopularError::Key(format!(
                "GoatCounter says the API key can't read statistics (HTTP 403); {}",
                key_help()
            )))
        }
        _ => {
            let error = serde_json::from_str::<Value>(&body)
                .ok()
                .and_then(|json| json.get("error")?.as_str().map(str::to_string));
            return Err(format!(
                "HTTP {status}{}",
                error.map_or(String::new(), |error| format!(": {error}"))
            )
            .into());
        }
    }
    let json: Value = serde_json::from_str(&body)
        .map_err(|error| format!("GoatCounter's answer isn't JSON ({error})"))?;
    let mut visitors: BTreeMap<String, u64> = BTreeMap::new();
    for hit in json["hits"]
        .as_array()
        .ok_or("GoatCounter's answer has no hits")?
    {
        if hit["event"].as_bool() == Some(true) {
            continue;
        }
        let (Some(path), Some(count)) = (hit["path"].as_str(), hit["count"].as_u64()) else {
            continue;
        };
        *visitors.entry(page_path(path)).or_default() += count;
    }
    let mut ranked: Vec<(String, u64)> = visitors.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Ok(ranked)
}

/// The page's path as Zola writes it: /blog/hello/ for GoatCounter's
/// /blog/hello, without a query string.
fn page_path(path: &str) -> String {
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let path = match path.find("://") {
        Some(scheme) => path[scheme + 3..]
            .find('/')
            .map_or("/", |host| &path[scheme + 3 + host..]),
        None => path,
    };
    let mut path = if path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{path}")
    };
    if !path.ends_with('/') && !path.rsplit('/').next().unwrap_or_default().contains('.') {
        path.push('/');
    }
    path
}

/// GET `url` with the API key, as (HTTP status, body). The key goes to curl
/// on stdin rather than as an argument, which other processes could see.
fn curl(url: &str, key: &str) -> Result<(u16, String)> {
    let mut child = Command::new("curl")
        .args([
            "--silent",
            "--show-error",
            "--max-time",
            "60",
            "--config",
            "-",
            "--write-out",
            "\n%{http_code}",
            url,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("couldn't run curl: {error}"))?;
    let config = format!(
        "header = \"Authorization: Bearer {key}\"\nheader = \"Content-Type: application/json\"\n"
    );
    child
        .stdin
        .take()
        .ok_or("couldn't write to curl")?
        .write_all(config.as_bytes())
        .map_err(|error| format!("couldn't write to curl: {error}"))?;
    let output = child
        .wait_with_output()
        .map_err(|error| format!("curl failed: {error}"))?;
    if !output.status.success() {
        // "curl: (7) Failed to connect to …" without its "curl: (7) ".
        let error = String::from_utf8_lossy(&output.stderr);
        let error = error.trim().trim_start_matches("curl: ");
        let error = match error
            .strip_prefix('(')
            .and_then(|rest| rest.split_once(") "))
        {
            Some((code, rest)) if code.chars().all(|c| c.is_ascii_digit()) => rest,
            _ => error,
        };
        return Err(error.to_string());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let (body, status) = text.rsplit_once('\n').ok_or("curl gave no HTTP status")?;
    let status = status
        .trim()
        .parse()
        .map_err(|_| "curl gave no HTTP status")?;
    Ok((status, body.to_string()))
}

// --- Files ------------------------------------------------------------------------

fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "core.quotePath=false"])
        .args(args)
        .output()
        .map_err(|error| format!("couldn't run git: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    String::from_utf8(output.stdout)
        .map_err(|_| format!("git {} gave text that isn't UTF-8", args.join(" ")))
}

/// The rows of a CSV file, without its header; none if it isn't there.
fn read_csv(path: &Path) -> Vec<Vec<String>> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    let (mut row, mut field, mut quoted) = (Vec::new(), String::new(), false);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match (quoted, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            (true, '"') => quoted = false,
            (true, _) => field.push(c),
            (false, '"') => quoted = true,
            (false, ',') => row.push(std::mem::take(&mut field)),
            (false, '\n') => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            (false, '\r') => {}
            (false, _) => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows.into_iter().skip(1).collect()
}

fn write_csv(path: &Path, header: &[&str], rows: &[Vec<String>]) -> Result<()> {
    let field = |value: &str| {
        if value.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", value.replace('"', "\"\""))
        } else {
            value.to_string()
        }
    };
    let mut text = header.join(",") + "\n";
    for row in rows {
        text += &row
            .iter()
            .map(|value| field(value))
            .collect::<Vec<_>>()
            .join(",");
        text.push('\n');
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)
            .map_err(|error| format!("couldn't create {}: {error}", dir.display()))?;
    }
    fs::write(path, text).map_err(|error| format!("couldn't write {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(Date::from_days(0).to_string(), "1970-01-01");
        assert_eq!(Date::from_days(20_094).to_string(), "2025-01-06");
        assert_eq!(Date::from_days(20_819).to_string(), "2027-01-01");
        assert_eq!(Date::from_days(19_782).to_string(), "2024-02-29");
    }

    #[test]
    fn next_hour() {
        // 2026-12-16 21:15:00 UTC.
        let now = Now {
            date: Date::parse("2026-12-16").unwrap(),
            timestamp: 1_797_455_700,
        };
        assert_eq!(now.next_hour(), "2026-12-16T22:00:00Z");
        // 2026-12-31 23:30:00 UTC.
        let now = Now {
            date: Date::parse("2026-12-31").unwrap(),
            timestamp: 1_798_759_800,
        };
        assert_eq!(now.next_hour(), "2027-01-01T00:00:00Z");
    }

    #[test]
    fn content_or_website() {
        assert!(is_content(&[
            "content/blog/hello.md",
            "static/hello.png",
            "data/commits.csv"
        ]));
        assert!(is_content(&[
            "content/blog/hello.md",
            "static/video/hello.webp",
            "data/videos.toml"
        ]));
        assert!(!is_content(&[
            "content/pages/stats.md",
            "templates/stats.html"
        ]));
        assert!(!is_content(&["static/hello.png"]));
        assert!(!is_content(&["data/commits.csv", "data/stats.csv"]));
        assert!(!is_content(&[]));
        assert!(matches!(
            kind("github-actions[bot]", &["themes/tabi"]),
            Kind::Automatic
        ));
    }

    #[test]
    fn page_paths() {
        assert_eq!(page_path("/blog/hello"), "/blog/hello/");
        assert_eq!(page_path("/blog/hello/"), "/blog/hello/");
        assert_eq!(page_path("/blog/hello?ref=x#top"), "/blog/hello/");
        assert_eq!(page_path("/"), "/");
        assert_eq!(page_path("/feed.xml"), "/feed.xml");
        assert_eq!(page_path("https://nizzlay.com/about"), "/about/");
        assert_eq!(page_path("about"), "/about/");
    }

    #[test]
    fn csv_round_trip() {
        let dir = env::temp_dir().join(format!("stats-data-test-{}", std::process::id()));
        let path = dir.join("test.csv");
        let rows = vec![
            vec!["all".to_string(), "/a,b/".to_string(), "3".to_string()],
            vec![
                "2026".to_string(),
                "/say-\"hi\"/".to_string(),
                "1".to_string(),
            ],
        ];
        write_csv(&path, &["period", "path", "visitors"], &rows).unwrap();
        assert_eq!(read_csv(&path), rows);
        fs::remove_dir_all(dir).unwrap();
    }
}
