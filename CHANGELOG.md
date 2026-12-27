# Changelog

## 0.1.1

### Fixed (each pinned in `tests/textbook_invariants.rs`)
- `BatchSummary::pass_rate` counted accepted-with-warnings tiles twice and
  could exceed 1 (one warned tile gave 2.0); it is now `accepted / total`.
- A NaN confidence was accepted; it is now rejected.
- Validation messages said "chars" for what are UTF-8 byte lengths; they now
  say "bytes". The "(truncatable)" suffix was dropped (nothing truncates).
- README/crate docs claimed import, export and transform operations, which
  do not exist.

### Added
- `BatchValidator::new` for custom thresholds (fields were private and only
  `Default` existed). `BatchValidator` derives `Debug` and `Clone`.

### Changed
- README rewritten as a textbook chapter and included as the crate docs
  (doctests). `#![warn(missing_docs)]`.

## 0.1.0

Initial release.
