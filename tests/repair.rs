use plato_tile_batch::*;

fn tile(id: &str, q: &str, confidence: f64, tags: &[&str]) -> Tile {
    Tile {
        id: id.into(),
        question: q.into(),
        answer: "a long enough answer".into(),
        domain: "d".into(),
        confidence,
        tags: tags.iter().map(|t| t.to_string()).collect(),
    }
}
const Q: &str = "a long enough question";

#[test]
fn pass_rate_counts_each_tile_once() {
    let v = BatchValidator::default();
    let tiles = [
        tile("1", Q, 0.9, &[]),
        tile("2", Q, 0.9, &["t"]),
        tile("3", "?", 0.9, &[]),
    ];
    let (_, s) = TileBatch::validate_batch(&tiles, &v);
    assert!((s.pass_rate() - 2.0 / 3.0).abs() < 1e-12);
}

#[test]
fn impossible_confidence_is_rejected() {
    let v = BatchValidator::default();
    for c in [f64::NAN, f64::INFINITY, 1.5, -0.1] {
        let r = v.validate(&tile("1", Q, c, &["t"]));
        assert_eq!(r.status, TileStatus::Rejected, "{c}");
    }
    let s = TileBatch::quick_stats(&[tile("1", Q, f64::NAN, &[]), tile("2", Q, 0.5, &[])]);
    assert!(s.min_confidence.is_nan() && s.max_confidence.is_nan());
}

#[test]
fn lengths_are_counted_in_characters() {
    let v = BatchValidator::default();
    let r = v.validate(&tile("1", "éééééé", 0.9, &["t"]));
    assert_eq!(r.status, TileStatus::Rejected);
}

#[test]
fn partition_keeps_tiles_without_a_result() {
    let v = BatchValidator::default();
    let tiles = [tile("1", Q, 0.9, &[]), tile("2", Q, 0.9, &[])];
    let (results, _) = TileBatch::validate_batch(&tiles[..1], &v);
    let (ok, bad) = TileBatch::partition(&results, &tiles);
    assert_eq!((ok.len(), bad.len()), (1, 1));
}

#[test]
fn assigned_ids_do_not_collide() {
    let mut tiles = [
        tile("t-2", Q, 0.9, &[]),
        tile("", Q, 0.9, &[]),
        tile("", Q, 0.9, &[]),
    ];
    TileBatch::assign_ids(&mut tiles, "t");
    let ids: std::collections::HashSet<_> = tiles.iter().map(|t| &t.id).collect();
    assert_eq!(ids.len(), 3);
}
