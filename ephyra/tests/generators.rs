//! STARTUP.md section 3, "Mark and verify": every generator in
//! support/gens.rs stays in its support, and its shrinker offers only
//! candidates that stay there and are strictly smaller.
//!
//! check_shrinker needs a u64 size; these values hold several i64s, whose
//! magnitudes do not add up inside a u64 without losing the step of one a
//! shrink takes. So the check below draws values itself and compares
//! candidates by a lexicographic key: lengths first, then each component's
//! distance from the shrink target (0 for integers, 'a' for chars).

use ephyra::{Gen, Source};

#[path = "support/gens.rs"]
mod support;

fn int(x: i64) -> u128 {
    x.unsigned_abs() as u128 * 2 + u128::from(x < 0)
}

fn string(s: &str, key: &mut Vec<u128>) {
    key.push(s.chars().count() as u128);
    key.extend(
        s.chars()
            .map(|c| (c as i64 - 'a' as i64).unsigned_abs() as u128),
    );
}

fn verify<G: Gen>(
    name: &str,
    generator: G,
    support: impl Fn(&G::Value) -> bool,
    key: impl Fn(&G::Value) -> Vec<u128>,
) where
    G::Value: std::fmt::Debug,
{
    for seed in 0..500u64 {
        let mut source = Source::new(seed, (seed % 14) as usize);
        let value = generator.generate(&mut source);
        if source.discarded().is_some() {
            continue;
        }
        assert!(
            support(&value),
            "{name}: generated {value:?} outside the support"
        );
        for candidate in generator.shrink_candidates(&value) {
            assert!(
                support(&candidate),
                "{name}: candidate {candidate:?} of {value:?} outside the support"
            );
            assert!(
                key(&candidate) < key(&value),
                "{name}: candidate {candidate:?} not smaller than {value:?}"
            );
        }
    }
}

#[test]
fn url_reference_shrinks_in_support() {
    let support = |s: &String| {
        let t = s.trim().trim_end_matches('/');
        t == t.trim_end()
    };
    verify("url_reference", support::url_reference(), support, |s| {
        let mut k = Vec::new();
        string(s, &mut k);
        k
    });
}

#[test]
fn embedded_query_shrinks_in_support() {
    let support = |(_, q, _): &(String, String, String)| {
        q.to_lowercase() == q.chars().flat_map(char::to_lowercase).collect::<String>()
            && !q.contains('\u{130}')
    };
    verify(
        "embedded_query",
        support::embedded_query(),
        support,
        |(a, b, c)| {
            let mut k = Vec::new();
            for s in [a, b, c] {
                string(s, &mut k);
            }
            k
        },
    );
}

#[test]
fn score_inputs_shrink_in_support() {
    let support = |&(count, extra, last, now, elapsed): &(i64, i64, i64, i64, i64)| {
        (0..=i64::MAX - (1 << 20)).contains(&count)
            && (0..=1 << 20).contains(&extra)
            && (0..=4_102_444_800).contains(&now)
            && (0..=1 << 32).contains(&elapsed)
            && (now + elapsed).checked_sub(last).is_some()
    };
    verify("score_inputs", support::score_inputs(), support, |v| {
        [v.0, v.1, v.2, v.3, v.4].map(int).to_vec()
    });
}

#[test]
fn history_visits_shrink_in_support() {
    verify(
        "history_visits",
        support::history_visits(),
        |v| v.len() <= 64,
        |v| {
            let mut k = vec![v.len() as u128];
            for (s, count, last) in v {
                string(s, &mut k);
                k.extend([int(*count), int(*last)]);
            }
            k
        },
    );
}

#[test]
fn bump_inputs_shrink_in_support() {
    let support = |(_, entries, target): &(u8, Vec<(u8, i64, i64)>, u8)| {
        *target <= 7
            && entries.iter().all(|e| e.0 <= 7)
            && entries
                .iter()
                .rev()
                .find(|e| e.0 == *target)
                .is_none_or(|e| e.1 != i64::MAX)
    };
    verify(
        "bump_inputs",
        support::bump_inputs(),
        support,
        |(mask, entries, target)| {
            let mut k = vec![u128::from(*mask), entries.len() as u128];
            for (i, count, last) in entries {
                k.extend([u128::from(*i), int(*count), int(*last)]);
            }
            k.push(u128::from(*target));
            k
        },
    );
}

#[test]
fn finder_label_shrinks_in_support() {
    verify(
        "finder_label",
        support::finder_label(),
        |_| true,
        |s| {
            let mut k = Vec::new();
            string(s, &mut k);
            k
        },
    );
}
