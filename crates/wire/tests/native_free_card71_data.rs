use dof100_wire::{
    NATIVE_FREE_CARD71_REPLY_KEY, NativeFreeCard71ReplyShape, NativeFreeCard71RunScope,
    NativeStoryResultScope46, ObservedCommittedFreeCard71Data, ObservedSoloStoryFreeCardExit,
    PreparedNativeFreeCard71, WireError,
};

fn observed(tile: u8) -> ObservedCommittedFreeCard71Data {
    let role = NativeStoryResultScope46 {
        owner_id: 1,
        role_id: 1,
        active_quest: 3145,
        dungeon: 3,
        map: 76126,
    };
    ObservedCommittedFreeCard71Data {
        // Synthetic descriptive receipt identity; captured tile and payload
        // below are actual, not a reconstructed run or a live commit.
        run: NativeFreeCard71RunScope {
            role,
            entry_utc_ticks: 123_456_789,
        },
        exit: ObservedSoloStoryFreeCardExit {
            before: role,
            after_card: role,
            same_current_ordinary_solo_run: true,
            card_index: tile,
            member_slot: 0,
            settlement_published: true,
            free_claimed_before: false,
            free_claimed_after: true,
            observed_no_paid_card_owner: true,
        },
        confirmed_bag_commit: true,
        first_viewer_publication: true,
    }
}

fn hex(s: &str) -> Vec<u8> {
    s.as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

#[test]
fn actual_c42_free_card71_tile2_exact_raw_and_old_decoder_roundtrip() {
    // Original actual run51776314820/job160065171839, 158 PASS.
    let facts = observed(2);
    let prepared = PreparedNativeFreeCard71::new(facts.run, Some(facts)).unwrap();
    assert_eq!(
        prepared.body().as_slice(),
        hex("01ffff0000ffff000000ff0000ffff0000ffff0000ffff0000ffff0000ffff0000")
    );
    let decoded = NativeFreeCard71ReplyShape::decode(
        Some(facts.exit),
        NATIVE_FREE_CARD71_REPLY_KEY,
        prepared.body(),
    )
    .unwrap();
    assert_eq!(decoded.card_index(), 2);
}

#[test]
fn synthetic_other_free_tiles_preserve_all_unrevealed_rows() {
    for (tile, capture) in [
        (
            0,
            "0100ff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000",
        ),
        (
            1,
            "01ffff000000ff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000",
        ),
        (
            3,
            "01ffff0000ffff0000ffff000000ff0000ffff0000ffff0000ffff0000ffff0000",
        ),
    ] {
        let facts = observed(tile);
        let prepared = PreparedNativeFreeCard71::new(facts.run, Some(facts)).unwrap();
        assert_eq!(prepared.body().as_slice(), hex(capture));
        assert_eq!(
            NativeFreeCard71ReplyShape::decode(
                Some(facts.exit),
                NATIVE_FREE_CARD71_REPLY_KEY,
                prepared.body(),
            )
            .unwrap()
            .card_index(),
            tile
        );
    }
}

#[test]
fn wrong_scope_unknown_commit_duplicate_and_paid_rejected() {
    let good = observed(2);
    let invalid = [
        None,
        Some(ObservedCommittedFreeCard71Data {
            confirmed_bag_commit: false,
            ..good
        }),
        Some(ObservedCommittedFreeCard71Data {
            first_viewer_publication: false,
            ..good
        }),
        Some(ObservedCommittedFreeCard71Data {
            run: NativeFreeCard71RunScope {
                entry_utc_ticks: good.run.entry_utc_ticks + 1,
                ..good.run
            },
            ..good
        }),
        Some(ObservedCommittedFreeCard71Data {
            exit: ObservedSoloStoryFreeCardExit {
                observed_no_paid_card_owner: false,
                ..good.exit
            },
            ..good
        }),
        Some(ObservedCommittedFreeCard71Data {
            exit: ObservedSoloStoryFreeCardExit {
                free_claimed_before: true,
                ..good.exit
            },
            ..good
        }),
        Some(ObservedCommittedFreeCard71Data {
            exit: ObservedSoloStoryFreeCardExit {
                free_claimed_after: false,
                ..good.exit
            },
            ..good
        }),
        Some(ObservedCommittedFreeCard71Data {
            exit: ObservedSoloStoryFreeCardExit {
                member_slot: 1,
                ..good.exit
            },
            ..good
        }),
        Some(ObservedCommittedFreeCard71Data {
            exit: ObservedSoloStoryFreeCardExit {
                after_card: NativeStoryResultScope46 {
                    role_id: 2,
                    ..good.run.role
                },
                ..good.exit
            },
            ..good
        }),
        Some(observed(4)),
    ];
    for facts in invalid {
        assert_eq!(
            PreparedNativeFreeCard71::new(good.run, facts),
            Err(WireError::InvalidBodyValue)
        );
    }
    for ticks in [0, u64::MAX] {
        let run = NativeFreeCard71RunScope {
            entry_utc_ticks: ticks,
            ..good.run
        };
        assert_eq!(
            PreparedNativeFreeCard71::new(
                run,
                Some(ObservedCommittedFreeCard71Data { run, ..good }),
            ),
            Err(WireError::InvalidBodyValue)
        );
    }
}
