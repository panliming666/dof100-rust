// Reuse the exact isolated card SQL harness, including its foreign row and
// unrelated document invariants. Existing ignored tests keep their own names;
// Actions selects only full_dispatch::actual_csharp_ordinary_three_card_full_dispatch_sql_and_publications here.
include!("ordinary3_card_session_transaction.rs");

mod full_dispatch {
    use super::*;
    use dof100_native_host::{
        adventure_session::AdventureProgress,
        ordinary3_card_dispatch::{
            CardDispatchClock, CardDispatchContext, CardDispatchPublication, CardDispatchStage,
            CardDispatchState, execute_observed as execute_dispatch,
        },
        ordinary3_session::OrdinaryCommandContext,
        room_loading::RoomRuntime,
    };
    use std::io::Read;

    fn fixture(case: &Value) -> Value {
        let input = &case["Before"];
        let selected: CharacterRecord = serde_json::from_value(input["Row"].clone()).unwrap();
        let physical = input["Rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["Id"] == selected.id)
            .unwrap();
        json!({"PhysicalBeforeRow":physical,"SourceOwnerRoster":input["Rows"],"Row":input["Row"],"BeforeWorld":input["World"],"BeforeRuntime":input["Runtime"],"CacheBefore":input["Cache"],"MailboxBefore":input["Mailbox"],"BeforeRevision":input["Revision"],"BeforeDocumentRevision":input["DocumentRevision"],"Now":case["Now"],"ClockAfter":case["ClockAfter"],"NowTicks":case["NowTicks"],"ClockAfterTicks":case["ClockAfterTicks"],"CardsBefore":input["Cards"],"CardsAfter":case["After"]["Cards"],"CacheAfter":case["After"]["Cache"],"SourceSelectedRawMatchesCurrent":input["RawMatchesCurrent"],"CurrentBeforeRow":input["CurrentRow"]})
    }
    fn initial(
        store: &NativeMysqlStore,
        account: &AccountRecord,
        case: &Value,
    ) -> CardDispatchState {
        let mut ordinary = state(store, account, &fixture(case));
        let cache = &case["Before"]["Adventure"];
        ordinary.adventure.owner = cache["AdventureOwner"]
            .as_u64()
            .unwrap()
            .try_into()
            .unwrap();
        ordinary.adventure.day = cache["AdventureDay"].as_i64().unwrap().try_into().unwrap();
        ordinary.adventure.progress = serde_json::from_value(cache["Adventure"].clone()).unwrap();
        ordinary.adventure.mastery_level = cache["ChallengeMasteryLevel"]
            .as_u64()
            .unwrap()
            .try_into()
            .unwrap();
        ordinary.adventure.last_mastery_experience =
            cache["LastMasteryExperience"].as_u64().unwrap();
        if let Some(body) = cache["Challenge1763"].as_str() {
            ordinary.adventure.challenges = STANDARD.decode(body).unwrap();
        }
        ordinary.journey_shown = (!case["Before"]["JourneyShown"].is_null())
            .then(|| serde_json::from_value(case["Before"]["JourneyShown"].clone()).unwrap());
        CardDispatchState {
            ordinary,
            rest: (!case["Before"]["Rest"].is_null())
                .then(|| serde_json::from_value(case["Before"]["Rest"].clone()).unwrap()),
        }
    }
    fn same_packet(packet: &EntryPacket, expected: &Value) {
        let source = STANDARD.decode(expected.as_str().unwrap()).unwrap();
        let actual = encode_native_server_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            u16::from_le_bytes(source[11..13].try_into().unwrap()),
            &packet.body,
            packet.compressed,
        )
        .unwrap();
        if packet.class == 0 && packet.opcode == 342 {
            let (mut a, mut b) = (Vec::new(), Vec::new());
            flate2::read::ZlibDecoder::new(&actual[16..])
                .read_to_end(&mut a)
                .unwrap();
            flate2::read::ZlibDecoder::new(&source[16..])
                .read_to_end(&mut b)
                .unwrap();
            assert_eq!(actual[..3], source[..3]);
            assert_eq!(actual[7..16], source[7..16]);
            assert_eq!(a, b);
        } else {
            assert_eq!(actual, source);
        }
    }
    fn same_view(actual: &CardDispatchState, expected: &Value, label: &str) {
        same_row(&actual.ordinary.character, &expected["Row"]);
        assert_eq!(
            dof100_native_host::ordinary3_card_session::selected_matches_current(
                &actual.ordinary.snapshot,
                &actual.ordinary.character
            )
            .unwrap(),
            expected["RawMatchesCurrent"].as_bool().unwrap(),
            "exact current runtime CAS authority {label}"
        );
        assert_eq!(
            actual.ordinary.runtime,
            serde_json::from_value::<RoomRuntime>(expected["Runtime"].clone()).unwrap(),
            "runtime {label}"
        );
        assert_eq!(
            actual.ordinary.snapshot.revision,
            expected["Revision"].as_i64().unwrap(),
            "world revision {label}"
        );
        assert_eq!(
            native_world::normalized(actual.ordinary.snapshot.globals.clone()),
            native_world::normalized(expected["World"].clone()),
            "all world fields {label}"
        );
        for row in expected["Rows"].as_array().unwrap() {
            let source: CharacterRecord = serde_json::from_value(row.clone()).unwrap();
            same_row(
                actual
                    .ordinary
                    .snapshot
                    .characters
                    .iter()
                    .find(|r| r.id == source.id)
                    .unwrap(),
                row,
            );
        }
        assert_eq!(
            actual
                .ordinary
                .auction
                .as_ref()
                .and_then(|d| d.document.clone())
                .unwrap_or(Value::Null),
            expected["Cache"],
            "runtime cache {label}"
        );
        if let Some(doc) = actual.ordinary.auction.as_ref() {
            assert_eq!(doc.revision, expected["DocumentRevision"].as_i64().unwrap());
        }
        assert_eq!(
            actual
                .rest
                .as_ref()
                .map(serde_json::to_value)
                .transpose()
                .unwrap()
                .unwrap_or(Value::Null),
            expected["Rest"],
            "rest {label}"
        );
        let a = &actual.ordinary.adventure;
        let e = &expected["Adventure"];
        assert_eq!(u64::from(a.owner), e["AdventureOwner"].as_u64().unwrap());
        assert_eq!(i64::from(a.day), e["AdventureDay"].as_i64().unwrap());
        assert_eq!(
            a.progress,
            serde_json::from_value::<AdventureProgress>(e["Adventure"].clone()).unwrap()
        );
        assert_eq!(
            u64::from(a.mastery_level),
            e["ChallengeMasteryLevel"].as_u64().unwrap()
        );
        assert_eq!(
            a.last_mastery_experience,
            e["LastMasteryExperience"].as_u64().unwrap()
        );
        if let Some(body) = e["Challenge1763"].as_str() {
            assert_eq!(
                a.challenges,
                STANDARD.decode(body).unwrap(),
                "all cached challenge bytes {label}"
            );
        }
        assert_eq!(
            actual
                .ordinary
                .journey_shown
                .as_ref()
                .map(serde_json::to_value)
                .transpose()
                .unwrap()
                .unwrap_or(Value::Null),
            expected["JourneyShown"],
            "Journey shown cache {label}"
        );
    }
    fn title_fault(sql: &mut Conn, id: u16, enabled: bool) {
        let statement = if enabled {
            format!(
                "CREATE TRIGGER card_network_title_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND COALESCE(CAST(JSON_UNQUOTE(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.title_actions.\"6539\"')) AS SIGNED),0)=1 THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='native ACK72 then title rejection'; END IF; END"
            )
        } else {
            "DROP TRIGGER IF EXISTS card_network_title_fault".to_owned()
        };
        sql.query_drop(statement).unwrap();
    }
    #[test]
    #[ignore = "actual full card Dispatch, independent SQL and each publication; GitHub Actions only"]
    fn actual_csharp_ordinary_three_card_full_dispatch_sql_and_publications() {
        let source = source();
        let families = source["Game"]["OrdinaryThreeCardNetwork"]["Cases"]
            .as_array()
            .unwrap();
        assert_eq!(families.len(), 4);
        let account: AccountRecord =
            serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
        let store = store();
        let mut sql = sql();
        title_fault(&mut sql, 0, false);
        let (
            mut commands,
            mut frames,
            mut auto_before_ui,
            mut partial_exit,
            mut cache_handoff,
            mut external_edits,
        ) = (0, 0, 0, 0, 0, 0);
        for family in families {
            assert_eq!(family["KillerCommands"], 32);
            assert_eq!(
                family["Setup"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|step| step["Opcode"] == 39)
                    .count(),
                32
            );
            let cases = family["Commands"].as_array().unwrap();
            seed(&mut sql, &account, &fixture(&cases[0]));
            let mut live = initial(&store, &account, &cases[0]);
            let id = live.ordinary.character.id;
            let foreign = read_row(&mut sql, 60001);
            for case in cases {
                assert!(case["Exception"].is_null());
                let opcode = case["Opcode"].as_u64().unwrap() as u16;
                if !case["External"].is_null() {
                    let external = &case["External"];
                    let format_only = external["Kind"] == "original-SaveRosterRow-format-only";
                    let metadata_only = external["Kind"] == "original-SaveRosterRow-name-only";
                    assert!(
                        format_only
                            || metadata_only
                            || external["Kind"] == "original-peer-GrantDungeonLoot-gold"
                    );
                    let edited_id = external["CharacterId"].as_u64().unwrap();
                    same_view(
                        &live,
                        &external["Before"],
                        "before explicit original external roster edit",
                    );
                    let mut candidate: CharacterRecord = serde_json::from_value(
                        external["After"]["Rows"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .find(|r| r["Id"] == edited_id)
                            .unwrap()
                            .clone(),
                    )
                    .unwrap();
                    let current = live
                        .ordinary
                        .snapshot
                        .characters
                        .iter()
                        .find(|r| u64::from(r.id) == edited_id)
                        .unwrap();
                    if metadata_only {
                        assert_eq!(
                            external["Before"]["CurrentRow"]["StateJson"],
                            external["After"]["CurrentRow"]["StateJson"]
                        );
                        assert_eq!(candidate.state().unwrap(), current.state().unwrap());
                        assert_ne!(candidate.name, current.name);
                        // Original external operation changes only metadata;
                        // retain this engine's proven-current raw state bytes.
                        candidate.state_json = current.state_json.clone();
                    } else if format_only {
                        assert_eq!(candidate.state().unwrap(), current.state().unwrap());
                    } else {
                        assert_ne!(edited_id, u64::from(id));
                        assert_eq!(
                            candidate.state().unwrap()["gold"].as_i64().unwrap(),
                            current.state().unwrap()["gold"].as_i64().unwrap() + 1
                        );
                        assert_eq!(
                            external["Before"]["Adventure"], external["After"]["Adventure"],
                            "external peer changes the persisted counter without refreshing this session cache"
                        );
                    }
                    assert_eq!(candidate.state_json == current.state_json, metadata_only);
                    let selected_raw = live.ordinary.character.state_json.clone();
                    let saved = store
                        .save_native_world_stage(
                            &live.ordinary.snapshot,
                            &candidate,
                            &external["After"]["World"],
                            true,
                        )
                        .unwrap();
                    live.ordinary.snapshot = saved.snapshot;
                    assert_eq!(live.ordinary.character.state_json, selected_raw);
                    assert_eq!(external["After"]["RawMatchesCurrent"], !format_only);
                    assert_eq!(
                        dof100_native_host::ordinary3_card_session::selected_matches_current(
                            &live.ordinary.snapshot,
                            &live.ordinary.character
                        )
                        .unwrap(),
                        !format_only
                    );
                    same_view(
                        &live,
                        &external["After"],
                        "after explicit original external roster edit",
                    );
                    external_edits += 1;
                }
                if family["Variant"] == 3
                    && opcode == 43
                    && !live.ordinary.runtime.ground_drops.contains_key(&60000)
                {
                    let expected: RoomRuntime =
                        serde_json::from_value(case["Before"]["Runtime"].clone()).unwrap();
                    let drop = expected.ground_drops.get(&60000).unwrap().clone();
                    assert_eq!((drop.item, drop.count), (0, 1));
                    live.ordinary.runtime.ground_drops.insert(60000, drop);
                }
                same_view(&live, &case["Before"], "continuous before next command");
                let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
                let mut ctx = OrdinaryCommandContext::source_factory_default(
                    opcode,
                    &body,
                    case["CurrentOwner"].as_bool().unwrap(),
                    &family["PickupRules"],
                    (0, 0),
                    case["Before"]["Adventure"]["AradRefreshAt"]
                        .as_i64()
                        .unwrap(),
                );
                ctx.journey_visible = family["JourneyVisible"].as_bool().unwrap();
                let at = CardDispatchClock {
                    card: clock(&fixture(case)),
                    monotonic: case["TickBefore"].as_i64().unwrap(),
                };
                let mut random = ChosenFree {
                    card: case["After"]["Cards"]["FreeCardIndex"]
                        .as_i64()
                        .unwrap()
                        .max(0) as i32,
                    calls: 0,
                };
                let mut publications =
                    Vec::<(CardDispatchPublication, JourneyDocument, CharacterRecord)>::new();
                let selected_raw = live.ordinary.character.state_json.clone();
                let failure = case["TitleFailure"].as_bool().unwrap();
                if failure {
                    title_fault(&mut sql, id, true);
                }
                let result = execute_dispatch(
                    &store,
                    live,
                    &CardDispatchContext {
                        command: ctx,
                        free_fatigue: false,
                    },
                    &mut random,
                    || at,
                    |event| {
                        publications.push((event, document(&mut sql), read_row(&mut sql, id)));
                        Ok(())
                    },
                );
                if failure {
                    title_fault(&mut sql, id, false);
                }
                assert!(
                    !result.close_transport && result.failure.is_none(),
                    "{}/{} failure={:?}",
                    family["Name"],
                    case["Name"],
                    result.failure
                );
                let expected = case["Published"].as_array().unwrap();
                let actual = publications
                    .iter()
                    .flat_map(|(event, doc, row)| {
                        event
                            .packets
                            .iter()
                            .map(move |packet| (event, doc, row, packet))
                    })
                    .collect::<Vec<_>>();
                assert_eq!(
                    actual.len(),
                    expected.len(),
                    "full packet count {}/{}",
                    family["Name"],
                    case["Name"]
                );
                for ((event, doc, row, packet), source_frame) in actual.iter().zip(expected) {
                    same_packet(packet, &source_frame["Frame"]);
                    same_view(
                        &event.state,
                        &source_frame["State"],
                        &format!(
                            "{}/{}/{}:{}",
                            family["Name"], case["Name"], packet.class, packet.opcode
                        ),
                    );
                    assert_eq!(
                        doc.document.clone().unwrap_or(Value::Null),
                        source_frame["State"]["Mailbox"]
                    );
                    assert_eq!(
                        doc.revision,
                        source_frame["State"]["DocumentRevision"].as_i64().unwrap()
                    );
                    let expected_row = source_frame["State"]["Rows"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|r| r["Id"] == id)
                        .unwrap();
                    same_row(row, expected_row);
                    frames += 1;
                }
                same_view(&result.state, &case["After"], "complete command final");
                if case["Before"]["RawMatchesCurrent"] == false {
                    assert_eq!(
                        result.state.ordinary.character.state_json, selected_raw,
                        "stale Selected is not replaced by a fresh physical row during C72/readiness"
                    );
                    assert_eq!(case["After"]["RawMatchesCurrent"], false);
                }
                let saved = store.account_snapshot(&account.id).unwrap();
                assert_eq!(saved.revision, result.state.ordinary.snapshot.revision);
                assert_eq!(saved.globals, result.state.ordinary.snapshot.globals);
                assert_eq!(
                    document(&mut sql).document.unwrap_or(Value::Null),
                    case["After"]["Mailbox"]
                );
                assert_eq!(read_row(&mut sql, 60001), foreign);
                let unrelated:(i64,String)=sql.query_first("SELECT revision,payload FROM cn100_documents WHERE document_key='card-unrelated'").unwrap().unwrap();
                assert_eq!(unrelated, (7, "{\"foreign\":true}".to_owned()));
                if family["Variant"] == 0 && case["Name"] == "free-gold-Adventure" {
                    let keys = actual
                        .iter()
                        .map(|(_, _, _, p)| (p.class, p.opcode))
                        .collect::<Vec<_>>();
                    let card = keys.iter().position(|k| *k == (1, 71)).unwrap();
                    let adventure = keys.iter().position(|k| *k == (0, 1765)).unwrap();
                    assert!(card < adventure);
                    assert_ne!(
                        case["Before"]["Adventure"]["LastChallengeState"],
                        case["After"]["Adventure"]["LastChallengeState"]
                    );
                }
                if family["Variant"] == 0
                    && case["Name"] == "free-repeat-keeps-prior-challenge-cache"
                {
                    assert_eq!(case["Before"]["Adventure"], case["After"]["Adventure"]);
                    assert!(
                        actual
                            .iter()
                            .all(|(_, _, _, p)| p.class != 0 || !matches!(p.opcode, 1763 | 1765)),
                        "unchanged C71 skips account challenge refresh after the peer's real credit"
                    );
                }
                if family["Variant"] == 1 && opcode == 70 {
                    let keys = actual
                        .iter()
                        .map(|(_, _, _, p)| (p.class, p.opcode))
                        .collect::<Vec<_>>();
                    let auto = keys.iter().position(|k| *k == (1, 71)).unwrap();
                    let ui = keys.iter().position(|k| *k == (1, 70)).unwrap();
                    assert!(auto < ui);
                    assert_eq!(random.calls, 1);
                    auto_before_ui += 1;
                }
                if failure {
                    assert!(
                        result
                            .caught
                            .iter()
                            .any(|f| f.stage == CardDispatchStage::ExitTitle)
                    );
                    let keys = actual
                        .iter()
                        .map(|(_, _, _, p)| (p.class, p.opcode))
                        .collect::<Vec<_>>();
                    let ack = keys.iter().position(|k| *k == (1, 72)).unwrap();
                    let scene = keys.iter().position(|k| *k == (0, 23)).unwrap();
                    let exit = keys.iter().position(|k| *k == (1, 42)).unwrap();
                    assert!(ack < scene && scene < exit);
                    assert_eq!(result.state.ordinary.runtime.phase, "Town");
                    assert!(
                        read_row(&mut sql, id).state().unwrap()["dungeon_reward_receipts"]
                            .as_object()
                            .is_some_and(|r| !r.is_empty())
                    );
                    partial_exit += 1;
                }
                if family["Variant"] == 3 && case["Name"] == "same-cache-original-C43-Journey" {
                    assert_ne!(case["Before"]["Cache"], case["Before"]["Mailbox"]);
                    assert_eq!(
                        case["After"]["DocumentRevision"].as_i64().unwrap(),
                        case["Before"]["DocumentRevision"].as_i64().unwrap() + 1
                    );
                    assert_eq!(case["After"]["Cache"], case["After"]["Mailbox"]);
                    cache_handoff += 1;
                }
                live = result.state;
                commands += 1;
            }
            same_view(&live, &family["Final"], "continuous family final");
        }
        assert_eq!(
            (
                commands,
                auto_before_ui,
                partial_exit,
                cache_handoff,
                external_edits
            ),
            (15, 1, 1, 1, 3)
        );
        println!(
            "RUST_ORDINARY3_CARD_FULL_DISPATCH_SQL_SOURCE_PASS families=4 commands=15 frames={frames} original-kills=128 auto-before-C70=1 ACK72-title-partial=1 same-cache-Journey=1 stale-Selected-external-edit=1 peer-counter-repeat-no-refresh=1 metadata-only-raw-CAS-true=1 every-published-state=true"
        );
    }
}
