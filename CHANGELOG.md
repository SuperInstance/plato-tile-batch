# Changelog

## 0.2.0

- `pass_rate` no longer counts tiles with warnings twice.
- NaN and out-of-range confidence is rejected: `confidence` must lie in
  `[0, 1]`; anything else (NaN, infinities, 1.5, -0.1) is an error.
- Lengths are counted in characters, not bytes. This supersedes the 0.1.1
  documentation of byte lengths; validation messages say "chars" again.
- `partition` keeps tiles that have no result (as rejected): a tile that was
  never validated has not passed.
- `assign_ids` avoids ids already in use instead of blindly using the slice
  position.
- `quick_stats` reports NaN min/max confidence when any tile has a NaN
  confidence, instead of silently skipping it.
- Merged the 0.1.1 textbook lineage: README kept as the crate docs
  (doctests), `BatchValidator::new`, `#![warn(missing_docs)]`, and
  `tests/textbook_invariants.rs`. Three textbook assertions that pinned the
  pre-0.2.0 behaviour (byte lengths, byte-worded messages, partition
  ignoring result-less tiles) were replaced with the 0.2.0 documented
  derivation; see the merge commit message.
- README no longer promises import, export or transform.

## 0.1.1

### Fixed (each pinned in `tests/textbook_invariants.rs`)
- `BatchSummary::pass_rate` counted accepted-with-warnings tiles twice and
  could exceed 1 (one warned tile gave 2.0); it is now `accepted / total`.
- A NaN confidence was accepted; it is now rejected.
- Validation messages said "chars" for what are UTF-8 byte lengths; they now
  say "bytes". The "(truncatable)" suffix was dropped (nothing truncates).
  (Superseded in 0.2.0: lengths are counted in characters.)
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
