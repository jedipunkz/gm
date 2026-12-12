# ephyra on gm: working notes

ephyra 0.0.1, gm at branch test/ephyra-properties. Run:

    cd ephyra && EPHYRA_REPORT_JSON=<file> EPHYRA_COVERAGE_HTML=<dir> cargo test -- --test-threads=1

Coverage: `coverage` feature, `.cargo/config.toml` (instrument-coverage,
EPHYRA_COVERAGE_FILTER=gm, one thread). Every report's coverage filter is
`gm`. "gm coverage" below = gm functions / lines linked into the test binary
(43 functions, ~310 lines), union over the four properties, from the JSON
report and the coverage pages. A passing `#[ephyra::test]` does not print
its report in 0.0.1 (the macro only calls `assert_passed`), so reports are
read from EPHYRA_REPORT_JSON.

## Where a bug would hurt, and what says what is correct

| Property | Code | Expected behaviour comes from |
|---|---|---|
| P1 history_reads_back_what_was_written | `History::open` (repo/history.rs:59) | doc: "open reads the log at an explicit path"; `round_trip` test |
| P2 normalize_url_is_idempotent | `normalize_url` (repo/url.rs:65) | doc table: "https://github.com/u/r -> as-is"; `Url.rest` "kept verbatim"; design.md "One URL normalizer" |
| P3 substring_match_finds_an_embedded_query | `substring_match` (finder/score.rs:70) | doc: "returns the byte offsets of query inside text when it occurs literally"; caller finder/list.rs:55 passes `pat.to_lowercase()` |
| P4 visit_score_is_monotonic | `Visit::score` (repo/history.rs:25) | doc: "weighs frequency by recency"; `score_ranks_recent_first` test |

## Round 0: baseline as given

- P1: 10000 tests, 0 discarded; 4/43 fn, 41 lines.
- P2: 10000 tests, 0 discarded; 26/43 fn, 142 lines. Never reached: the
  scp branch (url.rs:74-75), the `host/...` branch (url.rs:80), the
  dot-segment rejection (url.rs:96), most of `is_host` (url.rs:148-165).
- P3: 10000 tests, 0 discarded; 11/43 fn, 86 lines.
- P4: 10000 tests, 0 discarded; 2/43 fn, 22 lines.
- Union: 40/43 functions, 282/310 lines.
- Failures: none.

## Round 1: P2 references in the shapes normalize_url documents

Feature: `support::url_reference()`. 80% of inputs are built from the five
shapes of normalize_url's doc (scheme URL, `user@host:path`, `host/path`,
`u/r`, `r`), from host, segment and user lists taken from gm's own url.rs
tests (`git.example.com:2222`, `..git`, `.dotfiles`, `x_y.com`, ...), with an
optional `?`/`#` rest that may hold spaces, slashes and control characters,
an optional trailing `/`, ` /` and leading space. 20% stay raw
`gens::string()`. Shrinks with `gens::string()`'s shrinker. Why: round 0
never reached the scp branch, the `host/...` branch, the dot-segment check
or most of `is_host`, which is where normalize_url decides what becomes a
path (design.md).

Coverage after (100000 tests per property, 240 s budget): P2 28/43 fn,
161 lines (was 26, 142). Union 42/43 functions, 297/310 lines. Remaining
unreached P2 lines: url.rs:89 and :48/:50 (`?` error arms that the code
before them makes unreachable), url.rs:174-180 (self_name's git and $USER
fallbacks: environment).

Failures:

1. P2, tests/properties.rs:64:9, Real bug. Shrunk `("a?\u{85}/", true)`,
   original `("a b@gitlab.com:/foo..bar//-a/?b\u{85}/", true)`, found at
   iteration 1. `EPHYRA_REPLAY=1654170091236517389:1`. First pass gives
   `rest: "?\u{85}"`, second pass `rest: "?"`. Expected: "https://... ->
   as-is" (url.rs:58), `rest` "kept verbatim" (url.rs:9). Cause:
   `reference.trim().trim_end_matches('/')` (url.rs:66) trims whitespace
   before slashes, so whitespace in front of the trailing slash stays.
   Regression: `normalize_url_keeps_a_space_that_a_second_pass_trims`.
   Then excluded in `url_reference()` with a narrow commented filter
   (`t == t.trim_end()` after the same trims) and rerun: no other P2
   failure in 100000 tests.
2. P3, tests/properties.rs:77:5, Real bug, found by the unchanged
   baseline generator in the longer run (not in round 0's 10000).
   Shrunk `("", "aΣ", "")`, `EPHYRA_REPLAY=10234179838899423235:2738`.
   Expected: `substring_match` "returns the byte offsets of query inside
   text when it occurs literally" (finder/score.rs:64); its caller passes
   `pat.to_lowercase()` (finder/list.rs:55). Actual: None. Cause:
   `str::to_lowercase` turns a word-final `Σ` into `ς`, while `equal_fold`
   (score.rs:356) lowercases char by char (`Σ` -> `σ`), and `σ != ς`.
   Regression: `substring_match_finds_a_final_sigma`.

## Round 2: P3 characters whose case mapping is special

Feature: `support::embedded_query()`. Each of before, query and after is,
60% of the time, up to 6 chars from `CASE_CHARS` (Σ σ ς, İ ı, Kelvin and
Ohm signs, ß ẞ, ǅ, ﬀ, ſ, Å sign, combining U+0345 and U+0307, ASCII
letters and the label separators), 10% a piece of gm's label shape
(`github.com/x/`, ...), 30% the baseline's raw string. Each part shrinks
with `gens::string()`'s shrinker. Why: round 1 showed the bug class (case
mapping), but `char()` draws any scalar and reached it only once in 100000
tests; coverage cannot show this gap (substring_match was already fully
covered in round 0), only the input shapes can.

Coverage after (100000 tests, 240 s): P3 11/43 fn, 86 lines, unchanged.
Union 42/43 functions, 297/310 lines.

Failures:

3. P3, tests/properties.rs:77:5, Real bug. Shrunk `("", "İ", "")`,
   original `("P3p", "kİ", "vI\u{bfe}")`, iteration 53, seen 4420 times in
   104420 iterations. `EPHYRA_REPLAY=12548212310230008461:53`. Expected: as
   failure 2 (score.rs:64, list.rs:55). Actual: None. Cause:
   `"İ".to_lowercase()` is `"i\u{307}"` (2 chars); the non-ASCII path
   (score.rs:97-111) slides a window of the lowered query's char count over
   the text's chars, so a 2-char window never fits the 1-char `İ`.
   Regression: `substring_match_finds_a_dotted_capital_i`.

The final sigma (failure 2) is excluded in `embedded_query()` where
`str::to_lowercase` and per-char lowercase differ, and İ where the query
holds U+0130; both filters are commented. With both excluded: 200000 tests,
0 discarded, no failure.

## Round 3: P4 every `last` History::open can read, and the age thresholds

Feature: `support::score_inputs()`. `last` is 30% `now - threshold ± 2`
(thresholds 0, 3600, 86400, 604800 each side, and the future), 20%
`gens::edges` over all of i64, 20% uniform i64, 30% the baseline range.
`now` may be 0 (`now()`'s fallback, history.rs:18); `elapsed` lands on the
thresholds 30% of the time; `count` reaches `i64::MAX - 2^20` by edges but
stays >= 0 (bump only adds one, history.rs:97) and small enough that the
property's own `count + extra` and `now + elapsed` cannot overflow. Shrinks
with the tuple of `gens::int` shrinkers over those ranges. Why: round 0
drew `last` and `now` from the same small range only, so the age never
crossed a threshold on purpose and `last` never took a value a hand-edited
or corrupt frecency.json can hold.

Coverage after (100000 tests, 240 s): P4 2/43 fn, 22 lines (score was fully
covered already). Union unchanged: 42/43 functions, 297/310 lines.

Failures:

4. P4, panic `attempt to subtract with overflow` at
   src/repo/history.rs:26:19, Real bug (low severity). Shrunk
   `(0, 0, -9223372032850614860, 3751890144, 252270804)`, original
   `(91275, 596853, -9223372036854775808, 3751890144, 252270804)`, iteration
   18, seen 6070 times in 106070 iterations.
   `EPHYRA_REPLAY=9208271819166358456:18`. Expected: History::open accepts
   any i64 `last` (`as_i64`, history.rs:69) and "losing history must never
   block navigation" (history.rs:57); the finder scores every visit
   (finder/mod.rs:240). Actual: `now - self.last` overflows; a panic with
   overflow checks (gm's test and debug builds), a wrapped negative age
   without (gm's release profile has no overflow-checks), which scores the
   entry as visited this hour. Regression:
   `visit_score_survives_a_last_near_i64_min`.

Excluded with a commented filter where `now - last` or
`now + elapsed - last` would overflow; then 300000 tests, 0 discarded, no
monotonicity failure at the thresholds.

## Round 4: P1 keys JSON must escape, numbers at the edges, bigger logs

Feature: `support::history_visits()`. Up to 64 entries (the default size cap
kept round 0 at 13 or fewer), 10% of them repeating an earlier key (the
model and the JSON body both keep the last write). Keys: gm tree paths
(`<root>/<host>/<user>/<repo>`), text from quotes, backslashes, C0
controls, DEL, U+2028/2029, BOM, U+FFFD, U+10FFFF and emoji, words of the
log format (`count`, `last`, `{}`, `\u0000`), or the baseline's raw
string. Numbers: `gens::edges` over i64, the f64 integer limit 2^53 ± 1,
`i64::MIN + 1`, uniform i64, small values. Shrinks with the baseline
`gens::vec((string, int, int))` shrinker. Why: round 0's keys were short
random strings and its numbers uniform, so neither escaping nor the
integer edges that a reader going through f64 would round were exercised.

Coverage after (100000 tests, 240 s): P1 4/43 fn, 41 lines, unchanged.
The two lines of History::open it cannot reach (history.rs:64, :66, the
unreadable and non-object log) are out of P1's reach by construction: the
property always writes a JSON object. Union unchanged, 42/43 functions,
297/310 lines.

Failures: none.

## Round 5: new oracles on the same code (tests/extra.rs)

Feature: three properties, each with its source in a comment, and their
generators.

- E1 `bump_adds_one_visit_and_keeps_the_rest` (`support::bump_inputs()`):
  8 directories under a temp root, each present or not, a log of up to 12
  entries over them with round-4 numbers, bump one present directory.
  Oracle: history.rs:87-91 doc and the `round_trip` and
  `bump_keeps_entries_under_a_missing_root` tests.
- E2 `find_reports_exactly_the_labels_holding_the_pattern`
  (`support::finder_label()`, round-2 pieces plus a NUL and sort key 15% of
  the time): `find` against a greedy subsequence model with the same
  `equal_fold`. Oracle: score.rs:360-362 doc, score.rs:388, the
  `empty_inputs_answer_empty` test.
- E3 `an_accepted_reference_lands_under_its_host_and_user`: gm's own
  proptest oracle (url.rs:407-442) driven by the round-1 generator.

Why: rounds 2-4 left coverage flat, and STARTUP.md section 6 says a new
oracle on the same code finds more than an old one given more time.

Coverage after (100000 tests, 240 s): extra.rs binary 50/56 functions
(ephyra report union), 375/418 lines; properties.rs 42/43, 297/310. Never
reached by E1: `repo::under`, `Tree::at`'s closure and bump's
missing-root branch (E1 has no tree roots), `From<io::Error>` (no write
error).

Failures:

5. E1, panic `attempt to add with overflow` at src/repo/history.rs:97:9,
   Real bug (low severity, same class as failure 4). Shrunk
   `(0, [(0, 9223372036854775807, 0)], 0)`, iteration 47, seen 2129 times in
   102129 iterations. `EPHYRA_REPLAY=16659155402965496347:47`. Expected:
   bump "records a visit" (history.rs:87), open accepts any i64 count
   (history.rs:69). Actual: `v.count += 1` overflows: a panic with overflow
   checks, `i64::MIN` (ranked last) without. Regression:
   `bump_survives_a_count_of_i64_max`. Excluded with a commented filter
   where the bumped entry's count is i64::MAX; then 100000 tests, no other
   E1 failure.

E2 and E3: 100000 tests each, no failure.

## Generator checks

tests/generators.rs draws 500 values from every generator and checks each
value and each shrink candidate stays in the generator's support (the
known-bug filters included) and is lexicographically smaller (lengths
first, then distance from the shrink target). check_shrinker needs a u64
size; tuples of several i64 do not fit one without losing the step of a
single shrink, so the check is written out by hand. All pass.

## Next

- E1 with tree roots (`History.tree`), to reach the missing-root branch and
  `repo::under`.
- `Query::score` (the fzf-style terms) is `pub(super)`, so it cannot be
  driven from outside gm; it is reachable only through the finder.

## Version and duplicates

Tested on gm e360db6 (2026-12-07), which contains origin/main as last
fetched. jedipunkz/gm issues searched (sigma, to_lowercase, overflow, trim,
frecency, substring_match, normalize_url):

- Failure 3 (İ in substring_match) is the same root cause as open #336,
  which covers the `'`, `^`, `$` and `!` terms (substring_into, edge_into)
  and says the single fuzzy term is not affected. It is: the single fuzzy
  term's substring_match (finder/list.rs:58) misses İ too and falls back
  to find_one's positions. Not a new root cause; a new site.
- Failure 2 (final sigma): no issue found.
- Failures 4 and 5: same class as open #338 (an i64 that wraps in
  `expire`), at different sites; no issue found for history.rs.
- Failure 1 (trim order in normalize_url): no issue found.
