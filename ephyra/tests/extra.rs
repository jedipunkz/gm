//! New oracles on the code the four properties exercise. Each says where
//! its expected behaviour comes from.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use ephyra::gens;
use gm::finder::score::find;
use gm::repo::{History, Visit, normalize_url, rel_path_of};

#[path = "support/gens.rs"]
mod support;

static DIRS: AtomicU64 = AtomicU64::new(0);

/// equal_fold as finder/score.rs:356 defines it (private there).
fn equal_fold(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase())
}

// E1: History::bump "records a visit and prunes entries whose repository is
// gone", applied "to the log as it is on disk right now" (repo/history.rs:87-91);
// the tests `round_trip` and `bump_keeps_entries_under_a_missing_root`
// (same file) check the same on fixed inputs. With no tree roots, an entry
// whose directory is missing is pruned, every other entry is kept as is, and
// the bumped one gains exactly one visit, stamped now.
#[ephyra::test(gen = support::bump_inputs())]
fn bump_adds_one_visit_and_keeps_the_rest(input: (u8, Vec<(u8, i64, i64)>, u8)) {
    let (exists, entries, target) = input;
    let n = DIRS.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("gm-ephyra-bump-{}-{n}", std::process::id()));
    let dir = |i: u8| root.join(format!("r{i}")).to_string_lossy().into_owned();
    std::fs::create_dir_all(&root).unwrap();
    for i in 0..8u8 {
        if exists & (1 << i) != 0 || i == target {
            std::fs::create_dir(dir(i)).unwrap();
        }
    }
    let mut model: HashMap<String, Visit> = HashMap::new();
    let mut body = serde_json::Map::new();
    for (i, count, last) in &entries {
        model.insert(
            dir(*i),
            Visit {
                count: *count,
                last: *last,
            },
        );
        body.insert(dir(*i), serde_json::json!({"count": count, "last": last}));
    }
    let log = root.join("frecency.json").to_string_lossy().into_owned();
    std::fs::write(&log, serde_json::Value::Object(body).to_string()).unwrap();

    let before = gm::repo::now();
    History::open(&log).bump(&dir(target)).unwrap();
    let after = gm::repo::now();
    let again = History::open(&log);
    std::fs::remove_dir_all(&root).unwrap();

    for i in 0..8u8 {
        let got = again.visit(&dir(i));
        let old = model.get(&dir(i)).copied().unwrap_or_default();
        if i == target {
            // bump saturates at i64::MAX instead of overflowing.
            assert_eq!(got.count, old.count.saturating_add(1), "bumped r{i}");
            assert!(
                (before..=after).contains(&got.last),
                "bumped r{i} at {}",
                got.last
            );
        } else if exists & (1 << i) != 0 {
            assert_eq!(got, old, "kept r{i}");
        } else {
            assert_eq!(got, Visit::default(), "pruned r{i}");
        }
    }
}

// E2: find is "every candidate holding the pattern's characters in order,
// ignoring case" (finder/score.rs:360-362), in the label before its NUL
// (score.rs:388); an empty pattern finds nothing (the test
// `empty_inputs_answer_empty`). Reference model: a greedy subsequence test
// with the same equal_fold.
#[ephyra::test(gen = (support::finder_label(), gens::vec(support::finder_label()).len(0..=8)))]
fn find_reports_exactly_the_labels_holding_the_pattern(input: (String, Vec<String>)) {
    let (pattern, labels) = input;
    let texts: Vec<&str> = labels.iter().map(String::as_str).collect();
    let mut got: Vec<usize> = find(&pattern, &texts).iter().map(|m| m.index).collect();
    got.sort_unstable();
    let want: Vec<usize> = (0..texts.len())
        .filter(|&i| {
            let mut wanted = pattern.chars().peekable();
            if wanted.peek().is_none() {
                return false;
            }
            for c in texts[i].split('\0').next().unwrap_or("").chars() {
                if wanted.peek().is_some_and(|&p| equal_fold(c, p)) {
                    wanted.next();
                }
            }
            wanted.peek().is_none()
        })
        .collect();
    assert_eq!(got, want, "find({pattern:?}, {texts:?})");
}

// E3: gm's own proptest `an_accepted_reference_lands_safely_under_the_root`
// (repo/url.rs:407-442) and design.md ("normalize_url, whose dot-segment and
// control-character checks are the one place that has to reject a reference
// before it becomes a path"), driven by the round-1 reference generator,
// which reaches shapes that test's strategy does not.
#[ephyra::test(gen = (support::url_reference(), gens::bool()))]
fn an_accepted_reference_lands_under_its_host_and_user(input: (String, bool)) {
    let (r, ssh) = input;
    if let Ok(u) = normalize_url(&r, ssh) {
        let rel = rel_path_of(&u);
        let segments: Vec<&str> = rel.split('/').collect();
        let host = segments[0];
        assert!(
            !host.is_empty() && host == u.hostname(),
            "host lost: {rel:?} from {r:?}"
        );
        assert!(segments.len() >= 3, "too shallow: {rel:?} from {r:?}");
        assert!(
            rel.chars().all(|c| !c.is_whitespace() && !c.is_control()),
            "space or control in {rel:?} from {r:?}"
        );
        for segment in &segments[1..] {
            assert!(
                !segment.is_empty() && *segment != "." && *segment != "..",
                "segment {segment:?} in {rel:?} from {r:?}"
            );
        }
        let root = std::path::Path::new("/tmp/gm-root");
        let user = root.join(host).join(segments[1]);
        let destination = root.join(&rel);
        assert!(
            destination.starts_with(&user) && destination != user,
            "escaped: {rel:?} from {r:?}"
        );
    }
}
