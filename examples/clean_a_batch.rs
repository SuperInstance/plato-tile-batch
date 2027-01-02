//! Number the tiles, throw out the bad ones, drop repeats.
use plato_tile_batch::{BatchValidator, Tile, TileBatch};

fn main() {
    let rows = [
        ("How deep is the channel?", "About four metres.", 0.9),
        ("How deep is the channel?", "About four metres.", 0.8),
        ("Where is the fuel dock?", "North side of the harbour.", 0.7),
        ("Where is the fuel dock?", "?", 0.7),
    ];
    let mut tiles: Vec<Tile> = rows
        .iter()
        .map(|(question, answer, confidence)| Tile {
            id: String::new(),
            question: question.to_string(),
            answer: answer.to_string(),
            domain: "nav".into(),
            confidence: *confidence,
            tags: vec!["boat".into()],
        })
        .collect();

    TileBatch::assign_ids(&mut tiles, "nav");
    let (results, summary) = TileBatch::validate_batch(&tiles, &BatchValidator::default());
    println!(
        "{} of {} passed; {:?}",
        summary.accepted, summary.total, summary.errors
    );

    let (good, _) = TileBatch::partition(&results, &tiles);
    let good: Vec<Tile> = good.into_iter().cloned().collect();
    for tile in TileBatch::dedup(&good) {
        println!("{}: {}", tile.id, tile.answer);
    }
}
