use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey, native_posttutorial_rewards::TownRewardScope,
};
use dof100_server::{
    native_completed_quest342::EffectiveCompletionSnapshot,
    native_early_completed_snapshot_parts::{
        ObservedEarlyCompletedQuestState, PreparedEarlyCompletedQuestSnapshot,
    },
};
use dof100_wire::{
    AdventureProgress1337Scope, GOLD_WALLET14_KEY, GoldWallet14, InventoryNotification,
    InventoryRow153, MessageKey, NATIVE_ADVENTURE_PROGRESS1337_KEY, NATIVE_EXPERIENCE37_KEY,
    NATIVE_SKILL_PANEL19_KEY, NativeSkillPanel19Row, ObservedAdventureProgress1337,
    ObservedNativeExperience37, ObservedOrdinaryQuestFinish34, OrdinarySkillPanel19Facts,
    PreparedAdventureProgress1337, PreparedNativeExperience37, PreparedOrdinaryQuestFinish34Body,
    PreparedOrdinarySkillPanel19, QUEST_FINISH34_REPLY_KEY, QuestFinish34Request,
};
use std::num::NonZeroU64;

// Actual original ordinary C34 results from the SAME C# oracle run:
// 51776314820/job160065171839, 158 PASS. The fixture combines per-frame
// measured values with existing independent prepared-data encoders.
// These are test comparison tuples, never a production response aggregate.
type ComparisonPart = (MessageKey, bool, Vec<u8>);

fn hex(s: &str) -> Vec<u8> {
    s.as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn data(key: MessageKey, body: &[u8]) -> ComparisonPart {
    (key, false, body.to_vec())
}

fn scope() -> TownRewardScope {
    // Descriptive synthetic scope labels, not actual persistence identifiers.
    TownRewardScope {
        realm: NativeRealmKey::new(NonZeroU64::MIN),
        owner: AccountId::new(1).unwrap(),
        character: CharacterId::new(1).unwrap(),
        role_revision: 9,
        selection_generation: NonZeroU64::MIN,
    }
}

fn exp_data(xp: u64) -> ComparisonPart {
    let exp = PreparedNativeExperience37::new(Some(ObservedNativeExperience37 {
        level: 6,
        stored_experience: xp,
        available_sp: 150,
    }))
    .unwrap();
    data(NATIVE_EXPERIENCE37_KEY, exp.body())
}

fn quest_ack(id: u16, xp: u32) -> ComparisonPart {
    // Source-derived request layout, not a captured original request.
    let [lo, hi] = id.to_le_bytes();
    let req = [0, 0, lo, hi];
    let ack = PreparedOrdinaryQuestFinish34Body::new(
        QuestFinish34Request::decode(&req).unwrap(),
        Some(ObservedOrdinaryQuestFinish34 {
            quest_id: id,
            effective_choice: u16::MAX,
            receipt_experience: xp,
            committed: true,
            expert_start_branch: false,
            pet_evolution_branch: false,
            grow_type_changed: false,
        }),
    )
    .unwrap();
    data(QUEST_FINISH34_REPLY_KEY, ack.body())
}

fn append_quest_snapshot(parts: &mut Vec<ComparisonPart>, completed: &[u32], available: &[u32]) {
    let scope = scope();
    let snapshot = PreparedEarlyCompletedQuestSnapshot::new(
        scope,
        ObservedEarlyCompletedQuestState {
            scope,
            current_player: true,
            tutorial_finished: true,
            level: 6,
            job: 9,
            growth: 0,
            complete_accepted_observation: true,
            raw_accepted: &[],
            effective_accepted: &[],
            raw_completed: completed,
            complete_original_availability: true,
            available_ids: Some(available),
        },
        EffectiveCompletionSnapshot {
            scope,
            complete: true,
            current_player: true,
            effective_completed: completed,
            faction_answers: &[],
        },
    )
    .unwrap();
    parts.extend(
        snapshot
            .ordered_parts()
            .map(|(key, compressed, body)| (key, compressed, body.to_vec())),
    );
}

fn adventure_data(team_xp: u64) -> ComparisonPart {
    let scope = AdventureProgress1337Scope {
        realm_id: 1,
        owner_id: 1,
        role_id: 1,
        account_revision: 7,
        role_revision: 9,
        selection_generation: 1,
    };
    let progress = PreparedAdventureProgress1337::new(
        scope,
        Some(ObservedAdventureProgress1337 {
            scope,
            level: 1,
            experience: team_xp,
            next: 500_000_000,
            capsule: 0,
        }),
    )
    .unwrap();
    data(NATIVE_ADVENTURE_PROGRESS1337_KEY, progress.body())
}

fn actual_skill_panel_data() -> ComparisonPart {
    // Actual DisplaySkills: id174 slot108 display rank6, saved rank1.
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
    let panel = PreparedOrdinarySkillPanel19::new(Some(OrdinarySkillPanel19Facts {
        available_sp: 150,
        available_tp: 0,
        display_rows: &rows,
        observed_custom_commands: Some(&[]),
    }))
    .unwrap();
    data(NATIVE_SKILL_PANEL19_KEY, panel.body())
}

#[test]
fn same_actual_3145_handin_fourteen_parts_match_bytes_order_compression() {
    // Current observed final item rows, not a newly granted reward table.
    let mut prepared = Vec::new();
    for (slot, template, durability) in [
        (10, 101010438, 45),
        (11, 400080187, 40),
        (12, 400130184, 34),
        (13, 400180184, 32),
        (14, 400230182, 26),
        (15, 400280189, 26),
        (177, 10165055, 0),
    ] {
        let mut attributes = [0; 143];
        attributes[1] = durability;
        let delta = InventoryNotification::BagDelta(InventoryRow153 {
            slot,
            template,
            quantity: 1,
            attributes,
        });
        prepared.push(data(delta.key(), &delta.encode().unwrap()));
    }
    prepared.push(exp_data(9640));
    prepared.push(actual_skill_panel_data());
    prepared.push(quest_ack(3145, 1668));
    append_quest_snapshot(&mut prepared, &[3145], &[4873]);
    prepared.push(adventure_data(2892));
    let actual = [
        (
            MessageKey {
                class: 0,
                opcode: 14,
            },
            false,
            hex(
                "0001000a00064c050601000000002d000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
            ),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 14,
            },
            false,
            hex(
                "0001000b003bbdd817010000000028000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
            ),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 14,
            },
            false,
            hex(
                "0001000c008880d917010000000022000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
            ),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 14,
            },
            false,
            hex(
                "0001000d00d843da17010000000020000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
            ),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 14,
            },
            false,
            hex(
                "0001000e002607db1701000000001a000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
            ),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 14,
            },
            false,
            hex(
                "0001000f007dcadb1701000000001a000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
            ),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 14,
            },
            false,
            hex(
                "000100b1003f1b9b00010000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
            ),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 37,
            },
            false,
            hex(
                "06a82500000000000000000000960096000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
            ),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 19,
            },
            false,
            hex(
                "88010000081312c00108960110001a060800107618011a060801107718011a060802107818011a060803107918011a060804107a18011a060805107b18011a07080610a90118011a060807102e18011a060808100518011a060809100818011a06080a106c18011a07080b10be0118011a07086610ac0118011a07086710ad0118011a07086810bb0118011a07086910c40118011a07086a10aa0118011a06086b102118011a07086c10ae0118061a07086d10c50118011a07086e10ff0318011a07086f10f503180112c00108960110001a060800107618011a060801107718011a060802107818011a060803107918011a060804107a18011a060805107b18011a07080610a90118011a060807102e18011a060808100518011a060809100818011a06080a106c18011a07080b10be0118011a07086610ac0118011a07086710ad0118011a07086810bb0118011a07086910c40118011a07086a10aa0118011a06086b102118011a07086c10ae0118061a07086d10c50118011a07086e10ff0318011a07086f10f5031801",
            ),
        ),
        (
            MessageKey {
                class: 1,
                opcode: 34,
            },
            false,
            hex("01490c0084060000000000"),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 561,
            },
            false,
            hex("00000000"),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 342,
            },
            true,
            hex(
                "789cedd0310100000803a0d9c872f6b7808f3f44a0270000007f250d00000000000000000000000000000000000000000000000000c869016c9e00a7",
            ),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 21,
            },
            false,
            hex("09000000081510061806208926"),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 1337,
            },
            false,
            hex(
                "01002800000001000000000000004c0b0000000000000065cd1d000000000000000000000000000000000000000000000000",
            ),
        ),
    ];
    assert_eq!(prepared, actual);
}

#[test]
fn same_actual_4873_handin_seven_parts_match_bytes_order_compression() {
    // Absolute current gold total 1076, not +101 quest delta or frozen card.
    let gold = GoldWallet14::new(1076).unwrap();
    let mut prepared = vec![
        data(GOLD_WALLET14_KEY, &gold.encode()),
        exp_data(10258),
        quest_ack(4873, 618),
    ];
    // No level increase in this actual outcome; N19 is absent.
    append_quest_snapshot(&mut prepared, &[3145, 4873], &[3146]);
    prepared.push(adventure_data(3077));
    let actual = [
        (
            MessageKey {
                class: 0,
                opcode: 14,
            },
            false,
            hex(
                "000100000000000000340400000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
            ),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 37,
            },
            false,
            hex(
                "06122800000000000000000000960096000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
            ),
        ),
        (
            MessageKey {
                class: 1,
                opcode: 34,
            },
            false,
            hex("010913006a020000000000"),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 561,
            },
            false,
            hex("00000000"),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 342,
            },
            true,
            hex(
                "789cedd5310d000008c030708439fca3818784a495b067d5010000b097a201f0907f010000000000000000000000000000000000000000000000c48501cec500a8",
            ),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 21,
            },
            false,
            hex("0900000008151006180620ca18"),
        ),
        (
            MessageKey {
                class: 0,
                opcode: 1337,
            },
            false,
            hex(
                "0100280000000100000000000000050c0000000000000065cd1d000000000000000000000000000000000000000000000000",
            ),
        ),
    ];
    assert_eq!(prepared, actual);
}
