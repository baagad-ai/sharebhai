use std::fs::File;

use sharebhai_glass::{Appearance, DrawOp, Glass, Surface};

fn fixture(name: &str) -> Surface {
    let path = format!(
        "{}/tests/fixtures/surfaces/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_reader(File::open(path).unwrap()).unwrap()
}

#[test]
fn the_drop_trays_more_count_is_a_chip_the_size_the_web_reports() {
    let mut glass = Glass::new(Appearance::default()).unwrap();
    let scene = glass.layout(&fixture("drop"), 1.0);
    let chips: Vec<_> = scene
        .ops
        .iter()
        .filter_map(|op| match op {
            DrawOp::Chip { rect, label } => Some((rect, label)),
            _ => None,
        })
        .collect();
    assert_eq!(chips.len(), 1);
    let (rect, label) = chips[0];
    assert_eq!(label, "+2");
    assert!((rect.width() - 38.2).abs() < 0.5, "{}", rect.width());
    assert!((rect.height() - 26.0).abs() < 0.5, "{}", rect.height());
}
