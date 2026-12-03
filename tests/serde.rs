//! A test of the `serde` feature.

#![cfg(feature = "serde")]

use std::collections::BTreeMap;

use charon::BackgroundDrop;

#[test]
fn round_trip_gives_the_same_value() {
    let shelves: BTreeMap<String, Vec<u32>> = [
        ("history".to_owned(), vec![3, 14, 15]),
        ("poetry".to_owned(), vec![92, 65]),
    ]
    .into_iter()
    .collect();

    let text =
        serde_json::to_string(&BackgroundDrop::new(shelves.clone())).expect("The map serializes");
    assert_eq!(
        text,
        serde_json::to_string(&shelves).expect("The map serializes")
    );

    let copy: BackgroundDrop<BTreeMap<String, Vec<u32>>> =
        serde_json::from_str(&text).expect("The map deserializes");
    assert_eq!(*copy, shelves);
}
