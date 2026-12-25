use dof100_wire::{
    AdventureProgress1337Scope, GoldWallet14, InventoryNotification, InventoryRow153,
    NATIVE_EXPERIENCE37_KEY, NATIVE_FREE_CARD71_REPLY_KEY, NATIVE_STORY_EXIT42_REPLY_KEY,
    NativeExperience37Shape, NativeFreeCard71ReplyShape, NativeSkillPanel19Row,
    NativeStoryExit42ReplyShape, NativeStoryResultScope46, NativeTutorialExit42Request,
    ObservedAdventureProgress1337, ObservedNativeExperience37, ObservedSoloStoryFreeCardExit,
    ObservedSoloStoryReturn42, OrdinarySkillPanel19Facts, PreparedAdventureProgress1337,
    PreparedOrdinarySkillPanel19, WireError,
};

// Actual original ordinary synthetic story frames, not inferred reward results.
// C# run51776314820/job160065171839, 158 PASS.
fn hex(s: &str) -> Vec<u8> {
    s.as_bytes()
        .chunks_exact(2)
        .map(|b| u8::from_str_radix(std::str::from_utf8(b).unwrap(), 16).unwrap())
        .collect()
}

#[test]
fn actual_c34_ordinary_rewards_and_gold_total() {
    let cases = [
        (
            10,
            101010438,
            45,
            concat!(
                "0001000a00064c050601000000002d0000000000000000000000000000000000000000000000000000000000000000000000",
                "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "000000000000",
            ),
        ),
        (
            11,
            400080187,
            40,
            concat!(
                "0001000b003bbdd8170100000000280000000000000000000000000000000000000000000000000000000000000000000000",
                "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "000000000000",
            ),
        ),
        (
            12,
            400130184,
            34,
            concat!(
                "0001000c008880d9170100000000220000000000000000000000000000000000000000000000000000000000000000000000",
                "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "000000000000",
            ),
        ),
        (
            13,
            400180184,
            32,
            concat!(
                "0001000d00d843da170100000000200000000000000000000000000000000000000000000000000000000000000000000000",
                "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "000000000000",
            ),
        ),
        (
            14,
            400230182,
            26,
            concat!(
                "0001000e002607db1701000000001a0000000000000000000000000000000000000000000000000000000000000000000000",
                "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "000000000000",
            ),
        ),
        (
            15,
            400280189,
            26,
            concat!(
                "0001000f007dcadb1701000000001a0000000000000000000000000000000000000000000000000000000000000000000000",
                "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "000000000000",
            ),
        ),
        (
            177,
            10165055,
            0,
            concat!(
                "000100b1003f1b9b000100000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "000000000000",
            ),
        ),
    ];
    for (slot, template, durability, capture) in cases {
        let mut attributes = [0; 143];
        attributes[1] = durability;
        let expected = InventoryNotification::BagDelta(InventoryRow153 {
            slot,
            template,
            quantity: 1,
            attributes,
        });
        let body = hex(capture);
        assert_eq!(expected.encode().unwrap(), body);
        assert_eq!(
            InventoryNotification::decode(expected.key(), &body).unwrap(),
            expected
        );
    }
    for (total, capture) in [
        (
            975,
            concat!(
                "000100000000000000cf03000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "000000000000",
            ),
        ),
        (
            1076,
            concat!(
                "0001000000000000003404000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "000000000000",
            ),
        ),
    ] {
        let body = hex(capture);
        assert_eq!(GoldWallet14::new(total).unwrap().encode().as_slice(), body);
        assert_eq!(GoldWallet14::decode(&body).unwrap().total_gold(), total);
    }
}

#[test]
fn actual_c34_n37_and_n19_display_rank_is_not_stored_rank() {
    for (xp, capture) in [
        (
            9640,
            "06a82500000000000000000000960096000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
        ),
        (
            10258,
            "06122800000000000000000000960096000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
        ),
    ] {
        let body = hex(capture);
        let actual = NativeExperience37Shape::decode(
            Some(ObservedNativeExperience37 {
                level: 6,
                stored_experience: xp,
                available_sp: 150,
            }),
            NATIVE_EXPERIENCE37_KEY,
            &body,
        )
        .unwrap();
        assert_eq!(actual.projected_experience(), xp);
        assert_eq!(actual.available_sp(), 150);
    }
    // Captured DisplaySkills slots; stored id174 remains rank1, display is6.
    let rows = [
        (0, 118, 1),
        (1, 119, 1),
        (2, 120, 1),
        (3, 121, 1),
        (4, 122, 1),
        (5, 123, 1),
        (6, 169, 1),
        (7, 46, 1),
        (8, 5, 1),
        (9, 8, 1),
        (10, 108, 1),
        (11, 190, 1),
        (102, 172, 1),
        (103, 173, 1),
        (104, 187, 1),
        (105, 196, 1),
        (106, 170, 1),
        (107, 33, 1),
        (108, 174, 6),
        (109, 197, 1),
        (110, 511, 1),
        (111, 501, 1),
    ]
    .map(|(slot, skill, rank)| NativeSkillPanel19Row { slot, skill, rank });
    let facts = OrdinarySkillPanel19Facts {
        available_sp: 150,
        available_tp: 0,
        display_rows: &rows,
        observed_custom_commands: Some(&[]),
    };
    let body = hex(concat!(
        "88010000081312c00108960110001a060800107618011a060801107718011a060802107818011a060803107918011a060804",
        "107a18011a060805107b18011a07080610a90118011a060807102e18011a060808100518011a060809100818011a06080a10",
        "6c18011a07080b10be0118011a07086610ac0118011a07086710ad0118011a07086810bb0118011a07086910c40118011a07",
        "086a10aa0118011a06086b102118011a07086c10ae0118061a07086d10c50118011a07086e10ff0318011a07086f10f50318",
        "0112c00108960110001a060800107618011a060801107718011a060802107818011a060803107918011a060804107a18011a",
        "060805107b18011a07080610a90118011a060807102e18011a060808100518011a060809100818011a06080a106c18011a07",
        "080b10be0118011a07086610ac0118011a07086710ad0118011a07086810bb0118011a07086910c40118011a07086a10aa01",
        "18011a06086b102118011a07086c10ae0118061a07086d10c50118011a07086e10ff0318011a07086f10f5031801",
    ));
    assert_eq!(body.len(), 396);
    assert_eq!(
        PreparedOrdinarySkillPanel19::new(Some(facts))
            .unwrap()
            .body(),
        body
    );
    let mut wrong = rows;
    wrong[18].rank = 1;
    assert_ne!(
        PreparedOrdinarySkillPanel19::new(Some(OrdinarySkillPanel19Facts {
            display_rows: &wrong,
            ..facts
        }))
        .unwrap()
        .body(),
        body
    );
    assert_eq!(
        PreparedOrdinarySkillPanel19::new(Some(OrdinarySkillPanel19Facts {
            observed_custom_commands: None,
            ..facts
        })),
        Err(WireError::InvalidBodyValue)
    );
}

#[test]
fn actual_free_card71_tile2_and_ordinary_return_shape() {
    let scope = NativeStoryResultScope46 {
        owner_id: 1,
        role_id: 1,
        active_quest: 3145,
        dungeon: 3,
        map: 76126,
    };
    let card = ObservedSoloStoryFreeCardExit {
        before: scope,
        after_card: scope,
        same_current_ordinary_solo_run: true,
        card_index: 2,
        member_slot: 0,
        settlement_published: true,
        free_claimed_before: false,
        free_claimed_after: true,
        observed_no_paid_card_owner: true,
    };
    let raw = hex("01ffff0000ffff000000ff0000ffff0000ffff0000ffff0000ffff0000ffff0000");
    let observed =
        NativeFreeCard71ReplyShape::decode(Some(card), NATIVE_FREE_CARD71_REPLY_KEY, &raw).unwrap();
    assert_eq!(observed.card_index(), 2);
    let returned = ObservedSoloStoryReturn42 {
        returned_owner_id: 1,
        returned_role_id: 1,
        same_run_exit_confirmed: true,
        returned_town_phase: true,
        pre_entry_position: (38, 2, 1677, 222, 5),
        returned_position: (38, 2, 1677, 222, 5),
    };
    let ack = hex("01");
    assert_eq!(
        NativeStoryExit42ReplyShape::decode(
            NativeTutorialExit42Request::decode(&[]).unwrap(),
            observed,
            Some(returned),
            NATIVE_STORY_EXIT42_REPLY_KEY,
            &ack,
        )
        .unwrap()
        .raw(),
        ack
    );
}

#[test]
fn actual_account_adventure1337_and_explicit_independent_variation() {
    let scope = AdventureProgress1337Scope {
        realm_id: 1,
        owner_id: 1,
        role_id: 1,
        account_revision: 7,
        role_revision: 9,
        selection_generation: 11,
    };
    let mut observed = ObservedAdventureProgress1337 {
        scope,
        level: 1,
        experience: 2892,
        next: 500_000_000,
        capsule: 0,
    };
    for (xp, capture) in [
        (
            2892,
            "01002800000001000000000000004c0b0000000000000065cd1d000000000000000000000000000000000000000000000000",
        ),
        (
            3077,
            "0100280000000100000000000000050c0000000000000065cd1d000000000000000000000000000000000000000000000000",
        ),
    ] {
        observed.experience = xp;
        let prepared = PreparedAdventureProgress1337::new(scope, Some(observed)).unwrap();
        assert_eq!(prepared.body().as_slice(), hex(capture));
    }
    // Explicitly synthetic values exercise field order independently.
    let other = AdventureProgress1337Scope {
        role_id: 258,
        ..scope
    };
    let varied = ObservedAdventureProgress1337 {
        scope: other,
        level: 2,
        experience: 0x0102_0304_0506_0708,
        next: 0x1112_1314_1516_1718,
        capsule: 0x2122_2324_2526_2728,
    };
    let body = PreparedAdventureProgress1337::new(other, Some(varied)).unwrap();
    assert_eq!(
        body.body().as_slice(),
        hex(
            "0201280000000200000000000000080706050403020118171615141312112827262524232221000000000000000000000000"
        )
    );
    assert_eq!(
        PreparedAdventureProgress1337::new(scope, None),
        Err(WireError::InvalidBodyValue)
    );
    assert_eq!(
        PreparedAdventureProgress1337::new(scope, Some(varied)),
        Err(WireError::InvalidBodyValue)
    );
    assert_eq!(
        PreparedAdventureProgress1337::new(
            scope,
            Some(ObservedAdventureProgress1337 {
                scope: AdventureProgress1337Scope {
                    account_revision: 8,
                    ..scope
                },
                ..observed
            })
        ),
        Err(WireError::InvalidBodyValue)
    );
}
