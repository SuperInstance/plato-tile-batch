# plato-tile-batch

Bulk operations on question/answer tiles: validate a slice of tiles
against fixed thresholds and get one verdict per tile plus a batch
summary; then filter by domain, partition into accepted/rejected,
remove exact duplicates, fill in missing IDs, and compute summary
statistics. Plain `std`, no dependencies.

```toml
[dependencies]
plato-tile-batch = "0.2.0"
```

## Quick start

```rust
use plato_tile_batch::{BatchValidator, Tile, TileBatch};

let tile = |id: &str, answer: &str, confidence: f64| Tile {
    id: id.into(),
    question: "How deep is the channel?".into(),
    answer: answer.into(),
    domain: "nav".into(),
    confidence, // 0.0 to 1.0
    tags: vec!["boat".into()],
};
let tiles = [
    tile("a", "About four metres.", 0.9),
    tile("b", "About four metres.", 0.1), // below the minimum of 0.3
    tile("c", "4 m", 0.9),                 // shorter than 10 characters
];

let (results, summary) = TileBatch::validate_batch(&tiles, &BatchValidator::default());
assert_eq!((summary.accepted, summary.rejected), (1, 2));
for error in &results[2].errors {
    println!("c: {error}"); // why it was rejected
}

let (good, bad) = TileBatch::partition(&results, &tiles);
assert_eq!(good[0].id, "a");
assert_eq!(bad.len(), 2);
```

`cargo run --example clean_a_batch` goes on to fill in missing ids and drop duplicates.

## Why it exists

You have hundreds or thousands of Q/A tiles (from an export, a training
run, an audit) and need to know, in one pass, which ones meet minimum
quality thresholds, why the others fail, and what the batch looks like.
This crate answers that with threshold rules that are cheap (O(1) per
rule per tile) and fully enumerated below.

What it deliberately is **not**:

- **Not a semantic validator.** It checks lengths, a confidence floor,
  a non-empty domain, and the presence of tags — nothing about whether
  an answer is correct, fresh or consistent. For freshness, completeness
  and consistency rules use
  [plato-tile-validate](https://github.com/SuperInstance/plato-tile-validate).
- **Not an importer/exporter or transformer.** Earlier documentation said
  "import, export, transform"; no such operations exist. For
  serialisation use
  [plato-tile-encoder](https://github.com/SuperInstance/plato-tile-encoder).
- **Not near-duplicate detection.** `dedup` is exact byte equality of
  `(question, answer)`.
- **Not the canonical tile type.** `Tile` here is a six-field struct; the
  shared lifecycle type is in
  [plato-tile-core](https://github.com/SuperInstance/plato-tile-core).

Corrected in 0.1.1 (each pinned in `tests/textbook_invariants.rs`):

1. **`BatchSummary::pass_rate` double-counted** tiles accepted with
   warnings (they are already in `accepted`): one warned tile gave a
   pass rate of 2.0. It is now `accepted / total ∈ [0, 1]`.
2. **A NaN confidence was accepted** (`NaN < 0.3` is false). It is now
   rejected.
3. **Messages said "chars" for `str::len` byte lengths** — 0.2.0 resolved
   the mismatch by counting characters, so "chars" is true again; the
   "(truncatable)" suffix names the caller's option (this crate
   truncates nothing).
4. The validator could not be configured (private fields, only
   `Default`); `BatchValidator::new` is added.

**Corrections in the 0.2 line:** each change below is pinned by a test in
`tests/repair.rs`. The 0.1.1 pins in `tests/textbook_invariants.rs` that
contradicted a correction were rewritten to the 0.2.0 derivation and are
named in the merge commit message:

- **Impossible confidence was accepted.** Only values in `[0, 1]` are
  plausible; NaN, `±∞`, `1.5`, `-0.1` are rejected with
  `"confidence {c} is not between 0 and 1"` before the minimum check.
- **Lengths are counted in characters** (`chars().count()`), so a
  12-character minimum means 12 `é`s, not 12 bytes.
- **`partition` silently ignored tiles with no result** — a tile never
  validated is not passed; it lands on the rejected side.
- **`assign_ids` could collide with ids already present**; it now steps
  past used ids.
- **`quick_stats` hid a NaN**: `f64::min`/`f64::max` skipped it, so the
  reported range was wrong; a NaN is now reported in the mean, the min
  and the max.
- **The over-length warning keeps the 0.1.1 wording**: `question {n} chars >
  {max} max`, with no "(truncatable)" suffix — nothing here truncates.

## Theory

This is bookkeeping, so the "theory" is the exact rule set and the
invariants of the summary.

**Rules** (`BatchValidator`, lengths in **characters**,
`str::chars().count()`):

| Rule | Default | Kind | Message |
|---|---|---|---|
| `confidence` not in `[0, 1]` (NaN included) | — | error | `confidence {c} is not between 0 and 1` |
| `confidence < min_confidence` (in-range confidences only) | 0.3 | error | `confidence {c:.2} < {min:.2}` |
| question chars `< min_question_len` | 10 | error | `question {n} chars < {min} min` |
| answer chars `< min_answer_len` | 10 | error | `answer {n} chars < {min} min` |
| `domain` is empty | — | error | `empty domain` |
| question chars `> max_question_len` | 50 000 | warning | `question {n} chars > {max} max` |
| answer chars `> max_answer_len` | 100 000 | warning | `answer {n} chars > {max} max` |
| `tags` is empty | — | warning | `no tags` |

All rules are evaluated (no short-circuit); messages appear in the table
order. **Status:** `Rejected` iff any error; else `AcceptedWithWarnings`
iff any warning; else `Accepted`. `Skipped` is never produced here; it
exists for callers that pre-screen. Confidence must lie in `[0, 1]`:
`±∞` and NaN are refused, not treated as ordinary values.

**Summary invariants** (for `TileBatch::validate_batch`):

- `results.len() == tiles.len()`, in input order;
- `accepted + rejected + skipped == total`, `skipped == 0`;
- `warnings ≤ accepted` (`accepted` *includes* accepted-with-warnings;
  `warnings` counts tiles, not messages);
- `errors.len() == rejected`, one `"<id>: <e1>; <e2>…"` line each;
- `pass_rate() = accepted / total ∈ [0, 1]`, and 0.0 for an empty batch;
- `domains` counts every tile, rejected ones included.

These are checked exhaustively over all 5 461 batches of length 0–6
drawn from four tile kinds (clean, warned, low-confidence, no-domain):
test `summary_invariants_sweep`.

**Other operations.** `dedup` keeps the first tile of each byte-equal
`(question, answer)` pair (O(n) expected, clones the two strings per
tile). `assign_ids(prefix)` sets every empty `id` to `"{prefix}-{n}"`,
`n` starting at the tile's 1-based position and stepping past ids that
are already present, so no assignment collides; ids may skip numbers.
`partition` pairs results with tiles; a tile past the end of the results
has no verdict, counts as `Skipped`, and lands on the rejected side
(extra results are ignored).

## Worked examples

**By hand.** `"What is a tile?"` is 15 characters and
`"A question/answer pair."` 23 characters; both clear the 10-character
minimum.
Four tiles — two clean, one without tags (warning), one with an empty
domain (error) — give `accepted = 3`, `warnings = 1`, `rejected = 1`,
pass rate `3/4 = 0.75`.

```rust
use plato_tile_batch::*;

fn tile(id: &str, domain: &str, conf: f64, tags: &[&str]) -> Tile {
    Tile {
        id: id.into(),
        question: "What is a tile?".into(),
        answer: "A question/answer pair.".into(),
        domain: domain.into(),
        confidence: conf,
        tags: tags.iter().map(|s| s.to_string()).collect(),
    }
}

let tiles = [
    tile("a", "plato", 0.9, &["core"]),
    tile("b", "plato", 0.9, &["core"]),
    tile("c", "flux", 0.9, &[]),       // no tags: warning
    tile("r", "", 0.9, &["core"]),      // empty domain: error
];
let (results, summary) = TileBatch::validate_batch(&tiles, &BatchValidator::default());
assert_eq!(results[2].status, TileStatus::AcceptedWithWarnings);
assert_eq!(results[3].errors, vec!["empty domain"]);
assert_eq!((summary.accepted, summary.warnings, summary.rejected), (3, 1, 1));
assert_eq!(summary.pass_rate(), 0.75);
assert_eq!(summary.errors, vec!["r: empty domain"]);
assert_eq!(summary.domains["plato"], 2);

let (accepted, rejected) = TileBatch::partition(&results, &tiles);
assert_eq!((accepted.len(), rejected.len()), (3, 1));
assert_eq!(TileBatch::filter_by_domain(&tiles, "plato").len(), 2);
assert_eq!(TileBatch::dedup(&tiles).len(), 1); // all four share question and answer
```

**Custom thresholds, characters not bytes.** `"héllo wörld"` is 11
characters (13 bytes); the validator counts the 11.

```rust
use plato_tile_batch::*;

let t = Tile {
    id: "u".into(),
    question: "héllo wörld".into(),
    answer: "an answer".into(),
    domain: "text".into(),
    confidence: f64::NAN,
    tags: vec!["utf8".into()],
};
let v = BatchValidator::new(0.0, 12, 1, 1_000, 1_000);
let r = v.validate(&t);
assert_eq!(r.status, TileStatus::Rejected);
assert_eq!(
    r.errors,
    vec!["confidence NaN is not between 0 and 1", "question 11 chars < 12 min"]
);

let mut ids = vec![t.clone(), Tile { id: String::new(), ..t.clone() }];
ids[0].id.clear();
TileBatch::assign_ids(&mut ids, "batch");
assert_eq!((ids[0].id.as_str(), ids[1].id.as_str()), ("batch-1", "batch-2"));

let stats = TileBatch::quick_stats(&ids);
assert_eq!(stats.total, 2);
assert_eq!(stats.avg_question_len, 11.0);
assert!(stats.min_confidence.is_nan() && stats.max_confidence.is_nan());
```

## API guide

No function panics; there is no `Result` or `Option` in the API —
every input produces a verdict.

| Signature | Notes |
|---|---|
| `pub struct Tile { id: String, question: String, answer: String, domain: String, confidence: f64, tags: Vec<String> }` | all fields public, unvalidated |
| `BatchValidator::default()` | `new(0.3, 10, 10, 50_000, 100_000)` |
| `BatchValidator::new(min_confidence: f64, min_question_len: usize, min_answer_len: usize, max_question_len: usize, max_answer_len: usize) -> Self` | no checks on the thresholds (a NaN `min_confidence` accepts every in-range confidence; the `[0, 1]` rule always applies) |
| `BatchValidator::validate(&self, tile: &Tile) -> BatchResult` | O(1); rules above |
| `BatchResult { tile_id: String, status: TileStatus, errors: Vec<String>, warnings: Vec<String> }` | — |
| `TileStatus::{Accepted, Rejected, AcceptedWithWarnings, Skipped}` | `PartialEq` |
| `TileBatch::validate_batch(tiles: &[Tile], validator: &BatchValidator) -> (Vec<BatchResult>, BatchSummary)` | O(n) |
| `BatchSummary { total, accepted, rejected, skipped, warnings, domains: HashMap<String, usize>, errors: Vec<String> }`, `.pass_rate() -> f64`, `.accepted_with_warnings() -> usize` | invariants above |
| `TileBatch::filter_by_domain<'a>(tiles: &'a [Tile], domain: &str) -> Vec<&'a Tile>` | exact, case-sensitive |
| `TileBatch::partition<'a>(results: &[BatchResult], tiles: &'a [Tile]) -> (Vec<&'a Tile>, Vec<&'a Tile>)` | `Skipped` goes to the rejected side; a tile with no result counts as `Skipped` |
| `TileBatch::dedup(tiles: &[Tile]) -> Vec<&Tile>` | first occurrence wins |
| `TileBatch::assign_ids(tiles: &mut [Tile], prefix: &str)` | position-based start, steps past ids already in use |
| `TileBatch::quick_stats(tiles: &[Tile]) -> BatchStats` | `BatchStats::default()` (all zero) for empty input; a NaN confidence makes the mean, the min and the max NaN; lengths are characters |

## Honest limitations

- Character counts (`chars().count()`), not bytes, tokens or grapheme
  clusters — the over-length check is linear in text length.
- Thresholds only; no content checks, no near-duplicate detection.
- `Tile` is its own type; moving to/from other tile crates is a
  field-by-field copy.
- `dedup` clones both strings of every tile into a `HashSet`; memory is
  O(total text).
- Single-threaded; no streaming API — the whole batch is a slice.
- No `serde` derives.

## Not this? Look next

- **Richer quality rules (freshness, completeness, consistency)?** Use
  [plato-tile-validate](https://github.com/SuperInstance/plato-tile-validate)
  — it scores tiles on more dimensions; this crate only applies
  thresholds.
- **The canonical tile type and lifecycle stages?** Use
  [plato-tile-core](https://github.com/SuperInstance/plato-tile-core).
- **Serialising tiles (JSON, fixed binary, base64)?** Use
  [plato-tile-encoder](https://github.com/SuperInstance/plato-tile-encoder).
- **Finding related or near-duplicate tiles?** Use
  [plato-tile-search](https://github.com/SuperInstance/plato-tile-search)
  (keyword/domain ranking); `dedup` here is exact match only.
- **Splitting long answers that trip the max-length warning?** Use
  [plato-tile-split](https://github.com/SuperInstance/plato-tile-split),
  a byte-limited text chunker (note: this crate counts characters).
- **Invalidating dependents when a tile changes?** Use
  [plato-tile-cascade](https://github.com/SuperInstance/plato-tile-cascade).

## Goes with

- Recipe — clean an export: decode tiles with
  [plato-tile-encoder](https://github.com/SuperInstance/plato-tile-encoder)
  → copy into `Vec<Tile>` → `TileBatch::assign_ids` →
  `TileBatch::dedup` (`Vec<&Tile>`) → `TileBatch::validate_batch`
  (`(Vec<BatchResult>, BatchSummary)`) → `TileBatch::partition` → store
  the accepted side; log `summary.errors` (`Vec<String>`).
- Recipe — long answers: tiles with an `answer … chars > … max` warning
  → [plato-tile-split](https://github.com/SuperInstance/plato-tile-split)
  with the same character limit → re-validate the pieces.
- Arriving from plato-tile-validate because you only need cheap
  threshold screening of a large batch? This crate is that.
- Map: synergy `INTERCONNECTIONS.md` (SuperInstance estate catalog).

## Help improve / expand

- **Byte-length mode.** 0.2.0 counts characters; a `LengthUnit` option
  via a new constructor (additive) would restore the 0.1.1 byte measure
  for callers who need it. Pin: `"héllo wörld"` is 11 in `Chars`,
  13 in `Bytes`.
- **Configurable upper bound.** `[0, 1]` is now a hard rule; a new
  constructor could relax or tighten the ceiling with its own error
  message. Pin: `confidence = 1.5` rejected by `default()`.
- **Character-length mode.** Done in 0.2.0.
- **Conversions.** `From<plato_tile_core::Tile>` behind a cargo feature.
  Pin: round trip preserves the six shared fields.

## References

- The Rust Reference / `std` documentation for `str::chars` (Unicode
  scalar count) and IEEE 754 comparison semantics of `f64` (every
  comparison with NaN is false, so a range `contains` check refuses
  NaN) — the facts behind the 0.1.1 NaN fix and the 0.2.0
  character-count and `[0, 1]` rules.
- IEEE Std 754-2019, *Standard for Floating-Point Arithmetic*, §5.11.

MIT. No dependencies.
