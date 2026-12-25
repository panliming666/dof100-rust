use dof100_domain::{
    AccountId, CharacterId, ItemId,
    content_stage::{ContentStage, ProgressionPolicy},
    native_raid_entry_stage::RaidEntryStageError,
    native_stage_manifest::{StageContentKey, StageManifest, StageRule},
    raid_admission::{
        RaidAdmission, RaidAdmissionError, RaidBagRow, RaidCalendar, RaidKind, RaidMemberId,
        RaidMemberView, RaidMode, RaidQuota,
    },
};

type E = RaidEntryStageError;
const CASES: [(RaidKind, RaidMode, u32); 7] = [
    (RaidKind::Ozma, RaidMode::OzmaNormal, 100000592),
    (RaidKind::Ozma, RaidMode::OzmaGuide, 400001551),
    (RaidKind::Ozma, RaidMode::OzmaSquad, 400001556),
    (RaidKind::Sirocco, RaidMode::SiroccoNormal, 100000231),
    (RaidKind::Sirocco, RaidMode::SiroccoHard, 100000343),
    (RaidKind::Sirocco, RaidMode::SiroccoGuide, 100000387),
    (RaidKind::Sirocco, RaidMode::SiroccoSquad, 100000447),
];

fn ticket(mode: RaidMode) -> RaidBagRow {
    RaidBagRow {
        slot: 121,
        item: ItemId::new(mode.ticket()).unwrap(),
        quantity: 2,
        locked: false,
    }
}

fn member(bag: &[RaidBagRow], calendar: RaidCalendar) -> RaidMemberView<'_> {
    RaidMemberView {
        member: RaidMemberId {
            owner: AccountId::new(1).unwrap(),
            character: CharacterId::new(2).unwrap(),
        },
        level: 100,
        quota: RaidQuota::fresh(calendar),
        bag,
    }
}

#[test]
fn all_seven_original_modes_default100_return_identical_debit_candidates() {
    let calendar = RaidCalendar::from_unix_seconds(0);
    for (kind, mode, map) in CASES {
        let bag = [ticket(mode)];
        let member = member(&bag, calendar);
        let roster = [member];
        let admission = RaidAdmission::prepare(kind, &roster, calendar).unwrap();
        let original = admission.plan_first_entry(&roster, map, calendar).unwrap();
        assert_eq!(original.mode, mode);
        assert_eq!(original.dungeon, map);
        assert_eq!(
            admission
                .plan_first_entry_with_stage(
                    &roster,
                    map,
                    calendar,
                    ProgressionPolicy::default(),
                    &StageManifest::default(),
                )
                .unwrap(),
            original
        );
        // No payment is carried out. All actual input rows and counters stay put.
        assert_eq!(bag[0].quantity, 2);
        assert_eq!(member.quota.daily_entries, 0);
        assert_eq!(original.debits[0].next_quantity, 1);
    }
}

#[test]
fn lower_stages_never_enable_original_lv100_raid_even_with_explicit_map_rule() {
    let calendar = RaidCalendar::from_unix_seconds(0);
    for (kind, mode, map) in CASES {
        let bag = [ticket(mode)];
        let original_member = member(&bag, calendar);
        let roster = [original_member];
        let admission = RaidAdmission::prepare(kind, &roster, calendar).unwrap();
        // Synthetic operator rule only; this does not assert historical release.
        let configured = StageManifest::from_server_config(&[StageRule {
            key: StageContentKey::RaidFirstMap { mode, map },
            required_stage: ContentStage::Level86,
        }])
        .unwrap();
        let empty = StageManifest::default();
        for stage in [
            ContentStage::Level86,
            ContentStage::Level90,
            ContentStage::Level95,
        ] {
            let policy = ProgressionPolicy::new(stage);
            let lower = RaidMemberView {
                level: stage.max_level(),
                ..original_member
            };
            for manifest in [&empty, &configured] {
                assert_eq!(
                    admission.plan_first_entry_with_stage(
                        &[lower],
                        map,
                        calendar,
                        policy,
                        manifest,
                    ),
                    Err(E::Original(RaidAdmissionError::InvalidLevel))
                );
                assert_eq!(
                    admission
                        .plan_first_entry_with_stage(&roster, map, calendar, policy, manifest,),
                    Err(E::RosterBeyondStageCap)
                );
            }
        }
        assert_eq!(bag[0].quantity, 2);
        assert_eq!(original_member.quota.daily_entries, 0);
    }
}

#[test]
fn original_same_ticket_mode_map_quota_and_lock_errors_keep_precedence() {
    let calendar = RaidCalendar::from_unix_seconds(0);
    let bag = [ticket(RaidMode::SiroccoGuide)];
    let member = member(&bag, calendar);
    let roster = [member];
    let admission = RaidAdmission::prepare(RaidKind::Sirocco, &roster, calendar).unwrap();
    let manifest = StageManifest::from_server_config(&[StageRule {
        key: StageContentKey::RaidFirstMap {
            mode: RaidMode::SiroccoGuide,
            map: 100000387,
        },
        required_stage: ContentStage::Level86,
    }])
    .unwrap();
    for (map, mode) in [
        (100000387, RaidMode::SiroccoGuide),
        (100000447, RaidMode::SiroccoSquad),
    ] {
        let candidate = admission
            .plan_first_entry_with_stage(
                &roster,
                map,
                calendar,
                ProgressionPolicy::default(),
                &manifest,
            )
            .unwrap();
        assert_eq!(candidate.mode, mode);
        assert_eq!(candidate.debits[0].item.get(), 10316916);
    }
    let locked = [RaidBagRow {
        locked: true,
        ..bag[0]
    }];
    let locked_member = RaidMemberView {
        bag: &locked,
        ..member
    };
    let exhausted = RaidMemberView {
        quota: RaidQuota {
            daily_entries: 1,
            ..member.quota
        },
        ..member
    };
    for (player, map, error) in [
        (locked_member, 100000387, RaidAdmissionError::MissingTicket),
        (exhausted, 100000387, RaidAdmissionError::QuotaExhausted),
        (member, 100000388, RaidAdmissionError::UnsupportedMap),
    ] {
        assert_eq!(
            admission.plan_first_entry(&[player], map, calendar),
            Err(error)
        );
        for stage in [ContentStage::Level86, ContentStage::Level100] {
            assert_eq!(
                admission.plan_first_entry_with_stage(
                    &[player],
                    map,
                    calendar,
                    ProgressionPolicy::new(stage),
                    &manifest,
                ),
                Err(E::Original(error))
            );
        }
    }
    assert_eq!(bag[0].quantity, 2);
}
