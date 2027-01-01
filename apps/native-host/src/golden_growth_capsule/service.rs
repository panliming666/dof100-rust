use super::{Request, commit_candidate, consume, recognize};
use crate::{
    monthly_capsule_feedback::CAPSULE,
    period_inventory,
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};

pub struct Context<'a> {
    pub current_owner: bool,
    pub phase: &'a str,
    pub town: u32,
    pub area: u32,
    pub fixed_revision: Option<i64>,
}
pub struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub before: CharacterRecord,
    request: Request,
    rejection_message: Option<&'static str>,
}
fn rejected(before: &CharacterRecord, request: Request, context: &Context<'_>) -> Outcome {
    let rejection_message = context.current_owner.then_some(if before.level > 85 {
        "黄金成长胶囊仅供 1 至 85 级角色使用。"
    } else if context.town != 38 || context.area != 1 {
        "请进入赛丽亚房间再使用黄金成长胶囊。"
    } else {
        "未使用成长胶囊，请检查道具锁和有效期。"
    });
    Outcome {
        prepared: None,
        before: before.clone(),
        request,
        rejection_message,
    }
}

/// The original reader and immutable Selected feed this operation. Source's
/// CommitCharacterState matches raw state and its hidden account-fixed token;
/// it does not upgrade authority by loading a fresh row into Selected.
pub fn execute(
    store: &NativeMysqlStore,
    selected: &CharacterRecord,
    body: &[u8],
    context: &Context<'_>,
    mut clock: impl FnMut() -> Result<i64, StoreError>,
) -> Result<Option<Outcome>, StoreError> {
    let Some(request) = recognize(selected, body, clock()?)? else {
        return Ok(None);
    };
    let newcomer = crate::starter86::enabled() && super::starter(selected, &request, clock()?)?;
    if !context.current_owner
        || context.phase != "Town"
        || !newcomer && (context.town != 38 || context.area != 1)
    {
        return Ok(Some(rejected(selected, request, context)));
    }
    let now = clock()?;
    let started = period_inventory::calendar(now).month;
    let Some(next) = consume(selected, &request, now)? else {
        let mut outcome = rejected(selected, request, context);
        if selected.level <= 85 && crate::campaign86::configured()?.is_some() {
            outcome.rejection_message = Some("当前阶段最高86级，黄金成长胶囊已保留。");
        }
        return Ok(Some(outcome));
    };
    if !newcomer && started != period_inventory::calendar(clock()?).month {
        return Ok(Some(rejected(selected, request, context)));
    }
    let next = commit_candidate(selected, &next, now)?;
    let saved = (|| {
        let snapshot = store.account_snapshot(&selected.account_id)?;
        if crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
            != context.fixed_revision
            || !crate::ordinary3_card_session::selected_matches_current(&snapshot, selected)?
        {
            return Err(StoreError::RevisionConflict);
        }
        let mut physical = crate::selection_switch::source_selected_physical(&snapshot, &next)?;
        physical.state_json = crate::source_state_json::state(&physical.state()?)?;
        store.save_native_character_no_cera_delta_stage(&snapshot, &physical)
    })();
    match saved {
        Ok(prepared) => Ok(Some(Outcome {
            prepared: Some(prepared),
            before: selected.clone(),
            request,
            rejection_message: None,
        })),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            Ok(Some(rejected(selected, request, context)))
        }
        Err(error) => Err(error),
    }
}

fn packet(class: u8, opcode: u16, body: Vec<u8>, compressed: bool) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed,
    }
}

/// Caller adopts only the committed current-ID row before this publisher.
/// The source's inner UpdateAdventureProgress follows this prefix and has
/// independent account saves; it must never be folded into the role commit.
pub fn publish_before_adventure<E: From<StoreError>>(
    outcome: &Outcome,
    mut clock: impl FnMut() -> Result<i64, E>,
    mut send: impl FnMut(EntryPacket) -> Result<(), E>,
) -> Result<bool, E> {
    let Some(saved) = outcome.prepared.as_ref() else {
        send(packet(
            1,
            44,
            crate::pet_rename::item_use_rejection(&outcome.request.original),
            false,
        ))?;
        if let Some(message) = outcome.rejection_message {
            for short in [false, true] {
                send(packet(
                    0,
                    488,
                    crate::town_entry::activity_body(message, short)?,
                    false,
                ))?;
            }
        }
        return Ok(false);
    };
    let mut ack = vec![1];
    ack.extend((outcome.request.slot as u16).to_le_bytes());
    ack.push(0);
    ack.extend(outcome.request.instance.to_le_bytes());
    let used = if crate::starter86::enabled()
        && super::starter(&outcome.before, &outcome.request, clock()?)?
    {
        crate::starter86::CAPSULE
    } else {
        CAPSULE
    };
    ack.extend((used as u32).to_le_bytes());
    send(packet(1, 44, ack, false))?;
    let after =
        crate::selection_switch::source_selected_runtime(&saved.snapshot, &saved.character)?;
    crate::jar_contract::publish_craft_changes(&outcome.before, &after, &mut clock, &mut send)?;
    if after.level == outcome.before.level {
        return Ok(false);
    }
    send(crate::tutorial_combat::experience_packet(
        &after,
        &saved.snapshot.globals,
    )?)?;
    let premium =
        crate::premium_state::PremiumView::read(&saved.snapshot.globals, &after.account_id)?;
    send(packet(
        0,
        19,
        crate::skills::skill19_body(
            &after,
            crate::skills::NativeTpCatalog::pinned()?,
            premium.skill_contract(clock()?),
        )?,
        false,
    ))?;
    let now = clock()?;
    let quests = crate::quests::NativeQuestCatalog::pinned()?;
    send(packet(
        0,
        561,
        crate::quest_progress::NativeQuestProgressView::new(
            &after,
            quests,
            crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
            now,
        )?
        .active561()?,
        false,
    ))?;
    let visible_events = std::collections::BTreeSet::new();
    let environment = crate::quests::QuestEnvironment {
        visible_events: &visible_events,
        sanctuary_week: -1,
    };
    // Source computes QuestList first; SendAsync then precedes it with N342.
    let offers = quests
        .entry_view(&after, &environment)?
        .available_quest21()
        .to_vec();
    send(packet(0, 342, quests.completed342_body(&after)?, true))?;
    send(packet(0, 21, offers, false))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{AccountRecord, NativeAccountSnapshot};
    use base64::{Engine, engine::general_purpose::STANDARD};
    use serde_json::Value;
    use std::io::Read;

    #[test]
    #[ignore = "actual fd72 original core success/fault inputs; role plans and lazy prefix only"]
    fn actual_fd72_golden_capsule_source_roles_and_lazy_prefixes() {
        let raw =
            std::fs::read(std::env::var("CSHARP_GOLDEN_CAPSULE_SOURCE_JSON").unwrap()).unwrap();
        assert!(raw.len() < 536_870_912);
        let source: Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(
            source["SourceCommit"],
            "fd72e69992bcdf9cf46257469944832420df8a28"
        );
        let cases = source["Cases"].as_array().unwrap();
        assert_eq!(cases.len(), 20);
        let mut complete = 0;
        let mut stopped = 0;
        for case in cases {
            let before: CharacterRecord =
                serde_json::from_value(case["SessionBefore"]["Selected"].clone()).unwrap();
            let now = case["Now"].as_i64().unwrap();
            let owner = &before.account_id;
            let accounts = case["Before"]["Accounts"].as_array().unwrap();
            let account = accounts
                .iter()
                .map(|row| serde_json::from_value::<AccountRecord>(row.clone()).unwrap())
                .find(|account| &account.id == owner)
                .unwrap();
            let mut snapshot = NativeAccountSnapshot {
                revision: case["Before"]["Revision"].as_i64().unwrap(),
                globals: case["Before"]["Globals"].clone(),
                account,
                characters: case["Before"]["Rows"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|row| serde_json::from_value::<CharacterRecord>(row.clone()).unwrap())
                    .filter(|row| &row.account_id == owner)
                    .collect(),
            };
            let request = recognize(
                &before,
                &STANDARD.decode(case["Body"].as_str().unwrap()).unwrap(),
                now,
            )
            .unwrap()
            .unwrap();
            let next = consume(&before, &request, now).unwrap().unwrap();
            let next = commit_candidate(&before, &next, now).unwrap();
            let mut actual =
                crate::selection_switch::source_selected_physical(&snapshot, &next).unwrap();
            actual.state_json = crate::source_state_json::state(&actual.state().unwrap()).unwrap();
            let expected = case["After"]["Rows"]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| serde_json::from_value::<CharacterRecord>(row.clone()).unwrap())
                .find(|row| row.id == before.id)
                .unwrap();
            assert_eq!(
                actual.state().unwrap(),
                expected.state().unwrap(),
                "entire source role {}",
                case["Name"]
            );
            assert_eq!(
                actual, expected,
                "raw state and every source metadata field {}",
                case["Name"]
            );
            snapshot.revision += 1;
            *snapshot
                .characters
                .iter_mut()
                .find(|row| row.id == before.id)
                .unwrap() = actual.clone();
            let outcome = Outcome {
                prepared: Some(PreparedSessionCommand {
                    snapshot,
                    character: actual,
                    packets: vec![],
                }),
                before,
                request,
                rejection_message: None,
            };
            let fault = case["FaultOpcode"].as_u64().map(|op| op as u16);
            let mut packets = vec![];
            let result = publish_before_adventure::<StoreError>(
                &outcome,
                || Ok(now),
                |packet| {
                    if fault == Some(packet.opcode) {
                        return Err(StoreError::Unavailable);
                    }
                    packets.push(packet);
                    Ok(())
                },
            );
            if matches!(fault, Some(44 | 14 | 37 | 19 | 561 | 342 | 21)) {
                assert!(result.is_err());
                stopped += 1;
            } else {
                assert!(result.unwrap());
                complete += 1;
            }
            let expected = case["Frames"].as_array().unwrap();
            assert!(expected.len() >= packets.len());
            for (packet, frame) in packets.iter().zip(expected) {
                let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
                assert_eq!(packet.class, frame[0]);
                assert_eq!(
                    packet.opcode,
                    u16::from_le_bytes(frame[1..3].try_into().unwrap())
                );
                if packet.compressed {
                    let mut a = vec![];
                    let mut b = vec![];
                    flate2::read::ZlibDecoder::new(packet.body.as_slice())
                        .read_to_end(&mut a)
                        .unwrap();
                    flate2::read::ZlibDecoder::new(&frame[16..])
                        .read_to_end(&mut b)
                        .unwrap();
                    assert_eq!(a, b);
                } else {
                    assert_eq!(
                        packet.body,
                        frame[16..],
                        "complete prefix {} opcode {}",
                        case["Name"],
                        packet.opcode
                    );
                }
            }
            if result.is_err() {
                assert_eq!(
                    packets.len(),
                    expected.len(),
                    "every retained source prefix frame"
                );
            }
        }
        assert_eq!(complete, 13);
        assert_eq!(stopped, 7);
        println!(
            "NATIVE_GOLDEN_CAPSULE_ROLE_PREFIX_PASS cases=20 completePrefix=13 interruptedPrefix=7"
        );
    }

    #[test]
    #[ignore = "immutable fd72 original successful capsule prefix; no SQL or source rebuild"]
    fn actual_fd72_existing_capsule_control_preserves_ack_craft_and_level_prefix() {
        let bytes =
            std::fs::read(std::env::var("CSHARP_CAPSULE_FEEDBACK_SOURCE_JSON").unwrap()).unwrap();
        assert!(bytes.len() < 67_108_864);
        let source: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            source["SourceCommit"],
            "fd72e69992bcdf9cf46257469944832420df8a28"
        );
        let case = source["Cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["Name"] == "eligible-original-success-control")
            .unwrap();
        let before: CharacterRecord = serde_json::from_value(case["Selected"].clone()).unwrap();
        let now = case["Now"].as_i64().unwrap();
        let mut characters: Vec<CharacterRecord> = case["Before"]["Rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| serde_json::from_value(row.clone()).unwrap())
            .collect();
        let after: CharacterRecord = case["After"]["Rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| serde_json::from_value::<CharacterRecord>(row.clone()).unwrap())
            .find(|row| row.id == before.id)
            .unwrap();
        *characters
            .iter_mut()
            .find(|row| row.id == before.id)
            .unwrap() = after.clone();
        let account = case["Before"]["Accounts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| serde_json::from_value::<AccountRecord>(row.clone()).unwrap())
            .find(|account| account.id == before.account_id)
            .unwrap();
        let snapshot = NativeAccountSnapshot {
            revision: case["Before"]["Revision"].as_i64().unwrap() + 1,
            globals: case["Before"]["Globals"].clone(),
            account,
            characters,
        };
        let request = recognize(
            &before,
            &STANDARD.decode(case["Body"].as_str().unwrap()).unwrap(),
            now,
        )
        .unwrap()
        .unwrap();
        let outcome = Outcome {
            prepared: Some(PreparedSessionCommand {
                snapshot,
                character: after,
                packets: vec![],
            }),
            before,
            request,
            rejection_message: None,
        };
        let mut packets = vec![];
        assert!(
            publish_before_adventure::<StoreError>(
                &outcome,
                || Ok(now),
                |packet| {
                    packets.push(packet);
                    Ok(())
                }
            )
            .unwrap()
        );
        assert_eq!(packets.len(), 7);
        let frames = case["Frames"].as_array().unwrap();
        for (packet, frame) in packets.iter().zip(frames) {
            let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
            assert_eq!(packet.class, frame[0]);
            assert_eq!(
                packet.opcode,
                u16::from_le_bytes(frame[1..3].try_into().unwrap())
            );
            if packet.compressed {
                assert_eq!(packet.opcode, 342);
                let mut expected = vec![];
                flate2::read::ZlibDecoder::new(&frame[16..])
                    .read_to_end(&mut expected)
                    .unwrap();
                let mut actual = vec![];
                flate2::read::ZlibDecoder::new(packet.body.as_slice())
                    .read_to_end(&mut actual)
                    .unwrap();
                assert_eq!(actual, expected);
            } else {
                assert_eq!(packet.body, frame[16..]);
            }
        }
        println!("NATIVE_GOLDEN_CAPSULE_PREFIX_CONTROL_PASS cases=1 frames=7 source=immutable407");
    }
}
