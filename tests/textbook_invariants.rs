//! Invariants stated in the README, plus regression pins for the errors
//! corrected in 0.1.1 and again in 0.2.0.
//!
//! Three assertions here pinned the 0.1.1 derivation and were rewritten to
//! the 0.2.0 derivation (the corrections in the 0.2 line):
//!   * `lengths_are_bytes`            -> `lengths_are_counted_in_characters`
//!   * `message_order`                 -> the same rule, "chars" instead of "bytes"
//!   * `dedup_ids_partition`           -> `dedup_ids_and_partition_without_results`

use plato_tile_batch::*;

fn tile(id: &str, q: &str, a: &str, domain: &str, conf: f64, tags: &[&str]) -> Tile {
    Tile {
        id: id.into(),
        question: q.into(),
        answer: a.into(),
        domain: domain.into(),
        confidence: conf,
        tags: tags.iter().map(|s| s.to_string()).collect(),
    }
}

const Q: &str = "What is a tile?"; // 15 bytes
const A: &str = "A question/answer pair."; // 23 bytes

/// Correction: `pass_rate` counted accepted-with-warnings tiles twice and could
/// exceed 1. One warned tile used to give 2.0.
#[test]
fn pass_rate_counts_each_tile_once() {
    let one = [tile("w", Q, A, "d", 0.9, &[])]; // no tags -> warning
    let (_, s) = TileBatch::validate_batch(&one, &BatchValidator::default());
    assert_eq!((s.accepted, s.warnings), (1, 1));
    assert_eq!(s.pass_rate(), 1.0);

    // 2 clean, 1 warned, 1 rejected: pass rate 3/4.
    let mix = [
        tile("a", Q, A, "d", 0.9, &["t"]),
        tile("b", Q, A, "d", 0.9, &["t"]),
        tile("c", Q, A, "d", 0.9, &[]),
        tile("r", Q, A, "", 0.9, &["t"]),
    ];
    let (_, s) = TileBatch::validate_batch(&mix, &BatchValidator::default());
    assert_eq!(
        (s.accepted, s.warnings, s.rejected, s.skipped),
        (3, 1, 1, 0)
    );
    assert_eq!(s.pass_rate(), 0.75);
    assert_eq!(s.accepted + s.rejected + s.skipped, s.total);
}

/// Sweep: for every subset pattern of 4 tile kinds over batches of size 0..=6,
/// pass_rate is in [0, 1] and the summary invariants hold.
#[test]
fn summary_invariants_sweep() {
    let kinds = [
        tile("ok", Q, A, "d", 0.9, &["t"]),
        tile("warn", Q, A, "d", 0.9, &[]),
        tile("lowc", Q, A, "d", 0.1, &["t"]),
        tile("nodom", Q, A, "", 0.9, &["t"]),
    ];
    let v = BatchValidator::default();
    let mut batches = 0;
    for n in 0..=6u32 {
        for code in 0..4usize.pow(n) {
            let mut c = code;
            let b: Vec<Tile> = (0..n)
                .map(|_| {
                    let t = kinds[c % 4].clone();
                    c /= 4;
                    t
                })
                .collect();
            let (r, s) = TileBatch::validate_batch(&b, &v);
            assert_eq!(r.len(), b.len());
            assert!((0.0..=1.0).contains(&s.pass_rate()));
            assert_eq!(s.accepted + s.rejected + s.skipped, s.total);
            assert!(s.warnings <= s.accepted);
            assert_eq!(s.errors.len(), s.rejected);
            batches += 1;
        }
    }
    assert_eq!(batches, 5461); // sum of 4^n for n = 0..=6
}

/// Correction: a NaN confidence passed validation (NaN < 0.3 is false).
#[test]
fn nan_confidence_is_rejected() {
    let r = BatchValidator::default().validate(&tile("n", Q, A, "d", f64::NAN, &["t"]));
    assert_eq!(r.status, TileStatus::Rejected);
    assert!(r.errors[0].starts_with("confidence NaN"));
}

/// Correction in the 0.2 line: lengths are counted in characters, not
/// UTF-8 bytes. "héllo wörld" is 11 characters and 13 bytes; the validator
/// counts the 11. (Was `lengths_are_bytes`, which pinned the 0.1.1 byte
/// measure.)
#[test]
fn lengths_are_counted_in_characters() {
    let v = BatchValidator::new(0.0, 11, 1, 1000, 1000);
    let r = v.validate(&tile("u", "héllo wörld", A, "d", 0.9, &["t"]));
    assert_eq!(r.status, TileStatus::Accepted); // 11 chars >= 11
    let r = BatchValidator::new(0.0, 12, 1, 1000, 1000).validate(&tile(
        "u",
        "héllo wörld",
        A,
        "d",
        0.9,
        &["t"],
    ));
    assert_eq!(r.errors, vec!["question 11 chars < 12 min".to_string()]);
}

/// Error and warning order, by triggering input.
#[test]
fn message_order() {
    let v = BatchValidator::new(0.5, 20, 30, 20, 30);
    let r = v.validate(&tile("x", Q, A, "", 0.1, &[]));
    assert_eq!(
        r.errors,
        vec![
            "confidence 0.10 < 0.50",
            "question 15 chars < 20 min",
            "answer 23 chars < 30 min",
            "empty domain"
        ]
    );
    assert_eq!(r.warnings, vec!["no tags"]);
    let long = "x".repeat(21);
    let r = v.validate(&tile("y", &long, &"y".repeat(31), "d", 0.9, &["t"]));
    assert_eq!(r.status, TileStatus::AcceptedWithWarnings);
    assert_eq!(
        r.warnings,
        vec!["question 21 chars > 20 max", "answer 31 chars > 30 max"]
    );
}

/// dedup keeps the first of each exact (question, answer); assign_ids uses
/// slice position and skips ids already in use; a tile with no result has
/// not passed and lands on the rejected side.
/// (Was `dedup_ids_partition`, which pinned the 0.1.1 behaviour where a
/// result-less tile was dropped.)
#[test]
fn dedup_ids_and_partition_without_results() {
    let ts = [
        tile("1", Q, A, "d", 0.9, &[]),
        tile("2", Q, A, "e", 0.1, &[]),
        tile("3", Q, "other answer", "d", 0.9, &[]),
    ];
    let d = TileBatch::dedup(&ts);
    assert_eq!(
        d.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
        ["1", "3"]
    );

    let mut ids = [
        tile("", Q, A, "d", 0.9, &[]),
        tile("k", Q, A, "d", 0.9, &[]),
        tile("", Q, A, "d", 0.9, &[]),
    ];
    TileBatch::assign_ids(&mut ids, "b");
    assert_eq!(
        [ids[0].id.as_str(), ids[1].id.as_str(), ids[2].id.as_str()],
        ["b-1", "k", "b-3"]
    );

    let (r, _) = TileBatch::validate_batch(&ts[..1], &BatchValidator::default());
    let (acc, rej) = TileBatch::partition(&r, &ts);
    // One result for three tiles: the two without a result have not passed.
    assert_eq!((acc.len(), rej.len()), (1, 2));
}

/// quick_stats by hand: confidences 0.9, 0.8, 0.7 -> mean 0.8.
#[test]
fn quick_stats_by_hand() {
    let ts = [
        tile("1", Q, A, "plato", 0.9, &[]),
        tile("2", "Q2", "A2", "flux", 0.8, &[]),
        tile("3", Q, A, "plato", 0.7, &[]),
    ];
    let s = TileBatch::quick_stats(&ts);
    assert!((s.avg_confidence - 0.8).abs() < 1e-12);
    assert_eq!((s.min_confidence, s.max_confidence), (0.7, 0.9));
    assert_eq!(s.avg_question_len, (15.0 + 2.0 + 15.0) / 3.0);
    assert_eq!(s.domain_count, 2);
    assert_eq!(s.domains["plato"], 2);
    assert_eq!(TileBatch::quick_stats(&[]).total, 0);
}
