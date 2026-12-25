//! Original NPC quest progress words, source-derived only.
//! No objective computation, dialogue, cost, hand-in, or send.
use dof100_wire::{
    ACTIVE_QUEST561_KEY, ActiveQuest561, ActiveQuest561Row, QUEST_TRIGGER33_REPLY_KEY,
    QuestTrigger33Reply,
};

#[test]
fn source_pending_meet_and_capped_missing_counts_roundtrip_existing_n561() {
    // C# NpcQuests.Remaining (dbb813e8) and catalog085ac505:
    // 3622 requires 500×3037; 3763 requires 200 of each3033..3036.
    // Prior to meeting, empty stock means 500|512 and min(800,511)|512.
    // These are source-derived raw values, not a capture or complete
    // actual simultaneous active list of these different original quests.
    let progress = ActiveQuest561::new(vec![
        ActiveQuest561Row {
            quest: 3763,
            progress: 1023,
        },
        ActiveQuest561Row {
            quest: 3622,
            progress: 1012,
        },
    ])
    .unwrap();
    let golden = [
        2, 0, 0, 0, 0x26, 0x0e, 0xf4, 0x03, 0, 0, 0xb3, 0x0e, 0xff, 0x03, 0, 0,
    ];
    assert_eq!(progress.encode(), golden);
    assert_eq!(
        ActiveQuest561::decode(ACTIVE_QUEST561_KEY, &golden).unwrap(),
        progress
    );
}

#[test]
fn original_meet_success_c33_can_still_have_missing_materials() {
    // GameServer.NpcQuests.HandleQuestNpcAsync first records the meeting,
    // then reports NpcQuests.Remaining in C33, and sends current N561
    // after FinishStoryEventAsync. Missing items can remain after success.
    // Do not put the pending meeting bit into the successful C33 for
    // this scope, or treat ACK as item/quest paid.
    for (quest_id, progress, fixture) in [
        (3622, 500, [1, 0x26, 0x0e, 0xf4, 1, 0, 0]),
        (3763, 511, [1, 0xb3, 0x0e, 0xff, 1, 0, 0]),
    ] {
        let reply = QuestTrigger33Reply::Progress { quest_id, progress };
        assert_eq!(reply.encode(), fixture);
        assert_eq!(
            QuestTrigger33Reply::decode(QUEST_TRIGGER33_REPLY_KEY, &fixture).unwrap(),
            reply
        );
    }
    let after_meet = ActiveQuest561::new(vec![
        ActiveQuest561Row {
            quest: 3622,
            progress: 500,
        },
        ActiveQuest561Row {
            quest: 3763,
            progress: 511,
        },
    ])
    .unwrap();
    let golden = [
        2, 0, 0, 0, 0x26, 0x0e, 0xf4, 1, 0, 0, 0xb3, 0x0e, 0xff, 1, 0, 0,
    ];
    assert_eq!(after_meet.encode(), golden);
    assert_eq!(
        ActiveQuest561::decode(ACTIVE_QUEST561_KEY, &golden).unwrap(),
        after_meet
    );
}

#[test]
fn full_materials_pending_meeting_remains_512_not_completed() {
    // At full stock but before dialogue, bit9 remains. Neither the raw
    // zero progress after both prerequisites nor a C33 ACK performs C34.
    // A ready row only belongs to N561 if still actually active; the
    // original story event may already remove 3763 after a successful save.
    for (quest, low) in [(3622, 0x26), (3763, 0xb3)] {
        let pending = ActiveQuest561::new(vec![ActiveQuest561Row {
            quest,
            progress: 512,
        }])
        .unwrap();
        let pending_golden = [1, 0, 0, 0, low, 0x0e, 0, 2, 0, 0];
        assert_eq!(pending.encode(), pending_golden);
        assert_eq!(
            ActiveQuest561::decode(ACTIVE_QUEST561_KEY, &pending_golden).unwrap(),
            pending
        );
        let ready = ActiveQuest561::new(vec![ActiveQuest561Row { quest, progress: 0 }]).unwrap();
        let ready_golden = [1, 0, 0, 0, low, 0x0e, 0, 0, 0, 0];
        assert_eq!(ready.encode(), ready_golden);
        assert_eq!(
            ActiveQuest561::decode(ACTIVE_QUEST561_KEY, &ready_golden).unwrap(),
            ready
        );
    }
}
