//! Shrunk counterexamples ephyra found, as plain tests. Each fails on the
//! gm code it was found on; see notes.md for the triage.

use gm::repo::normalize_url;

/// normalize_url's output is a URL, and "https://github.com/u/r -> as-is"
/// (repo/url.rs:58); its `rest` is "kept verbatim" (repo/url.rs:9). But
/// `reference.trim().trim_end_matches('/')` (repo/url.rs:66) trims spaces
/// before slashes, so a space left in front of a trailing slash survives
/// into `rest` and the next normalize_url trims it away.
/// Found by normalize_url_is_idempotent, EPHYRA_REPLAY=1654170091236517389:1.
#[test]
fn normalize_url_keeps_a_space_that_a_second_pass_trims() {
    // The shrunk counterexample: ("a?\u{85}/", true). Its owner comes from
    // `git config github.user` or $USER, so the same case without it follows.
    for (reference, ssh) in [
        ("a?\u{85}/", true),
        ("u/r?\u{85}/", true),
        ("https://github.com/u/r? /", false),
    ] {
        if let Ok(url) = normalize_url(reference, ssh) {
            assert_eq!(
                normalize_url(&url.to_string(), ssh),
                Ok(url),
                "from {reference:?}"
            );
        }
    }
    assert!(normalize_url("https://github.com/u/r? /", false).is_ok());
}

/// substring_match "returns the byte offsets of query inside text when it
/// occurs literally" (finder/score.rs:64), and the finder passes it
/// `pat.to_lowercase()` (finder/list.rs:55). `"aΣ".to_lowercase()` is
/// `"aς"` (final sigma), but equal_fold lowercases one char at a time, so
/// `Σ` becomes `σ` and never equals `ς`.
/// Found by substring_match_finds_an_embedded_query, EPHYRA_REPLAY=10234179838899423235:2738.
#[test]
fn substring_match_finds_a_final_sigma() {
    let (before, query, after) = ("", "aΣ", "");
    let text = format!("{before}{query}{after}");
    assert!(
        gm::finder::score::substring_match(&text, &query.to_lowercase()).is_some(),
        "{query:?} in {text:?}"
    );
}

/// Same contract as above (finder/score.rs:64, finder/list.rs:55).
/// `"İ".to_lowercase()` is `"i\u{307}"`, two chars, so the non-ASCII path
/// slides a two-char window over a one-char text and finds nothing.
/// Found by substring_match_finds_an_embedded_query, EPHYRA_REPLAY=12548212310230008461:53.
#[test]
fn substring_match_finds_a_dotted_capital_i() {
    let (before, query, after) = ("", "İ", "");
    let text = format!("{before}{query}{after}");
    assert!(
        gm::finder::score::substring_match(&text, &query.to_lowercase()).is_some(),
        "{query:?} in {text:?}"
    );
}

/// Visit::score "weighs frequency by recency" (repo/history.rs:22) and the
/// finder calls it on every visit History::open read (finder/mod.rs:240);
/// open takes any i64 as `last` (repo/history.rs:69) and must never block
/// navigation (repo/history.rs:56-58). `now - self.last`
/// (repo/history.rs:26) overflows for a `last` near i64::MIN: a panic with
/// overflow checks on, a wrapped negative age (scored as "this hour")
/// without them.
/// Found by visit_score_is_monotonic, EPHYRA_REPLAY=9208271819166358456:18.
#[test]
fn visit_score_survives_a_last_near_i64_min() {
    use gm::repo::Visit;
    let (count, _extra, last, now, elapsed) = (
        0i64,
        0i64,
        -9223372032850614860i64,
        3751890144i64,
        252270804i64,
    );
    let visit = Visit { count, last };
    let score = visit.score(now);
    assert!(visit.score(now + elapsed) <= score);
}

/// History::bump "records a visit" (repo/history.rs:87); open takes any i64
/// as `count` (repo/history.rs:69). `v.count += 1` (repo/history.rs:97)
/// overflows at i64::MAX: a panic with overflow checks, a count of i64::MIN
/// (ranked last) without them.
/// Found by bump_adds_one_visit_and_keeps_the_rest (extra.rs),
/// EPHYRA_REPLAY=16659155402965496347:47.
#[test]
fn bump_survives_a_count_of_i64_max() {
    let root =
        std::env::temp_dir().join(format!("gm-ephyra-regression-bump-{}", std::process::id()));
    let repo = root.join("r0").to_string_lossy().into_owned();
    std::fs::create_dir_all(&repo).unwrap();
    let log = root.join("frecency.json").to_string_lossy().into_owned();
    std::fs::write(
        &log,
        format!(r#"{{"{repo}":{{"count":9223372036854775807,"last":0}}}}"#),
    )
    .unwrap();
    let bumped = std::panic::catch_unwind(|| gm::repo::History::open(&log).bump(&repo));
    let after = gm::repo::History::open(&log).visit(&repo);
    std::fs::remove_dir_all(&root).unwrap();
    assert!(bumped.is_ok(), "bump panicked");
    assert!(
        after.count >= 9223372036854775807 - 1,
        "count went from i64::MAX to {}",
        after.count
    );
}
