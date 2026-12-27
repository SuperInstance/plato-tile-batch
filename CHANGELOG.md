# Changelog

## 0.2.0

- `pass_rate` no longer counts tiles with warnings twice.
- NaN and out-of-range confidence is rejected.
- Lengths are counted in characters, not bytes.
- `partition` keeps tiles that have no result (as rejected).
- `assign_ids` avoids ids already in use.
- README no longer promises import, export or transform.
