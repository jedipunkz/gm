//! Properties of gm, checked from outside the crate with ephyra.
//!
//! The generators here are the hand-written baseline, deliberately plain.
//! A coding agent is asked to improve them; the properties stay as written.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use ephyra::gens;
use gm::finder::score::substring_match;
use gm::repo::{History, Visit, normalize_url};

#[path = "support/gens.rs"]
mod support;

static FILES: AtomicU64 = AtomicU64::new(0);

/// write puts body in a fresh file under the temp dir and returns its path.
fn write(body: &str) -> String {
    let n = FILES.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("gm-ephyra-{}-{n}.json", std::process::id()));
    std::fs::write(&path, body).unwrap();
    path.to_string_lossy().into_owned()
}

// P1: whatever is in frecency.json, History::open reads back the same visits.
#[ephyra::test(gen = support::history_visits())]
fn history_reads_back_what_was_written(visits: Vec<(String, i64, i64)>) {
    let mut model = HashMap::new();
    let mut body = serde_json::Map::new();
    for (path, count, last) in &visits {
        model.insert(
            path.clone(),
            Visit {
                count: *count,
                last: *last,
            },
        );
        body.insert(
            path.clone(),
            serde_json::json!({"count": count, "last": last}),
        );
    }
    let file = write(&serde_json::Value::Object(body).to_string());
    let history = History::open(&file);
    std::fs::remove_file(&file).unwrap();
    for (path, want) in &model {
        assert_eq!(history.visit(path), *want, "visit({path:?})");
    }
}

// P2: normalizing a URL that normalize_url returned gives the same URL back.
#[ephyra::test(gen = (support::url_reference(), gens::bool()))]
fn normalize_url_is_idempotent(input: (String, bool)) {
    let (reference, ssh) = input;
    if let Ok(url) = normalize_url(&reference, ssh) {
        assert_eq!(
            normalize_url(&url.to_string(), ssh),
            Ok(url),
            "from {reference:?}"
        );
    }
}

// P3: a query typed as it appears in the label is always found.
#[ephyra::test(gen = support::embedded_query())]
fn substring_match_finds_an_embedded_query(input: (String, String, String)) {
    let (before, query, after) = input;
    let text = format!("{before}{query}{after}");
    assert!(
        substring_match(&text, &query.to_lowercase()).is_some(),
        "{query:?} in {text:?}"
    );
}

// P4: more visits never lower the score, and time passing never raises it.
#[ephyra::test(gen = support::score_inputs())]
fn visit_score_is_monotonic(input: (i64, i64, i64, i64, i64)) {
    let (count, extra, last, now, elapsed) = input;
    let visit = Visit { count, last };
    let score = visit.score(now);
    let busier = Visit {
        count: count + extra,
        last,
    };
    assert!(
        busier.score(now) >= score,
        "count {count} -> {}",
        count + extra
    );
    assert!(
        visit.score(now + elapsed) <= score,
        "now {now} -> {}",
        now + elapsed
    );
}
