use dof100_wire::{
    NATIVE_AVAILABLE_QUEST21_KEY, NATIVE_SELECT_COMPLETE124_KEY, NATIVE_STORY_DIGEST1370_KEY,
    OrdinaryEntryQuestFacts, PreparedOrdinaryEntryQuestView, WireError,
};

fn observed() -> OrdinaryEntryQuestFacts<'static> {
    OrdinaryEntryQuestFacts {
        role_id: 1,
        current_level: 1,
        available_quest_ids: Some(&[3145]),
    }
}

#[test]
fn exact_actual_csharp_two_entry_quest_views() {
    // Real isolated synthetic MySQL run51716557836/job159872911173,
    // both CRC/ISIZE-verified gzip entry traces. Zero-based frame indices
    // 28 N1370, 29 N21, 30 N124; available ID3145 from actual varint c9 18.
    let job9 = PreparedOrdinaryEntryQuestView::new(Some(observed())).unwrap();
    assert_eq!(job9.story_digest1370(), &[1, 0, 0, 0]);
    assert_eq!(
        job9.available_quest21(),
        &[9, 0, 0, 0, 8, 21, 16, 1, 24, 1, 32, 201, 24]
    );
    assert_eq!(job9.select_complete124(), &[1, 0, 0, 0]);
    let job10 = PreparedOrdinaryEntryQuestView::new(Some(OrdinaryEntryQuestFacts {
        role_id: 2,
        ..observed()
    }))
    .unwrap();
    assert_eq!(job10.story_digest1370(), &[1, 0, 0, 0]);
    assert_eq!(
        job10.available_quest21(),
        &[9, 0, 0, 0, 8, 21, 16, 1, 24, 1, 32, 201, 24]
    );
    assert_eq!(job10.select_complete124(), &[2, 0, 0, 0]);
    assert_eq!(NATIVE_STORY_DIGEST1370_KEY.class, 0);
    assert_eq!(NATIVE_STORY_DIGEST1370_KEY.opcode, 1370);
    assert_eq!(NATIVE_AVAILABLE_QUEST21_KEY.class, 0);
    assert_eq!(NATIVE_AVAILABLE_QUEST21_KEY.opcode, 21);
    assert_eq!(NATIVE_SELECT_COMPLETE124_KEY.class, 0);
    assert_eq!(NATIVE_SELECT_COMPLETE124_KEY.opcode, 124);
}

#[test]
fn explicit_empty_and_unsigned_varint_boundary_preserve_current_level() {
    // Synthetic framing boundaries only, not a claim that these particular
    // IDs or levels are eligible in the actual quest catalogue.
    let f = OrdinaryEntryQuestFacts {
        role_id: u64::from(u16::MAX),
        current_level: 100,
        available_quest_ids: Some(&[1, 128, u32::MAX]),
    };
    let view = PreparedOrdinaryEntryQuestView::new(Some(f)).unwrap();
    assert_eq!(view.story_digest1370(), &[100, 0, 0, 0]);
    assert_eq!(view.select_complete124(), &[255, 255, 0, 0]);
    assert_eq!(
        view.available_quest21(),
        &[
            17, 0, 0, 0, 8, 21, 16, 100, 24, 100, 32, 1, 32, 128, 1, 32, 255, 255, 255, 255, 15
        ]
    );
    let empty = PreparedOrdinaryEntryQuestView::new(Some(OrdinaryEntryQuestFacts {
        available_quest_ids: Some(&[]),
        ..f
    }))
    .unwrap();
    assert_eq!(
        empty.available_quest21(),
        &[6, 0, 0, 0, 8, 21, 16, 100, 24, 100]
    );
    assert_eq!(empty.story_digest1370(), view.story_digest1370());
    assert_eq!(empty.select_complete124(), view.select_complete124());
}

#[test]
fn missing_or_invalid_current_facts_reject_without_fabricating_quest_list() {
    let f = observed();
    assert_eq!(
        PreparedOrdinaryEntryQuestView::new(None),
        Err(WireError::InvalidBodyValue)
    );
    for bad in [
        OrdinaryEntryQuestFacts {
            available_quest_ids: None,
            ..f
        },
        OrdinaryEntryQuestFacts {
            available_quest_ids: Some(&[0]),
            ..f
        },
        OrdinaryEntryQuestFacts {
            available_quest_ids: Some(&[3145, 3145]),
            ..f
        },
        OrdinaryEntryQuestFacts {
            available_quest_ids: Some(&[2, 1]),
            ..f
        },
        OrdinaryEntryQuestFacts { role_id: 0, ..f },
        OrdinaryEntryQuestFacts {
            role_id: 65536,
            ..f
        },
        OrdinaryEntryQuestFacts {
            current_level: 0,
            ..f
        },
        OrdinaryEntryQuestFacts {
            current_level: 101,
            ..f
        },
    ] {
        assert_eq!(
            PreparedOrdinaryEntryQuestView::new(Some(bad)),
            Err(WireError::InvalidBodyValue)
        );
    }
    let over = (1..=180_000u32).collect::<Vec<_>>();
    assert_eq!(
        PreparedOrdinaryEntryQuestView::new(Some(OrdinaryEntryQuestFacts {
            available_quest_ids: Some(&over),
            ..f
        })),
        Err(WireError::InvalidBodyLength)
    );
}
