//! Generators for the gm properties. Each one is valid by construction for
//! the property that uses it, and shrinks like the plain baseline generator
//! it replaces, so a counterexample still shrinks char by char.

#![allow(dead_code, reason = "each test binary uses a subset")]

use std::ops::ControlFlow;

use ephyra::{Gen, GenExt, Source, gens};

/// shrink_string offers the candidates `gens::string()` would: every string
/// is in that generator's support, so any generated string can use it.
pub fn shrink_string(
    s: &String,
    visit: &mut dyn FnMut(String) -> ControlFlow<()>,
) -> ControlFlow<()> {
    gens::string().shrink(s, visit)
}

fn text(g: &mut Source, alphabet: &[char], max: usize) -> String {
    let n = g.int(0..=max);
    (0..n).map(|_| *g.pick(alphabet)).collect()
}

const URL_CHARS: &[char] = &[
    'a', 'b', 'r', 'u', 'Z', '0', '9', '.', '-', '_', '~', '/', ':', '@', '?', '#', '=', '&', '%',
];

/// Whitespace and control characters: what normalize_url trims or refuses.
const URL_SPACES: &[char] = &[
    ' ', '\t', '\n', '\r', '\u{0}', '\u{7f}', '\u{85}', '\u{a0}', '\u{3000}',
];

fn segment(g: &mut Source) -> String {
    // gm's own fixtures (repo/url.rs tests), then generated names.
    const FIXED: &[&str] = &[
        "u",
        "r",
        "x-motemen",
        "ghq",
        "ghq.git",
        ".git",
        "..",
        ".",
        "...git",
        "..git",
        "foo..bar",
        ".dotfiles",
        "2222",
        "r.git",
        "",
    ];
    if g.bool_with(0.6) {
        g.pick(FIXED).to_string()
    } else {
        text(g, &URL_CHARS[..11], 8)
    }
}

fn host(g: &mut Source) -> String {
    const HOSTS: &[&str] = &[
        "github.com",
        "gitlab.com",
        "example.com",
        "git.example.com",
        "a-b.co",
        "h.com",
        "1.com",
        "x.c",
        "x_y.com",
        "x.c0m",
        ".com",
        "github",
        "[::1]",
        "..",
        "",
    ];
    let mut h = g.pick(HOSTS).to_string();
    if g.bool_with(0.2) {
        h.push_str(g.pick(&[":2222", ":22", ":", ":123456", ":x"]));
    }
    h
}

fn path(g: &mut Source) -> String {
    let n = g.int(1usize..=4);
    let mut p = String::new();
    if g.bool_with(0.3) {
        p.push('/');
    }
    for i in 0..n {
        if i > 0 {
            p.push_str(if g.bool_with(0.1) { "//" } else { "/" });
        }
        p.push_str(&segment(g));
    }
    p
}

/// rest is a query or fragment, kept verbatim by Url::parse; it may carry
/// spaces and slashes, which normalize_url trims at the very end.
fn rest(g: &mut Source) -> String {
    if !g.bool_with(0.3) {
        return String::new();
    }
    let mut r = g.pick(&["?", "#"]).to_string();
    let n = g.int(0usize..=4);
    for _ in 0..n {
        r.push(if g.bool_with(0.25) {
            *g.pick(URL_SPACES)
        } else {
            *g.pick(URL_CHARS)
        });
    }
    r
}

/// A reference in one of the shapes normalize_url's doc lists
/// (repo/url.rs:56-64), built from the parts gm's own tests use.
fn reference_shape(g: &mut Source) -> String {
    let user = |g: &mut Source| g.pick(&["git", "u", "a:b", "", "a b", "git@x"]).to_string();
    let mut r = match g.int(0u8..=4) {
        // scheme://[user@]host/path
        0 => {
            let scheme = g.pick(&[
                "https", "ssh", "git", "http", "HTTPS", "git+ssh", "1git", "h.com",
            ]);
            let u = if g.bool() {
                format!("{}@", user(g))
            } else {
                String::new()
            };
            format!("{scheme}://{u}{}{}{}", host(g), slash(g), path(g))
        }
        // [user@]host:path
        1 => {
            let u = if g.bool_with(0.7) {
                format!("{}@", user(g))
            } else {
                String::new()
            };
            format!("{u}{}:{}", host(g), path(g))
        }
        // host/path
        2 => format!("{}/{}", host(g), path(g)),
        // u/r
        3 => format!("{}/{}", segment(g), segment(g)),
        // r
        _ => segment(g),
    };
    r.push_str(&rest(g));
    if g.bool_with(0.2) {
        r.push_str(g.pick(&["/", "//", " ", " /", "\t/"]));
    }
    if g.bool_with(0.1) {
        r.insert(0, *g.pick(URL_SPACES));
    }
    r
}

fn slash(g: &mut Source) -> &'static str {
    if g.bool_with(0.9) { "/" } else { "" }
}

/// url_reference mixes structured references with the baseline's raw
/// strings, so nothing the baseline reached is lost.
pub fn url_reference() -> impl Gen<Value = String> {
    (|g: &mut Source| {
        if g.bool_with(0.8) {
            reference_shape(g)
        } else {
            g.draw(&gens::string())
        }
    })
    .with_shrink(shrink_string)
    // Known bug, kept by regressions.rs normalize_url_keeps_a_space_that_a_second_pass_trims:
    // a space in front of trailing slashes survives normalize_url's trim.
    // Excluded so it does not hide other idempotence failures.
    .filter("known bug: space before trailing slash", |s: &String| {
        let t = s.trim().trim_end_matches('/');
        t == t.trim_end()
    })
}

/// Characters whose case mapping is not one-to-one or depends on context:
/// final sigma, dotted/dotless i, Kelvin and Ohm signs, sharp s, titlecase
/// digraphs, ligatures, combining marks. `char()` draws any scalar, so it
/// almost never puts two of these where a case rule applies.
const CASE_CHARS: &[char] = &[
    'Σ', 'σ', 'ς', 'İ', 'ı', 'I', 'i', '\u{212a}', 'k', 'K', 'ß', 'ẞ', 'ǅ', 'ǆ', 'Ǆ', 'ﬀ',
    '\u{2126}', 'ω', 'Ω', 'µ', 'Μ', 'ſ', 's', 'S', '\u{212b}', 'å', 'Å', '\u{345}', '\u{307}', 'Ö',
    'ö', 'a', 'A', 'g', 'M', '/', '-', '.', '_', ' ',
];

/// A piece of a finder label: gm's label shape (host/user/repo, finder/list.rs)
/// or text from CASE_CHARS, and sometimes the baseline's raw string.
fn label_piece(g: &mut Source) -> String {
    match g.int(0u8..=9) {
        0..=5 => text(g, CASE_CHARS, 6),
        6 => g
            .pick(&[
                "github.com/",
                "github.com/x/",
                "/",
                "github.com/jedipunkz/gm",
                "",
            ])
            .to_string(),
        _ => g.draw(&gens::string()),
    }
}

pub fn label_part() -> impl Gen<Value = String> {
    label_piece.with_shrink(shrink_string)
}

/// The (before, query, after) triple of P3.
pub fn embedded_query() -> impl Gen<Value = (String, String, String)> {
    (label_part(), label_part(), label_part())
        // Known bug, kept by regressions.rs substring_match_finds_a_final_sigma:
        // a word-final Σ lowercases to ς as a string but to σ as a char.
        // Excluded only where the two lowercasings differ, so it does not
        // hide other failures of the same assertion.
        .filter(
            "known bug: final sigma",
            |(_, q, _): &(String, String, String)| {
                q.to_lowercase() == q.chars().flat_map(char::to_lowercase).collect::<String>()
            },
        )
        // Known bug, kept by regressions.rs substring_match_finds_a_dotted_capital_i:
        // İ is the one char whose lowercase is two chars. Excluded for the
        // same reason.
        .filter("known bug: İ", |(_, q, _): &(String, String, String)| {
            !q.contains('\u{130}')
        })
}

/// Unix seconds up to 2100-01-01, as in properties.rs.
const UNIX_2100: i64 = 4_102_444_800;
/// The largest count P4 can add 2^20 visits to without overflowing in the
/// property itself.
const COUNT_MAX: i64 = i64::MAX - (1 << 20);
/// Visit::score's age thresholds (repo/history.rs:29-31), each side.
const AGES: &[i64] = &[
    0, 1, 3599, 3600, 3601, 86_399, 86_400, 86_401, 604_799, 604_800, 604_801, -1, -3600,
];

/// The P4 input (count, extra, last, now, elapsed). `last` covers every i64
/// History::open can read from frecency.json (`as_i64`, repo/history.rs:69),
/// not only plausible times, and lands on each age threshold relative to
/// `now`. `now` may be 0, which `now()` returns for a clock before 1970
/// (repo/history.rs:18). count stays >= 0: bump only ever adds one
/// (repo/history.rs:97).
pub fn score_inputs() -> impl Gen<Value = (i64, i64, i64, i64, i64)> {
    let support = (
        gens::int(0i64..=COUNT_MAX),
        gens::int(0i64..=1 << 20),
        gens::int(i64::MIN..=i64::MAX),
        gens::int(0i64..=UNIX_2100),
        gens::int(0i64..=1 << 32),
    );
    (move |g: &mut Source| {
        let count = if g.bool_with(0.2) {
            g.draw(&gens::edges(0i64..=COUNT_MAX))
        } else {
            g.int(0i64..=1 << 20)
        };
        let extra = g.int(0i64..=1 << 20);
        let now = if g.bool_with(0.1) {
            g.draw(&gens::edges(0i64..=UNIX_2100))
        } else {
            g.int(0i64..=UNIX_2100)
        };
        let last = match g.int(0u8..=9) {
            0..=2 => now - g.pick(AGES) + g.int(-2i64..=2),
            3 | 4 => g.draw(&gens::edges(i64::MIN..=i64::MAX)),
            5 | 6 => g.int(i64::MIN..=i64::MAX),
            _ => g.int(1i64..=UNIX_2100),
        };
        let elapsed = if g.bool_with(0.3) {
            g.pick(AGES).max(&0) + g.int(0i64..=2)
        } else {
            g.int(0i64..=1 << 32)
        };
        (count, extra, last, now, elapsed)
    })
    .with_shrink(move |v, visit| support.shrink(v, visit))
    // Known bug, kept by regressions.rs visit_score_survives_a_last_near_i64_min:
    // `now - last` overflows. Excluded only where it would, so it does not
    // hide a monotonicity failure at the age thresholds.
    .filter(
        "known bug: age overflows",
        |&(_, _, last, now, elapsed): &(i64, i64, i64, i64, i64)| {
            (now + elapsed).checked_sub(last).is_some() && now.checked_sub(last).is_some()
        },
    )
}

/// Characters JSON has to escape, or that serializers treat specially.
const JSON_CHARS: &[char] = &[
    '"',
    '\\',
    '/',
    '\u{0}',
    '\u{1}',
    '\u{8}',
    '\u{c}',
    '\n',
    '\r',
    '\t',
    '\u{1f}',
    '\u{7f}',
    '\u{2028}',
    '\u{2029}',
    '\u{feff}',
    '\u{fffd}',
    '\u{10ffff}',
    '😀',
    'é',
    'a',
    ' ',
    'u',
    '0',
];

/// A frecency.json key: a repository path in gm's tree shape
/// (`<root>/<host>/<user>/<repo>`, design.md), text JSON must escape, a
/// word the log format itself uses, or the baseline's raw string.
fn history_key(g: &mut Source) -> String {
    match g.int(0u8..=9) {
        0..=2 => format!(
            "{}/{}/{}/{}",
            g.pick(&["/home/u/ghq", "/tmp/gm root", "~/src", "", "/"]),
            g.pick(&["github.com", "gitlab.com", "git.example.com:2222"]),
            text(g, JSON_CHARS, 4),
            text(g, JSON_CHARS, 4),
        ),
        3..=5 => text(g, JSON_CHARS, 8),
        6 => g
            .pick(&[
                "",
                "count",
                "last",
                "{}",
                "null",
                "__proto__",
                "\\u0000",
                "\"count\":1",
            ])
            .to_string(),
        _ => g.draw(&gens::string()),
    }
}

fn history_number(g: &mut Source) -> i64 {
    match g.int(0u8..=9) {
        0..=2 => g.draw(&gens::edges(i64::MIN..=i64::MAX)),
        // f64's integer limit: a JSON reader that goes through f64 rounds here.
        3 => g
            .pick(&[
                1i64 << 53,
                (1 << 53) + 1,
                -(1 << 53) - 1,
                i64::MAX - 1,
                i64::MIN + 1,
            ])
            .to_owned(),
        4..=6 => g.int(i64::MIN..=i64::MAX),
        _ => g.int(-2i64..=1000),
    }
}

/// The P1 visits: up to 64 entries, some repeating an earlier key (the model
/// and the JSON body both keep the last write), so a map larger than the
/// default size cap and key collisions both happen.
pub fn history_visits() -> impl Gen<Value = Vec<(String, i64, i64)>> {
    let support = gens::vec((
        gens::string(),
        gens::int(i64::MIN..=i64::MAX),
        gens::int(i64::MIN..=i64::MAX),
    ));
    (|g: &mut Source| {
        let n = g.int(0usize..=64);
        let mut out: Vec<(String, i64, i64)> = Vec::with_capacity(n);
        for _ in 0..n {
            let key = if !out.is_empty() && g.bool_with(0.1) {
                out[g.index(out.len())].0.clone()
            } else {
                history_key(g)
            };
            out.push((key, history_number(g), history_number(g)));
        }
        out
    })
    .with_shrink(move |v, visit| support.shrink(v, visit))
}

/// A finder label: a label piece, sometimes followed by the NUL and the
/// sort key gm's own proptest labels carry (finder/score.rs:558).
pub fn finder_label() -> impl Gen<Value = String> {
    (|g: &mut Source| {
        let mut s = label_piece(g);
        if g.bool_with(0.15) {
            s.push('\0');
            s.push_str(&text(g, &['0', '9', '-', 'Σ', 'a'], 4));
        }
        s
    })
    .with_shrink(shrink_string)
}

/// The History::bump input: which of 8 repository directories exist (bit i
/// for directory i), log entries (directory, count, last), and the directory
/// to bump, which always exists.
pub fn bump_inputs() -> impl Gen<Value = (u8, Vec<(u8, i64, i64)>, u8)> {
    let support = (
        gens::int(0u8..=255),
        gens::vec((
            gens::int(0u8..=7),
            gens::int(i64::MIN..=i64::MAX),
            gens::int(i64::MIN..=i64::MAX),
        )),
        gens::int(0u8..=7),
    );
    (|g: &mut Source| {
        let n = g.int(0usize..=12);
        let entries = (0..n)
            .map(|_| (g.int(0u8..=7), history_number(g), history_number(g)))
            .collect();
        (g.int(0u8..=255), entries, g.int(0u8..=7))
    })
    .with_shrink(move |v, visit| support.shrink(v, visit))
    // Known bug, kept by regressions.rs bump_survives_a_count_of_i64_max:
    // `count += 1` overflows. Excluded only where the bumped entry's count
    // (its last write wins) is i64::MAX.
    .filter(
        "known bug: count overflows",
        |(_, entries, target): &(u8, Vec<(u8, i64, i64)>, u8)| {
            entries
                .iter()
                .rev()
                .find(|e| e.0 == *target)
                .is_none_or(|e| e.1 != i64::MAX)
        },
    )
}
