//! The height index: rows to offsets and back.

use i3tui_kernel::HeightIndex;
use proptest::prelude::*;

proptest! {
    #[test]
    fn offsets_and_rows_round_trip(
        heights in proptest::collection::vec(1u16..=5, 1..200),
        front in proptest::collection::vec(1u16..=5, 0..20),
        estimate in 1u16..=5,
    ) {
        let mut index = HeightIndex::new(heights.len() as u64, estimate);
        for (i, h) in heights.iter().enumerate() {
            index.set(i as u64, *h);
        }
        // Rows added at the top, each set after, as a list measures them.
        index.push_front(front.len() as u64, estimate);
        for (i, h) in front.iter().enumerate() {
            index.set(i as u64, *h);
        }
        let all: Vec<u16> = front.iter().chain(&heights).copied().collect();

        let mut offset = 0u64;
        for (i, h) in all.iter().enumerate() {
            let i = i as u64;
            prop_assert_eq!(index.offset_of(i), offset);
            prop_assert_eq!(index.row_at(index.offset_of(i)), i);
            // Every row of a tall row is that row.
            prop_assert_eq!(index.row_at(offset + u64::from(*h) - 1), i);
            offset += u64::from(*h);
        }
        prop_assert_eq!(index.total(), all.iter().map(|h| u64::from(*h)).sum::<u64>());
    }

    #[test]
    fn rows_pushed_at_the_back_follow_the_rest(
        heights in proptest::collection::vec(1u16..=5, 0..50),
        n in 0u64..30,
        h in 1u16..=5,
    ) {
        let mut index = HeightIndex::new(heights.len() as u64, 1);
        for (i, height) in heights.iter().enumerate() {
            index.set(i as u64, *height);
        }
        let before = index.total();
        index.push_back(n, h);
        prop_assert_eq!(index.total(), before + n * u64::from(h));
        prop_assert_eq!(index.len(), heights.len() as u64 + n);
    }
}

#[test]
fn truncate_drops_the_rows_past_the_end() {
    let mut index = HeightIndex::new(10, 1);
    index.set(2, 4);
    index.set(8, 6);
    index.truncate(5);
    assert_eq!(index.len(), 5);
    assert_eq!(index.total(), 8);
    assert_eq!(index.get(8), 0);
    index.push_back(5, 1);
    assert_eq!(index.get(8), 1);
    assert_eq!(index.total(), 13);
}
