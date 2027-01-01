//! Bulk operations on question/answer tiles: threshold validation with a
//! per-batch summary, domain filtering, accept/reject partitioning, exact
//! duplicate removal, ID assignment, and summary statistics.
//!
//! The README follows as the crate documentation; its examples are doctests.
#![warn(missing_docs)]
#![doc = include_str!("../README.md")]

use std::collections::HashMap;

/// A minimal question/answer tile. All fields are public and unvalidated;
/// [`BatchValidator::validate`] is the only check.
#[derive(Debug, Clone)]
pub struct Tile {
    /// Identifier; may be empty (see [`TileBatch::assign_ids`]).
    pub id: String,
    /// The question text.
    pub question: String,
    /// The answer text.
    pub answer: String,
    /// Domain label; an empty domain is a validation error.
    pub domain: String,
    /// Confidence score. Must lie in `[0, 1]`; a NaN or infinite confidence
    /// is rejected by [`BatchValidator::validate`].
    pub confidence: f64,
    /// Free-form tags; none is a validation warning.
    pub tags: Vec<String>,
}

/// Result of processing a single tile in a batch.
#[derive(Debug, Clone)]
pub struct BatchResult {
    /// The tile's `id` at validation time.
    pub tile_id: String,
    /// The verdict.
    pub status: TileStatus,
    /// One message per failed rule; non-empty iff `status == Rejected`.
    pub errors: Vec<String>,
    /// One message per warning rule that fired.
    pub warnings: Vec<String>,
}

/// Verdict for one tile.
#[derive(Debug, Clone, PartialEq)]
pub enum TileStatus {
    /// No errors, no warnings.
    Accepted,
    /// At least one error.
    Rejected,
    /// No errors, at least one warning.
    AcceptedWithWarnings,
    /// Never produced by this crate; available to callers that pre-screen
    /// tiles. Counted in `BatchSummary::skipped`, and treated as rejected by
    /// [`TileBatch::partition`].
    Skipped,
}

/// Result of an entire batch operation.
///
/// Invariant: `accepted + rejected + skipped == total`, and
/// `warnings <= accepted`.
#[derive(Debug, Clone)]
pub struct BatchSummary {
    /// Number of tiles in the batch.
    pub total: usize,
    /// Tiles with status `Accepted` **or** `AcceptedWithWarnings`.
    pub accepted: usize,
    /// Tiles with status `Rejected`.
    pub rejected: usize,
    /// Tiles with status `Skipped` (always 0 from [`TileBatch::validate_batch`]).
    pub skipped: usize,
    /// Tiles with status `AcceptedWithWarnings` (a subset of `accepted`); a
    /// count of tiles, not of warning messages.
    pub warnings: usize,
    /// Tile count per domain string, over all tiles (rejected included).
    pub domains: HashMap<String, usize>,
    /// One line per rejected tile: `"<id>: <error>; <error>..."`.
    pub errors: Vec<String>,
}

impl BatchSummary {
    /// `accepted / total` (accepted includes accepted-with-warnings), in
    /// `[0, 1]`; 0.0 for an empty batch.
    ///
    /// Before 0.1.1 this added the warned tiles a second time and could exceed
    /// 1 (one warned tile gave 2.0).
    pub fn pass_rate(&self) -> f64 {
        if self.total == 0 {
            return 0.0;
        }
        self.accepted as f64 / self.total as f64
    }
    /// Number of tiles accepted with warnings (same as `warnings`).
    pub fn accepted_with_warnings(&self) -> usize {
        self.warnings
    }
}

/// Validation thresholds. Lengths are measured in **characters** (Unicode
/// scalar values), not bytes.
///
/// Errors (reject): `confidence` outside `[0, 1]` (NaN and the infinities
/// included) or below `min_confidence`; question or answer shorter than its
/// minimum; empty `domain`. Warnings (accept with warnings): question or
/// answer longer than its maximum (nothing is truncated); no tags.
#[derive(Debug, Clone)]
pub struct BatchValidator {
    min_confidence: f64,
    min_question_len: usize,
    min_answer_len: usize,
    max_question_len: usize,
    max_answer_len: usize,
}

impl Default for BatchValidator {
    fn default() -> Self {
        BatchValidator {
            min_confidence: 0.3,
            min_question_len: 10,
            min_answer_len: 10,
            max_question_len: 50000,
            max_answer_len: 100000,
        }
    }
}

impl BatchValidator {
    /// A validator with explicit thresholds. The default is
    /// `new(0.3, 10, 10, 50_000, 100_000)`.
    pub fn new(
        min_confidence: f64,
        min_question_len: usize,
        min_answer_len: usize,
        max_question_len: usize,
        max_answer_len: usize,
    ) -> Self {
        BatchValidator {
            min_confidence,
            min_question_len,
            min_answer_len,
            max_question_len,
            max_answer_len,
        }
    }

    /// Check one tile against every rule and collect all messages. Never
    /// panics. Rule order in `errors`: confidence, question length, answer
    /// length, domain; in `warnings`: question length, answer length, tags.
    pub fn validate(&self, tile: &Tile) -> BatchResult {
        let mut errors = Vec::new();
        let mut warnings = Vec::new();
        let question_chars = tile.question.chars().count();
        let answer_chars = tile.answer.chars().count();

        // A confidence outside [0, 1] is impossible; a NaN fails every
        // comparison, so reject it explicitly as well.
        if !(0.0..=1.0).contains(&tile.confidence) {
            errors.push(format!(
                "confidence {} is not between 0 and 1",
                tile.confidence
            ));
        } else if tile.confidence < self.min_confidence {
            errors.push(format!(
                "confidence {:.2} < {:.2}",
                tile.confidence, self.min_confidence
            ));
        }
        if question_chars < self.min_question_len {
            errors.push(format!(
                "question {} chars < {} min",
                question_chars, self.min_question_len
            ));
        }
        if answer_chars < self.min_answer_len {
            errors.push(format!(
                "answer {} chars < {} min",
                answer_chars, self.min_answer_len
            ));
        }
        if question_chars > self.max_question_len {
            warnings.push(format!(
                "question {} chars > {} max",
                question_chars, self.max_question_len
            ));
        }
        if answer_chars > self.max_answer_len {
            warnings.push(format!(
                "answer {} chars > {} max",
                answer_chars, self.max_answer_len
            ));
        }
        if tile.domain.is_empty() {
            errors.push("empty domain".into());
        }
        if tile.tags.is_empty() {
            warnings.push("no tags".into());
        }

        let status = if !errors.is_empty() {
            TileStatus::Rejected
        } else if !warnings.is_empty() {
            TileStatus::AcceptedWithWarnings
        } else {
            TileStatus::Accepted
        };

        BatchResult {
            tile_id: tile.id.clone(),
            status,
            errors,
            warnings,
        }
    }
}

/// Namespace for batch operations (all associated functions; no state).
pub struct TileBatch;

impl TileBatch {
    /// Validate every tile; return one result per tile, in input order, and a
    /// summary. O(n) plus the validator's cost per tile.
    pub fn validate_batch(
        tiles: &[Tile],
        validator: &BatchValidator,
    ) -> (Vec<BatchResult>, BatchSummary) {
        let mut results = Vec::new();
        let mut domains: HashMap<String, usize> = HashMap::new();
        let mut accepted = 0usize;
        let mut rejected = 0usize;
        let mut skipped = 0usize;
        let mut warnings = 0usize;
        let mut all_errors = Vec::new();

        for tile in tiles {
            *domains.entry(tile.domain.clone()).or_insert(0) += 1;
            let result = validator.validate(tile);
            match result.status {
                TileStatus::Accepted => accepted += 1,
                TileStatus::AcceptedWithWarnings => {
                    accepted += 1;
                    warnings += 1;
                }
                TileStatus::Rejected => rejected += 1,
                TileStatus::Skipped => skipped += 1,
            }
            if result.status == TileStatus::Rejected {
                all_errors.push(format!("{}: {}", tile.id, result.errors.join("; ")));
            }
            results.push(result);
        }

        let summary = BatchSummary {
            total: tiles.len(),
            accepted,
            rejected,
            skipped,
            warnings,
            domains,
            errors: all_errors,
        };

        (results, summary)
    }

    /// Tiles whose `domain` equals `domain` exactly (case-sensitive), in order.
    pub fn filter_by_domain<'a>(tiles: &'a [Tile], domain: &str) -> Vec<&'a Tile> {
        tiles.iter().filter(|t| t.domain == domain).collect()
    }

    /// Split tiles into (accepted or accepted-with-warnings, rejected or
    /// skipped), pairing `results[i]` with `tiles[i]`. A tile with no
    /// matching result has not passed: it is returned on the rejected side.
    pub fn partition<'a>(
        results: &[BatchResult],
        tiles: &'a [Tile],
    ) -> (Vec<&'a Tile>, Vec<&'a Tile>) {
        let mut accepted = Vec::new();
        let mut rejected = Vec::new();
        // A tile with no result has not passed.
        let statuses = results
            .iter()
            .map(|r| &r.status)
            .chain(std::iter::repeat(&TileStatus::Skipped));
        for (status, t) in statuses.zip(tiles.iter()) {
            match status {
                TileStatus::Accepted | TileStatus::AcceptedWithWarnings => accepted.push(t),
                TileStatus::Rejected | TileStatus::Skipped => rejected.push(t),
            }
        }
        (accepted, rejected)
    }

    /// Keep the first tile of each exact (byte-equal) `(question, answer)`
    /// pair, in input order. IDs, domains and confidence are not compared.
    pub fn dedup(tiles: &[Tile]) -> Vec<&Tile> {
        let mut seen: std::collections::HashSet<(String, String)> =
            std::collections::HashSet::new();
        tiles
            .iter()
            .filter(|t| {
                let key = (t.question.clone(), t.answer.clone());
                seen.insert(key)
            })
            .collect()
    }

    /// Give every tile with an empty `id` the id `"{prefix}-{position}"`, where
    /// `position` is its 1-based position in the slice (not a count of empty
    /// ids). An id already in use is skipped, so the assigned ids never
    /// collide with an existing one.
    pub fn assign_ids(tiles: &mut [Tile], prefix: &str) {
        let mut used: std::collections::HashSet<String> =
            tiles.iter().map(|t| t.id.clone()).collect();
        for (i, tile) in tiles.iter_mut().enumerate() {
            if tile.id.is_empty() {
                let mut n = i + 1;
                while used.contains(&format!("{}-{}", prefix, n)) {
                    n += 1;
                }
                tile.id = format!("{}-{}", prefix, n);
                used.insert(tile.id.clone());
            }
        }
    }

    /// Means, min/max confidence, mean question/answer character lengths and
    /// the domain histogram, without validating. All zeros for an empty
    /// slice. A NaN confidence makes the mean NaN, and min/max report NaN
    /// as well rather than skipping the unknown value.
    pub fn quick_stats(tiles: &[Tile]) -> BatchStats {
        if tiles.is_empty() {
            return BatchStats::default();
        }
        let total = tiles.len();
        let avg_confidence: f64 = tiles.iter().map(|t| t.confidence).sum::<f64>() / total as f64;
        // `f64::min` would skip a NaN; report it instead.
        let unknown = tiles.iter().any(|t| t.confidence.is_nan());
        let min_conf = tiles.iter().map(|t| t.confidence).fold(f64::MAX, f64::min);
        let min_conf = if unknown { f64::NAN } else { min_conf };
        let max_conf = tiles.iter().map(|t| t.confidence).fold(f64::MIN, f64::max);
        let max_conf = if unknown { f64::NAN } else { max_conf };
        let avg_q_len: f64 = tiles
            .iter()
            .map(|t| t.question.chars().count() as f64)
            .sum::<f64>()
            / total as f64;
        let avg_a_len: f64 = tiles
            .iter()
            .map(|t| t.answer.chars().count() as f64)
            .sum::<f64>()
            / total as f64;
        let mut domains: HashMap<String, usize> = HashMap::new();
        for t in tiles {
            *domains.entry(t.domain.clone()).or_insert(0) += 1;
        }
        BatchStats {
            total,
            avg_confidence,
            min_confidence: min_conf,
            max_confidence: max_conf,
            avg_question_len: avg_q_len,
            avg_answer_len: avg_a_len,
            domain_count: domains.len(),
            domains,
        }
    }
}

/// Output of [`TileBatch::quick_stats`].
#[derive(Debug, Clone, Default)]
pub struct BatchStats {
    /// Number of tiles.
    pub total: usize,
    /// Arithmetic mean of `confidence`.
    pub avg_confidence: f64,
    /// Smallest `confidence`.
    pub min_confidence: f64,
    /// Largest `confidence`.
    pub max_confidence: f64,
    /// Mean question length in characters.
    pub avg_question_len: f64,
    /// Mean answer length in characters.
    pub avg_answer_len: f64,
    /// Number of distinct domain strings.
    pub domain_count: usize,
    /// Tile count per domain.
    pub domains: HashMap<String, usize>,
}

#[cfg(test)]
fn make_tile(id: &str, q: &str, a: &str, domain: &str, conf: f64, tags: Vec<&str>) -> Tile {
    Tile {
        id: id.into(),
        question: q.into(),
        answer: a.into(),
        domain: domain.into(),
        confidence: conf,
        tags: tags.iter().map(|s| s.to_string()).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_good_tile() {
        let v = BatchValidator::default();
        let t = make_tile(
            "t1",
            "What is PLATO?",
            "Training pipeline for agents.",
            "plato",
            0.9,
            vec!["training", "pipeline"],
        );
        let r = v.validate(&t);
        assert_eq!(r.status, TileStatus::Accepted);
        assert!(r.errors.is_empty());
    }

    #[test]
    fn test_validate_low_confidence() {
        let v = BatchValidator::default();
        let t = make_tile(
            "t2",
            "What is PLATO?",
            "Training pipeline.",
            "plato",
            0.1,
            vec![],
        );
        let r = v.validate(&t);
        assert_eq!(r.status, TileStatus::Rejected);
        assert!(r.errors.iter().any(|e| e.contains("confidence")));
    }

    #[test]
    fn test_validate_short_content() {
        let v = BatchValidator::default();
        let t = make_tile("t3", "Short", "Short", "x", 0.9, vec![]);
        let r = v.validate(&t);
        assert_eq!(r.status, TileStatus::Rejected);
    }

    #[test]
    fn test_validate_empty_domain() {
        let v = BatchValidator::default();
        let t = make_tile(
            "t4",
            "What is flux?",
            "Bytecode runtime for agents.",
            "",
            0.9,
            vec![],
        );
        let r = v.validate(&t);
        assert!(r.errors.iter().any(|e| e.contains("domain")));
    }

    #[test]
    fn test_validate_warnings() {
        let v = BatchValidator::default();
        let t = make_tile(
            "t5",
            "What is constraint theory?",
            "Geometric snapping for deterministic computation across all machines.",
            "ct",
            0.9,
            vec![],
        );
        let r = v.validate(&t);
        assert_eq!(r.status, TileStatus::AcceptedWithWarnings);
        assert!(r.warnings.iter().any(|w| w.contains("tags")));
    }

    #[test]
    fn test_batch_validate_100() {
        let tiles: Vec<Tile> = (0..100)
            .map(|i| {
                if i < 90 {
                    make_tile(
                        &format!("g{}", i),
                        &format!("Question number {} about PLATO and tiles", i),
                        &format!("Answer number {} describing the training pipeline", i),
                        "plato",
                        0.9,
                        vec!["test"],
                    )
                } else {
                    make_tile(&format!("b{}", i), "Short", "Short", "x", 0.1, vec![])
                }
            })
            .collect();
        let (_results, summary) = TileBatch::validate_batch(&tiles, &BatchValidator::default());
        assert_eq!(summary.total, 100);
        assert_eq!(summary.accepted, 90);
        assert_eq!(summary.rejected, 10);
        assert!(summary.pass_rate() > 0.89);
        assert_eq!(summary.domains.get("plato").copied().unwrap_or(0), 90);
    }

    #[test]
    fn test_filter_by_domain() {
        let tiles = vec![
            make_tile(
                "t1",
                "Q1 about PLATO?",
                "A1 about PLATO.",
                "plato",
                0.9,
                vec![],
            ),
            make_tile(
                "t2",
                "Q2 about flux?",
                "A2 about flux.",
                "flux",
                0.9,
                vec![],
            ),
            make_tile(
                "t3",
                "Q3 about PLATO?",
                "A3 about PLATO.",
                "plato",
                0.8,
                vec![],
            ),
        ];
        let plato = TileBatch::filter_by_domain(&tiles, "plato");
        assert_eq!(plato.len(), 2);
    }

    #[test]
    fn test_partition() {
        let tiles = vec![
            make_tile(
                "g1",
                "Good question about tiles",
                "Good answer about tiles",
                "plato",
                0.9,
                vec!["test"],
            ),
            make_tile("b1", "Short", "Short", "x", 0.1, vec![]),
        ];
        let (results, _) = TileBatch::validate_batch(&tiles, &BatchValidator::default());
        let (accepted, rejected) = TileBatch::partition(&results, &tiles);
        assert_eq!(accepted.len(), 1);
        assert_eq!(rejected.len(), 1);
    }

    #[test]
    fn test_dedup() {
        let tiles = vec![
            make_tile("t1", "Q?", "A.", "x", 0.9, vec![]),
            make_tile("t2", "Q?", "A.", "x", 0.9, vec![]),
            make_tile("t3", "Different Q", "Different A", "x", 0.9, vec![]),
        ];
        let deduped = TileBatch::dedup(&tiles);
        assert_eq!(deduped.len(), 2);
    }

    #[test]
    fn test_assign_ids() {
        let mut tiles = vec![
            Tile {
                id: String::new(),
                question: "Q".into(),
                answer: "A".into(),
                domain: "x".into(),
                confidence: 0.9,
                tags: vec![],
            },
            Tile {
                id: "existing".into(),
                question: "Q".into(),
                answer: "A".into(),
                domain: "x".into(),
                confidence: 0.9,
                tags: vec![],
            },
        ];
        TileBatch::assign_ids(&mut tiles, "batch");
        assert_eq!(tiles[0].id, "batch-1");
        assert_eq!(tiles[1].id, "existing");
    }

    #[test]
    fn test_quick_stats() {
        let tiles = vec![
            make_tile(
                "t1",
                "Q1 about PLATO?",
                "A1 about PLATO.",
                "plato",
                0.9,
                vec![],
            ),
            make_tile(
                "t2",
                "Q2 about flux?",
                "A2 about flux.",
                "flux",
                0.8,
                vec![],
            ),
            make_tile(
                "t3",
                "Q3 about tiles?",
                "A3 about tiles.",
                "plato",
                0.7,
                vec![],
            ),
        ];
        let stats = TileBatch::quick_stats(&tiles);
        assert_eq!(stats.total, 3);
        assert_eq!(stats.domain_count, 2);
        assert!((stats.avg_confidence - 0.8).abs() < 0.01);
    }

    #[test]
    fn test_quick_stats_empty() {
        let stats = TileBatch::quick_stats(&[]);
        assert_eq!(stats.total, 0);
    }

    #[test]
    fn test_summary_errors_list() {
        let tiles = vec![
            make_tile("bad1", "Q?", "A.", "", 0.1, vec![]),
            make_tile("bad2", "Tiny", "Tiny", "x", 0.1, vec![]),
        ];
        let (_, summary) = TileBatch::validate_batch(&tiles, &BatchValidator::default());
        assert_eq!(summary.rejected, 2);
        assert_eq!(summary.errors.len(), 2);
    }
}
