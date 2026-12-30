//! A096 pure #603 original actual same-live manual recall model.
//! Source fd72 actual f190b9a6/run52700949877/job163099948325.
//! Exact first live dispatch Version2 -> same-route repeat Version3 ->
//! explicit recall Version4 -> duplicate refusal/fresh retained.
//! No writer, current-owner witness, route admission, battle, experience,
//! visitor, asset, reward. Additionally the actual #681 repeated active
//! V3 fresh projected read + next ordinary entry V4 source scope. The exact
//! archive shape alone must never authorize a live action or selection.
use super::*;

const ASSIGN: [i32; 4] = [601, 13, 10000, 100];
const RECALL: [i32; 4] = [601, 13, 10000, 0];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SameLiveStage {
    Active2,
    Repeated3,
    Returned4,
}

fn request_is(body: &[u8], fields: [i32; 4]) -> bool {
    body.len() == 16
        && body
            .chunks_exact(4)
            .zip(fields)
            .all(|(got, n)| got == n.to_le_bytes())
}

fn expected_book(day: i32, role: u16, stage: SameLiveStage) -> Result<Value, StoreError> {
    if day <= 0 || role == 0 {
        return Err(invalid());
    }
    let mut book = canonical_book(day, 1)?;
    let (version, route, owner, trip) = match stage {
        SameLiveStage::Active2 => (2, 100, role, 1),
        SameLiveStage::Repeated3 => (3, 100, role, 1),
        SameLiveStage::Returned4 => (4, 0, 0, 0),
    };
    book["Town601"]["Version"] = json!(version);
    book["Town601"]["NextTrip"] = json!(1);
    book["Town601"]["Roster"]["10000"] = json!({
        "Level":1,"Xp":0,"Energy":156,"Life":1000,"Route":route,
        "Owner":owner,"Trip":trip,"SurvivorsAfterLoss":0,"RestUntil":0,
        "Points":[0,0,0,0],"Gear":[0,0,0,0],
        "MaxLife":1000,"Ready":true,"RestRoom":0
    });
    book["Pixel"]["Revision"] = json!(2);
    book["Pixel"]["Today"]["1"] = json!(1);
    Ok(book)
}

pub(crate) fn exact_document(
    owner: &str,
    day: i32,
    role: u16,
    stage: SameLiveStage,
) -> Result<Value, StoreError> {
    with_book(
        mailbox::default_document(),
        owner,
        expected_book(day, role, stage)?,
    )
}

/// Only read-only support clone for actual ordinary current C4; no
/// ownership or action permission follows from a raw returned image.
pub(crate) fn exact_trip_archive(raw: &Value, day: i32, role: u16) -> bool {
    [SameLiveStage::Repeated3, SameLiveStage::Returned4]
        .into_iter()
        .any(|stage| expected_book(day, role, stage).is_ok_and(|expected| expected == *raw))
}

fn expected_panel(day: i32, stage: SameLiveStage) -> Result<Vec<u8>, StoreError> {
    let mut body = panel(&canonical_book(day, 1)?)?;
    if stage != SameLiveStage::Returned4 {
        put(&mut body, 0xe24 + 28, 100);
    }
    put(&mut body, 0x343c + 8, 1);
    Ok(body)
}

pub(crate) fn check_stage(
    actual: &JourneyDocument,
    owner: &str,
    day: i32,
    role: u16,
) -> Result<Option<SameLiveStage>, StoreError> {
    if actual.revision <= 0 || owner.is_empty() || day <= 0 || role == 0 {
        return Ok(None);
    }
    for stage in [
        SameLiveStage::Active2,
        SameLiveStage::Repeated3,
        SameLiveStage::Returned4,
    ] {
        if actual.document.as_ref() == Some(&exact_document(owner, day, role, stage)?) {
            return Ok(Some(stage));
        }
    }
    Ok(None)
}

/// Pure prediction only; future callers must separately establish a
/// genuine current live receipt and the trusted actual prior dispatch.
/// Returned4 has Owner0 in the source, so its raw shape cannot prove the
/// original selected role or create even duplicate-refusal authority.
pub(crate) struct ExpectedSameLiveAction {
    pub(crate) next_document: Option<(i64, Value)>,
    pub(crate) panel: Option<Vec<u8>>,
    pub(crate) ack: Vec<u8>,
}

pub(crate) fn expected_same_live_action(
    actual: &JourneyDocument,
    owner: &str,
    day: i32,
    role: u16,
    request: &[u8],
) -> Result<Option<ExpectedSameLiveAction>, StoreError> {
    let Some(stage) = check_stage(actual, owner, day, role)? else {
        return Ok(None);
    };
    let next = match stage {
        SameLiveStage::Active2 if request_is(request, ASSIGN) => Some(SameLiveStage::Repeated3),
        SameLiveStage::Repeated3 if request_is(request, RECALL) => Some(SameLiveStage::Returned4),
        SameLiveStage::Returned4 if request_is(request, RECALL) => None,
        _ => return Ok(None),
    };
    if let Some(next) = next {
        let Some(revision) = actual.revision.checked_add(1) else {
            return Ok(None);
        };
        let mut ack = vec![0; 45];
        ack[0] = 1;
        ack[1..17].copy_from_slice(request);
        Ok(Some(ExpectedSameLiveAction {
            next_document: Some((revision, exact_document(owner, day, role, next)?)),
            panel: Some(expected_panel(day, next)?),
            ack,
        }))
    } else {
        let mut ack = vec![0; 47];
        ack[1..3].copy_from_slice(&19u16.to_le_bytes());
        ack[3..19].copy_from_slice(request);
        Ok(Some(ExpectedSameLiveAction {
            next_document: None,
            panel: None,
            ack,
        }))
    }
}

/// Read-only body prediction of source actual #603 completed return.
/// It is not a C4 support check or authority to modify a returned archive;
/// caller must independently prove current authenticated own role.
pub(crate) fn completed_return_body(
    actual: &JourneyDocument,
    owner: &str,
    day: i32,
    role: u16,
) -> Result<Option<Vec<u8>>, StoreError> {
    if check_stage(actual, owner, day, role)? == Some(SameLiveStage::Returned4) {
        return expected_panel(day, SameLiveStage::Returned4).map(Some);
    }
    Ok(None)
}

/// Exact actual #681 prior repeated active V3, fresh projected return
/// does not change the durable source book. Returned4 retained is a
/// separate exact read-only outcome and cannot authorize another entry.
pub(crate) fn interrupted_fresh_body(
    actual: &JourneyDocument,
    owner: &str,
    day: i32,
    role: u16,
) -> Result<Option<Vec<u8>>, StoreError> {
    match check_stage(actual, owner, day, role)? {
        Some(SameLiveStage::Repeated3) => expected_panel(day, SameLiveStage::Returned4).map(Some),
        Some(SameLiveStage::Returned4) => completed_return_body(actual, owner, day, role),
        _ => Ok(None),
    }
}

/// Fresh actual #681 projected-return denial and next original fixed
/// ordinary entry prediction. Requires a separate real first C1/C4
/// projected publication and actual C1715 proof in any future caller.
/// No write/permission follows from this pure result.
pub(crate) fn expected_interrupted_action(
    actual: &JourneyDocument,
    owner: &str,
    day: i32,
    role: u16,
    request: &[u8],
) -> Result<Option<ExpectedSameLiveAction>, StoreError> {
    if check_stage(actual, owner, day, role)? != Some(SameLiveStage::Repeated3) {
        return Ok(None);
    }
    if request_is(request, RECALL) {
        let mut ack = vec![0; 47];
        ack[1..3].copy_from_slice(&19u16.to_le_bytes());
        ack[3..19].copy_from_slice(request);
        return Ok(Some(ExpectedSameLiveAction {
            next_document: None,
            panel: None,
            ack,
        }));
    }
    if !super::exact_entry_request(request) {
        return Ok(None);
    }
    let Some(revision) = actual.revision.checked_add(1).filter(|r| *r > 0) else {
        return Ok(None);
    };
    let mut ack = vec![0; 45];
    ack[0] = 1;
    ack[1..1 + request.len()].copy_from_slice(request);
    Ok(Some(ExpectedSameLiveAction {
        next_document: Some((
            revision,
            exact_document(owner, day, role, SameLiveStage::Returned4)?,
        )),
        panel: Some(expected_panel(day, SameLiveStage::Returned4)?),
        ack,
    }))
}

pub(crate) fn active_first_body(
    actual: &JourneyDocument,
    owner: &str,
    day: i32,
    role: u16,
) -> Result<Option<Vec<u8>>, StoreError> {
    if check_stage(actual, owner, day, role)? != Some(SameLiveStage::Active2) {
        return Ok(None);
    }
    expected_panel(day, SameLiveStage::Active2).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    const OWNER: &str = "pure-manual-recall";
    const DAY: i32 = 1000;
    const ROLE: u16 = 7;
    fn input(fields: [i32; 4]) -> Vec<u8> {
        fields.into_iter().flat_map(i32::to_le_bytes).collect()
    }
    #[test]
    fn manual_recall_exact_source_versions_and_no_extra_fact() -> Result<(), StoreError> {
        let active = JourneyDocument {
            revision: 2,
            document: Some(exact_document(OWNER, DAY, ROLE, SameLiveStage::Active2)?),
        };
        let repeat = expected_same_live_action(&active, OWNER, DAY, ROLE, &input(ASSIGN))?
            .ok_or_else(invalid)?;
        let (rev, repeated) = repeat.next_document.ok_or_else(invalid)?;
        assert_eq!(rev, 3);
        assert_eq!(&repeat.ack[1..17], input(ASSIGN).as_slice());
        let mut undo = repeated.clone();
        undo["Festivals"][OWNER]["Town601"]["Version"] = json!(2);
        assert_eq!(active.document.as_ref(), Some(&undo));
        assert_eq!(
            repeat.panel,
            Some(expected_panel(DAY, SameLiveStage::Active2)?)
        );
        let repeated = JourneyDocument {
            revision: rev,
            document: Some(repeated),
        };
        let recalled = expected_same_live_action(&repeated, OWNER, DAY, ROLE, &input(RECALL))?
            .ok_or_else(invalid)?;
        let (rev, returned) = recalled.next_document.ok_or_else(invalid)?;
        assert_eq!(rev, 4);
        let mut undo = returned.clone();
        let hero = &mut undo["Festivals"][OWNER]["Town601"]["Roster"]["10000"];
        hero["Route"] = json!(100);
        hero["Owner"] = json!(ROLE);
        hero["Trip"] = json!(1);
        undo["Festivals"][OWNER]["Town601"]["Version"] = json!(3);
        assert_eq!(repeated.document.as_ref(), Some(&undo));
        let panel = recalled.panel.ok_or_else(invalid)?;
        assert_eq!(&panel[0xe24 + 28..0xe24 + 32], &0i32.to_le_bytes());
        assert_eq!(&panel[0x343c + 8..0x343c + 12], &1i32.to_le_bytes());
        assert_eq!(&recalled.ack[1..17], input(RECALL).as_slice());
        let returned = JourneyDocument {
            revision: rev,
            document: Some(returned),
        };
        assert_eq!(
            completed_return_body(&returned, OWNER, DAY, ROLE)?,
            Some(panel)
        );
        let duplicate = expected_same_live_action(&returned, OWNER, DAY, ROLE, &input(RECALL))?
            .ok_or_else(invalid)?;
        assert!(duplicate.next_document.is_none() && duplicate.panel.is_none());
        assert_eq!(&duplicate.ack[..3], &[0, 19, 0]);
        assert_eq!(&duplicate.ack[3..19], input(RECALL).as_slice());
        Ok(())
    }
    #[test]
    fn wrong_owner_day_role_action_or_extra_state_never_predicted() -> Result<(), StoreError> {
        let active = JourneyDocument {
            revision: 2,
            document: Some(exact_document(OWNER, DAY, ROLE, SameLiveStage::Active2)?),
        };
        let repeated = JourneyDocument {
            revision: 3,
            document: Some(exact_document(OWNER, DAY, ROLE, SameLiveStage::Repeated3)?),
        };
        for (owner, day, role) in [
            ("other", DAY, ROLE),
            (OWNER, DAY + 1, ROLE),
            (OWNER, DAY, ROLE + 1),
            (OWNER, DAY, 0),
        ] {
            assert!(
                expected_same_live_action(&active, owner, day, role, &input(ASSIGN))?.is_none()
            );
            assert!(
                expected_same_live_action(&repeated, owner, day, role, &input(RECALL))?.is_none()
            );
        }
        assert!(expected_same_live_action(&active, OWNER, DAY, ROLE, &input(RECALL))?.is_none());
        assert!(expected_same_live_action(&repeated, OWNER, DAY, ROLE, &input(ASSIGN))?.is_none());
        assert!(
            expected_same_live_action(&repeated, OWNER, DAY, ROLE, &input([601, 7, 100, 10000]))?
                .is_none()
        );
        let mut mixed = repeated.clone();
        mixed.document.as_mut().ok_or_else(invalid)?["Festivals"][OWNER]["Town601"]["Roster"]["10000"]
            ["Energy"] = json!(155);
        assert!(expected_same_live_action(&mixed, OWNER, DAY, ROLE, &input(RECALL))?.is_none());
        assert!(completed_return_body(&repeated, OWNER, DAY, ROLE)?.is_none());
        Ok(())
    }
    #[test]
    fn interrupted_repeated_trip_exact_projected_read_and_next_entry() -> Result<(), StoreError> {
        let repeated = JourneyDocument {
            revision: 3,
            document: Some(exact_document(OWNER, DAY, ROLE, SameLiveStage::Repeated3)?),
        };
        let before = repeated.clone();
        let projected = interrupted_fresh_body(&repeated, OWNER, DAY, ROLE)?.ok_or_else(invalid)?;
        assert_eq!(projected, expected_panel(DAY, SameLiveStage::Returned4)?);
        assert_eq!(repeated, before);
        let denied = expected_interrupted_action(&repeated, OWNER, DAY, ROLE, &input(RECALL))?
            .ok_or_else(invalid)?;
        assert!(denied.next_document.is_none() && denied.panel.is_none());
        assert_eq!(&denied.ack[..3], &[0, 19, 0]);
        let entry: Vec<u8> = [601i32, 14, 1]
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect();
        let expected = expected_interrupted_action(&repeated, OWNER, DAY, ROLE, &entry)?
            .ok_or_else(invalid)?;
        let (revision, document) = expected.next_document.ok_or_else(invalid)?;
        assert_eq!(revision, 4);
        assert_eq!(expected.panel, Some(projected.clone()));
        assert_eq!(&expected.ack[1..13], entry.as_slice());
        assert_eq!(repeated, before);
        let returned = JourneyDocument {
            revision,
            document: Some(document),
        };
        assert_eq!(
            interrupted_fresh_body(&returned, OWNER, DAY, ROLE)?,
            Some(projected)
        );
        assert!(expected_interrupted_action(&returned, OWNER, DAY, ROLE, &entry)?.is_none());
        assert!(interrupted_fresh_body(&repeated, OWNER, DAY, ROLE + 1)?.is_none());
        Ok(())
    }
}
