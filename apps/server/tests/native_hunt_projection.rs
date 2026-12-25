use dof100_domain::{
    AccountId, CharacterId,
    native_hunt_batch::{
        HuntBatchError, HuntSnapshotRow, HuntSnapshotVersion, TrustedHuntSnapshot,
    },
    native_hunts::HuntEligibility,
};
use dof100_server::native_hunt_projection::{
    HuntProjectionError, project_hunt_c33, project_hunt_n561,
};
use dof100_wire::{
    ACTIVE_QUEST561_KEY, ActiveQuest561, QUEST_TRIGGER33_REPLY_KEY, QuestTrigger33Reply,
};

fn version(revision: u64) -> HuntSnapshotVersion {
    HuntSnapshotVersion {
        owner: AccountId::new(1).unwrap(),
        character: CharacterId::new(2).unwrap(),
        revision,
    }
}

fn row(quest: u16, counts: &[i32]) -> HuntSnapshotRow {
    HuntSnapshotRow {
        quest,
        counts: counts.to_vec(),
        eligibility: HuntEligibility {
            accepted: true,
            completed: false,
            step_eligible: true,
            character_eligible: true,
        },
    }
}

fn snapshot(rows: Vec<HuntSnapshotRow>) -> TrustedHuntSnapshot {
    let ids: Vec<_> = rows.iter().map(|entry| entry.quest).collect();
    TrustedHuntSnapshot::new(version(7), true, &ids, &ids, rows).unwrap()
}

fn check(quest: u16, counts: &[i32], golden: [u8; 6]) {
    let snapshot = snapshot(vec![row(quest, counts)]);
    let mut n561 = vec![1, 0, 0, 0];
    n561.extend(golden);
    let packet = project_hunt_n561(&snapshot, version(7)).unwrap();
    assert_eq!(packet.encode(), n561);
    assert_eq!(
        ActiveQuest561::decode(ACTIVE_QUEST561_KEY, &n561).unwrap(),
        packet
    );
    let mut c33 = vec![1];
    c33.extend(golden);
    let reply = project_hunt_c33(&snapshot, version(7), quest)
        .unwrap()
        .unwrap();
    assert_eq!(reply.encode(), c33);
    assert_eq!(
        QuestTrigger33Reply::decode(QUEST_TRIGGER33_REPLY_KEY, &c33).unwrap(),
        reply
    );
}

#[test]
fn native_3520_csharp_mysql_oracle_golden_progress_bodies() {
    check(3520, &[0, 0], [0xc0, 0x0d, 0x19, 0x02, 0, 0]);
    check(3520, &[1, 0], [0xc0, 0x0d, 0x18, 0x02, 0, 0]);
    check(3520, &[1, 1], [0xc0, 0x0d, 0x18, 0, 0, 0]);
    check(3520, &[25, 1], [0xc0, 0x0d, 0, 0, 0, 0]);
}

#[test]
fn native_674_csharp_mysql_oracle_golden_progress_bodies() {
    check(674, &[0, 0, 0], [0xa2, 0x02, 0x01, 0x02, 0x04, 0]);
    check(674, &[0, 1, 0], [0xa2, 0x02, 0x01, 0, 0x04, 0]);
    check(674, &[1, 1, 0], [0xa2, 0x02, 0, 0, 0x04, 0]);
    check(674, &[1, 1, 1], [0xa2, 0x02, 0, 0, 0, 0]);
}

#[test]
fn complete_sorted_ordinary_hunt_list_and_absent_query() {
    let snapshot = snapshot(vec![row(3520, &[1, 0]), row(674, &[0, 1, 0])]);
    let encoded = project_hunt_n561(&snapshot, version(7)).unwrap().encode();
    assert_eq!(
        encoded,
        vec![
            2, 0, 0, 0, 0xa2, 0x02, 1, 0, 4, 0, 0xc0, 0x0d, 0x18, 2, 0, 0
        ]
    );
    assert_eq!(project_hunt_c33(&snapshot, version(7), 675), Ok(None));
}

#[test]
fn stale_version_cannot_project_any_packet() {
    let snapshot = snapshot(vec![row(3520, &[1, 0])]);
    let error = HuntProjectionError::Batch(HuntBatchError::StaleVersion);
    assert_eq!(project_hunt_n561(&snapshot, version(8)), Err(error.clone()));
    assert_eq!(project_hunt_c33(&snapshot, version(8), 3520), Err(error));
}

#[test]
fn complete_empty_list_has_no_successful_query() {
    let snapshot = snapshot(vec![]);
    assert_eq!(
        project_hunt_n561(&snapshot, version(7)).unwrap().encode(),
        vec![0, 0, 0, 0]
    );
    assert_eq!(project_hunt_c33(&snapshot, version(7), 3520), Ok(None));
}
