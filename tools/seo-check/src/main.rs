//! Checks the built site's SEO basics (see checks.rs), so a regression stops
//! the commit instead of waiting for the next audit. The pre-commit hook runs
//! it through scripts/check-site.sh.
//! Prints one line per problem, then a summary; exits 1 if there are problems.
//!
//! Usage: tools/seo-check/target/release/seo-check <site-dir>

mod checks;
mod page;

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let [_, dir] = args.as_slice() else {
        eprintln!("Usage: seo-check <site-dir>");
        return ExitCode::from(2);
    };
    let site = match page::Site::load(Path::new(dir)) {
        Ok(site) => site,
        Err(e) => {
            eprintln!("Can't read {dir}: {e}");
            return ExitCode::from(2);
        }
    };

    let problems = checks::run(&site);
    for problem in &problems {
        println!("{problem}");
    }
    if problems.is_empty() {
        let indexable = site
            .pages
            .iter()
            .filter(|(url, page)| checks::is_indexable(url, page))
            .count();
        println!("OK: {indexable} pages");
        ExitCode::SUCCESS
    } else {
        println!("{} problems", problems.len());
        ExitCode::FAILURE
    }
}
