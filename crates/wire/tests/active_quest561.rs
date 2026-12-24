use dof100_wire::{ACTIVE_QUEST561_KEY, ActiveQuest561, ActiveQuest561Row, MessageKey, WireError};

#[test]
fn original_sorted_count_and_raw_progress_fixture() {
    let body = ActiveQuest561::new(vec![
        ActiveQuest561Row {
            quest: 3209,
            progress: 0xaabb_ccdd,
        },
        ActiveQuest561Row {
            quest: 649,
            progress: 5,
        },
    ])
    .unwrap();
    let fixture = [2, 0, 0, 0, 137, 2, 5, 0, 0, 0, 137, 12, 221, 204, 187, 170];
    assert_eq!(body.encode(), fixture);
    assert_eq!(
        ActiveQuest561::decode(ACTIVE_QUEST561_KEY, &fixture),
        Ok(body)
    );
    let empty = ActiveQuest561::new(vec![]).unwrap();
    assert_eq!(empty.encode(), [0; 4]);
    assert_eq!(
        ActiveQuest561::decode(ACTIVE_QUEST561_KEY, &[0; 4]),
        Ok(empty)
    );
}

#[test]
fn exact_lengths_count_key_unique_sorted_and_nonzero() {
    let row = ActiveQuest561Row {
        quest: 649,
        progress: u32::MAX,
    };
    let body = ActiveQuest561::new(vec![row]).unwrap().encode();
    for end in 0..body.len() {
        assert_eq!(
            ActiveQuest561::decode(ACTIVE_QUEST561_KEY, &body[..end]),
            Err(WireError::InvalidBodyLength)
        );
    }
    let mut trailing = body.clone();
    trailing.push(0);
    for bad in [trailing, vec![255; 4], vec![0, 0, 1, 0]] {
        assert_eq!(
            ActiveQuest561::decode(ACTIVE_QUEST561_KEY, &bad),
            Err(WireError::InvalidBodyLength)
        );
    }
    assert_eq!(
        ActiveQuest561::decode(
            MessageKey {
                class: 1,
                opcode: 561
            },
            &body
        ),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        ActiveQuest561::new(vec![row, row]),
        Err(WireError::InvalidBodyValue)
    );
    assert_eq!(
        ActiveQuest561::new(vec![ActiveQuest561Row { quest: 0, ..row }]),
        Err(WireError::InvalidBodyValue)
    );
    let mut unsorted = vec![2, 0, 0, 0];
    unsorted.extend(&body[4..]);
    unsorted.extend([1, 0, 0, 0, 0, 0]);
    assert_eq!(
        ActiveQuest561::decode(ACTIVE_QUEST561_KEY, &unsorted),
        Err(WireError::InvalidBodyValue)
    );
}
