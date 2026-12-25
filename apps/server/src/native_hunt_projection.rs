//! Pure, offline typed wire projection from a complete trusted hunt snapshot.
//! It cannot project an uncommitted NativeHuntBatchPlan or decide C33 authority.
use dof100_domain::{
    native_hunt_batch::{HuntBatchError, HuntSnapshotVersion, TrustedHuntSnapshot},
    native_hunts::project_quest,
};
use dof100_wire::{ActiveQuest561, ActiveQuest561Row, QuestTrigger33Reply, WireError};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HuntProjectionError {
    Batch(HuntBatchError),
    Wire(WireError),
}

impl From<HuntBatchError> for HuntProjectionError {
    fn from(error: HuntBatchError) -> Self {
        Self::Batch(error)
    }
}

impl From<WireError> for HuntProjectionError {
    fn from(error: WireError) -> Self {
        Self::Wire(error)
    }
}

/// Complete native N561 body, never a partial list or an actual send.
pub fn project_hunt_n561(
    snapshot: &TrustedHuntSnapshot,
    expected: HuntSnapshotVersion,
) -> Result<ActiveQuest561, HuntProjectionError> {
    snapshot.check_version(expected)?;
    let rows = snapshot
        .rows()
        .iter()
        .map(|row| {
            let projection = project_quest(row.quest, &row.counts).map_err(HuntBatchError::from)?;
            Ok(ActiveQuest561Row {
                quest: row.quest,
                progress: projection.packed_remaining,
            })
        })
        .collect::<Result<Vec<_>, HuntBatchError>>()?;
    Ok(ActiveQuest561::new(rows)?)
}

/// Only the progress fields for an already-authorized ordinary C33 query.
/// No request decoding, acceptance, completion, reward or success decision
/// for an absent quest. The real handler still has to establish authority.
pub fn project_hunt_c33(
    snapshot: &TrustedHuntSnapshot,
    expected: HuntSnapshotVersion,
    quest: u16,
) -> Result<Option<QuestTrigger33Reply>, HuntProjectionError> {
    snapshot.check_version(expected)?;
    let Some(row) = snapshot.rows().iter().find(|row| row.quest == quest) else {
        return Ok(None);
    };
    let progress = project_quest(row.quest, &row.counts)
        .map_err(HuntBatchError::from)?
        .packed_remaining;
    Ok(Some(QuestTrigger33Reply::Progress {
        quest_id: quest,
        progress,
    }))
}
