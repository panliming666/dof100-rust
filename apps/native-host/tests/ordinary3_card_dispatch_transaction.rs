#[path = "support/synthetic_fixture.rs"]
mod synthetic_fixture;
// Reuse the exact isolated card SQL harness, including its foreign row and
// unrelated document invariants. Existing ignored tests keep their own names;
// Actions selects only full_dispatch::actual_csharp_ordinary_three_card_full_dispatch_sql_and_publications here.
include!("ordinary3_card_session_transaction.rs");

/// Isolated test-only SQL observation. MyISAM retains a trigger's attempted
/// write counter when the actual native InnoDB transaction rolls back. The
/// service never reads this probe; it proves an idle attempt really happened.
struct IdleProbe {
    connection: Conn,
}
impl IdleProbe {
    fn new() -> Self {
        let mut connection = sql();
        connection
            .query_drop("DROP TRIGGER IF EXISTS settlement_recovery_role_fault")
            .unwrap();
        connection
            .query_drop("DROP TRIGGER IF EXISTS card_boundary_idle_fault")
            .unwrap();
        connection
            .query_drop("DROP TABLE IF EXISTS card_boundary_attempts")
            .unwrap();
        connection
            .query_drop("CREATE TABLE card_boundary_attempts(marker INT NOT NULL) ENGINE=MyISAM")
            .unwrap();
        Self { connection }
    }
    fn enable(&mut self) {
        self.connection.query_drop("CREATE TRIGGER card_boundary_idle_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN INSERT INTO card_boundary_attempts(marker) VALUES(1); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='native automatic card SQL rollback'; END").unwrap();
    }
    fn enable_role(&mut self, id: u16) {
        self.connection.query_drop(format!("CREATE TRIGGER settlement_recovery_role_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} THEN INSERT INTO card_boundary_attempts(marker) VALUES(1); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='native C46 role EXP rollback'; END IF; END")).unwrap();
    }
    fn disable(&mut self) {
        self.connection
            .query_drop("DROP TRIGGER IF EXISTS card_boundary_idle_fault")
            .unwrap();
    }
    fn attempts(&mut self) -> u64 {
        self.connection
            .query_first::<u64, _>("SELECT COUNT(*) FROM card_boundary_attempts")
            .unwrap()
            .unwrap()
    }
}
impl Drop for IdleProbe {
    fn drop(&mut self) {
        let _ = self
            .connection
            .query_drop("DROP TRIGGER IF EXISTS settlement_recovery_role_fault");
        let _ = self
            .connection
            .query_drop("DROP TRIGGER IF EXISTS card_boundary_idle_fault");
        let _ = self
            .connection
            .query_drop("DROP TABLE IF EXISTS card_boundary_attempts");
    }
}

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
    fn compare_boundary_publications(
        actual: &[(
            CardDispatchState,
            JourneyDocument,
            CharacterRecord,
            EntryPacket,
        )],
        case: &Value,
        id: u16,
    ) {
        let expected = case["Published"].as_array().unwrap();
        assert_eq!(actual.len(), expected.len(), "{} frame count", case["Name"]);
        for ((state, doc, physical, packet), expected) in actual.iter().zip(expected) {
            let label = format!("{}/{}:{}", case["Name"], packet.class, packet.opcode);
            same_packet(packet, &expected["Frame"]);
            same_view(state, &expected["State"], &label);
            assert_eq!(
                doc.document.clone().unwrap_or(Value::Null),
                expected["State"]["Mailbox"]
            );
            assert_eq!(
                doc.revision,
                expected["State"]["DocumentRevision"].as_i64().unwrap()
            );
            same_row(
                physical,
                expected["State"]["Rows"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|row| row["Id"] == id)
                    .unwrap(),
            );
        }
    }

    #[test]
    #[ignore = "actual Source C16 and C42 full dispatch plus original idle retry and live SQL failure probe; Actions only"]
    fn actual_csharp_ordinary_three_card_direct_exit_and_idle_retry_boundaries() {
        let source = source();
        let families = source["Game"]["OrdinaryThreeCardNetwork"]["BoundaryCases"]
            .as_array()
            .unwrap();
        assert_eq!(families.len(), 2);
        let account: AccountRecord =
            serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
        let store = store();
        let mut sql = sql();
        let (mut frames, mut commands) = (0, 0);
        for family in families {
            assert_eq!(family["KillerCommands"], 32);
            let cases = family["Commands"].as_array().unwrap();
            if family["Variant"] == 0 {
                let denied = &cases[0];
                assert_eq!(denied["Opcode"], 16);
                assert_eq!(denied["Frames"], json!([]));
                for key in ["Rows", "Revision", "World", "Cards", "Mailbox"] {
                    assert_eq!(
                        denied["Before"][key], denied["After"][key],
                        "source ordinary C16 leaves {key}"
                    );
                }
                assert_eq!(denied["After"]["Runtime"]["Phase"], "Dungeon");
                let case = &cases[1];
                seed(&mut sql, &account, &fixture(case));
                let live = initial(&store, &account, case);
                let id = live.ordinary.character.id;
                same_view(&live, &case["Before"], "direct C42 input");
                assert!(!live.ordinary.runtime.cards.card_layout_ready);
                let at = CardDispatchClock {
                    card: clock(&fixture(case)),
                    monotonic: case["TickBefore"].as_i64().unwrap(),
                };
                let mut random = ChosenFree {
                    card: case["After"]["Cards"]["FreeCardIndex"].as_i64().unwrap() as i32,
                    calls: 0,
                };
                let mut actual = Vec::new();
                let result = execute_dispatch(
                    &store,
                    live,
                    &CardDispatchContext {
                        command: OrdinaryCommandContext::source_factory_default(
                            42,
                            &[],
                            true,
                            &family["PickupRules"],
                            (0, 0),
                            case["Before"]["Adventure"]["AradRefreshAt"]
                                .as_i64()
                                .unwrap(),
                        ),
                        free_fatigue: false,
                        settlement: None,
                    },
                    &mut random,
                    || at,
                    |event| {
                        let doc = document(&mut sql);
                        let row = read_row(&mut sql, id);
                        for packet in event.packets {
                            actual.push((event.state.clone(), doc.clone(), row.clone(), packet));
                        }
                        Ok(())
                    },
                );
                assert!(
                    result.failure.is_none() && !result.close_transport,
                    "direct C42 {:?}",
                    result.failure
                );
                assert_eq!(random.calls, 1);
                compare_boundary_publications(&actual, case, id);
                same_view(&result.state, &case["After"], "direct C42 final");
                assert_eq!(result.state.ordinary.runtime.phase, "Town");
                assert!(result.state.ordinary.runtime.cards.free_card_claimed);
                let keys = actual
                    .iter()
                    .map(|(_, _, _, p)| (p.class, p.opcode))
                    .collect::<Vec<_>>();
                assert!(
                    keys.iter().position(|k| *k == (1, 71)).unwrap()
                        < keys.iter().position(|k| *k == (1, 42)).unwrap()
                );
                assert!(!keys.contains(&(1, 72)));
                frames += actual.len();
                commands += 2;
            } else {
                assert_eq!(cases.len(), 4);
                seed(&mut sql, &account, &fixture(&cases[0]));
                let mut live = initial(&store, &account, &cases[0]);
                let id = live.ordinary.character.id;
                let foreign = read_row(&mut sql, 60001);
                let mut probe = IdleProbe::new();
                for case in cases {
                    same_view(&live, &case["Before"], case["Name"].as_str().unwrap());
                    let mut random = ChosenFree {
                        card: case["After"]["Cards"]["FreeCardIndex"]
                            .as_i64()
                            .unwrap()
                            .max(0) as i32,
                        calls: 0,
                    };
                    let at = clock(&fixture(case));
                    let previous_rest = live.rest.clone();
                    let mut actual = Vec::new();
                    assert_eq!(probe.attempts(), case["AttemptsBefore"].as_u64().unwrap());
                    let should_fault = case["SqlFault"].as_bool().unwrap();
                    if should_fault {
                        probe.enable();
                    }
                    let result = execute_observed(
                        &store,
                        live.ordinary,
                        &CardCommandContext {
                            action: CardCommandAction::Automatic {
                                poll_ticks: case["PollTicks"].as_i64().unwrap(),
                            },
                            body: &[],
                            current_owner: true,
                        },
                        &mut random,
                        || at,
                        |event| {
                            let doc = document(&mut sql);
                            let row = read_row(&mut sql, id);
                            for packet in event.packets {
                                actual.push((
                                    CardDispatchState {
                                        ordinary: event.state.clone(),
                                        rest: previous_rest.clone(),
                                    },
                                    doc.clone(),
                                    row.clone(),
                                    packet,
                                ));
                            }
                            Ok(())
                        },
                    );
                    if should_fault {
                        probe.disable();
                    }
                    assert!(
                        result.failure.is_none() && !result.close_transport,
                        "idle {:?}",
                        result.failure
                    );
                    assert_eq!(probe.attempts(), case["AttemptsAfter"].as_u64().unwrap());
                    if should_fault {
                        assert_eq!(result.caught.len(), 1);
                        assert_eq!(result.caught[0].stage, CardStage::AssetSave);
                        assert!(actual.is_empty());
                        assert!(!result.state.runtime.cards.free_card_claimed);
                        assert_eq!(
                            result.state.runtime.cards.auto_card_due_ticks,
                            at.ticks + 50_000_000
                        );
                    }
                    compare_boundary_publications(&actual, case, id);
                    live = CardDispatchState {
                        ordinary: result.state,
                        rest: previous_rest,
                    };
                    same_view(&live, &case["After"], case["Name"].as_str().unwrap());
                    assert_eq!(read_row(&mut sql, 60001), foreign);
                    assert!(
                        !actual
                            .iter()
                            .any(|(_, _, _, p)| p.class == 0
                                && matches!(p.opcode, 1337 | 1763 | 1765)),
                        "idle must not run command wrapper"
                    );
                    frames += actual.len();
                    commands += 1;
                }
                assert_eq!(probe.attempts(), 1);
                assert!(live.ordinary.runtime.cards.free_card_claimed);
                assert_eq!(live.ordinary.runtime.cards.auto_card_due_ticks, 0);
            }
        }
        assert_eq!(commands, 6);
        println!(
            "NATIVE_ORDINARY3_CARD_BOUNDARY_SOURCE_PASS families=2 commands={commands} exact-frames={frames} direct-C42=true idle-trigger-attempt=1 five-second-retry=true original-C16-silent=true"
        );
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
                        settlement: None,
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

// Native game socket smoke using the actual source setup route and persisted
// pre-C4 fixture. No runtime injection, prerecorded packet responses or mocked
// store. Source draws are random; the native draw must belong to the freshly
// exported source pool and the observed item/gold must reach physical MySQL.
mod host_tcp {
    use super::*;
    use dof100_native_host::{
        auth::{AuthService, PendingLogins},
        auth_http::HostClock,
        game::{NativeGameConfig, NativeGameServer},
    };
    use std::{
        io::{self, Read, Write},
        net::{Ipv4Addr, TcpListener, TcpStream},
        sync::{
            Arc,
            atomic::{AtomicU64, Ordering},
        },
        time::{Duration, Instant},
    };

    struct Clock(AtomicU64);
    impl HostClock for Clock {
        fn unix_millis(&self) -> io::Result<u64> {
            Ok(self.0.load(Ordering::SeqCst))
        }
        fn monotonic_millis(&self) -> io::Result<i64> {
            Ok(self.0.load(Ordering::SeqCst) as i64)
        }
    }
    fn packet_key(frame: &[u8]) -> (u8, u16) {
        (
            frame[0],
            u16::from_le_bytes(frame[1..3].try_into().unwrap()),
        )
    }
    struct Peer {
        stream: TcpStream,
        incoming: u16,
        outgoing: u16,
    }
    impl Peer {
        fn read(&mut self) -> Vec<u8> {
            let mut header = [0u8; 16];
            self.stream.read_exact(&mut header).unwrap();
            let size = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
            assert!((16..=1_048_576).contains(&size));
            let mut frame = vec![0; size];
            frame[..16].copy_from_slice(&header);
            self.stream.read_exact(&mut frame[16..]).unwrap();
            if frame[15] == 1 {
                assert_eq!(&frame[7..16], &[1, 0, 0, 0, 0, 0, 0, 0, 1]);
            } else {
                assert_eq!(
                    u16::from_le_bytes(frame[11..13].try_into().unwrap()),
                    self.incoming
                );
                self.incoming = self.incoming.wrapping_add(1);
                assert_eq!(
                    u32::from_le_bytes(frame[7..11].try_into().unwrap()),
                    dof100_wire::checksum(&frame[11..])
                );
            }
            frame
        }
        fn send(&mut self, opcode: u16, body: &[u8]) {
            let size = 13 + body.len();
            let mut frame = vec![0; size];
            frame[0] = 1;
            frame[1..3].copy_from_slice(&opcode.to_le_bytes());
            frame[3..7].copy_from_slice(&(size as u32).to_le_bytes());
            frame[11..13].copy_from_slice(&self.outgoing.to_le_bytes());
            frame[13..].copy_from_slice(body);
            self.outgoing = self.outgoing.wrapping_add(1);
            let checksum = dof100_wire::checksum(&frame[11..]);
            frame[7..11].copy_from_slice(&checksum.to_le_bytes());
            self.stream.write_all(&frame).unwrap();
        }
        fn command(&mut self, opcode: u16, body: &[u8]) -> Vec<Vec<u8>> {
            self.send(opcode, body);
            self.send(637, &[]);
            self.send(637, &[]);
            let mut fences = 0;
            let mut frames: Vec<Vec<u8>> = Vec::new();
            while fences < 2 {
                let frame = self.read();
                if packet_key(&frame) == (1, 637) {
                    assert!(
                        matches!(&frame[16..], [1, 0] | [0, 1, 0]),
                        "C{opcode} fence denied {:?}; prior frames {:?}",
                        &frame[16..],
                        frames.iter().map(|f| packet_key(f)).collect::<Vec<_>>()
                    );
                    fences += 1;
                } else {
                    frames.push(frame);
                    assert!(frames.len() < 4096, "C{opcode}: bounded real TCP response");
                }
            }
            frames
        }
    }
    fn require(frames: &[Vec<u8>], class: u8, opcode: u16) -> &[u8] {
        let mut found = frames.iter().filter(|p| packet_key(p) == (class, opcode));
        let frame = found.next().unwrap_or_else(|| {
            panic!(
                "missing {class}:{opcode}; keys={:?}",
                frames.iter().map(|f| packet_key(f)).collect::<Vec<_>>()
            )
        });
        assert!(found.next().is_none(), "duplicate {class}:{opcode}");
        &frame[16..]
    }
    fn item_count(row: &CharacterRecord, item: u32) -> i64 {
        row.state().unwrap()["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|entry| entry[1].as_u64() == Some(u64::from(item)))
            .map(|entry| entry[2].as_i64().unwrap())
            .sum()
    }
    fn gold(row: &CharacterRecord) -> i64 {
        row.state().unwrap()["gold"].as_i64().unwrap()
    }

    #[test]
    #[ignore = "real native TCP from original pre-C4 SQL fixture, actual source room commands and observed random reward; Actions only"]
    fn actual_source_ordinary_three_cards_native_tcp_and_idle() {
        let source = source();
        let game = &source["Game"];
        let account: AccountRecord =
            serde_json::from_value(game["InitialAccount"].clone()).unwrap();
        let families = game["OrdinaryThreeCardNetwork"]["Cases"]
            .as_array()
            .unwrap();
        let pools = game["OrdinaryThreeCardUi"]["Metadata"]["CardPools"]
            .as_array()
            .unwrap();
        let store = Arc::new(store());
        let mut db = sql();
        let (mut kills, mut manual, mut idle) = (0, 0, 0);
        assert!(families.len() >= 2);
        for (variant, family) in families.iter().take(2).enumerate() {
            let origin = &family["EntrySeed"];
            let id = origin["SelectedId"].as_u64().unwrap() as u16;
            let row = origin["Rows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["Id"] == id)
                .unwrap();
            seed(
                &mut db,
                &account,
                &json!({"PhysicalBeforeRow":row,"SourceOwnerRoster":origin["Rows"],"BeforeRevision":origin["Revision"],"BeforeWorld":origin["World"],"BeforeDocumentRevision":origin["DocumentRevision"],"MailboxBefore":origin["Mailbox"]}),
            );
            let now_ticks = family["Commands"][0]["NowTicks"].as_i64().unwrap();
            let now = ((now_ticks - 621_355_968_000_000_000) / 10_000) as u64;
            let clock = Arc::new(Clock(AtomicU64::new(now)));
            let pending = Arc::new(PendingLogins::default());
            let auth = AuthService::new(store.clone(), pending.clone());
            assert_eq!(auth.login(&serde_json::to_vec(&json!({"account":account.id,"password":synthetic_fixture::login_secret(),"mac":"aabbccddee77"})).unwrap(), now).unwrap().status, 200);
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let host = NativeGameServer::start_with_clock(
                listener,
                store.clone(),
                pending,
                NativeGameConfig {
                    public_address: Ipv4Addr::LOCALHOST,
                    relay_port: 20181,
                    roster_slots: 50,
                },
                clock.clone(),
            )
            .unwrap();
            let stream = TcpStream::connect(address).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(15)))
                .unwrap();
            stream.set_nodelay(true).unwrap();
            let mut peer = Peer {
                stream,
                incoming: 0,
                outgoing: 0,
            };
            assert_eq!(packet_key(&peer.read()), (1, 1));
            let mut login = vec![0; 8];
            login.extend(b"aabbccddee77");
            peer.command(585, &login);
            peer.command(8, &[]);
            let setup = family["Setup"].as_array().unwrap();
            assert_eq!(setup[0]["Opcode"], 4);
            assert_eq!(
                require(
                    &peer.command(
                        4,
                        &STANDARD.decode(setup[0]["Body"].as_str().unwrap()).unwrap()
                    ),
                    1,
                    4
                )[0],
                1
            );
            peer.command(1715, &[]);
            // Reach the ordinary entrance using actual movement requests; the
            // direct source component oracle sets this location explicitly.
            peer.command(36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5]);
            peer.command(35, &[194, 1, 74, 1, 2, 0, 0]);
            peer.command(36, &[38, 0, 0, 0, 2, 44, 1, 250, 0, 5]);
            let mut frozen = None;
            for step in setup.iter().skip(2) {
                let op = step["Opcode"].as_u64().unwrap() as u16;
                let body = STANDARD.decode(step["Body"].as_str().unwrap()).unwrap();
                let before = read_row(&mut db, id);
                let frames = peer.command(op, &body);
                match op {
                    16 => assert_eq!(require(&frames, 1, 16)[0], 1),
                    39 => {
                        require(&frames, 0, 38);
                        require(&frames, 0, 37);
                        kills += 1;
                    }
                    46 => {
                        let reward = require(&frames, 0, 35);
                        let keys: Vec<_> = frames.iter().map(|f| packet_key(f)).collect();
                        let find = |key| keys.iter().position(|v| *v == key).unwrap();
                        assert!(find((0, 34)) < find((0, 37)) && find((0, 37)) < find((0, 35)));
                        let number = |offset: usize| {
                            u32::from_le_bytes(reward[offset..offset + 4].try_into().unwrap())
                        };
                        let draw = (number(168), number(188), number(164));
                        let pool =
                            &pools.iter().find(|p| p["Level"] == before.level).unwrap()["Items"];
                        assert!(pool.as_array().unwrap().contains(&json!(draw.0)));
                        assert!(pool.as_array().unwrap().contains(&json!(draw.1)));
                        assert!(
                            (u32::from(before.level) * 170..=u32::from(before.level) * 230)
                                .contains(&draw.2)
                        );
                        assert_eq!(number(199), 4000);
                        frozen = Some(draw);
                    }
                    69 => assert_eq!(require(&frames, 1, 69)[0], 1),
                    70 => assert_eq!(require(&frames, 1, 70)[0], 1),
                    37 | 45 => {}
                    _ => panic!("unknown real source setup C{op}"),
                }
            }
            let (free, paid, amount) = frozen.unwrap();
            let before = read_row(&mut db, id);
            if variant == 0 {
                let frames = peer.command(71, &[0]);
                assert_eq!(require(&frames, 1, 71)[0], 1);
                let after = read_row(&mut db, id);
                assert_eq!(gold(&after), gold(&before) + i64::from(amount));
                assert_eq!(item_count(&after, free), item_count(&before, free) + 1);
                assert_eq!(require(&peer.command(71, &[0]), 1, 71)[0], 1);
                assert_eq!(
                    read_row(&mut db, id),
                    after,
                    "free replay never repeats assets"
                );
                assert_eq!(require(&peer.command(71, &[1, 1]), 1, 71)[0], 1);
                let bought = read_row(&mut db, id);
                assert_eq!(gold(&bought), gold(&after) - 4000);
                assert_eq!(item_count(&bought, paid), item_count(&after, paid) + 1);
                let returned = peer.command(72, &[1, 1]);
                assert_eq!(require(&returned, 1, 72), &[1, 1, 1]);
                assert_eq!(require(&returned, 1, 42)[0], 1);
                assert!(
                    returned
                        .iter()
                        .position(|f| packet_key(f) == (1, 72))
                        .unwrap()
                        < returned
                            .iter()
                            .position(|f| packet_key(f) == (1, 42))
                            .unwrap()
                );
                manual += 1;
            } else {
                // No command is sent to trigger this grant. The same server
                // socket's idle loop reads the trusted wall-clock advancement.
                clock.0.fetch_add(9000, Ordering::SeqCst);
                let mut frames = Vec::new();
                loop {
                    let frame = peer.read();
                    let sent = packet_key(&frame) == (1, 71);
                    assert!(
                        !matches!(packet_key(&frame), (0, 1337) | (0, 1763) | (0, 1765)),
                        "idle auto cannot run the common command suffix"
                    );
                    frames.push(frame);
                    assert!(frames.len() < 32);
                    if sent {
                        break;
                    }
                }
                assert_eq!(require(&frames, 1, 71)[0], 1);
                let after = read_row(&mut db, id);
                assert_eq!(gold(&after), gold(&before) + i64::from(amount));
                assert_eq!(item_count(&after, free), item_count(&before, free) + 1);
                assert_eq!(require(&peer.command(42, &[]), 1, 42)[0], 1);
                idle += 1;
            }
            peer.command(1715, &[]);
            drop(peer);
            host.stop();
        }
        assert_eq!((kills, manual, idle), (64, 1, 1));
        println!(
            "NATIVE_ORDINARY3_CARD_HOST_TCP_PASS kills={kills} manual={manual} idle={idle} real-native-reader=true observed-random-source-pool=true actual-mysql=true no-synthetic-heartbeat=true"
        );
    }

    fn no_idle_frames(peer: &Peer, reason: &str) {
        peer.stream
            .set_read_timeout(Some(Duration::from_millis(750)))
            .unwrap();
        let received = peer.stream.peek(&mut [0]);
        peer.stream
            .set_read_timeout(Some(Duration::from_secs(15)))
            .unwrap();
        assert!(
            matches!(received,Err(error) if matches!(error.kind(),io::ErrorKind::TimedOut|io::ErrorKind::WouldBlock)),
            "{reason}: real socket emitted bytes or disconnected"
        );
    }

    fn require_asset_delta(
        before: &CharacterRecord,
        after: &CharacterRecord,
        item: u32,
        amount: u32,
    ) {
        assert_eq!(gold(after), gold(before) + i64::from(amount));
        assert_eq!(item_count(after, item), item_count(before, item) + 1);
    }

    #[test]
    #[ignore = "real native TCP direct C42 unopened cards, C16 silent gate, failed idle SQL trigger and timed retry; Actions only"]
    fn actual_source_ordinary_three_card_exit_and_idle_retry_real_tcp() {
        let source = source();
        let game = &source["Game"];
        let families = game["OrdinaryThreeCardNetwork"]["BoundaryCases"]
            .as_array()
            .unwrap();
        let pools = game["OrdinaryThreeCardUi"]["Metadata"]["CardPools"]
            .as_array()
            .unwrap();
        let account: AccountRecord =
            serde_json::from_value(game["InitialAccount"].clone()).unwrap();
        let store = Arc::new(store());
        let mut db = sql();
        let mut kills = 0;
        for family in families {
            let origin = &family["EntrySeed"];
            let id = origin["SelectedId"].as_u64().unwrap() as u16;
            let row = origin["Rows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["Id"] == id)
                .unwrap();
            seed(
                &mut db,
                &account,
                &json!({"PhysicalBeforeRow":row,"SourceOwnerRoster":origin["Rows"],"BeforeRevision":origin["Revision"],"BeforeWorld":origin["World"],"BeforeDocumentRevision":origin["DocumentRevision"],"MailboxBefore":origin["Mailbox"]}),
            );
            let steps = family["Commands"].as_array().unwrap();
            let now = ((steps[0]["NowTicks"].as_i64().unwrap() - 621_355_968_000_000_000) / 10_000)
                as u64;
            let clock = Arc::new(Clock(AtomicU64::new(now)));
            let pending = Arc::new(PendingLogins::default());
            let auth = AuthService::new(store.clone(), pending.clone());
            assert_eq!(auth.login(&serde_json::to_vec(&json!({"account":account.id,"password":synthetic_fixture::login_secret(),"mac":"aabbccddee77"})).unwrap(),now).unwrap().status,200);
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let host = NativeGameServer::start_with_clock(
                listener,
                store.clone(),
                pending,
                NativeGameConfig {
                    public_address: Ipv4Addr::LOCALHOST,
                    relay_port: 20181,
                    roster_slots: 50,
                },
                clock.clone(),
            )
            .unwrap();
            let stream = TcpStream::connect(address).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(15)))
                .unwrap();
            stream.set_nodelay(true).unwrap();
            let mut peer = Peer {
                stream,
                incoming: 0,
                outgoing: 0,
            };
            assert_eq!(packet_key(&peer.read()), (1, 1));
            let mut login = vec![0; 8];
            login.extend(b"aabbccddee77");
            peer.command(585, &login);
            peer.command(8, &[]);
            let setup = family["Setup"].as_array().unwrap();
            assert_eq!(setup[0]["Opcode"], 4);
            assert_eq!(
                require(
                    &peer.command(
                        4,
                        &STANDARD.decode(setup[0]["Body"].as_str().unwrap()).unwrap()
                    ),
                    1,
                    4
                )[0],
                1
            );
            peer.command(1715, &[]);
            peer.command(36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5]);
            peer.command(35, &[194, 1, 74, 1, 2, 0, 0]);
            peer.command(36, &[38, 0, 0, 0, 2, 44, 1, 250, 0, 5]);
            let mut frozen = None;
            for step in setup.iter().skip(2) {
                let op = step["Opcode"].as_u64().unwrap() as u16;
                let body = STANDARD.decode(step["Body"].as_str().unwrap()).unwrap();
                let before = read_row(&mut db, id);
                let frames = peer.command(op, &body);
                match op {
                    16 => assert_eq!(require(&frames, 1, 16)[0], 1),
                    39 => {
                        require(&frames, 0, 38);
                        require(&frames, 0, 37);
                        kills += 1;
                    }
                    46 => {
                        let reward = require(&frames, 0, 35);
                        let number = |offset: usize| {
                            u32::from_le_bytes(reward[offset..offset + 4].try_into().unwrap())
                        };
                        let item = number(168);
                        let amount = number(164);
                        let pool =
                            &pools.iter().find(|p| p["Level"] == before.level).unwrap()["Items"];
                        assert!(pool.as_array().unwrap().contains(&json!(item)));
                        assert!(
                            (u32::from(before.level) * 170..=u32::from(before.level) * 230)
                                .contains(&amount)
                        );
                        frozen = Some((item, amount));
                    }
                    69 => assert_eq!(require(&frames, 1, 69)[0], 1),
                    70 => assert_eq!(require(&frames, 1, 70)[0], 1),
                    37 | 45 => {}
                    _ => panic!("unexpected boundary setup C{op}"),
                }
            }
            let (free, amount) = frozen.unwrap();
            let before = read_row(&mut db, id);
            let before_snapshot = store.account_snapshot(&account.id).unwrap();
            let before_document = document(&mut db);
            if family["Variant"] == 0 {
                assert!(
                    !setup
                        .iter()
                        .any(|step| step["Opcode"] == 69 || step["Opcode"] == 70),
                    "never opened result layout"
                );
                assert_eq!(steps[0]["Frames"], json!([]));
                assert!(
                    peer.command(16, &[3, 0, 0, 0, 0]).is_empty(),
                    "valid C16 in ordinary Dungeon remains silent"
                );
                assert_eq!(read_row(&mut db, id), before);
                let denied = store.account_snapshot(&account.id).unwrap();
                assert_eq!(denied.revision, before_snapshot.revision);
                assert_eq!(denied.globals, before_snapshot.globals);
                assert_eq!(document(&mut db), before_document);
                let exit = peer.command(42, &[]);
                let keys = exit
                    .iter()
                    .map(|frame| packet_key(frame))
                    .collect::<Vec<_>>();
                let card = keys.iter().position(|key| *key == (1, 71)).unwrap();
                let ack = keys.iter().position(|key| *key == (1, 42)).unwrap();
                assert!(card < ack);
                assert!(!keys.contains(&(1, 72)));
                assert!(keys[..card].iter().filter(|k| **k == (0, 14)).count() >= 2);
                assert_eq!(require(&exit, 1, 42)[0], 1);
                let after = read_row(&mut db, id);
                require_asset_delta(&before, &after, free, amount);
                let actual_writes = store.account_snapshot(&account.id).unwrap().revision
                    - before_snapshot.revision;
                let source_writes = steps[1]["After"]["Revision"].as_i64().unwrap()
                    - steps[1]["Before"]["Revision"].as_i64().unwrap();
                assert_eq!(actual_writes, source_writes);
                let returned = peer.command(42, &[]);
                assert!(!returned.iter().any(|f| packet_key(f) == (1, 71)));
                assert_eq!(gold(&read_row(&mut db, id)), gold(&after));
                assert_eq!(
                    item_count(&read_row(&mut db, id), free),
                    item_count(&after, free)
                );
            } else {
                assert!(setup.iter().any(|step| step["Opcode"] == 70));
                let mut probe = IdleProbe::new();
                probe.enable();
                clock.0.fetch_add(9000, Ordering::SeqCst);
                let deadline = Instant::now() + Duration::from_secs(10);
                let expected_attempts = steps[0]["AttemptsAfter"].as_u64().unwrap();
                assert_eq!(expected_attempts, 1);
                while probe.attempts() < expected_attempts {
                    assert!(
                        Instant::now() < deadline,
                        "idle reached original asset SQL failure without a client command"
                    );
                    std::thread::sleep(Duration::from_millis(20));
                }
                no_idle_frames(&peer, "failed idle no client ACK");
                assert_eq!(probe.attempts(), expected_attempts);
                assert_eq!(read_row(&mut db, id), before);
                let failed = store.account_snapshot(&account.id).unwrap();
                assert_eq!(failed.revision, before_snapshot.revision);
                assert_eq!(failed.globals, before_snapshot.globals);
                assert_eq!(document(&mut db), before_document);
                probe.disable();
                clock.0.fetch_add(4999, Ordering::SeqCst);
                no_idle_frames(&peer, "one millisecond before retry deadline");
                assert_eq!(read_row(&mut db, id), before);
                assert_eq!(
                    store.account_snapshot(&account.id).unwrap().revision,
                    before_snapshot.revision
                );
                clock.0.fetch_add(1, Ordering::SeqCst);
                let mut granted = Vec::new();
                loop {
                    let frame = peer.read();
                    let done = packet_key(&frame) == (1, 71);
                    granted.push(frame);
                    assert!(granted.len() < 32);
                    if done {
                        break;
                    }
                }
                let source_keys = steps[2]["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| packet_key(&STANDARD.decode(p.as_str().unwrap()).unwrap()))
                    .collect::<Vec<_>>();
                assert_eq!(
                    granted.iter().map(|f| packet_key(f)).collect::<Vec<_>>(),
                    source_keys,
                    "idle emits only original core frames"
                );
                assert_eq!(require(&granted, 1, 71)[0], 1);
                let saved = read_row(&mut db, id);
                require_asset_delta(&before, &saved, free, amount);
                let revision = store.account_snapshot(&account.id).unwrap().revision;
                let source_writes = steps[2]["After"]["Revision"].as_i64().unwrap()
                    - steps[2]["Before"]["Revision"].as_i64().unwrap();
                assert_eq!(revision - before_snapshot.revision, source_writes);
                clock.0.fetch_add(6000, Ordering::SeqCst);
                no_idle_frames(&peer, "subsequent idle cannot grant twice");
                assert_eq!(read_row(&mut db, id), saved);
                assert_eq!(
                    store.account_snapshot(&account.id).unwrap().revision,
                    revision
                );
                assert_eq!(probe.attempts(), 1);
                assert_eq!(require(&peer.command(42, &[]), 1, 42)[0], 1);
            }
            drop(peer);
            host.stop();
        }
        assert_eq!(kills, 64);
        println!(
            "NATIVE_ORDINARY3_CARD_BOUNDARY_TCP_PASS kills={kills} C16-in-dungeon-silent=true C42-before-layout-grants=true actual-idle-SQL-attempt=1 failed-idle-silent=true retry-at-5s=true no-double-grant=true"
        );
    }

    fn connect_roster_peer(
        address: std::net::SocketAddr,
        auth: &AuthService<NativeMysqlStore>,
        account: &AccountRecord,
        now: u64,
    ) -> (Peer, Vec<Vec<u8>>) {
        assert_eq!(
            auth.login(
                &serde_json::to_vec(
                    &json!({"account":account.id,"password":synthetic_fixture::login_secret(),"mac":"aabbccddee77"})
                )
                .unwrap(),
                now
            )
            .unwrap()
            .status,
            200
        );
        let stream = TcpStream::connect(address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(15)))
            .unwrap();
        stream.set_nodelay(true).unwrap();
        let mut peer = Peer {
            stream,
            incoming: 0,
            outgoing: 0,
        };
        assert_eq!(packet_key(&peer.read()), (1, 1));
        let mut login = vec![0; 8];
        login.extend(b"aabbccddee77");
        peer.command(585, &login);
        let roster = peer.command(8, &[]);
        (peer, roster)
    }
    fn connect_mail_peer(
        address: std::net::SocketAddr,
        auth: &AuthService<NativeMysqlStore>,
        account: &AccountRecord,
        now: u64,
        select: &[u8],
    ) -> (Peer, Vec<Vec<u8>>) {
        let (mut peer, _) = connect_roster_peer(address, auth, account, now);
        let frames = peer.command(4, select);
        assert_eq!(require(&frames, 1, 4)[0], 1);
        (peer, frames)
    }
    fn matching_card_mails(doc: &Value, id: u16) -> Vec<Value> {
        doc["Mails"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|m| m["ToCharId"] == id && m["Title"] == "地下城通关奖励")
            .cloned()
            .collect()
    }
    struct MailProbe(Conn);
    impl MailProbe {
        fn new(id: u16, variant: u64) -> Self {
            let mut conn = sql();
            for name in [
                "card_mail_relog_doc",
                "card_mail_relog_insert",
                "card_mail_relog_confirm",
            ] {
                conn.query_drop(format!("DROP TRIGGER IF EXISTS {name}"))
                    .unwrap();
            }
            conn.query_drop("DROP TABLE IF EXISTS card_mail_attempts")
                .unwrap();
            conn.query_drop("CREATE TABLE card_mail_attempts(marker INT NOT NULL) ENGINE=MyISAM")
                .unwrap();
            if variant == 0 {
                for (name, action) in [
                    ("card_mail_relog_doc", "UPDATE"),
                    ("card_mail_relog_insert", "INSERT"),
                ] {
                    conn.query_drop(format!("CREATE TRIGGER {name} BEFORE {action} ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN INSERT INTO card_mail_attempts VALUES(1); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='card document failure'; END IF; END")).unwrap();
                }
            } else {
                conn.query_drop(format!("CREATE TRIGGER card_mail_relog_confirm BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND JSON_CONTAINS_PATH(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'one','$.pending_story_card_mail')=1 AND JSON_CONTAINS_PATH(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'one','$.pending_story_card_mail')=0 THEN INSERT INTO card_mail_attempts VALUES(1); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='card confirmation failure'; END IF; END")).unwrap();
            }
            Self(conn)
        }
        fn attempts(&mut self) -> u64 {
            self.0
                .query_first("SELECT COUNT(*) FROM card_mail_attempts")
                .unwrap()
                .unwrap()
        }
    }
    impl Drop for MailProbe {
        fn drop(&mut self) {
            for name in [
                "card_mail_relog_doc",
                "card_mail_relog_insert",
                "card_mail_relog_confirm",
            ] {
                let _ = self.0.query_drop(format!("DROP TRIGGER IF EXISTS {name}"));
            }
            let _ = self.0.query_drop("DROP TABLE IF EXISTS card_mail_attempts");
        }
    }

    #[test]
    #[ignore = "actual full bag card reservation, SQL doc/confirm rejection and restart/relog; Actions only"]
    fn actual_source_ordinary_three_card_mail_relog_real_tcp() {
        let source = source();
        let game = &source["Game"];
        let families = game["OrdinaryThreeCardNetwork"]["MailCases"]
            .as_array()
            .unwrap();
        let account: AccountRecord =
            serde_json::from_value(game["InitialAccount"].clone()).unwrap();
        let mut db = sql();
        let store = Arc::new(store());
        let mut kills = 0;
        for family in families {
            let variant = family["Variant"].as_u64().unwrap();
            let origin = &family["EntrySeed"];
            let id = origin["SelectedId"].as_u64().unwrap() as u16;
            let row = origin["Rows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["Id"] == id)
                .unwrap();
            seed(
                &mut db,
                &account,
                &json!({"PhysicalBeforeRow":row,"SourceOwnerRoster":origin["Rows"],"BeforeRevision":origin["Revision"],"BeforeWorld":origin["World"],"BeforeDocumentRevision":origin["DocumentRevision"],"MailboxBefore":origin["Mailbox"]}),
            );
            let steps = family["Commands"].as_array().unwrap();
            let now = ((steps[0]["NowTicks"].as_i64().unwrap() - 621_355_968_000_000_000) / 10_000)
                as u64;
            let clock = Arc::new(Clock(AtomicU64::new(now)));
            let pending = Arc::new(PendingLogins::default());
            let auth = AuthService::new(store.clone(), pending.clone());
            let start = || {
                let listener = TcpListener::bind("127.0.0.1:0").unwrap();
                let address = listener.local_addr().unwrap();
                let host = NativeGameServer::start_with_clock(
                    listener,
                    store.clone(),
                    pending.clone(),
                    NativeGameConfig {
                        public_address: Ipv4Addr::LOCALHOST,
                        relay_port: 20181,
                        roster_slots: 50,
                    },
                    clock.clone(),
                )
                .unwrap();
                (address, host)
            };
            let setup = family["Setup"].as_array().unwrap();
            let select = STANDARD.decode(setup[0]["Body"].as_str().unwrap()).unwrap();
            let (address, host) = start();
            let (mut peer, _) = connect_mail_peer(address, &auth, &account, now, &select);
            peer.command(1715, &[]);
            peer.command(36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5]);
            peer.command(35, &[194, 1, 74, 1, 2, 0, 0]);
            peer.command(36, &[38, 0, 0, 0, 2, 44, 1, 250, 0, 5]);
            let mut frozen = None;
            for step in setup.iter().skip(2) {
                let op = step["Opcode"].as_u64().unwrap() as u16;
                let body = STANDARD.decode(step["Body"].as_str().unwrap()).unwrap();
                let frames = peer.command(op, &body);
                match op {
                    16 => assert_eq!(require(&frames, 1, 16)[0], 1),
                    39 => {
                        require(&frames, 0, 38);
                        require(&frames, 0, 37);
                        kills += 1;
                    }
                    46 => {
                        let reward = require(&frames, 0, 35);
                        let num = |offset: usize| {
                            u32::from_le_bytes(reward[offset..offset + 4].try_into().unwrap())
                        };
                        frozen = Some((num(168), num(164)));
                    }
                    69 | 70 => assert_eq!(require(&frames, 1, op)[0], 1),
                    45 | 37 => {}
                    _ => panic!("unexpected source mail setup C{op}"),
                }
            }
            let (free, amount) = frozen.unwrap();
            let before = read_row(&mut db, id);
            let inventory = before.state().unwrap()["inventory"].clone();
            for slot in 9..=40 {
                assert!(
                    inventory
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|entry| entry[0] == slot)
                );
            }
            let doc_before = document(&mut db);
            let mut probe = MailProbe::new(id, variant);
            let paid = peer.command(71, &[0]);
            assert_eq!(require(&paid, 1, 71)[0], 1);
            assert_eq!(probe.attempts(), 1);
            let reserved = read_row(&mut db, id);
            let state = reserved.state().unwrap();
            assert_eq!(state["inventory"], inventory);
            assert_eq!(gold(&reserved), gold(&before) + i64::from(amount));
            let queue = state["pending_story_card_mail"].as_object().unwrap();
            assert_eq!(queue.len(), 1);
            let (receipt, value) = queue.iter().next().unwrap();
            assert_eq!(*value, json!(free));
            assert_eq!(state["dungeon_reward_receipts"][receipt.as_str()], true);
            let marker = format!("{}/{}/{}", account.id, id, receipt);
            let doc_partial = document(&mut db);
            let source_delta = steps[0]["After"]["DocumentRevision"].as_i64().unwrap()
                - steps[0]["Before"]["DocumentRevision"].as_i64().unwrap();
            assert_eq!(source_delta, variant as i64);
            assert_eq!(doc_partial.revision - doc_before.revision, source_delta);
            let partial = doc_partial.document.as_ref().unwrap_or(&Value::Null);
            assert_eq!(matching_card_mails(partial, id).len(), variant as usize);
            if variant == 1 {
                assert!(
                    partial["StoryCardDeliveries"]
                        .as_array()
                        .unwrap()
                        .contains(&json!(marker))
                );
            }
            let replay = peer.command(71, &[0]);
            assert_eq!(require(&replay, 1, 71)[0], 1);
            assert_eq!(probe.attempts(), 1);
            assert_eq!(read_row(&mut db, id), reserved);
            assert_eq!(document(&mut db), doc_partial);
            drop(peer);
            host.stop();
            drop(probe);
            // True process cache boundary: new NativeGameServer instance.
            let (address, host) = start();
            let (peer, frames) = connect_mail_peer(address, &auth, &account, now, &select);
            let after = read_row(&mut db, id);
            let after_state = after.state().unwrap();
            assert!(after_state.get("pending_story_card_mail").is_none());
            assert_eq!(
                after_state["dungeon_reward_receipts"][receipt.as_str()],
                true
            );
            assert_eq!(gold(&after), gold(&reserved));
            assert_eq!(after_state["inventory"], inventory);
            let recovered = document(&mut db);
            let source_recovery_delta = steps[2]["After"]["DocumentRevision"].as_i64().unwrap()
                - steps[2]["Before"]["DocumentRevision"].as_i64().unwrap();
            assert_eq!(source_recovery_delta, 1 - variant as i64);
            assert_eq!(
                recovered.revision - doc_partial.revision,
                source_recovery_delta
            );
            let recovered_doc = recovered.document.as_ref().unwrap();
            let mails = matching_card_mails(recovered_doc, id);
            assert_eq!(mails.len(), 1);
            let mail = &mails[0];
            let source_mail = matching_card_mails(&steps[2]["After"]["Mailbox"], id);
            assert_eq!(source_mail.len(), 1);
            for key in [
                "ToCharId",
                "ToAccount",
                "Sender",
                "Title",
                "Body",
                "Gold",
                "Cera",
            ] {
                assert_eq!(mail[key], source_mail[0][key], "{key}");
            }
            assert_eq!(mail["Items"].as_array().unwrap().len(), 1);
            assert_eq!(mail["Items"][0]["ItemId"], free);
            assert_eq!(mail["Items"][0]["Count"], 1);
            assert!(
                recovered_doc["StoryCardDeliveries"]
                    .as_array()
                    .unwrap()
                    .contains(&json!(marker))
            );
            // Source sends the new-mail alarm before the TownBurst area frame
            // only when the delivery itself actually writes the document.
            let alarm_before_area = |keys: &[(u8, u16)]| {
                let area = keys.iter().position(|key| *key == (0, 23)).unwrap();
                keys[..area].iter().filter(|key| **key == (0, 99)).count()
            };
            let source_keys = steps[2]["Frames"]
                .as_array()
                .unwrap()
                .iter()
                .map(|frame| packet_key(&STANDARD.decode(frame.as_str().unwrap()).unwrap()))
                .collect::<Vec<_>>();
            let native_keys = frames
                .iter()
                .map(|frame| packet_key(frame))
                .collect::<Vec<_>>();
            assert_eq!(
                alarm_before_area(&native_keys),
                alarm_before_area(&source_keys)
            );
            drop(peer);
            host.stop();
            let (address, host) = start();
            let (peer, _) = connect_mail_peer(address, &auth, &account, now, &select);
            assert_eq!(document(&mut db), recovered);
            assert_eq!(gold(&read_row(&mut db, id)), gold(&reserved));
            assert!(
                read_row(&mut db, id)
                    .state()
                    .unwrap()
                    .get("pending_story_card_mail")
                    .is_none()
            );
            drop(peer);
            host.stop();
        }
        assert_eq!(kills, 64);
        println!(
            "NATIVE_ORDINARY3_CARD_MAIL_RELOG_TCP_PASS kills={kills} document-fault=1 confirm-fault=1 fresh-host-relog=true no-double-reward=true stored-mail-attachment=true"
        );
    }

    #[test]
    #[ignore = "original C16 N28/N29/N36 write rejection and real native TCP disconnect, fresh run and durable fatigue; Actions only"]
    fn actual_source_ordinary_entry_transport_tcp() {
        let source = source();
        let game = &source["Game"];
        let families = game["OrdinaryThreeCardNetwork"]["EntryTransport"]
            .as_array()
            .unwrap();
        assert_eq!(families.len(), 3);
        let account: AccountRecord =
            serde_json::from_value(game["InitialAccount"].clone()).unwrap();
        let store = Arc::new(store());
        let mut db = sql();
        let mut observed = std::collections::BTreeSet::new();
        for family in families {
            let rejection = family["Reject"].as_u64().unwrap() as u16;
            assert!(observed.insert(rejection));
            let origin = &family["EntrySeed"];
            let id = origin["SelectedId"].as_u64().unwrap() as u16;
            let row = origin["Rows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["Id"] == id)
                .unwrap();
            seed(
                &mut db,
                &account,
                &json!({"PhysicalBeforeRow":row,"SourceOwnerRoster":origin["Rows"],"BeforeRevision":origin["Revision"],"BeforeWorld":origin["World"],"BeforeDocumentRevision":origin["DocumentRevision"],"MailboxBefore":origin["Mailbox"]}),
            );
            let now = family["Now"].as_u64().unwrap();
            let steps = family["Steps"].as_array().unwrap();
            let select = STANDARD.decode(steps[0]["Body"].as_str().unwrap()).unwrap();
            let start = |time| {
                let listener = TcpListener::bind("127.0.0.1:0").unwrap();
                let address = listener.local_addr().unwrap();
                let pending = Arc::new(PendingLogins::default());
                let auth = AuthService::new(store.clone(), pending.clone());
                let host = NativeGameServer::start_with_clock(
                    listener,
                    store.clone(),
                    pending,
                    NativeGameConfig {
                        public_address: Ipv4Addr::LOCALHOST,
                        relay_port: 20181,
                        roster_slots: 50,
                    },
                    Arc::new(Clock(AtomicU64::new(time))),
                )
                .unwrap();
                let (peer, _) = connect_mail_peer(address, &auth, &account, time, &select);
                (peer, host)
            };
            let fatigue = |row: &CharacterRecord| row.state().unwrap()["fatigue"].as_i64().unwrap();
            let expected_frames = |step: &Value| {
                step["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                    .collect::<Vec<_>>()
            };
            let mut connection = Some(start(now));
            let mut consumed = 0;
            let mut last_fatigue = None;
            for step in steps.iter().skip(1) {
                let name = step["Name"].as_str().unwrap();
                let op = step["Opcode"].as_u64().unwrap() as u16;
                let body = STANDARD.decode(step["Body"].as_str().unwrap()).unwrap();
                let expected = expected_frames(step);
                println!("entry transport N{rejection} {name}");
                if matches!(name, "restart-select" | "final-select") {
                    if let Some((peer, host)) = connection.take() {
                        drop(peer);
                        host.stop();
                    }
                    let before = read_row(&mut db, id);
                    let before_document = document(&mut db);
                    connection = Some(start(
                        now + if name == "restart-select" { 1000 } else { 2000 },
                    ));
                    let after = read_row(&mut db, id);
                    assert_eq!(fatigue(&after), fatigue(&before));
                    assert_eq!(last_fatigue, Some(fatigue(&after)));
                    assert_eq!(fatigue(&after), step["After"]["Fatigue"].as_i64().unwrap());
                    assert_eq!(
                        after.effective_experience().unwrap(),
                        before.effective_experience().unwrap()
                    );
                    assert_eq!(gold(&after), gold(&before));
                    assert_eq!(document(&mut db), before_document);
                    continue;
                }
                let before = read_row(&mut db, id);
                let before_doc = document(&mut db);
                let rev = store.account_snapshot(&account.id).unwrap().revision;
                let (peer, _) = connection.as_mut().unwrap();
                if name == "entry-send-fault" {
                    assert_eq!(step["Rejected"], 1);
                    assert_eq!(step["Error"], "IOException");
                    assert!(expected.iter().all(|f| packet_key(f) != (0, rejection)));
                    let boundary = match rejection {
                        28 => (1, 16),
                        29 => (0, 28),
                        36 => (0, 29),
                        _ => unreachable!(),
                    };
                    peer.send(16, &body);
                    let mut frames = Vec::new();
                    loop {
                        let frame = peer.read();
                        let key = packet_key(&frame);
                        frames.push(frame);
                        if key == boundary {
                            break;
                        }
                        assert!(frames.len() < 128);
                    }
                    // The actual TCP disconnect after the observed prefix is
                    // not a deterministic rejection of a particular OS write.
                    assert_eq!(require(&frames, 1, 16), require(&expected, 1, 16));
                    if rejection > 28 {
                        assert_eq!(require(&frames, 0, 28), require(&expected, 0, 28));
                    }
                    if rejection > 29 {
                        assert_eq!(require(&frames, 0, 29), require(&expected, 0, 29));
                    }
                    peer.stream.shutdown(std::net::Shutdown::Both).unwrap();
                    let (peer, host) = connection.take().unwrap();
                    drop(peer);
                    host.stop();
                    let after = read_row(&mut db, id);
                    assert_eq!(fatigue(&before) - fatigue(&after), 1);
                    assert_eq!(fatigue(&after), step["After"]["Fatigue"].as_i64().unwrap());
                    assert_eq!(
                        store.account_snapshot(&account.id).unwrap().revision - rev,
                        step["After"]["Revision"].as_i64().unwrap()
                            - step["Before"]["Revision"].as_i64().unwrap()
                    );
                    assert_eq!(document(&mut db), before_doc);
                    assert_eq!(
                        after.effective_experience().unwrap(),
                        before.effective_experience().unwrap()
                    );
                    assert_eq!(gold(&after), gold(&before));
                    last_fatigue = Some(fatigue(&after));
                    consumed += 1;
                    continue;
                }
                let frames = peer.command(op, &body);
                let after = read_row(&mut db, id);
                match name {
                    "new-entry" => {
                        for (class, opcode) in [(1, 16), (0, 28), (0, 29), (0, 36)] {
                            assert_eq!(
                                require(&frames, class, opcode),
                                require(&expected, class, opcode)
                            );
                        }
                        assert_eq!(fatigue(&before) - fatigue(&after), 1);
                        assert_eq!(fatigue(&after), step["After"]["Fatigue"].as_i64().unwrap());
                        assert_eq!(
                            store.account_snapshot(&account.id).unwrap().revision - rev,
                            1
                        );
                        assert_eq!(document(&mut db), before_doc);
                        last_fatigue = Some(fatigue(&after));
                        consumed += 1;
                    }
                    "restart-stale-load" | "repeat-entry" | "load" | "repeat-load" => {
                        assert_eq!(
                            frames.iter().map(|f| packet_key(f)).collect::<Vec<_>>(),
                            expected.iter().map(|f| packet_key(f)).collect::<Vec<_>>()
                        );
                        for f in &expected {
                            let (class, opcode) = packet_key(f);
                            assert_eq!(require(&frames, class, opcode), &f[16..]);
                        }
                        assert_eq!(before, after);
                        assert_eq!(store.account_snapshot(&account.id).unwrap().revision, rev);
                        assert_eq!(document(&mut db), before_doc);
                    }
                    "exit" => {
                        assert_eq!(require(&frames, 1, 42), require(&expected, 1, 42));
                        assert_eq!(require(&frames, 0, 23), require(&expected, 0, 23));
                        assert_eq!(fatigue(&after), last_fatigue.unwrap());
                    }
                    "town" | "area" | "movement" | "gate" => {}
                    _ => panic!("unexpected C16 transport step {name}"),
                }
            }
            assert_eq!(consumed, 2);
            let (peer, host) = connection.take().unwrap();
            drop(peer);
            host.stop();
        }
        assert_eq!(observed, std::collections::BTreeSet::from([28, 29, 36]));
        println!(
            "NATIVE_ORDINARY_ENTRY_TRANSPORT_TCP_PASS families=3 source-N28-N29-N36-send-failure=true actual-peer-disconnect-after-ACK16-N28-N29=true durable-entry-payments=6 fresh-run=true stale-and-repeat-no-write=true relog=true"
        );
    }

    #[test]
    #[ignore = "actual 4 ordinary clears: paid affordability/full bag, source ACK71 fault and native TCP close, persistent relog; Actions only"]
    fn actual_source_ordinary_paid_publication_tcp() {
        let source = source();
        let game = &source["Game"];
        let families = game["OrdinaryThreeCardNetwork"]["PaidPublication"]
            .as_array()
            .unwrap();
        assert_eq!(families.len(), 4);
        let account: AccountRecord =
            serde_json::from_value(game["InitialAccount"].clone()).unwrap();
        let store = Arc::new(store());
        let mut db = sql();
        let mut kills = 0;
        let mut ack_faults = 0;
        let mut rejected_paid = 0;
        for family in families {
            let variant = family["Variant"].as_u64().unwrap();
            println!("paid publication variant {variant}");
            let origin = &family["EntrySeed"];
            let id = origin["SelectedId"].as_u64().unwrap() as u16;
            let row = origin["Rows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["Id"] == id)
                .unwrap();
            seed(
                &mut db,
                &account,
                &json!({"PhysicalBeforeRow":row,"SourceOwnerRoster":origin["Rows"],"BeforeRevision":origin["Revision"],"BeforeWorld":origin["World"],"BeforeDocumentRevision":origin["DocumentRevision"],"MailboxBefore":origin["Mailbox"]}),
            );
            let now = family["Now"].as_u64().unwrap();
            let steps = family["Steps"].as_array().unwrap();
            let select = STANDARD.decode(steps[0]["Body"].as_str().unwrap()).unwrap();
            let start = || {
                let listener = TcpListener::bind("127.0.0.1:0").unwrap();
                let address = listener.local_addr().unwrap();
                let pending = Arc::new(PendingLogins::default());
                let auth = AuthService::new(store.clone(), pending.clone());
                let host = NativeGameServer::start_with_clock(
                    listener,
                    store.clone(),
                    pending,
                    NativeGameConfig {
                        public_address: Ipv4Addr::LOCALHOST,
                        relay_port: 20181,
                        roster_slots: 50,
                    },
                    Arc::new(Clock(AtomicU64::new(now))),
                )
                .unwrap();
                let (peer, _) = connect_mail_peer(address, &auth, &account, now, &select);
                (peer, host)
            };
            let has_receipt = |row: &CharacterRecord, prefix: &str| {
                row.state().unwrap()["dungeon_reward_receipts"]
                    .as_object()
                    .is_some_and(|receipts| {
                        receipts
                            .iter()
                            .any(|(key, v)| key.starts_with(prefix) && *v == true)
                    })
            };
            let expected_frames = |step: &Value| {
                step["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                    .collect::<Vec<_>>()
            };
            let mut connection = Some(start());
            let mut frozen = None;
            let mut receipt_count = 0;
            let mut saved_after_card = None;
            let mut saved_document = None;
            for step in steps.iter().skip(1) {
                let name = step["Name"].as_str().unwrap();
                let op = step["Opcode"].as_u64().unwrap() as u16;
                let body = STANDARD.decode(step["Body"].as_str().unwrap()).unwrap();
                let expected = expected_frames(step);
                if name != "kill" {
                    println!("card publication {variant} {name}");
                }
                if name == "restart-select" {
                    if let Some((peer, host)) = connection.take() {
                        drop(peer);
                        host.stop();
                    }
                    let before = read_row(&mut db, id);
                    let before_doc = document(&mut db);
                    connection = Some(start());
                    let after = read_row(&mut db, id);
                    assert_eq!(gold(&after), gold(&before));
                    assert_eq!(
                        after.state().unwrap()["inventory"],
                        before.state().unwrap()["inventory"]
                    );
                    assert_eq!(
                        after.state().unwrap()["dungeon_reward_receipts"],
                        before.state().unwrap()["dungeon_reward_receipts"]
                    );
                    assert_eq!(document(&mut db), before_doc);
                    if let Some(saved) = saved_after_card.as_ref() {
                        assert_eq!(&before, saved);
                    }
                    if let Some(doc) = saved_document.as_ref() {
                        assert_eq!(&document(&mut db), doc);
                    }
                    continue;
                }
                let (peer, _) = connection.as_mut().unwrap();
                let before = read_row(&mut db, id);
                let rev = store.account_snapshot(&account.id).unwrap().revision;
                let before_doc = document(&mut db);
                if name == "ack-send-fault" {
                    let (free, amount, paid, cost) = frozen.unwrap();
                    assert_eq!(step["Rejected"], 1);
                    assert_eq!(step["Error"], "IOException");
                    assert_eq!(step["EmptyAtWrite"], true);
                    let cards = &step["After"]["Cards"]["Round"];
                    assert_eq!(cards["PublishedFree"][id.to_string()], json!([]));
                    assert_eq!(cards["PublishedPaid"][id.to_string()], json!([]));
                    assert!(expected.iter().all(|f| packet_key(f) != (1, 71)));
                    assert_eq!(
                        expected.iter().filter(|f| packet_key(f) == (0, 14)).count(),
                        2
                    );
                    peer.send(71, &body);
                    let mut reward_frames = 0;
                    loop {
                        let frame = peer.read();
                        let key = packet_key(&frame);
                        assert_ne!(
                            key,
                            (1, 71),
                            "actual TCP boundary must observe both asset frames before ACK71"
                        );
                        if key == (0, 14) {
                            reward_frames += 1;
                            if reward_frames == 2 {
                                break;
                            }
                        }
                    }
                    // The real TCP peer disconnects after the two already-paid
                    // asset publications; the OS may have queued ACK71 already.
                    peer.stream.shutdown(std::net::Shutdown::Both).unwrap();
                    let (peer, host) = connection.take().unwrap();
                    drop(peer);
                    host.stop();
                    let after = read_row(&mut db, id);
                    let (item, delta, prefix) = if variant == 2 {
                        (free, i64::from(amount), "card:")
                    } else {
                        (paid, -i64::from(cost), "paid-card:")
                    };
                    assert_eq!(gold(&after) - gold(&before), delta);
                    assert_eq!(item_count(&after, item) - item_count(&before, item), 1);
                    assert!(has_receipt(&after, prefix));
                    assert_eq!(
                        store.account_snapshot(&account.id).unwrap().revision,
                        rev + 1
                    );
                    assert_eq!(document(&mut db), before_doc);
                    saved_document = Some(before_doc);
                    saved_after_card = Some(after);
                    ack_faults += 1;
                    receipt_count += 1;
                    continue;
                }
                let frames = peer.command(op, &body);
                let after = read_row(&mut db, id);
                match name {
                    "entry" => assert_eq!(require(&frames, 1, 16), require(&expected, 1, 16)),
                    "kill" => {
                        require(&frames, 0, 38);
                        require(&frames, 0, 37);
                        kills += 1;
                    }
                    "settle" => {
                        let reward = require(&frames, 0, 35);
                        let num = |offset: usize| {
                            u32::from_le_bytes(reward[offset..offset + 4].try_into().unwrap())
                        };
                        frozen = Some((num(168), num(164), num(188), num(199)));
                        assert_eq!(num(199), 4000);
                    }
                    "scroll" | "layout" => assert_eq!(require(&frames, 1, op)[0], 1),
                    "paid-denied" | "paid-full-after-free" | "old-paid" | "old-free" => {
                        assert_eq!(require(&frames, 1, 71), require(&expected, 1, 71));
                        assert_eq!(before, after);
                        assert_eq!(store.account_snapshot(&account.id).unwrap().revision, rev);
                        assert_eq!(document(&mut db), before_doc);
                        if name.starts_with("paid-") {
                            if variant == 0 {
                                assert_eq!(gold(&before), 3999);
                            }
                            if variant == 1 {
                                for slot in 9..=40 {
                                    assert!(
                                        before.state().unwrap()["inventory"]
                                            .as_array()
                                            .unwrap()
                                            .iter()
                                            .any(|v| v[0] == slot)
                                    );
                                }
                            }
                            assert!(!has_receipt(&after, "paid-card:"));
                            rejected_paid += 1;
                        }
                    }
                    "free-success" => {
                        let (free, amount, _, _) = frozen.unwrap();
                        assert_eq!(require(&frames, 1, 71)[0], 1);
                        assert_eq!(gold(&after) - gold(&before), i64::from(amount));
                        assert!(has_receipt(&after, "card:"));
                        if variant == 0 {
                            assert_eq!(item_count(&after, free) - item_count(&before, free), 1);
                            assert!(gold(&after) >= 4000);
                            assert_eq!(document(&mut db), before_doc);
                        } else {
                            assert_eq!(
                                after.state().unwrap()["inventory"],
                                before.state().unwrap()["inventory"]
                            );
                            let doc = document(&mut db);
                            assert_eq!(doc.revision, before_doc.revision + 1);
                            let mails = matching_card_mails(doc.document.as_ref().unwrap(), id);
                            assert_eq!(mails.len(), 1);
                            assert_eq!(mails[0]["Items"].as_array().unwrap().len(), 1);
                            assert_eq!(mails[0]["Items"][0]["ItemId"], free);
                            assert_eq!(mails[0]["Items"][0]["Count"], 1);
                            assert!(
                                after
                                    .state()
                                    .unwrap()
                                    .get("pending_story_card_mail")
                                    .is_none()
                            );
                        }
                        receipt_count += 1;
                    }
                    "paid-success" => {
                        let (_, _, paid, cost) = frozen.unwrap();
                        assert_eq!(require(&frames, 1, 71)[0], 1);
                        assert_eq!(gold(&before) - gold(&after), i64::from(cost));
                        assert_eq!(item_count(&after, paid) - item_count(&before, paid), 1);
                        assert!(has_receipt(&after, "paid-card:"));
                        assert_eq!(
                            store.account_snapshot(&account.id).unwrap().revision,
                            rev + 1
                        );
                        assert_eq!(document(&mut db), before_doc);
                        receipt_count += 1;
                    }
                    "free-repeat" | "paid-repeat" => {
                        assert_eq!(require(&frames, 1, 71)[0], 1);
                        assert_eq!(before, after);
                        assert_eq!(store.account_snapshot(&account.id).unwrap().revision, rev);
                        assert_eq!(document(&mut db), before_doc);
                    }
                    "town" | "area" | "movement" | "gate" | "load" | "move" => {}
                    _ => panic!("unexpected paid-publication command {name}"),
                }
            }
            assert_eq!(receipt_count, if variant == 0 { 2 } else { 1 });
            let final_row = read_row(&mut db, id);
            assert_eq!(
                final_row.state().unwrap()["dungeon_reward_receipts"]
                    .as_object()
                    .unwrap()
                    .len(),
                receipt_count
            );
            let (peer, host) = connection.take().unwrap();
            drop(peer);
            host.stop();
        }
        assert_eq!(kills, 128);
        assert_eq!(ack_faults, 2);
        assert_eq!(rejected_paid, 3);
        println!(
            "NATIVE_ORDINARY_PAID_PUBLICATION_TCP_PASS families=4 kills=128 wallet-3999-reject-then-paid=true fullbag-paid-no-mail=true free-mail-single=true source-free-paid-ACK71-fault=true real-TCP-close-after-two-N14=true receipt-no-duplicate-relog=true"
        );
    }

    #[test]
    #[ignore = "actual 4 ordinary clears: C46 role/world SQL and N35 failure, C70 owner restore N261 source failure, real TCP relog; Actions only"]
    fn actual_source_ordinary_settlement_recovery_tcp() {
        let source = source();
        let game = &source["Game"];
        let families = game["OrdinaryThreeCardNetwork"]["SettlementRecovery"]
            .as_array()
            .unwrap();
        assert_eq!(families.len(), 4);
        let account: AccountRecord =
            serde_json::from_value(game["InitialAccount"].clone()).unwrap();
        let store = Arc::new(store());
        let mut db = sql();
        let mut kills = 0;
        let mut sql_faults = 0;
        let mut transport_faults = 0;
        let mut reopened = 0;
        for family in families {
            let variant = family["Variant"].as_u64().unwrap();
            let origin = &family["EntrySeed"];
            let id = origin["SelectedId"].as_u64().unwrap() as u16;
            let row = origin["Rows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["Id"] == id)
                .unwrap();
            seed(
                &mut db,
                &account,
                &json!({"PhysicalBeforeRow":row,"SourceOwnerRoster":origin["Rows"],"BeforeRevision":origin["Revision"],"BeforeWorld":origin["World"],"BeforeDocumentRevision":origin["DocumentRevision"],"MailboxBefore":origin["Mailbox"]}),
            );
            let now = family["Now"].as_u64().unwrap();
            let steps = family["Steps"].as_array().unwrap();
            let select = STANDARD.decode(steps[0]["Body"].as_str().unwrap()).unwrap();
            let start = || {
                let listener = TcpListener::bind("127.0.0.1:0").unwrap();
                let address = listener.local_addr().unwrap();
                let pending = Arc::new(PendingLogins::default());
                let auth = AuthService::new(store.clone(), pending.clone());
                let host = NativeGameServer::start_with_clock(
                    listener,
                    store.clone(),
                    pending,
                    NativeGameConfig {
                        public_address: Ipv4Addr::LOCALHOST,
                        relay_port: 20181,
                        roster_slots: 50,
                    },
                    Arc::new(Clock(AtomicU64::new(now))),
                )
                .unwrap();
                let (peer, _) = connect_mail_peer(address, &auth, &account, now, &select);
                (peer, host)
            };
            let frames_of = |step: &Value| {
                step["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                    .collect::<Vec<_>>()
            };
            let mut connection = Some(start());
            let mut frozen = None;
            let mut first_reopened: Option<Vec<u8>> = None;
            let mut final_assets: Option<CharacterRecord> = None;
            for step in steps.iter().skip(1) {
                let name = step["Name"].as_str().unwrap();
                let op = step["Opcode"].as_u64().unwrap() as u16;
                let body = STANDARD.decode(step["Body"].as_str().unwrap()).unwrap();
                let expected = frames_of(step);
                if name != "kill" {
                    println!("settlement recovery {variant} {name}");
                }
                if name == "restart-select" {
                    assert!(connection.is_none());
                    let before = read_row(&mut db, id);
                    let before_doc = document(&mut db);
                    let before_global = store.account_snapshot(&account.id).unwrap();
                    assert_eq!(final_assets.as_ref(), Some(&before));
                    connection = Some(start());
                    let after = read_row(&mut db, id);
                    assert_eq!(gold(&after), gold(&before));
                    assert_eq!(
                        after.effective_experience().unwrap(),
                        before.effective_experience().unwrap()
                    );
                    assert_eq!(
                        after.state().unwrap()["inventory"],
                        before.state().unwrap()["inventory"]
                    );
                    assert_eq!(
                        after.state().unwrap()["dungeon_reward_receipts"],
                        before.state().unwrap()["dungeon_reward_receipts"]
                    );
                    assert_eq!(document(&mut db), before_doc);
                    if variant == 1 {
                        let after_global = store.account_snapshot(&account.id).unwrap();
                        assert_eq!(
                            after_global.globals["AdventureAccounts"][&account.id],
                            before_global.globals["AdventureAccounts"][&account.id]
                        );
                    }
                    continue;
                }
                let before = read_row(&mut db, id);
                let snapshot = store.account_snapshot(&account.id).unwrap();
                let before_doc = document(&mut db);
                let (peer, _) = connection.as_mut().unwrap();
                if name == "settlement-sql-fault" {
                    assert!(expected.is_empty());
                    assert!(!step["Error"].is_null());
                    assert_eq!(step["SqlAttempts"], 1);
                    assert_eq!(step["After"]["Runtime"]["SettlementPublished"], true);
                    assert!(!step["After"]["Cards"]["Round"].is_null());
                    let mut probe = IdleProbe::new();
                    if variant == 0 {
                        probe.enable_role(id);
                    } else {
                        probe.enable();
                    }
                    peer.send(46, &body);
                    let mut byte = [0];
                    match peer.stream.read(&mut byte) {
                        Ok(0) => {}
                        Err(e)
                            if matches!(
                                e.kind(),
                                io::ErrorKind::ConnectionReset | io::ErrorKind::BrokenPipe
                            ) => {}
                        other => {
                            panic!("actual C46 SQL fault must close without result: {other:?}")
                        }
                    }
                    assert_eq!(probe.attempts(), 1);
                    drop(probe);
                    let (peer, host) = connection.take().unwrap();
                    drop(peer);
                    host.stop();
                    let after = read_row(&mut db, id);
                    assert_eq!(after, before);
                    let saved = store.account_snapshot(&account.id).unwrap();
                    assert_eq!(saved.revision, snapshot.revision);
                    assert_eq!(saved.globals, snapshot.globals);
                    assert_eq!(document(&mut db), before_doc);
                    final_assets = Some(after);
                    sql_faults += 1;
                    continue;
                }
                if matches!(name, "settlement-N35-fault" | "layout-N261-fault") {
                    assert_eq!(step["Rejected"], 1);
                    assert_eq!(step["Error"], "IOException");
                    let boundary = if variant == 2 { (0, 37) } else { (1, 70) };
                    if variant == 2 {
                        assert!(expected.iter().any(|f| packet_key(f) == (0, 34)));
                        assert!(expected.iter().all(|f| packet_key(f) != (0, 35)));
                    } else {
                        assert_eq!(
                            expected.iter().map(|f| packet_key(f)).collect::<Vec<_>>(),
                            vec![(1, 70)]
                        );
                        let source_round = &step["After"]["Cards"]["Round"];
                        assert!(source_round["PublishedFree"].get(id.to_string()).is_none());
                        assert!(source_round["PublishedPaid"].get(id.to_string()).is_none());
                        assert_eq!(
                            source_round["FreeOwners"],
                            step["Before"]["Cards"]["Round"]["FreeOwners"]
                        );
                        assert_eq!(
                            source_round["PaidOwners"],
                            step["Before"]["Cards"]["Round"]["PaidOwners"]
                        );
                    }
                    peer.send(op, &body);
                    let mut frames = Vec::new();
                    loop {
                        let frame = peer.read();
                        let key = packet_key(&frame);
                        frames.push(frame);
                        if key == boundary {
                            break;
                        }
                        assert!(frames.len() < 128);
                    }
                    // Actual TCP close after the relevant source prefix, not a
                    // claim that the OS rejected the next particular write.
                    assert_eq!(
                        require(&frames, boundary.0, boundary.1),
                        require(&expected, boundary.0, boundary.1)
                    );
                    peer.stream.shutdown(std::net::Shutdown::Both).unwrap();
                    let (peer, host) = connection.take().unwrap();
                    drop(peer);
                    host.stop();
                    let after = read_row(&mut db, id);
                    if variant == 2 {
                        let delta = step["After"]["RoleExp"].as_u64().unwrap()
                            - step["Before"]["RoleExp"].as_u64().unwrap();
                        assert!(delta > 0);
                        assert_eq!(
                            after.effective_experience().unwrap()
                                - before.effective_experience().unwrap(),
                            delta
                        );
                        assert_eq!(
                            store.account_snapshot(&account.id).unwrap().revision,
                            snapshot.revision + 1
                        );
                    } else {
                        assert_eq!(after, before);
                        assert_eq!(
                            store.account_snapshot(&account.id).unwrap().revision,
                            snapshot.revision
                        );
                    }
                    assert_eq!(document(&mut db), before_doc);
                    final_assets = Some(after);
                    transport_faults += 1;
                    continue;
                }
                let frames = peer.command(op, &body);
                let after = read_row(&mut db, id);
                match name {
                    "entry" => assert_eq!(require(&frames, 1, 16), require(&expected, 1, 16)),
                    "kill" => {
                        require(&frames, 0, 38);
                        require(&frames, 0, 37);
                        kills += 1;
                    }
                    "settle" => {
                        let reward = require(&frames, 0, 35);
                        let num = |offset: usize| {
                            u32::from_le_bytes(reward[offset..offset + 4].try_into().unwrap())
                        };
                        frozen = Some((num(168), num(164), num(188), num(199)));
                        assert_eq!(num(199), 4000);
                        let delta = step["After"]["RoleExp"].as_u64().unwrap()
                            - step["Before"]["RoleExp"].as_u64().unwrap();
                        assert_eq!(
                            after.effective_experience().unwrap()
                                - before.effective_experience().unwrap(),
                            delta
                        );
                    }
                    "scroll" | "layout" => {
                        assert_eq!(require(&frames, 1, op), require(&expected, 1, op))
                    }
                    "free" | "paid" => {
                        let (free, amount, paid, cost) = frozen.unwrap();
                        let (item, delta) = if name == "free" {
                            (free, i64::from(amount))
                        } else {
                            (paid, -i64::from(cost))
                        };
                        assert_eq!(require(&frames, 1, 71)[0], 1);
                        assert_eq!(gold(&after) - gold(&before), delta);
                        assert_eq!(item_count(&after, item) - item_count(&before, item), 1);
                    }
                    "reopen-layout" => {
                        assert_eq!(
                            frames.iter().map(|f| packet_key(f)).collect::<Vec<_>>(),
                            expected.iter().map(|f| packet_key(f)).collect::<Vec<_>>()
                        );
                        for (class, opcode) in [(1, 70), (0, 261)] {
                            assert_eq!(
                                require(&frames, class, opcode),
                                require(&expected, class, opcode)
                            );
                        }
                        let owners = require(&frames, 1, 71);
                        // C70 resends the full two adopted owners. Random reward
                        // IDs are verified against this native round, not copied from C#.
                        let (_, _, paid, _) = frozen.unwrap();
                        assert_eq!(&owners[..8], &[1, 0, 255, 0, 0, 255, 0, 2]);
                        assert_eq!(u32::from_le_bytes(owners[16..20].try_into().unwrap()), paid);
                        assert_eq!(u32::from_le_bytes(owners[20..24].try_into().unwrap()), 1);
                        assert_eq!(owners[24], 0);
                        assert_eq!(&owners[25..], &[255, 255, 0, 0].repeat(6));
                        if let Some(previous) = first_reopened.as_ref() {
                            assert_eq!(owners, previous.as_slice());
                        } else {
                            first_reopened = Some(owners.to_vec());
                        }
                        assert_eq!(before, after);
                        assert_eq!(
                            store.account_snapshot(&account.id).unwrap().revision,
                            snapshot.revision
                        );
                        assert_eq!(document(&mut db), before_doc);
                        reopened += 1;
                    }
                    "old-result" | "old-ui" => {
                        assert_eq!(
                            frames.iter().map(|f| packet_key(f)).collect::<Vec<_>>(),
                            expected.iter().map(|f| packet_key(f)).collect::<Vec<_>>()
                        );
                        if name == "old-ui" {
                            assert_eq!(require(&frames, 1, op), require(&expected, 1, op));
                        }
                        assert_eq!(before, after);
                        assert_eq!(
                            store.account_snapshot(&account.id).unwrap().revision,
                            snapshot.revision
                        );
                        assert_eq!(document(&mut db), before_doc);
                    }
                    "deselect" | "town" | "area" | "movement" | "gate" | "load" | "move" => {}
                    _ => panic!("unexpected settlement recovery step {name}"),
                }
            }
            let (peer, host) = connection.take().unwrap();
            drop(peer);
            host.stop();
        }
        assert_eq!(kills, 128);
        assert_eq!(sql_faults, 2);
        assert_eq!(transport_faults, 2);
        assert_eq!(reopened, 2);
        println!(
            "NATIVE_ORDINARY_SETTLEMENT_RECOVERY_TCP_PASS families=4 kills=128 C46-role-world-SQL-real-EOF=true C46-N35-source-failure-native-close-after-N37=true C70-repeat-frozen-owners=true C70-N261-source-failure-native-close-after-ACK70=true relog-stale-C46-69-70-no-write=true"
        );
    }

    #[test]
    #[ignore = "actual source C30 denominations/guard/SQL and send recovery, Town/Dungeon/C41 and no C44 double use; Actions only"]
    fn actual_source_revival_refill_tcp() {
        let source = source();
        let game = &source["Game"];
        let refill = &game["OrdinaryThreeCardNetwork"]["RevivalRefill"];
        let rules = refill["Rules"].as_array().unwrap();
        assert_eq!(rules.len(), 4);
        for (rule, (item, added)) in
            rules
                .iter()
                .zip([(42, 1), (7180, 1), (7181, 5), (10098140, 0)])
        {
            assert_eq!(rule["Item"], item);
            assert_eq!(rule["Added"], added);
            if added > 0 {
                assert_eq!(rule["Start"], 65);
                assert_eq!(rule["End"], 120);
            }
        }
        let families = refill["Cases"].as_array().unwrap();
        assert_eq!(families.len(), 4);
        let account: AccountRecord =
            serde_json::from_value(game["InitialAccount"].clone()).unwrap();
        let store = Arc::new(store());
        let mut db = sql();
        let mut gained = 0;
        let mut consumed = 0;
        let mut denied = 0;
        let mut sql_faults = 0;
        let mut send_faults = 0;
        for family in families {
            let variant = family["Variant"].as_u64().unwrap();
            let origin = &family["EntrySeed"];
            let id = origin["SelectedId"].as_u64().unwrap() as u16;
            let row = origin["Rows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["Id"] == id)
                .unwrap();
            seed(
                &mut db,
                &account,
                &json!({"PhysicalBeforeRow":row,"SourceOwnerRoster":origin["Rows"],"BeforeRevision":origin["Revision"],"BeforeWorld":origin["World"],"BeforeDocumentRevision":origin["DocumentRevision"],"MailboxBefore":origin["Mailbox"]}),
            );
            let now = family["Now"].as_u64().unwrap();
            let steps = family["Steps"].as_array().unwrap();
            let select = STANDARD.decode(steps[0]["Body"].as_str().unwrap()).unwrap();
            let start = || {
                let listener = TcpListener::bind("127.0.0.1:0").unwrap();
                let address = listener.local_addr().unwrap();
                let pending = Arc::new(PendingLogins::default());
                let auth = AuthService::new(store.clone(), pending.clone());
                let host = NativeGameServer::start_with_clock(
                    listener,
                    store.clone(),
                    pending,
                    NativeGameConfig {
                        public_address: Ipv4Addr::LOCALHOST,
                        relay_port: 20181,
                        roster_slots: 50,
                    },
                    Arc::new(Clock(AtomicU64::new(now))),
                )
                .unwrap();
                let (peer, _) = connect_mail_peer(address, &auth, &account, now, &select);
                (peer, host)
            };
            let frames_of = |step: &Value| {
                step["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                    .collect::<Vec<_>>()
            };
            let assets = |actual: &CharacterRecord, step: &Value| {
                let expected: CharacterRecord =
                    serde_json::from_value(step["After"]["Physical"].clone()).unwrap();
                let a = actual.state().unwrap();
                let b = expected.state().unwrap();
                for key in [
                    "inventory",
                    "inventory_locks",
                    "unsealed",
                    "durability",
                    "equipment_craft",
                    "change_ability",
                    "gold",
                    "dungeon_reward_receipts",
                ] {
                    assert_eq!(
                        a[key], b[key],
                        "refill variant {variant} {} {key}",
                        step["Name"]
                    );
                }
            };
            let mut connection = Some(start());
            let original_pool =
                store.account_snapshot(&account.id).unwrap().globals["AccountFixedMaterials"]
                    [&account.id]
                    .clone();
            if variant == 0 {
                assert_eq!(
                    original_pool["Counts"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_i64().unwrap())
                        .sum::<i64>(),
                    23
                );
                assert!(
                    read_row(&mut db, id).state().unwrap()["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|i| i[0] != 363)
                );
            }
            for step in steps.iter().skip(1) {
                let name = step["Name"].as_str().unwrap();
                let op = step["Opcode"].as_u64().unwrap() as u16;
                let body = STANDARD.decode(step["Body"].as_str().unwrap()).unwrap();
                let expected = frames_of(step);
                println!("revival refill {variant} {name}");
                if name == "restart-select" {
                    if let Some((peer, host)) = connection.take() {
                        drop(peer);
                        host.stop();
                    }
                    let before = read_row(&mut db, id);
                    let doc = document(&mut db);
                    connection = Some(start());
                    let after = read_row(&mut db, id);
                    assets(&after, step);
                    assert_eq!(
                        before.state().unwrap()["inventory"],
                        after.state().unwrap()["inventory"]
                    );
                    assert_eq!(document(&mut db), doc);
                    continue;
                }
                let before = read_row(&mut db, id);
                let snap = store.account_snapshot(&account.id).unwrap();
                let doc = document(&mut db);
                let (peer, _) = connection.as_mut().unwrap();
                if name == "gain-N14-send-fault" {
                    assert_eq!(step["Rejected"], 1);
                    assert_eq!(step["Error"], "IOException");
                    assert_eq!(
                        expected.iter().map(|p| packet_key(p)).collect::<Vec<_>>(),
                        vec![(1, 30)]
                    );
                    peer.send(30, &body);
                    let frame = peer.read();
                    assert_eq!(packet_key(&frame), (1, 30));
                    assert_eq!(&frame[16..], require(&expected, 1, 30));
                    peer.stream.shutdown(std::net::Shutdown::Both).unwrap();
                    let (peer, host) = connection.take().unwrap();
                    drop(peer);
                    host.stop();
                    let after = read_row(&mut db, id);
                    assets(&after, step);
                    assert_eq!(
                        store.account_snapshot(&account.id).unwrap().revision,
                        snap.revision + 1
                    );
                    assert_eq!(document(&mut db), doc);
                    send_faults += 1;
                    gained += 1;
                    continue;
                }
                let frames = if name == "sql-rejected" {
                    let mut probe = IdleProbe::new();
                    probe.enable();
                    let frames = peer.command(op, &body);
                    assert_eq!(probe.attempts(), 1);
                    assert_eq!(step["SqlAttempts"], 1);
                    drop(probe);
                    sql_faults += 1;
                    frames
                } else {
                    peer.command(op, &body)
                };
                let after = read_row(&mut db, id);
                if matches!(op, 30 | 41 | 44 | 40) {
                    assert_eq!(
                        frames
                            .iter()
                            .map(|f| (packet_key(f), &f[16..]))
                            .collect::<Vec<_>>(),
                        expected
                            .iter()
                            .map(|f| (packet_key(f), &f[16..]))
                            .collect::<Vec<_>>(),
                        "{variant}:{name}"
                    );
                    assets(&after, step);
                    let changes = step["After"]["Revision"].as_i64().unwrap()
                        - step["Before"]["Revision"].as_i64().unwrap();
                    assert_eq!(
                        store.account_snapshot(&account.id).unwrap().revision - snap.revision,
                        changes
                    );
                    assert_eq!(document(&mut db), doc);
                    if changes == 0 {
                        assert_eq!(before, after);
                    }
                    if op == 30 {
                        if require(&frames, 1, 30)[0] == 1 {
                            let ack = require(&frames, 1, 30);
                            let add = u32::from_le_bytes(ack[4..8].try_into().unwrap());
                            assert!(matches!(add, 1 | 5));
                            assert_eq!(
                                item_count(&after, 1) - item_count(&before, 1),
                                i64::from(add)
                            );
                            gained += add;
                        } else {
                            denied += 1;
                        }
                    } else if op == 41 {
                        assert_eq!(item_count(&before, 1) - item_count(&after, 1), 1);
                        consumed += 1;
                    }
                    if variant == 0 {
                        assert_eq!(
                            store.account_snapshot(&account.id).unwrap().globals["AccountFixedMaterials"]
                                [&account.id],
                            original_pool
                        );
                        assert!(
                            after.state().unwrap()["inventory"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .all(|i| i[0] != 363)
                        );
                    }
                } else if op == 16 {
                    assert_eq!(require(&frames, 1, 16), require(&expected, 1, 16));
                } else if op == 42 {
                    assert_eq!(require(&frames, 1, 42), require(&expected, 1, 42));
                    assert_eq!(require(&frames, 0, 23), require(&expected, 0, 23));
                }
            }
            let (peer, host) = connection.take().unwrap();
            drop(peer);
            host.stop();
        }
        assert_eq!(gained, 11);
        assert_eq!(consumed, 1);
        assert_eq!(sql_faults, 1);
        assert_eq!(send_faults, 1);
        assert!(denied >= 12);
        println!(
            "NATIVE_REVIVAL_REFILL_TCP_PASS cases=4 C30=42,7180,7181 coins-credit={gained} real-C41-spent={consumed} wrong-C44=true no-undefined-amount=true overflow-and-invalid-slot1-filter=true SQL-retry=true source-N14-fault-real-close-after-ACK30=true relog=true"
        );
    }

    #[test]
    #[ignore = "original ordinary life C40/C41: source legal and rejected real TCP/MySQL, split coins and fixed pool, free boss revival; Actions only"]
    fn actual_source_ordinary_life_revival_tcp() {
        let source = source();
        let game = &source["Game"];
        let families = game["OrdinaryThreeCardNetwork"]["OrdinaryLife"]
            .as_array()
            .unwrap();
        assert_eq!(families.len(), 3);
        let account: AccountRecord =
            serde_json::from_value(game["InitialAccount"].clone()).unwrap();
        let store = Arc::new(store());
        let mut db = sql();
        let mut paid = 0;
        let mut rejected = 0;
        let mut dead_kills = 0;
        let mut free_revives = 0;
        let mut pipeline = 0;
        for family in families {
            let variant = family["Variant"].as_u64().unwrap();
            let origin = &family["EntrySeed"];
            let id = origin["SelectedId"].as_u64().unwrap() as u16;
            let row = origin["Rows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["Id"] == id)
                .unwrap();
            seed(
                &mut db,
                &account,
                &json!({"PhysicalBeforeRow":row,"SourceOwnerRoster":origin["Rows"],"BeforeRevision":origin["Revision"],"BeforeWorld":origin["World"],"BeforeDocumentRevision":origin["DocumentRevision"],"MailboxBefore":origin["Mailbox"]}),
            );
            let now = family["Now"].as_u64().unwrap();
            let steps = family["Steps"].as_array().unwrap();
            let select = STANDARD.decode(steps[0]["Body"].as_str().unwrap()).unwrap();
            let start = || {
                let listener = TcpListener::bind("127.0.0.1:0").unwrap();
                let address = listener.local_addr().unwrap();
                let pending = Arc::new(PendingLogins::default());
                let auth = AuthService::new(store.clone(), pending.clone());
                let host = NativeGameServer::start_with_clock(
                    listener,
                    store.clone(),
                    pending,
                    NativeGameConfig {
                        public_address: Ipv4Addr::LOCALHOST,
                        relay_port: 20181,
                        roster_slots: 50,
                    },
                    Arc::new(Clock(AtomicU64::new(now))),
                )
                .unwrap();
                let (peer, _) = connect_mail_peer(address, &auth, &account, now, &select);
                (peer, host)
            };
            let frames_of = |step: &Value| {
                step["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                    .collect::<Vec<_>>()
            };
            let coins = |row: &CharacterRecord| {
                row.state().unwrap()["inventory"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|i| i[1] == 1)
                    .map(|i| i[2].as_i64().unwrap())
                    .sum::<i64>()
            };
            let pool = |snapshot: &dof100_native_host::store::NativeAccountSnapshot| {
                snapshot.globals["AccountFixedMaterials"][&account.id]["Counts"].clone()
            };
            let mut connection = Some(start());
            let initial_pool = pool(&store.account_snapshot(&account.id).unwrap());
            if variant == 0 {
                assert_eq!(
                    initial_pool
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|x| x.as_i64().unwrap())
                        .sum::<i64>(),
                    23
                );
                assert!(
                    read_row(&mut db, id).state().unwrap()["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|i| i[0] != 363)
                );
            }
            let mut skip = false;
            for (index, step) in steps.iter().enumerate().skip(1) {
                if skip {
                    skip = false;
                    continue;
                }
                let name = step["Name"].as_str().unwrap();
                let op = step["Opcode"].as_u64().unwrap() as u16;
                let body = STANDARD.decode(step["Body"].as_str().unwrap()).unwrap();
                let expected = frames_of(step);
                if name != "kill" {
                    println!("ordinary life {variant} {name}");
                }
                if name == "restart-select" {
                    let (peer, host) = connection.take().unwrap();
                    drop(peer);
                    host.stop();
                    let before = read_row(&mut db, id);
                    connection = Some(start());
                    let after = read_row(&mut db, id);
                    assert_eq!(coins(&after), coins(&before));
                    assert_eq!(coins(&after), step["After"]["Coins"].as_i64().unwrap());
                    assert_eq!(
                        after.state().unwrap()["inventory"],
                        before.state().unwrap()["inventory"]
                    );
                    continue;
                }
                let before = read_row(&mut db, id);
                let snapshot = store.account_snapshot(&account.id).unwrap();
                let doc = document(&mut db);
                let (peer, _) = connection.as_mut().unwrap();
                let frames = if name == "revive-sql-rejected" {
                    let mut probe = IdleProbe::new();
                    probe.enable();
                    let frames = peer.command(op, &body);
                    assert_eq!(probe.attempts(), 1);
                    assert_eq!(step["SqlAttempts"], 1);
                    drop(probe);
                    frames
                } else if name == "revive-first" {
                    // Send two actual C41 commands before either response is
                    // read. The same owner must consume only one coin.
                    let replay = &steps[index + 1];
                    assert_eq!(replay["Name"], "repeat-alive");
                    peer.send(41, &body);
                    peer.send(41, &body);
                    peer.send(637, &[]);
                    peer.send(637, &[]);
                    let mut frames = Vec::new();
                    let mut fences = 0;
                    while fences < 2 {
                        let f = peer.read();
                        if packet_key(&f) == (1, 637) {
                            fences += 1;
                        } else {
                            frames.push(f);
                        }
                        assert!(frames.len() < 64);
                    }
                    let mut expected = expected.clone();
                    expected.extend(frames_of(replay));
                    assert_eq!(
                        frames
                            .iter()
                            .map(|p| (packet_key(p), &p[16..]))
                            .collect::<Vec<_>>(),
                        expected
                            .iter()
                            .map(|p| (packet_key(p), &p[16..]))
                            .collect::<Vec<_>>(),
                        "back-to-back paid and alive-rejection"
                    );
                    skip = true;
                    pipeline += 1;
                    frames
                } else {
                    peer.command(op, &body)
                };
                let after = read_row(&mut db, id);
                match name {
                    "entry" => assert_eq!(require(&frames, 1, 16), require(&expected, 1, 16)),
                    "death-before-load" | "malformed-death" | "death" | "repeat-death"
                    | "second-death" | "third-death" | "boss-death" | "death-after-clear"
                    | "town-death" | "death-reload" | "dead-door" => {
                        assert_eq!(
                            frames
                                .iter()
                                .map(|f| (packet_key(f), &f[16..]))
                                .collect::<Vec<_>>(),
                            expected
                                .iter()
                                .map(|f| (packet_key(f), &f[16..]))
                                .collect::<Vec<_>>()
                        );
                        assert_eq!(before, after);
                        assert_eq!(
                            store.account_snapshot(&account.id).unwrap().revision,
                            snapshot.revision
                        );
                        assert_eq!(document(&mut db), doc);
                    }
                    "alive-reject"
                    | "wrong-target"
                    | "bad-target-body"
                    | "revive-sql-rejected"
                    | "no-coin"
                    | "revive-after-clear"
                    | "town-revive"
                    | "restart-revive" => {
                        assert_eq!(require(&frames, 1, 41), require(&expected, 1, 41));
                        assert_eq!(require(&frames, 1, 41), &[0, 0, 0]);
                        assert_eq!(before, after);
                        assert_eq!(
                            store.account_snapshot(&account.id).unwrap().revision,
                            snapshot.revision
                        );
                        assert_eq!(document(&mut db), doc);
                        rejected += 1;
                    }
                    "revive-first" | "revive-second" => {
                        if name == "revive-second" {
                            assert_eq!(
                                frames
                                    .iter()
                                    .map(|f| (packet_key(f), &f[16..]))
                                    .collect::<Vec<_>>(),
                                expected
                                    .iter()
                                    .map(|f| (packet_key(f), &f[16..]))
                                    .collect::<Vec<_>>()
                            );
                        }
                        assert_eq!(coins(&before) - coins(&after), 1);
                        assert_eq!(coins(&after), step["After"]["Coins"].as_i64().unwrap());
                        assert_eq!(
                            store.account_snapshot(&account.id).unwrap().revision,
                            snapshot.revision + 1
                        );
                        assert_eq!(document(&mut db), doc);
                        assert_eq!(
                            pool(&store.account_snapshot(&account.id).unwrap()),
                            initial_pool
                        );
                        let inv = after.state().unwrap()["inventory"]
                            .as_array()
                            .unwrap()
                            .clone();
                        assert!(inv.iter().all(|i| i[0] != 363));
                        assert_eq!(
                            inv.iter().filter(|i| i[1] == 1).count(),
                            usize::from(coins(&after) > 0)
                        );
                        assert!(inv.iter().filter(|i| i[1] == 1).all(|i| i[0] == 1));
                        paid += 1;
                    }
                    "dead-kill" => {
                        require(&frames, 0, 38);
                        require(&frames, 0, 37);
                        let src_before: CharacterRecord =
                            serde_json::from_value(step["Before"]["Physical"].clone()).unwrap();
                        let src_after: CharacterRecord =
                            serde_json::from_value(step["After"]["Physical"].clone()).unwrap();
                        assert_eq!(
                            after.effective_experience().unwrap()
                                - before.effective_experience().unwrap(),
                            src_after.effective_experience().unwrap()
                                - src_before.effective_experience().unwrap()
                        );
                        assert_eq!(
                            before.state().unwrap()["durability"],
                            after.state().unwrap()["durability"]
                        );
                        assert_eq!(coins(&before), coins(&after));
                        dead_kills += 1;
                    }
                    "kill" => {
                        require(&frames, 0, 38);
                        require(&frames, 0, 37);
                    }
                    "boss-last-kill" => {
                        require(&frames, 0, 38);
                        require(&frames, 0, 37);
                        assert_eq!(require(&frames, 0, 32), require(&expected, 0, 32));
                        assert_eq!(require(&frames, 0, 31), require(&expected, 0, 31));
                        let order = frames.iter().map(|f| packet_key(f)).collect::<Vec<_>>();
                        assert!(
                            order.iter().position(|v| *v == (0, 32)).unwrap()
                                < order.iter().position(|v| *v == (0, 31)).unwrap()
                        );
                        assert_eq!(coins(&before), coins(&after));
                        assert_eq!(coins(&after), 1);
                        free_revives += 1;
                    }
                    "settle" => {
                        require(&frames, 0, 34);
                        require(&frames, 0, 35);
                    }
                    "exit" => {
                        assert_eq!(require(&frames, 1, 42), require(&expected, 1, 42));
                        assert_eq!(require(&frames, 0, 23), require(&expected, 0, 23));
                        assert_eq!(coins(&before), coins(&after));
                    }
                    "town" | "area" | "movement" | "gate" | "load" | "move" => {}
                    _ => panic!("unexpected ordinary life step {name}"),
                }
            }
            let (peer, host) = connection.take().unwrap();
            drop(peer);
            host.stop();
        }
        assert_eq!(paid, 2);
        assert_eq!(pipeline, 1);
        assert_eq!(free_revives, 1);
        assert!(dead_kills >= 8);
        assert!(rejected >= 12);
        println!(
            "NATIVE_ORDINARY_LIFE_TCP_PASS maps=3,9 paid-coins={paid} back-to-back=1 split-coins=true fixed-pool-unchanged=true SQL-reject-retry=true dead-kills={dead_kills} dead-first-wear-skipped=true no-coins=true free-boss-revive=true old-run-reject=true relog=true"
        );
    }

    #[test]
    #[ignore = "actual source C37 full first/replay/late frames, native TCP disconnect and persistent restart; Actions only"]
    fn actual_source_ordinary_three_loading_lifecycle_tcp() {
        let source = source();
        let game = &source["Game"];
        let family = &game["OrdinaryThreeCardNetwork"]["LoadingLifecycle"];
        let origin = &family["EntrySeed"];
        let id = origin["SelectedId"].as_u64().unwrap() as u16;
        let row = origin["Rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["Id"] == id)
            .unwrap();
        let account: AccountRecord =
            serde_json::from_value(game["InitialAccount"].clone()).unwrap();
        let mut db = sql();
        let store = Arc::new(store());
        seed(
            &mut db,
            &account,
            &json!({"PhysicalBeforeRow":row,"SourceOwnerRoster":origin["Rows"],"BeforeRevision":origin["Revision"],"BeforeWorld":origin["World"],"BeforeDocumentRevision":origin["DocumentRevision"],"MailboxBefore":origin["Mailbox"]}),
        );
        let now = family["Now"].as_u64().unwrap();
        let clock = Arc::new(Clock(AtomicU64::new(now)));
        let pending = Arc::new(PendingLogins::default());
        let auth = AuthService::new(store.clone(), pending.clone());
        let start = || {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let host = NativeGameServer::start_with_clock(
                listener,
                store.clone(),
                pending.clone(),
                NativeGameConfig {
                    public_address: Ipv4Addr::LOCALHOST,
                    relay_port: 20181,
                    roster_slots: 50,
                },
                clock.clone(),
            )
            .unwrap();
            (address, host)
        };
        let steps = family["Steps"].as_array().unwrap();
        let select = STANDARD.decode(steps[0]["Body"].as_str().unwrap()).unwrap();
        let (address, host) = start();
        let (mut peer, _) = connect_mail_peer(address, &auth, &account, now, &select);
        let mut killed = 0;
        let mut load_count = 0;
        let mut reject_count = 0;
        let expected_frames = |step: &Value| {
            step["Frames"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                .collect::<Vec<_>>()
        };
        for step in steps.iter().skip(1) {
            let name = step["Name"].as_str().unwrap();
            let op = step["Opcode"].as_u64().unwrap() as u16;
            let body = STANDARD.decode(step["Body"].as_str().unwrap()).unwrap();
            let before = read_row(&mut db, id);
            let revision = store.account_snapshot(&account.id).unwrap().revision;
            let before_doc = document(&mut db);
            if name == "send-fault" {
                // The source deliberately rejects the N30 write after ACK37.
                // The production TCP peer instead disappears on the observed ACK;
                // the OS may already have queued N30, so this is not an exact
                // duplicate of the deterministic source write failure.
                assert_eq!(step["Rejected"], 1);
                assert_eq!(step["Error"], "IOException");
                peer.send(37, &[]);
                let ack = peer.read();
                assert_eq!(packet_key(&ack), (1, 37));
                assert_eq!(&ack[16..], &[1]);
                peer.stream.shutdown(std::net::Shutdown::Both).unwrap();
                drop(peer);
                host.stop();
                assert_eq!(read_row(&mut db, id), before);
                assert_eq!(
                    store.account_snapshot(&account.id).unwrap().revision,
                    revision
                );
                assert_eq!(document(&mut db), before_doc);
                break;
            }
            let frames = peer.command(op, &body);
            match op {
                16 => {
                    assert_eq!(
                        require(&frames, 1, 16),
                        require(&expected_frames(step), 1, 16)
                    );
                }
                37 => {
                    let expected = expected_frames(step);
                    let frame_keys =
                        |fs: &[Vec<u8>]| fs.iter().map(|f| packet_key(f)).collect::<Vec<_>>();
                    assert_eq!(frame_keys(&frames), frame_keys(&expected), "{name}");
                    for f in &expected {
                        let (class, opcode) = packet_key(f);
                        assert_eq!(
                            require(&frames, class, opcode),
                            &f[16..],
                            "{name} C/N{class}:{opcode}"
                        );
                    }
                    assert_eq!(read_row(&mut db, id), before, "{name}");
                    assert_eq!(
                        store.account_snapshot(&account.id).unwrap().revision,
                        revision,
                        "{name}"
                    );
                    assert_eq!(document(&mut db), before_doc, "{name}");
                    if require(&frames, 1, 37) == [1] {
                        load_count += 1;
                    } else {
                        reject_count += 1;
                        assert_eq!(require(&frames, 1, 37), &[0, 20, 0]);
                    }
                }
                39 => {
                    require(&frames, 0, 38);
                    require(&frames, 0, 37);
                    killed += 1;
                }
                42 => {
                    assert_eq!(require(&frames, 1, 42)[0], 1);
                }
                45 => {
                    assert_eq!(
                        require(&frames, 1, 45),
                        require(&expected_frames(step), 1, 45)
                    );
                }
                _ => {}
            }
        }
        assert_eq!(killed, family["Killed"].as_u64().unwrap());
        assert_eq!(load_count, 5);
        assert_eq!(reject_count, 3);
        let (address, host) = start();
        let (mut peer, _) = connect_mail_peer(address, &auth, &account, now, &select);
        let before = read_row(&mut db, id);
        let revision = store.account_snapshot(&account.id).unwrap().revision;
        let before_doc = document(&mut db);
        let frames = peer.command(37, &[]);
        assert_eq!(frames.len(), 1);
        assert_eq!(require(&frames, 1, 37), &[0, 20, 0]);
        let last = steps.last().unwrap();
        assert_eq!(last["Name"], "restart-stale-load");
        assert_eq!(
            require(&expected_frames(last), 1, 37),
            require(&frames, 1, 37)
        );
        assert_eq!(read_row(&mut db, id), before);
        assert_eq!(
            store.account_snapshot(&account.id).unwrap().revision,
            revision
        );
        assert_eq!(document(&mut db), before_doc);
        drop(peer);
        host.stop();
        println!(
            "NATIVE_ORDINARY_LOAD_LIFECYCLE_TCP_PASS kills={killed} successful-loads={load_count} stale-loads={} complete-source-frame-parity=true persistent-unchanged=true source-N30-fault=true TCP-disconnect-after-ACK=true restart-stale-rejected=true",
            reject_count + 1
        );
    }

    #[test]
    #[ignore = "two real clears, original roster/entry lifecycle and SQL partial mail queue; Actions only"]
    fn actual_source_ordinary_three_two_rounds_and_partial_mail_tcp() {
        struct ElapsedClock(u64, Instant);
        impl HostClock for ElapsedClock {
            fn unix_millis(&self) -> io::Result<u64> {
                Ok(self.0 + self.1.elapsed().as_millis() as u64)
            }
            fn monotonic_millis(&self) -> io::Result<i64> {
                Ok((self.0 + self.1.elapsed().as_millis() as u64) as i64)
            }
        }
        struct PartialProbe(Conn);
        impl Drop for PartialProbe {
            fn drop(&mut self) {
                for name in ["card_multi_doc", "card_multi_insert"] {
                    let _ = self.0.query_drop(format!("DROP TRIGGER IF EXISTS {name}"));
                }
                let _ = self
                    .0
                    .query_drop("DROP TABLE IF EXISTS card_multi_attempts");
            }
        }
        let source = source();
        let game = &source["Game"];
        let family = &game["OrdinaryThreeCardNetwork"]["MultiMail"];
        let account: AccountRecord =
            serde_json::from_value(game["InitialAccount"].clone()).unwrap();
        let origin = &family["EntrySeed"];
        let id = origin["SelectedId"].as_u64().unwrap() as u16;
        let row = origin["Rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["Id"] == id)
            .unwrap();
        let mut db = sql();
        let store = Arc::new(store());
        seed(
            &mut db,
            &account,
            &json!({"PhysicalBeforeRow":row,"SourceOwnerRoster":origin["Rows"],"BeforeRevision":origin["Revision"],"BeforeWorld":origin["World"],"BeforeDocumentRevision":origin["DocumentRevision"],"MailboxBefore":origin["Mailbox"]}),
        );
        let epoch = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        let clock = Arc::new(ElapsedClock(epoch, Instant::now()));
        let pending = Arc::new(PendingLogins::default());
        let auth = AuthService::new(store.clone(), pending.clone());
        let start = || {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let host = NativeGameServer::start_with_clock(
                listener,
                store.clone(),
                pending.clone(),
                NativeGameConfig {
                    public_address: Ipv4Addr::LOCALHOST,
                    relay_port: 20181,
                    roster_slots: 50,
                },
                clock.clone(),
            )
            .unwrap();
            (address, host)
        };
        let steps = family["Steps"].as_array().unwrap();
        let select = STANDARD.decode(steps[0]["Body"].as_str().unwrap()).unwrap();
        let (address, host) = start();
        let (mut peer, _) = connect_mail_peer(
            address,
            &auth,
            &account,
            clock.unix_millis().unwrap(),
            &select,
        );
        let inventory = read_row(&mut db, id).state().unwrap()["inventory"].clone();
        let mut held = MailProbe::new(id, 0);
        let mut killed = 0;
        let mut prior_receipt = String::new();
        for step in steps.iter().skip(1) {
            let name = step["Name"].as_str().unwrap();
            if name == "partial-select" {
                break;
            }
            let op = step["Opcode"].as_u64().unwrap() as u16;
            let body = STANDARD.decode(step["Body"].as_str().unwrap()).unwrap();
            if name.starts_with("entry-") {
                peer.command(36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5]);
                peer.command(35, &[194, 1, 74, 1, 2, 0, 0]);
                peer.command(36, &[38, 0, 0, 0, 2, 44, 1, 250, 0, 5]);
            }
            let before = read_row(&mut db, id);
            let frames = peer.command(op, &body);
            match op {
                16 => assert_eq!(require(&frames, 1, 16)[0], 1),
                39 => {
                    require(&frames, 0, 38);
                    require(&frames, 0, 37);
                    killed += 1;
                }
                46 => {
                    require(&frames, 0, 35);
                }
                71 if name == "old-claim-replay" => {
                    let source_frames = step["Frames"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                        .collect::<Vec<_>>();
                    let source_acks = source_frames
                        .iter()
                        .filter(|f| packet_key(f) == (1, 71))
                        .collect::<Vec<_>>();
                    let actual_acks = frames
                        .iter()
                        .filter(|f| packet_key(f) == (1, 71))
                        .collect::<Vec<_>>();
                    assert_eq!(source_acks.len(), actual_acks.len());
                    for (source_ack, actual_ack) in source_acks.iter().zip(actual_acks) {
                        assert_eq!(&source_ack[16..], &actual_ack[16..]);
                    }
                    assert_eq!(read_row(&mut db, id), before);
                }
                4 | 69 | 70 | 71 => assert_eq!(require(&frames, 1, op)[0], 1),
                42 => {
                    assert_eq!(require(&frames, 1, 42)[0], 1);
                }
                _ => {}
            }
            if name == "direct-exit" || name == "claim" {
                let state = read_row(&mut db, id).state().unwrap();
                let queue = state["pending_story_card_mail"].as_object().unwrap();
                assert_eq!(queue.len(), if name == "direct-exit" { 1 } else { 2 });
                assert_eq!(state["inventory"], inventory);
                assert!(gold(&read_row(&mut db, id)) >= gold(&before));
                if name == "direct-exit" {
                    prior_receipt = queue.keys().next().unwrap().clone();
                    assert_eq!(require(&frames, 1, 71)[0], 1);
                }
                assert!(queue.contains_key(&prior_receipt));
                for key in queue.keys() {
                    assert_eq!(state["dungeon_reward_receipts"][key], true);
                }
            }
            if name == "select-old" || name == "entry-2" {
                let state = read_row(&mut db, id).state().unwrap();
                assert_eq!(
                    state["pending_story_card_mail"].as_object().unwrap().len(),
                    1
                );
                assert_eq!(state["dungeon_reward_receipts"][&prior_receipt], true);
                if name == "select-old" {
                    assert_eq!(state["inventory"], inventory);
                }
            }
        }
        assert_eq!(killed, 64);
        assert_eq!(family["KillerCommands"], 64);
        assert!(held.attempts() >= 2);
        let reserved = read_row(&mut db, id);
        let state = reserved.state().unwrap();
        let queue = state["pending_story_card_mail"].as_object().unwrap();
        let keys = queue.keys().cloned().collect::<Vec<_>>();
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0], prior_receipt);
        let baseline = document(&mut db);
        let count = baseline
            .document
            .as_ref()
            .and_then(|d| d["Mails"].as_array())
            .map_or(0, Vec::len);
        drop(peer);
        host.stop();
        drop(held);
        let mut probe = PartialProbe(sql());
        probe
            .0
            .query_drop("DROP TABLE IF EXISTS card_multi_attempts")
            .unwrap();
        probe.0.query_drop("CREATE TABLE card_multi_attempts(ordinal INT AUTO_INCREMENT PRIMARY KEY,mail_id BIGINT NOT NULL,created_at BIGINT NOT NULL) ENGINE=MyISAM").unwrap();
        for (name, action) in [
            ("card_multi_doc", "UPDATE"),
            ("card_multi_insert", "INSERT"),
        ] {
            probe
                .0
                .query_drop(format!("DROP TRIGGER IF EXISTS {name}"))
                .unwrap();
            probe.0.query_drop(format!("CREATE TRIGGER {name} BEFORE {action} ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND JSON_LENGTH(NEW.payload,'$.Mails')>{count} THEN INSERT INTO card_multi_attempts(mail_id,created_at) VALUES(CAST(JSON_UNQUOTE(JSON_EXTRACT(NEW.payload,'$.Mails[last].Id')) AS SIGNED),CAST(JSON_UNQUOTE(JSON_EXTRACT(NEW.payload,'$.Mails[last].CreatedAt')) AS SIGNED)); IF JSON_LENGTH(NEW.payload,'$.Mails')={} THEN DO SLEEP(1.2); ELSE SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='second story mail failed'; END IF; END IF; END",count+1)).unwrap();
        }
        let (address, host) = start();
        let (mut peer, _) = connect_mail_peer(
            address,
            &auth,
            &account,
            clock.unix_millis().unwrap(),
            &select,
        );
        let attempts: Vec<(u64, u64)> = probe
            .0
            .query("SELECT mail_id,created_at FROM card_multi_attempts ORDER BY ordinal")
            .unwrap();
        assert_eq!(attempts.len(), 2);
        assert_eq!(attempts[1].0, attempts[0].0 + 1);
        assert!(attempts[1].1 > attempts[0].1);
        assert!(
            family["Attempts"][1]["Time"].as_u64().unwrap()
                > family["Attempts"][0]["Time"].as_u64().unwrap()
        );
        let partial = read_row(&mut db, id);
        let partial_state = partial.state().unwrap();
        assert_eq!(
            partial_state["pending_story_card_mail"]
                .as_object()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            partial_state["pending_story_card_mail"][&keys[1]],
            queue[&keys[1]]
        );
        assert_eq!(
            partial_state["dungeon_reward_receipts"],
            state["dungeon_reward_receipts"]
        );
        assert_eq!(gold(&partial), gold(&reserved));
        assert_eq!(partial_state["inventory"], inventory);
        let after_first = document(&mut db);
        assert_eq!(after_first.revision, baseline.revision + 1);
        let first = matching_card_mails(after_first.document.as_ref().unwrap(), id);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0]["Id"], attempts[0].0);
        assert_eq!(first[0]["CreatedAt"], attempts[0].1);
        assert_eq!(first[0]["Items"][0]["ItemId"], queue[&keys[0]]);
        drop(probe);
        peer.command(7, &[]);
        assert_eq!(require(&peer.command(4, &select), 1, 4)[0], 1);
        let recovered = read_row(&mut db, id);
        let recovered_state = recovered.state().unwrap();
        assert!(recovered_state.get("pending_story_card_mail").is_none());
        assert_eq!(
            recovered_state["dungeon_reward_receipts"],
            state["dungeon_reward_receipts"]
        );
        assert_eq!(recovered_state["inventory"], inventory);
        assert_eq!(gold(&recovered), gold(&reserved));
        let final_doc = document(&mut db);
        assert_eq!(final_doc.revision, after_first.revision + 1);
        let mails = matching_card_mails(final_doc.document.as_ref().unwrap(), id);
        assert_eq!(mails.len(), 2);
        assert_eq!(mails[0], first[0]);
        assert_eq!(mails[1]["Id"], attempts[1].0 + 1);
        assert_eq!(mails[1]["Items"][0]["ItemId"], queue[&keys[1]]);
        drop(peer);
        host.stop();
        let (address, host) = start();
        let (peer, _) = connect_mail_peer(
            address,
            &auth,
            &account,
            clock.unix_millis().unwrap(),
            &select,
        );
        assert_eq!(document(&mut db), final_doc);
        assert_eq!(gold(&read_row(&mut db, id)), gold(&reserved));
        assert!(
            read_row(&mut db, id)
                .state()
                .unwrap()
                .get("pending_story_card_mail")
                .is_none()
        );
        drop(peer);
        host.stop();
        println!(
            "NATIVE_ORDINARY3_CARD_MULTI_MAIL_TCP_PASS actual-kills=64 two-receipts=true C42-direct=true C7-C4-reentry=true C16-new-run=true independent-time=true partial-queue=true failed-id-gap=true restart-no-duplicate=true"
        );
    }

    #[test]
    #[ignore = "four actual source SQL experience/wear role/world failures through real host TCP; Actions only"]
    fn actual_source_ordinary_combat_independent_stages_host_tcp() {
        struct StageProbe(Conn);
        impl StageProbe {
            fn new(id: u16, field: &str, target: &str) -> Self {
                let mut db = sql();
                db.query_drop("DROP TRIGGER IF EXISTS ordinary_host_combat_fault")
                    .unwrap();
                db.query_drop("DROP TABLE IF EXISTS ordinary_host_combat_attempts")
                    .unwrap();
                db.query_drop("CREATE TABLE ordinary_host_combat_attempts(field_name VARCHAR(32) NOT NULL) ENGINE=MyISAM").unwrap();
                assert!(matches!(field, "exp" | "durability"));
                let extract = |raw: &str| {
                    format!(
                        "(COALESCE(CAST(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT({raw},'$.StateJson')),'$.{field}') AS CHAR CHARACTER SET utf8mb4),'null') COLLATE utf8mb4_bin)"
                    )
                };
                let baseline: String = db
                    .query_first(format!(
                        "SELECT {} FROM cn100_characters WHERE character_id={id}",
                        extract("snapshot_json")
                    ))
                    .unwrap()
                    .unwrap();
                let hex = baseline
                    .as_bytes()
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<Vec<_>>()
                    .join("");
                let literal = format!("(CONVERT(0x{hex} USING utf8mb4) COLLATE utf8mb4_bin)");
                let (table, cond) = match target {
                    "role" => (
                        "cn100_characters",
                        format!(
                            "NEW.character_id={id} AND {} <> {literal}",
                            extract("NEW.snapshot_json")
                        ),
                    ),
                    "world" => (
                        "cn100_world",
                        format!(
                            "EXISTS(SELECT 1 FROM cn100_characters WHERE character_id={id} AND {} <> {literal})",
                            extract("snapshot_json")
                        ),
                    ),
                    _ => panic!("Source target"),
                };
                db.query_drop(format!("CREATE TRIGGER ordinary_host_combat_fault BEFORE UPDATE ON {table} FOR EACH ROW BEGIN IF {cond} THEN INSERT INTO ordinary_host_combat_attempts VALUES('{field}'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='ordinary combat independent stage rejected'; END IF; END")).unwrap();
                Self(db)
            }
            fn attempts(&mut self) -> u64 {
                self.0
                    .query_first("SELECT COUNT(*) FROM ordinary_host_combat_attempts")
                    .unwrap()
                    .unwrap()
            }
        }
        impl Drop for StageProbe {
            fn drop(&mut self) {
                let _ = self
                    .0
                    .query_drop("DROP TRIGGER IF EXISTS ordinary_host_combat_fault");
                let _ = self
                    .0
                    .query_drop("DROP TABLE IF EXISTS ordinary_host_combat_attempts");
            }
        }
        let source = source();
        let game = &source["Game"];
        let families = game["OrdinaryThreeNetworkFailures"]["Cases"]
            .as_array()
            .unwrap();
        assert_eq!(families.len(), 4);
        let account: AccountRecord =
            serde_json::from_value(game["InitialAccount"].clone()).unwrap();
        let store = Arc::new(store());
        let mut db = sql();
        let mut experience_failures = 0;
        let mut wear_failures = 0;
        let mut kills_examined = 0;
        let mut wear_continuations = 0;
        for family in families {
            let origin = &family["EntrySeed"];
            let id = origin["SelectedId"].as_u64().unwrap() as u16;
            let row = origin["Rows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["Id"] == id)
                .unwrap();
            let source_case = &family["Commands"][0];
            let source_before: CharacterRecord =
                serde_json::from_value(source_case["PhysicalBeforeRow"].clone()).unwrap();
            let source_after: CharacterRecord =
                serde_json::from_value(source_case["PhysicalAfterRow"].clone()).unwrap();
            let source_delta = source_case["AfterRevision"].as_i64().unwrap()
                - source_case["BeforeRevision"].as_i64().unwrap();
            let field = family["Field"].as_str().unwrap();
            let target = family["Target"].as_str().unwrap();
            let source_frames = source_case["Frames"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                .collect::<Vec<_>>();
            assert!(
                source_case["FaultAfter"].as_u64().unwrap()
                    > source_case["FaultBefore"].as_u64().unwrap()
            );
            assert_eq!(
                source_before.state().unwrap()["durability"],
                source_after.state().unwrap()["durability"]
            );
            let select = STANDARD
                .decode(family["SelectBody"].as_str().unwrap())
                .unwrap();
            let now = source_case["Now"].as_u64().unwrap() * 1000;
            let clock = Arc::new(Clock(AtomicU64::new(now)));
            let pending = Arc::new(PendingLogins::default());
            let auth = AuthService::new(store.clone(), pending.clone());
            let start = || {
                let listener = TcpListener::bind("127.0.0.1:0").unwrap();
                let address = listener.local_addr().unwrap();
                let host = NativeGameServer::start_with_clock(
                    listener,
                    store.clone(),
                    pending.clone(),
                    NativeGameConfig {
                        public_address: Ipv4Addr::LOCALHOST,
                        relay_port: 20181,
                        roster_slots: 50,
                    },
                    clock.clone(),
                )
                .unwrap();
                (address, host)
            };
            let enter = |peer: &mut Peer| {
                peer.command(1715, &[]);
                peer.command(36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5]);
                peer.command(35, &[194, 1, 74, 1, 2, 0, 0]);
                peer.command(36, &[38, 0, 0, 0, 2, 44, 1, 250, 0, 5]);
                assert_eq!(require(&peer.command(16, &[3, 0, 0, 0, 0]), 1, 16)[0], 1);
                assert_eq!(require(&peer.command(37, &[]), 1, 37)[0], 1);
            };
            let mut found = false;
            for visit in 0..12 {
                if found {
                    break;
                }
                seed(
                    &mut db,
                    &account,
                    &json!({"PhysicalBeforeRow":row,"SourceOwnerRoster":origin["Rows"],"BeforeRevision":origin["Revision"],"BeforeWorld":origin["World"],"BeforeDocumentRevision":origin["DocumentRevision"],"MailboxBefore":origin["Mailbox"]}),
                );
                clock.0.fetch_add(1000, Ordering::SeqCst);
                let (address, host) = start();
                let (mut peer, _) = connect_mail_peer(
                    address,
                    &auth,
                    &account,
                    clock.unix_millis().unwrap(),
                    &select,
                );
                enter(&mut peer);
                let mut probe = StageProbe::new(id, field, target);
                if field == "exp" {
                    assert!(!source_case["Failure"].is_null());
                    assert_eq!(source_delta, 0);
                    assert_eq!(
                        source_before.effective_experience().unwrap(),
                        source_after.effective_experience().unwrap()
                    );
                    let body = STANDARD
                        .decode(source_case["Body"].as_str().unwrap())
                        .unwrap();
                    let before = read_row(&mut db, id);
                    let rev = store.account_snapshot(&account.id).unwrap().revision;
                    let doc = document(&mut db);
                    peer.send(39, &body);
                    let prefix = peer.read();
                    assert_eq!(packet_key(&prefix), (0, 38));
                    assert_eq!(
                        source_frames
                            .iter()
                            .map(|f| packet_key(f))
                            .collect::<Vec<_>>(),
                        vec![(0, 38)]
                    );
                    let mut byte = [0];
                    match peer.stream.read(&mut byte) {
                        Ok(0) => {}
                        Err(e)
                            if matches!(
                                e.kind(),
                                io::ErrorKind::ConnectionReset | io::ErrorKind::BrokenPipe
                            ) => {}
                        unexpected => {
                            panic!("expected source socket close after N38, got {unexpected:?}")
                        }
                    }
                    assert_eq!(probe.attempts(), 1);
                    assert_eq!(read_row(&mut db, id), before);
                    assert_eq!(store.account_snapshot(&account.id).unwrap().revision, rev);
                    assert_eq!(document(&mut db), doc);
                    drop(probe);
                    drop(peer);
                    host.stop();
                    let (address, host) = start();
                    let (mut peer, _) = connect_mail_peer(
                        address,
                        &auth,
                        &account,
                        clock.unix_millis().unwrap(),
                        &select,
                    );
                    let after = read_row(&mut db, id);
                    assert_eq!(
                        after.effective_experience().unwrap(),
                        before.effective_experience().unwrap()
                    );
                    assert_eq!(
                        after.state().unwrap()["durability"],
                        before.state().unwrap()["durability"]
                    );
                    enter(&mut peer);
                    let before = read_row(&mut db, id);
                    let frames = peer.command(39, &body);
                    require(&frames, 0, 38);
                    require(&frames, 0, 37);
                    assert!(
                        read_row(&mut db, id).effective_experience().unwrap()
                            > before.effective_experience().unwrap()
                    );
                    drop(peer);
                    host.stop();
                    experience_failures += 1;
                    found = true;
                    break;
                }
                assert!(source_case["Failure"].is_null());
                assert!(
                    source_after.effective_experience().unwrap()
                        > source_before.effective_experience().unwrap()
                );
                assert!(source_delta > 0);
                assert!(source_frames.iter().any(|f| packet_key(f) == (0, 37)));
                let mut seen = std::collections::BTreeSet::new();
                'route: for map in family["Route"].as_array().unwrap() {
                    if map["Index"] != 0 {
                        let x = map["X"].as_u64().unwrap() as u8;
                        let y = map["Y"].as_u64().unwrap() as u8;
                        assert_eq!(require(&peer.command(45, &[x, y]), 1, 45)[0], 1);
                        assert_eq!(require(&peer.command(37, &[]), 1, 37)[0], 1);
                    }
                    for actor in map["Actors"].as_array().unwrap() {
                        if !seen.insert((map["Map"].as_u64().unwrap(), actor.as_u64().unwrap())) {
                            continue;
                        }
                        let body = (actor.as_u64().unwrap() as u32).to_le_bytes();
                        let before = read_row(&mut db, id);
                        let rev = store.account_snapshot(&account.id).unwrap().revision;
                        let doc = document(&mut db);
                        let frames = peer.command(39, &body);
                        kills_examined += 1;
                        require(&frames, 0, 38);
                        require(&frames, 0, 37);
                        if probe.attempts() == 0 {
                            continue;
                        }
                        assert_eq!(probe.attempts(), 1);
                        let after = read_row(&mut db, id);
                        assert!(
                            after.effective_experience().unwrap()
                                > before.effective_experience().unwrap()
                        );
                        assert_eq!(
                            after.state().unwrap()["durability"],
                            before.state().unwrap()["durability"]
                        );
                        assert_eq!(
                            store.account_snapshot(&account.id).unwrap().revision - rev,
                            source_delta
                        );
                        assert_eq!(document(&mut db), doc);
                        assert!(!frames.iter().any(|f| packet_key(f) == (0, 14)));
                        drop(probe);
                        let before_repeat = read_row(&mut db, id);
                        let revision = store.account_snapshot(&account.id).unwrap().revision;
                        let replay = peer.command(39, &body);
                        let source_replay = family["Commands"][1]["Frames"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                            .collect::<Vec<_>>();
                        assert_eq!(
                            replay.iter().map(|f| packet_key(f)).collect::<Vec<_>>(),
                            source_replay
                                .iter()
                                .map(|f| packet_key(f))
                                .collect::<Vec<_>>()
                        );
                        assert_eq!(read_row(&mut db, id), before_repeat);
                        assert_eq!(
                            store.account_snapshot(&account.id).unwrap().revision,
                            revision
                        );
                        if let Some(next) =
                            map["Actors"].as_array().unwrap().iter().find(|candidate| {
                                !seen.contains(&(
                                    map["Map"].as_u64().unwrap(),
                                    candidate.as_u64().unwrap(),
                                ))
                            })
                        {
                            let next_body = (next.as_u64().unwrap() as u32).to_le_bytes();
                            let next_before = read_row(&mut db, id);
                            let next_frames = peer.command(39, &next_body);
                            require(&next_frames, 0, 38);
                            require(&next_frames, 0, 37);
                            assert!(
                                read_row(&mut db, id).effective_experience().unwrap()
                                    > next_before.effective_experience().unwrap()
                            );
                        } else {
                            assert_eq!(require(&peer.command(37, &[]), 1, 37)[0], 1);
                        }
                        wear_continuations += 1;
                        wear_failures += 1;
                        found = true;
                        break 'route;
                    }
                }
                let final_row = read_row(&mut db, id);
                drop(peer);
                host.stop();
                // Probe lives until the end of this iteration unless the
                // actual caught wear branch removed it before replay.
                if found {
                    let (address, host) = start();
                    let (peer, _) = connect_mail_peer(
                        address,
                        &auth,
                        &account,
                        clock.unix_millis().unwrap(),
                        &select,
                    );
                    let relog = read_row(&mut db, id);
                    assert_eq!(
                        relog.effective_experience().unwrap(),
                        final_row.effective_experience().unwrap()
                    );
                    assert_eq!(
                        relog.state().unwrap()["durability"],
                        final_row.state().unwrap()["durability"]
                    );
                    drop(peer);
                    host.stop();
                    println!("real wear branch {target} captured on visit {visit}");
                }
            }
            assert!(
                found,
                "bounded real wear attempt missing for {field}/{target}"
            );
        }
        assert_eq!(
            (experience_failures, wear_failures, wear_continuations),
            (2, 2, 2)
        );
        println!(
            "NATIVE_ORDINARY_COMBAT_STAGE_HOST_TCP_PASS source-families=4 XP-role/world-close={experience_failures} wear-role/world-caught={wear_failures} random-real-kills={kills_examined} wear-continued={wear_continuations} N38-prefix=true N37-XP-retained=true repeat-no-write=true fresh-relog=true"
        );
    }

    #[test]
    #[ignore = "pinned source ordinary Toby C39/C37 passive route and actual TCP/MySQL rollback; Actions only"]
    fn actual_source_ordinary_toby_object_host_tcp() {
        let source = source();
        let game = &source["Game"];
        let families = game["OrdinaryThreeCardNetwork"]["TobyHost"]
            .as_array()
            .unwrap();
        let account: AccountRecord =
            serde_json::from_value(game["InitialAccount"].clone()).unwrap();
        let store = Arc::new(store());
        let mut db = sql();
        let mut failures = 0;
        let mut stale_tokens = 0;
        let mut positive_commits = 0;
        for family in families {
            let variant = family["Variant"].as_u64().unwrap();
            let origin = &family["EntrySeed"];
            let id = origin["SelectedId"].as_u64().unwrap() as u16;
            let row = origin["Rows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["Id"] == id)
                .unwrap();
            seed(
                &mut db,
                &account,
                &json!({"PhysicalBeforeRow":row,"SourceOwnerRoster":origin["Rows"],"BeforeRevision":origin["Revision"],"BeforeWorld":origin["World"],"BeforeDocumentRevision":origin["DocumentRevision"],"MailboxBefore":origin["Mailbox"]}),
            );
            let now = family["Now"].as_u64().unwrap();
            let clock = Arc::new(Clock(AtomicU64::new(now)));
            let pending = Arc::new(PendingLogins::default());
            let auth = AuthService::new(store.clone(), pending.clone());
            let start = || {
                let listener = TcpListener::bind("127.0.0.1:0").unwrap();
                let address = listener.local_addr().unwrap();
                let host = NativeGameServer::start_with_clock(
                    listener,
                    store.clone(),
                    pending.clone(),
                    NativeGameConfig {
                        public_address: Ipv4Addr::LOCALHOST,
                        relay_port: 20181,
                        roster_slots: 50,
                    },
                    clock.clone(),
                )
                .unwrap();
                (address, host)
            };
            let steps = family["Steps"].as_array().unwrap();
            let select = STANDARD.decode(steps[0]["Body"].as_str().unwrap()).unwrap();
            let (address, mut host) = start();
            let (mut peer, _) = connect_mail_peer(address, &auth, &account, now, &select);
            let completed = |row: &CharacterRecord| {
                row.state().unwrap()["completed_quests"]
                    .as_array()
                    .is_some_and(|q| q.contains(&json!(3157)))
            };
            let mut old_view = None;
            let mut old_physical = None;
            let check_pool = |db: &mut Conn| {
                let row = read_row(db, id);
                let snap = store.account_snapshot(&account.id).unwrap();
                assert!(
                    !row.state().unwrap()["inventory"]
                        .as_array()
                        .is_some_and(|items| items.iter().any(|item| item[1] == 3033))
                );
                let view = dof100_native_host::selection_session::RequestedRoster::from_physical(
                    &snap, &row,
                )
                .unwrap();
                assert!(
                    view.row.state().unwrap()["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|item| item[1] == 3033 && item[2] == 1)
                );
                assert!(view.fixed_revision.is_some());
            };
            for step in steps.iter().skip(1) {
                let name = step["Name"].as_str().unwrap();
                if name == "restart-select" {
                    break;
                }
                if name == "recovery-select" {
                    drop(peer);
                    host.stop();
                    let (address, new_host) = start();
                    host = new_host;
                    (peer, _) = connect_mail_peer(address, &auth, &account, now, &select);
                    check_pool(&mut db);
                    continue;
                }
                if matches!(name, "pool-debit" | "pool-credit") {
                    let physical = read_row(&mut db, id);
                    let snap = store.account_snapshot(&account.id).unwrap();
                    let view =
                        dof100_native_host::selection_session::RequestedRoster::from_physical(
                            &snap, &physical,
                        )
                        .unwrap();
                    if name == "pool-debit" {
                        old_view = Some(view.clone());
                        old_physical = Some(physical.clone());
                    }
                    let mut globals = snap.globals.clone();
                    let prior = &globals["AccountFixedMaterials"][&account.id];
                    let source_pool = &step["After"]["World"]["AccountFixedMaterials"][&account.id];
                    assert_eq!(
                        source_pool["Revision"].as_i64().unwrap(),
                        prior["Revision"].as_i64().unwrap() + 1
                    );
                    globals["AccountFixedMaterials"][&account.id] = source_pool.clone();
                    let saved = store
                        .save_native_world_stage(&snap, &physical, &globals, true)
                        .unwrap();
                    assert_eq!(saved.snapshot.revision, snap.revision + 1);
                    assert_eq!(read_row(&mut db, id), physical);
                    if name == "pool-credit" {
                        let current =
                            dof100_native_host::selection_session::RequestedRoster::from_physical(
                                &saved.snapshot,
                                &saved.character,
                            )
                            .unwrap();
                        let old = old_view.as_ref().unwrap();
                        assert_eq!(old.row.state_json, current.row.state_json);
                        assert_ne!(old.fixed_revision, current.fixed_revision);
                        assert_eq!(old_physical.as_ref().unwrap(), &saved.character);
                        assert_eq!(
                            current.fixed_revision,
                            step["After"]["CurrentFixed"].as_i64()
                        );
                        assert_eq!(old.fixed_revision, step["After"]["SelectedFixed"].as_i64());
                        check_pool(&mut db);
                    }
                    continue;
                }
                let op = step["Opcode"].as_u64().unwrap() as u16;
                let body = STANDARD.decode(step["Body"].as_str().unwrap()).unwrap();
                let expected = step["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                    .collect::<Vec<_>>();
                let before = read_row(&mut db, id);
                let rev = store.account_snapshot(&account.id).unwrap().revision;
                let doc = document(&mut db);
                let mut probe = (step["Fault"] == true).then(IdleProbe::new);
                if let Some(probe) = probe.as_mut() {
                    probe.enable();
                }
                let frames = peer.command(op, &body);
                if let Some(probe) = probe.as_mut() {
                    assert_eq!(probe.attempts(), 1);
                    failures += 1;
                    assert!(!completed(&read_row(&mut db, id)));
                }
                drop(probe);
                let after = read_row(&mut db, id);
                if matches!(op, 37 | 39 | 45) {
                    let expected_keys = expected.iter().map(|f| packet_key(f)).collect::<Vec<_>>();
                    let actual_keys = frames.iter().map(|f| packet_key(f)).collect::<Vec<_>>();
                    assert_eq!(actual_keys, expected_keys, "variant {variant} {name}");
                    for raw in &expected {
                        let (class, op) = packet_key(raw);
                        if op == 342 {
                            let mut native = Vec::new();
                            let mut source = Vec::new();
                            flate2::read::ZlibDecoder::new(require(&frames, class, op))
                                .read_to_end(&mut native)
                                .unwrap();
                            flate2::read::ZlibDecoder::new(&raw[16..])
                                .read_to_end(&mut source)
                                .unwrap();
                            assert_eq!(
                                native, source,
                                "variant {variant} {name} N342 logical body"
                            );
                        } else if matches!(op, 21 | 561 | 45 | 29 | 1453) {
                            assert_eq!(
                                require(&frames, class, op),
                                &raw[16..],
                                "variant {variant} {name} {class}:{op}"
                            );
                        }
                    }
                    let source_delta = step["After"]["Revision"].as_i64().unwrap()
                        - step["Before"]["Revision"].as_i64().unwrap();
                    assert_eq!(
                        store.account_snapshot(&account.id).unwrap().revision - rev,
                        source_delta,
                        "variant {variant} {name}"
                    );
                    assert_eq!(document(&mut db), doc);
                    if source_delta == 0 {
                        assert_eq!(after, before, "variant {variant} {name}");
                    }
                }
                if name == "entry" {
                    assert_eq!(require(&frames, 1, 16), require(&expected, 1, 16));
                    assert_eq!(require(&frames, 0, 28), require(&expected, 0, 28));
                    assert_eq!(require(&frames, 0, 29), require(&expected, 0, 29));
                }
                if name == "early"
                    || name == "early-repeat"
                    || name == "door-before-object"
                    || name == "bad-object"
                {
                    assert!(!completed(&after));
                    assert_eq!(gold(&after), gold(&before));
                    assert_eq!(
                        after.effective_experience().unwrap(),
                        before.effective_experience().unwrap()
                    );
                }
                if name == "object-retry"
                    || name == "positive-object"
                    || (name == "load" && variant == 2)
                {
                    assert!(completed(&after));
                    let state = after.state().unwrap();
                    assert!(
                        state["accepted_quests"]
                            .as_array()
                            .unwrap()
                            .contains(&json!(3054))
                    );
                    assert!(
                        !state["accepted_quests"]
                            .as_array()
                            .unwrap()
                            .contains(&json!(3157))
                    );
                    assert_eq!(gold(&after), gold(&before));
                    assert_eq!(
                        after.effective_experience().unwrap(),
                        before.effective_experience().unwrap()
                    );
                    require(&frames, 0, 342);
                    require(&frames, 0, 561);
                    if variant >= 3 {
                        check_pool(&mut db);
                        positive_commits += 1;
                    }
                    if variant == 2 {
                        let ready = frames
                            .iter()
                            .position(|f| packet_key(f) == (0, 30))
                            .unwrap();
                        let done = frames
                            .iter()
                            .position(|f| packet_key(f) == (0, 342))
                            .unwrap();
                        assert!(ready < done);
                    }
                }
                if matches!(name, "stale-token-direct" | "stale-token-repeat")
                    || (name == "load" && variant == 5)
                {
                    assert!(!completed(&after));
                    assert_eq!(after, before);
                    assert_ne!(
                        step["After"]["SelectedFixed"],
                        step["After"]["CurrentFixed"]
                    );
                    assert!(!frames.iter().any(|f| packet_key(f) == (0, 342)));
                    if name != "load" {
                        stale_tokens += 1;
                    }
                    check_pool(&mut db);
                }
                if name == "object-repeat" || name == "stale-object" {
                    assert!(completed(&after));
                    assert_eq!(after, before);
                }
                if name == "door-after-object" {
                    assert_eq!(require(&frames, 1, 45)[0], 1);
                }
            }
            assert_eq!(family["SqlAttempts"], if variant <= 1 { 1 } else { 0 });
            drop(peer);
            host.stop();
            let (address, host) = start();
            let (mut peer, _) = connect_mail_peer(address, &auth, &account, now, &select);
            let before = read_row(&mut db, id);
            let last = steps.last().unwrap();
            let body = STANDARD.decode(last["Body"].as_str().unwrap()).unwrap();
            let revision = store.account_snapshot(&account.id).unwrap().revision;
            let frames = peer.command(39, &body);
            let expected = last["Frames"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                .collect::<Vec<_>>();
            assert_eq!(
                frames.iter().map(|f| packet_key(f)).collect::<Vec<_>>(),
                expected.iter().map(|f| packet_key(f)).collect::<Vec<_>>()
            );
            assert_eq!(read_row(&mut db, id), before);
            assert_eq!(
                store.account_snapshot(&account.id).unwrap().revision,
                revision
            );
            assert!(completed(&before));
            if variant >= 3 {
                check_pool(&mut db);
            }
            drop(peer);
            host.stop();
        }
        assert_eq!(families.len(), 6);
        assert_eq!(stale_tokens, 2);
        assert_eq!(positive_commits, 3);
        assert_eq!(failures, 2);
        println!(
            "NATIVE_ORDINARY_TOBY_HOST_TCP_PASS families=6 positive-pool=3 raw-equal-stale-token=2 early-C39-deferred=true source-C37-resume=true SQL-rollback/retry=2 door-deny/open=true duplicate/stale=true restart-preserved=true"
        );
    }

    #[test]
    #[ignore = "source eligible level-100 mastery and saturation through real host TCP C39/C46; Actions only"]
    fn actual_source_ordinary_maximum_level_mastery_host_tcp() {
        struct EmotionProbe(Conn);
        impl EmotionProbe {
            fn new(owner: &str) -> Self {
                let mut db = sql();
                db.query_drop("DROP TRIGGER IF EXISTS mastery_capsule_emotion_fault")
                    .unwrap();
                db.query_drop("DROP TABLE IF EXISTS mastery_emotion_attempts")
                    .unwrap();
                db.query_drop(
                    "CREATE TABLE mastery_emotion_attempts(marker INT NOT NULL) ENGINE=MyISAM",
                )
                .unwrap();
                let path = format!(
                    "$.AdventureAccounts.{}.ChallengeState",
                    serde_json::to_string(owner).unwrap()
                );
                let claimed = |value: &str| {
                    format!(
                        "COALESCE(JSON_CONTAINS(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT({value}.globals_json,'{path}')),'$.Claimed'),'57'),0)"
                    )
                };
                db.query_drop(format!("CREATE TRIGGER mastery_capsule_emotion_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN IF {}=1 AND {}=0 THEN INSERT INTO mastery_emotion_attempts VALUES(1); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='capsule emotion57 world save rejected'; END IF; END",claimed("NEW"),claimed("OLD"))).unwrap();
                Self(db)
            }
            fn attempts(&mut self) -> u64 {
                self.0
                    .query_first("SELECT COUNT(*) FROM mastery_emotion_attempts")
                    .unwrap()
                    .unwrap()
            }
        }
        impl Drop for EmotionProbe {
            fn drop(&mut self) {
                let _ = self
                    .0
                    .query_drop("DROP TRIGGER IF EXISTS mastery_capsule_emotion_fault");
                let _ = self
                    .0
                    .query_drop("DROP TABLE IF EXISTS mastery_emotion_attempts");
            }
        }
        let source = source();
        let game = &source["Game"];
        let families = game["OrdinaryThreeCardNetwork"]["MasteryHost"]
            .as_array()
            .unwrap();
        let account: AccountRecord =
            serde_json::from_value(game["InitialAccount"].clone()).unwrap();
        let store = Arc::new(store());
        let mut db = sql();
        let mut kills = 0;
        let mut source_faults = 0;
        let mut emotion_failures = 0;
        let mut ineligible_kills = 0;
        for family in families {
            let variant = family["Variant"].as_u64().unwrap();
            println!("mastery variant {variant} initial C4");
            let origin = &family["EntrySeed"];
            let id = origin["SelectedId"].as_u64().unwrap() as u16;
            let row = origin["Rows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["Id"] == id)
                .unwrap();
            seed(
                &mut db,
                &account,
                &json!({"PhysicalBeforeRow":row,"SourceOwnerRoster":origin["Rows"],"BeforeRevision":origin["Revision"],"BeforeWorld":origin["World"],"BeforeDocumentRevision":origin["DocumentRevision"],"MailboxBefore":origin["Mailbox"]}),
            );
            let now = family["Now"].as_u64().unwrap();
            let clock = Arc::new(Clock(AtomicU64::new(now)));
            let pending = Arc::new(PendingLogins::default());
            let auth = AuthService::new(store.clone(), pending.clone());
            let start = || {
                let listener = TcpListener::bind("127.0.0.1:0").unwrap();
                let address = listener.local_addr().unwrap();
                let host = NativeGameServer::start_with_clock(
                    listener,
                    store.clone(),
                    pending.clone(),
                    NativeGameConfig {
                        public_address: Ipv4Addr::LOCALHOST,
                        relay_port: 20181,
                        roster_slots: 50,
                    },
                    clock.clone(),
                )
                .unwrap();
                (address, host)
            };
            let authority = || {
                let snapshot = store.account_snapshot(&account.id).unwrap();
                let data = &snapshot.globals["AdventureAccounts"][&account.id];
                (
                    data["MasteryByCharacter"][id.to_string()]
                        .as_u64()
                        .unwrap_or(0),
                    data["Extra"].as_u64().unwrap_or(0),
                    data["Capsule"].as_u64().unwrap_or(0),
                )
            };
            let no_personal_ledger_entry = || {
                let snap = store.account_snapshot(&account.id).unwrap();
                let data = &snap.globals["AdventureAccounts"][&account.id];
                data["MasteryByCharacter"].get(id.to_string()).is_none()
            };
            let source_emotions = || {
                let snap = store.account_snapshot(&account.id).unwrap();
                let data = &snap.globals["AdventureAccounts"][&account.id];
                dof100_native_host::challenges::ChallengeCatalog::pinned()
                    .unwrap()
                    .claimed_emotions(data)
                    .unwrap()
            };
            let expected_authority = |step: &Value| {
                let after = &step["After"];
                (
                    after["Mastery"].as_u64().unwrap(),
                    after["Extra"].as_u64().unwrap(),
                    after["Capsule"].as_u64().unwrap(),
                )
            };
            let steps = family["Steps"].as_array().unwrap();
            let select = STANDARD.decode(steps[0]["Body"].as_str().unwrap()).unwrap();
            let verify_roster_options = |name: &str, frames: &[Vec<u8>]| {
                let source_step = steps.iter().find(|step| step["Name"] == name).unwrap();
                let expected = source_step["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                    .collect::<Vec<_>>();
                // Source C8, not C4, owns this account options frame. Compare
                // it independently before asserting the entire C4 fail prefix.
                assert_eq!(
                    require(frames, 0, 173),
                    require(&expected, 0, 173),
                    "{name}"
                );
            };
            let (address, host) = start();
            let (peer, _) = connect_mail_peer(address, &auth, &account, now, &select);
            let mut connection = Some((peer, host));
            for step in steps.iter().skip(1) {
                let name = step["Name"].as_str().unwrap();
                if name != "kill" {
                    println!("mastery variant {variant} step {name}");
                }
                if name.starts_with("roster-before-") {
                    continue;
                }
                if name == "restart-select" {
                    break;
                }
                if name == "restart-claim-fault" {
                    assert_eq!(variant, 1);
                    let (peer, host) = connection.take().unwrap();
                    drop(peer);
                    host.stop();
                    let before_snapshot = store.account_snapshot(&account.id).unwrap();
                    assert!(source_emotions().is_empty());
                    let catalog =
                        dof100_native_host::challenges::ChallengeCatalog::pinned().unwrap();
                    assert!(
                        catalog
                            .has_unclaimed_awards(
                                &before_snapshot.globals["AdventureAccounts"][&account.id]
                            )
                            .unwrap()
                    );
                    let (address, host) = start();
                    let (mut peer, roster) = connect_roster_peer(address, &auth, &account, now);
                    verify_roster_options("roster-before-claim-fault", &roster);
                    // Measure the claim itself, after the true C8 predecessor.
                    let before = read_row(&mut db, id);
                    let before_snapshot = store.account_snapshot(&account.id).unwrap();
                    let mut probe = EmotionProbe::new(&account.id);
                    peer.send(4, &select);
                    let mut frames = Vec::new();
                    let mut peek = [0u8; 1];
                    loop {
                        match peer.stream.peek(&mut peek) {
                            Ok(0) => break,
                            Ok(_) => frames.push(peer.read()),
                            Err(e)
                                if matches!(
                                    e.kind(),
                                    io::ErrorKind::ConnectionReset | io::ErrorKind::BrokenPipe
                                ) =>
                            {
                                break;
                            }
                            unexpected => {
                                panic!("expected emotion claim failure to close C4: {unexpected:?}")
                            }
                        }
                    }
                    assert_eq!(probe.attempts(), 1);
                    drop(probe);
                    drop(peer);
                    host.stop();
                    let expected = step["Frames"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                        .collect::<Vec<_>>();
                    assert!(!step["Error"].is_null());
                    assert_eq!(
                        frames.iter().map(|f| packet_key(f)).collect::<Vec<_>>(),
                        expected.iter().map(|f| packet_key(f)).collect::<Vec<_>>(),
                        "emotion57 original C4 prefix"
                    );
                    assert_eq!(require(&frames, 1, 4)[0], 1);
                    assert!(!frames.iter().any(|f| packet_key(f) == (0, 1763)));
                    assert_eq!(read_row(&mut db, id), before);
                    let after = store.account_snapshot(&account.id).unwrap();
                    assert_eq!(
                        after.revision - before_snapshot.revision,
                        step["After"]["Revision"].as_i64().unwrap()
                            - step["Before"]["Revision"].as_i64().unwrap()
                    );
                    assert_eq!(after.globals, before_snapshot.globals);
                    assert!(source_emotions().is_empty());
                    emotion_failures += 1;
                    continue;
                }
                if name == "recovery-select" {
                    assert!(connection.is_none());
                    let (address, host) = start();
                    let (peer, _) = connect_mail_peer(address, &auth, &account, now, &select);
                    connection = Some((peer, host));
                    assert_eq!(authority(), expected_authority(step));
                    continue;
                }
                let (peer, _) = connection.as_mut().expect("source active connection");
                let op = step["Opcode"].as_u64().unwrap() as u16;
                let body = STANDARD.decode(step["Body"].as_str().unwrap()).unwrap();
                let source_frames = step["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                    .collect::<Vec<_>>();
                let before = read_row(&mut db, id);
                let before_authority = authority();
                let revision = store.account_snapshot(&account.id).unwrap().revision;
                if name == "kill-save-fault" {
                    assert_eq!(
                        source_frames
                            .iter()
                            .map(|f| packet_key(f))
                            .collect::<Vec<_>>(),
                        vec![(0, 38)]
                    );
                    assert!(!step["Error"].is_null());
                    let mut probe = IdleProbe::new();
                    probe.enable();
                    peer.send(39, &body);
                    assert_eq!(packet_key(&peer.read()), (0, 38));
                    let mut byte = [0];
                    match peer.stream.read(&mut byte) {
                        Ok(0) => {}
                        Err(e)
                            if matches!(
                                e.kind(),
                                io::ErrorKind::ConnectionReset | io::ErrorKind::BrokenPipe
                            ) => {}
                        unexpected => panic!(
                            "expected full-level credit failure to close after ground prefix: {unexpected:?}"
                        ),
                    }
                    assert_eq!(probe.attempts(), 1);
                    drop(probe);
                    let (peer, host) = connection.take().unwrap();
                    drop(peer);
                    host.stop();
                    assert_eq!(read_row(&mut db, id), before);
                    assert_eq!(
                        store.account_snapshot(&account.id).unwrap().revision,
                        revision
                    );
                    assert_eq!(authority(), before_authority);
                    source_faults += 1;
                    continue;
                }
                if name == "settle-send-fault" {
                    assert_eq!(step["Rejected"], 1);
                    assert_eq!(step["Error"], "IOException");
                    assert!(source_frames.iter().any(|f| packet_key(f) == (0, 34)));
                    assert!(!source_frames.iter().any(|f| packet_key(f) == (0, 37)));
                    peer.send(46, &[]);
                    loop {
                        let frame = peer.read();
                        if packet_key(&frame) == (0, 34) {
                            break;
                        }
                    }
                    peer.stream.shutdown(std::net::Shutdown::Both).unwrap();
                    let (peer, host) = connection.take().unwrap();
                    drop(peer);
                    host.stop();
                    assert_eq!(authority(), expected_authority(step));
                    assert!(authority().0 > before_authority.0);
                    assert_eq!(
                        read_row(&mut db, id).effective_experience().unwrap(),
                        before.effective_experience().unwrap()
                    );
                    source_faults += 1;
                    break;
                }
                let frames = peer.command(op, &body);
                if matches!(op, 39 | 46) {
                    assert_eq!(
                        authority(),
                        expected_authority(step),
                        "{name} variant {variant}"
                    );
                    assert_eq!(
                        read_row(&mut db, id).effective_experience().unwrap(),
                        before.effective_experience().unwrap()
                    );
                    assert_eq!(read_row(&mut db, id).level, 100);
                    if variant == 3 {
                        assert_eq!(authority().0, 0);
                        assert!(no_personal_ledger_entry());
                        if matches!(name, "kill" | "settle") {
                            assert!(authority().1 > before_authority.1);
                            assert!(authority().2 > before_authority.2);
                        }
                    }
                    if matches!(name, "repeat-kill" | "repeat-settle") {
                        assert_eq!(authority(), before_authority);
                        assert_eq!(
                            store.account_snapshot(&account.id).unwrap().revision,
                            revision
                        );
                    } else {
                        let native = require(&frames, 0, 37);
                        let expected = require(&source_frames, 0, 37);
                        assert_eq!(native.len(), 91);
                        assert_eq!(&native[59..71], &expected[59..71]);
                        assert_eq!(
                            u64::from_le_bytes(native[63..71].try_into().unwrap()),
                            authority().0
                        );
                        assert_eq!(
                            step["After"]["LastMastery"].as_u64().unwrap(),
                            authority().0
                        );
                        if name == "kill" {
                            require(&frames, 0, 38);
                            kills += 1;
                            if variant == 3 {
                                ineligible_kills += 1;
                            }
                        }
                        if name == "settle" {
                            require(&frames, 0, 34);
                            require(&frames, 0, 35);
                        }
                    }
                }
            }
            if let Some((peer, host)) = connection.take() {
                drop(peer);
                host.stop();
            }
            println!("mastery variant {variant} restart C4");
            let (address, host) = start();
            let (mut peer, roster) = connect_roster_peer(address, &auth, &account, now);
            if variant == 1 {
                verify_roster_options("roster-before-restart", &roster);
            }
            let before_relog = read_row(&mut db, id);
            let before_snapshot = store.account_snapshot(&account.id).unwrap();
            let frames = peer.command(4, &select);
            assert_eq!(require(&frames, 1, 4)[0], 1);
            let last = steps
                .iter()
                .find(|step| step["Name"] == "restart-select")
                .unwrap();
            assert_eq!(authority(), expected_authority(last));
            assert_eq!(authority().0, family["FinalMastery"].as_u64().unwrap());
            if variant == 3 {
                assert_eq!(authority().0, 0);
                assert!(no_personal_ledger_entry());
            }
            if variant == 1 {
                assert_eq!(
                    authority(),
                    (
                        family["Limit"].as_u64().unwrap(),
                        u64::MAX,
                        family["CapsuleLimit"].as_u64().unwrap()
                    )
                );
                assert_eq!(read_row(&mut db, id), before_relog);
                let after = store.account_snapshot(&account.id).unwrap();
                assert_eq!(after.revision, before_snapshot.revision + 1);
                let old = &before_snapshot.globals["AdventureAccounts"][&account.id];
                let new = &after.globals["AdventureAccounts"][&account.id];
                let mut old_state: Value =
                    serde_json::from_str(old["ChallengeState"].as_str().unwrap()).unwrap();
                let new_state: Value =
                    serde_json::from_str(new["ChallengeState"].as_str().unwrap()).unwrap();
                old_state["Claimed"] = json!([57]);
                assert_eq!(old_state, new_state);
                assert_eq!(new["Emotes"], old["Emotes"]);
                assert_eq!(source_emotions(), vec![38]);
                assert_eq!(last["After"]["Emotions"], json!([38]));
                let expected = last["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                    .collect::<Vec<_>>();
                assert_eq!(require(&frames, 0, 1763), require(&expected, 0, 1763));
                drop(peer);
                host.stop();
                let (address, host) = start();
                let (mut peer, roster) = connect_roster_peer(address, &auth, &account, now);
                verify_roster_options("roster-before-repeat", &roster);
                let frames = peer.command(4, &select);
                assert_eq!(require(&frames, 1, 4)[0], 1);
                let repeat = steps.last().unwrap();
                assert_eq!(repeat["Name"], "restart-repeat");
                let expected = repeat["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                    .collect::<Vec<_>>();
                assert_eq!(require(&frames, 0, 1763), require(&expected, 0, 1763));
                assert_eq!(
                    store.account_snapshot(&account.id).unwrap().revision,
                    after.revision
                );
                assert_eq!(read_row(&mut db, id), before_relog);
                assert_eq!(source_emotions(), vec![38]);
                drop(peer);
                host.stop();
            } else {
                drop(peer);
                host.stop();
            }
        }
        assert_eq!(kills, 128);
        assert_eq!(ineligible_kills, 32);
        assert_eq!(source_faults, 2);
        assert_eq!(emotion_failures, 1);
        println!(
            "NATIVE_ORDINARY_MASTERY_HOST_TCP_PASS families=4 kills=128 eligible100=true ineligible100-team-only=true N37-authority-display=true saturation=true C39-world-close=true source-C46-N37-failure=true native-close-after-N34=true emotion57-independent-reject-retry=true fresh-relog=true"
        );
    }

    #[test]
    #[ignore = "actual pinned source directory plus live dungeon5 full TCP path and MySQL authority; Actions only"]
    fn actual_source_dungeon_five_complete_tcp() {
        run_source_dungeon_base(5, 50, 8);
    }
    #[test]
    #[ignore = "actual min-level and rejected SQL entry then complete dungeon6 real TCP/MySQL; Actions only"]
    fn actual_source_dungeon_six_complete_tcp() {
        dungeon_entry_denial(6, 5, "DungeonSixLow", false);
        run_source_dungeon_base(6, 63, 7);
    }
    #[test]
    #[ignore = "actual min-level, rejected SQL entry and pickup retry then complete dungeon7 real TCP/MySQL; Actions only"]
    fn actual_source_dungeon_seven_complete_tcp() {
        dungeon_entry_denial(7, 11, "DungeonSevenLow", false);
        run_source_dungeon_base(7, 52, 7);
    }
    #[test]
    #[ignore = "actual min-level, rejected SQL entry and card retry then complete dungeon8 real TCP/MySQL; Actions only"]
    fn actual_source_dungeon_eight_complete_tcp() {
        dungeon_entry_denial(8, 13, "DungeonEightLow", false);
        base_loot_tapes(8, "DungeonEight", 61);
        run_source_dungeon_base(8, 61, 7);
    }
    #[test]
    #[ignore = "source selection-page/no-run, low/zero-fatigue admission, stale room, paid card SQL retry and dungeon9 real TCP/MySQL; Actions only"]
    fn actual_source_dungeon_nine_complete_tcp() {
        dungeon_entry_denial(9, 8, "DungeonNineLow", false);
        dungeon_entry_denial(9, 8, "DungeonNineFatigue", true);
        base_loot_tapes(9, "DungeonNine", 55);
        run_source_dungeon_base(9, 55, 7);
    }
    #[test]
    #[ignore = "source full-width dungeon1000 entry, selector, loading, loot, cards and physical TCP/MySQL; Actions only"]
    fn actual_source_dungeon_thousand_complete_tcp() {
        dungeon_entry_denial(1000, 14, "DungeonThousandLow", false);
        dungeon_entry_denial(1000, 14, "DungeonThousandFatigue", true);
        base_loot_tapes(1000, "DungeonThousand", 63);
        run_source_dungeon_base(1000, 63, 7);
    }
    #[test]
    #[ignore = "pinned Gate19 source plus real native TCP/MySQL; Actions only"]
    fn actual_source_gate19_101_complete_tcp() {
        run_source_dungeon_base(101, 88, 11);
    }
    #[test]
    #[ignore = "pinned Gate19 source plus real native TCP/MySQL; Actions only"]
    fn actual_source_gate19_102_complete_tcp() {
        run_source_dungeon_base(102, 80, 11);
    }
    #[test]
    #[ignore = "pinned Gate19 source plus real native TCP/MySQL; Actions only"]
    fn actual_source_gate19_103_complete_tcp() {
        run_source_dungeon_base(103, 62, 9);
    }
    #[test]
    #[ignore = "pinned Gate19 source plus real native TCP/MySQL; Actions only"]
    fn actual_source_gate19_104_complete_tcp() {
        run_source_dungeon_base(104, 86, 9);
    }
    #[test]
    #[ignore = "pinned Gate32 source plus real native TCP/MySQL; Actions only"]
    fn actual_source_gate32_190_complete_tcp() {
        run_source_dungeon_base(190, 106, 16);
    }
    #[test]
    #[ignore = "pinned Gate32 source plus real native TCP/MySQL; Actions only"]
    fn actual_source_gate32_191_complete_tcp() {
        run_source_dungeon_base(191, 110, 14);
    }
    #[test]
    #[ignore = "pinned Gate32 source plus real native TCP/MySQL; Actions only"]
    fn actual_source_gate32_192_complete_tcp() {
        run_source_dungeon_base(192, 88, 12);
    }
    #[test]
    #[ignore = "pinned Gate32 source plus real native TCP/MySQL; Actions only"]
    fn actual_source_gate32_193_complete_tcp() {
        run_source_dungeon_base(193, 105, 13);
    }
    #[test]
    #[ignore = "pinned Gate32 source plus real native TCP/MySQL; Actions only"]
    fn actual_source_gate32_194_complete_tcp() {
        run_source_dungeon_base(194, 130, 15);
    }
    fn dungeon_request(dungeon: u32, difficulty: u8) -> [u8; 5] {
        let mut body = [0; 5];
        body[..4].copy_from_slice(&dungeon.to_le_bytes());
        body[4] = difficulty;
        body
    }
    fn base_loot_tapes(dungeon: u32, source_key: &str, expected_actors: usize) {
        use dof100_native_host::ordinary3_combat::{LootContext, roll_loot};
        struct Tape<'a> {
            calls: &'a [Value],
            at: usize,
        }
        impl LootRandom for Tape<'_> {
            fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
                let row = &self.calls[self.at];
                self.at += 1;
                assert_eq!(row["Method"], kind.name());
                assert_eq!(row["Min"], min);
                assert_eq!(row["Max"], max);
                Ok(row["Value"].as_i64().unwrap())
            }
        }
        let source = source();
        let tapes = &source["Game"]["OrdinaryThreeCardNetwork"][source_key]["LootTapes"];
        let metadata: Value = serde_json::from_slice(
            dof100_native_host::ordinary_catalog::additional(dungeon)
                .unwrap()
                .1
                .metadata,
        )
        .unwrap();
        let cases = tapes["Cases"].as_array().unwrap();
        assert_eq!(cases.len(), expected_actors * 3);
        let mut witnessed = std::collections::BTreeSet::new();
        let mut draws = 0;
        for case in cases {
            let map = case["Map"].as_u64().unwrap();
            let actor = case["Actor"].as_u64().unwrap();
            assert!(witnessed.insert((map, actor, case["Mode"].as_u64().unwrap())));
            let actual_actor = metadata["Maps"]
                .as_array()
                .unwrap()
                .iter()
                .find(|m| m["Map"] == map)
                .unwrap()["Actors"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["Id"] == actor)
                .unwrap();
            assert_eq!(actual_actor["Level"], case["Level"]);
            assert_eq!(actual_actor["Kind"], case["Kind"]);
            assert_eq!(actual_actor["Code"], case["Monster"]);
            let mut tape = Tape {
                calls: case["Calls"].as_array().unwrap(),
                at: 0,
            };
            let result = roll_loot(
                &LootContext {
                    dungeon,
                    map: map as u32,
                    actor: actor as u32,
                    level: case["Level"].as_i64().unwrap() as i32,
                    kind: case["Kind"].as_i64().unwrap() as i32,
                    difficulty: 0,
                    members: 1,
                    monster: case["Monster"].as_u64().unwrap() as u32,
                    allow_items: true,
                    equipment_percent: tapes["Equipment"].as_i64().unwrap() as i32,
                    world_percent: tapes["World"].as_i64().unwrap() as i32,
                },
                &mut tape,
            )
            .unwrap();
            assert_eq!(
                serde_json::to_value(result).unwrap(),
                case["Loot"],
                "source map={map} actor={actor}"
            );
            assert_eq!(tape.at, tape.calls.len());
            draws += tape.at;
        }
        println!(
            "NATIVE_ORDINARY_DUNGEON{dungeon}_LOOT_SOURCE_PASS cases={} exact-draws={draws}",
            cases.len()
        );
    }
    fn run_source_dungeon_base(dungeon: u32, expected_kills: i64, expected_rooms: usize) {
        let source = source();
        let game = &source["Game"];
        let gate32 = matches!(dungeon, 190..=194);
        let district = gate32 || matches!(dungeon, 101..=104);
        let auto_quest = if gate32 { 13053 } else { 13050 };
        let quest_key = auto_quest.to_string();
        let power_item = if gate32 { 10099829 } else { 3341 };
        let district_name = if gate32 { "GATE32" } else { "GATE19" };
        let family = &game["OrdinaryThreeCardNetwork"][match dungeon {
            5 => "DungeonFive",
            6 => "DungeonSix",
            7 => "DungeonSeven",
            8 => "DungeonEight",
            9 => "DungeonNine",
            1000 => "DungeonThousand",
            101 => "DungeonGate19One",
            102 => "DungeonGate19Two",
            103 => "DungeonGate19Three",
            104 => "DungeonGate19Four",
            190 => "DungeonGate32One",
            191 => "DungeonGate32Two",
            192 => "DungeonGate32Three",
            193 => "DungeonGate32Four",
            194 => "DungeonGate32Five",
            _ => panic!("unexpected source base route"),
        }];
        assert_eq!(
            family["OnEntryCandidates"],
            if district {
                json!([auto_quest])
            } else {
                json!([])
            }
        );
        let metadata: Value = serde_json::from_slice(
            dof100_native_host::ordinary_catalog::additional(dungeon)
                .unwrap()
                .1
                .metadata,
        )
        .unwrap();
        let directory = dof100_native_host::ordinary_catalog::source_directory().unwrap();
        assert_eq!(
            directory, &family["Directory"],
            "complete actual Source directory"
        );
        assert_eq!(
            metadata, family["Metadata"],
            "independently emitted immutable metadata"
        );
        let ids = directory["StoryIds"]
            .as_array()
            .unwrap()
            .iter()
            .chain(directory["CirculationIds"].as_array().unwrap())
            .map(|id| id.as_u64().unwrap())
            .collect::<std::collections::BTreeSet<_>>();
        let entries = directory["Entries"].as_array().unwrap();
        assert_eq!(
            ids,
            entries
                .iter()
                .map(|row| row["Dungeon"].as_u64().unwrap())
                .collect::<std::collections::BTreeSet<_>>()
        );
        assert!(
            entries
                .iter()
                .filter(|row| row["Dungeon"] != 3
                    && row["Dungeon"] != 5
                    && row["Dungeon"] != 6
                    && row["Dungeon"] != 7
                    && row["Dungeon"] != 8
                    && row["Dungeon"] != 9
                    && row["Dungeon"] != 1000
                    && row["Dungeon"] != 101
                    && row["Dungeon"] != 102
                    && row["Dungeon"] != 103
                    && row["Dungeon"] != 104
                    && row["Dungeon"] != 190
                    && row["Dungeon"] != 191
                    && row["Dungeon"] != 192
                    && row["Dungeon"] != 193
                    && row["Dungeon"] != 194)
                .all(
                    |row| !dof100_native_host::ordinary_catalog::native_ordinary(
                        row["Dungeon"].as_u64().unwrap() as u32
                    )
                )
        );
        let account: AccountRecord =
            serde_json::from_value(game["InitialAccount"].clone()).unwrap();
        let origin = &family["EntrySeed"];
        let id = origin["SelectedId"].as_u64().unwrap() as u16;
        let row = origin["Rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["Id"] == id)
            .unwrap();
        let store = Arc::new(store());
        let mut db = sql();
        seed(
            &mut db,
            &account,
            &json!({"PhysicalBeforeRow":row,"SourceOwnerRoster":origin["Rows"],"BeforeRevision":origin["Revision"],"BeforeWorld":origin["World"],"BeforeDocumentRevision":origin["DocumentRevision"],"MailboxBefore":origin["Mailbox"]}),
        );
        let steps = family["Commands"].as_array().unwrap();
        let now =
            ((steps[0]["NowTicks"].as_i64().unwrap() - 621_355_968_000_000_000) / 10_000) as u64;
        let clock = Arc::new(Clock(AtomicU64::new(now)));
        let pending = Arc::new(PendingLogins::default());
        let auth = AuthService::new(store.clone(), pending.clone());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let host = NativeGameServer::start_with_clock(
            listener,
            store.clone(),
            pending,
            NativeGameConfig {
                public_address: Ipv4Addr::LOCALHOST,
                relay_port: 20181,
                roster_slots: 50,
            },
            clock,
        )
        .unwrap();
        let select = STANDARD.decode(steps[0]["Body"].as_str().unwrap()).unwrap();
        let (mut peer, _) = connect_mail_peer(address, &auth, &account, now, &select);
        peer.command(1715, &[]);
        if !district {
            let before = read_row(&mut db, id);
            let rejected = peer.command(16, &dungeon_request(dungeon, 0));
            assert_eq!(require(&rejected, 1, 16), &[0, 20, 0]);
            assert_eq!(read_row(&mut db, id), before);
            peer.command(36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5]);
            peer.command(35, &[194, 1, 74, 1, 2, 0, 0]);
            peer.command(36, &[38, 0, 0, 0, 2, 44, 1, 250, 0, 5]);
        }
        let mut kills = 0;
        let mut picked = false;
        let mut visited = std::collections::BTreeSet::new();
        let mut frozen = None;
        let mut current_map = 0;
        let mut sql_fault_attempts = 0;
        let mut pickup_fault_attempts = 0;
        let mut card_fault_attempts = 0;
        let mut paid_fault_attempts = 0;
        let mut paid_reward = None;
        let mut selector_count = 0;
        let mut rejected_progress = 0;
        let mut power_attempts = 0;
        let mut power_hits = 0;
        let mut power_exhausted = 0;
        let mut power_guards = 0;
        let mut power_counts = std::collections::BTreeMap::new();
        for step in steps.iter().skip(if district { 2 } else { 3 }) {
            let op = step["Opcode"].as_u64().unwrap() as u16;
            let body = STANDARD.decode(step["Body"].as_str().unwrap()).unwrap();
            let name = step["Name"].as_str().unwrap();
            if name == "restart-select" {
                break;
            }
            let before = read_row(&mut db, id);
            let rev_before = store.account_snapshot(&account.id).unwrap().revision;
            let frames = if matches!(
                name,
                "entry-sql-rejected" | "free-card-sql-rejected" | "paid-card-sql-rejected"
            ) {
                let before_document = document(&mut db);
                let mut probe = IdleProbe::new();
                probe.enable();
                let frames = peer.command(op, &body);
                let attempts = probe.attempts();
                assert_eq!(attempts, 1);
                if name == "entry-sql-rejected" {
                    sql_fault_attempts = attempts;
                } else if name == "free-card-sql-rejected" {
                    card_fault_attempts = attempts;
                } else {
                    paid_fault_attempts = attempts;
                }
                drop(probe);
                assert_eq!(document(&mut db), before_document);
                frames
            } else {
                peer.command(op, &body)
            };
            let after = read_row(&mut db, id);
            let source_before: CharacterRecord =
                serde_json::from_value(step["Before"]["Physical"].clone()).unwrap();
            let source_after: CharacterRecord =
                serde_json::from_value(step["After"]["Physical"].clone()).unwrap();
            let source_frames = step["Frames"]
                .as_array()
                .unwrap()
                .iter()
                .map(|frame| STANDARD.decode(frame.as_str().unwrap()).unwrap())
                .collect::<Vec<_>>();
            let xp_delta = |a: &CharacterRecord, b: &CharacterRecord| {
                b.effective_experience().unwrap() - a.effective_experience().unwrap()
            };
            match (op, name) {
                (36, "gate19-login-departure" | "gate19-entrance") => {
                    assert_eq!(require(&frames, 0, 23), require(&source_frames, 0, 23));
                    assert_eq!(
                        after.state().unwrap()["last_public_town"],
                        source_after.state().unwrap()["last_public_town"]
                    );
                }
                (39, "power-attempt") => {
                    assert!(district);
                    let code = u32::from_le_bytes(body[..4].try_into().unwrap());
                    let used = power_counts.entry((current_map, code)).or_insert(0i32);
                    *used += 1;
                    let count = |row: &CharacterRecord| -> i64 {
                        row.state().unwrap()["inventory"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .filter(|r| r[1] == power_item)
                            .map(|r| r[2].as_i64().unwrap())
                            .sum()
                    };
                    let delta = count(&after) - count(&before);
                    assert!((0..=1).contains(&delta));
                    assert!(!frames.iter().any(|frame| packet_key(frame) == (0, 38)));
                    if delta == 1 {
                        power_hits += 1;
                        assert!(!require(&frames, 0, 14).is_empty());
                        let suffix = format!(":{current_map}:{code}:{used}");
                        assert!(
                            after.state().unwrap()["dungeon_reward_receipts"]
                                .as_object()
                                .unwrap()
                                .iter()
                                .any(|(key, value)| {
                                    key.starts_with("power:")
                                        && key.ends_with(&suffix)
                                        && value.as_bool() == Some(true)
                                })
                        );
                    } else {
                        assert!(frames.is_empty());
                        assert_eq!(before, after);
                    }
                    power_attempts += 1;
                }
                (39, "power-before-ready" | "power-wrong-room") => {
                    assert!(district && frames.is_empty() && source_frames.is_empty());
                    assert_eq!(before, after);
                    assert_eq!(
                        store.account_snapshot(&account.id).unwrap().revision,
                        rev_before
                    );
                    power_guards += 1;
                }
                (39, "power-exhausted") => {
                    assert!(frames.is_empty());
                    assert!(source_frames.is_empty());
                    assert_eq!(before, after);
                    assert_eq!(
                        store.account_snapshot(&account.id).unwrap().revision,
                        rev_before
                    );
                    power_exhausted += 1;
                }
                (15, "selector-no-run") => {
                    assert_eq!(require(&frames, 1, 15), require(&source_frames, 1, 15));
                    assert_eq!(require(&frames, 0, 27), require(&source_frames, 0, 27));
                    assert_eq!(before, after);
                    assert_eq!(
                        store.account_snapshot(&account.id).unwrap().revision,
                        rev_before
                    );
                    selector_count += 1;
                }
                (16, "repeat-entry-loading" | "repeat-entry-dungeon")
                | (39, "kill-before-ready" | "stale-old-room-kill") => {
                    assert!(source_frames.is_empty());
                    assert!(frames.is_empty());
                    assert_eq!(before, after);
                    assert_eq!(
                        store.account_snapshot(&account.id).unwrap().revision,
                        rev_before
                    );
                    rejected_progress += 1;
                }
                (16, "wrong-entrance") => {
                    assert_eq!(require(&frames, 1, 16), require(&source_frames, 1, 16));
                    assert_eq!(before, after);
                    assert_eq!(
                        store.account_snapshot(&account.id).unwrap().revision,
                        rev_before
                    );
                }
                (16, "entry-sql-rejected") => {
                    assert_eq!(require(&frames, 1, 16), require(&source_frames, 1, 16));
                    assert_eq!(before, after);
                    assert_eq!(
                        store.account_snapshot(&account.id).unwrap().revision,
                        rev_before
                    );
                }
                (16, "entry-fixed-normal" | "entry-selected-difficulty") => {
                    assert_eq!(require(&frames, 1, 16), require(&source_frames, 1, 16));
                    assert_eq!(require(&frames, 0, 28), require(&source_frames, 0, 28));
                    assert_eq!(require(&frames, 0, 29), require(&source_frames, 0, 29));
                    assert_eq!(
                        after.state().unwrap()["fatigue"],
                        source_after.state().unwrap()["fatigue"]
                    );
                    assert_eq!(
                        before.state().unwrap()["fatigue"].as_i64().unwrap()
                            - after.state().unwrap()["fatigue"].as_i64().unwrap(),
                        1
                    );
                    if district {
                        assert_eq!(
                            after.state().unwrap()["accepted_quests"],
                            serde_json::json!([auto_quest])
                        );
                        assert_eq!(require(&frames, 0, 561), require(&source_frames, 0, 561));
                    }
                    current_map = metadata["FirstMap"].as_u64().unwrap() as u32;
                    visited.insert(current_map);
                }
                (45, "uncleared-door-denied") => {
                    assert_eq!(require(&frames, 1, 45), require(&source_frames, 1, 45));
                    assert_eq!(read_row(&mut db, id), before);
                }
                (45, "move") => {
                    assert_eq!(require(&frames, 1, 45), require(&source_frames, 1, 45));
                    assert_eq!(require(&frames, 0, 29), require(&source_frames, 0, 29));
                    let cell = metadata["Ordinary"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|c| c["X"] == body[0] && c["Y"] == body[1])
                        .unwrap();
                    current_map = cell["Id"].as_u64().unwrap() as u32;
                    visited.insert(current_map);
                    assert_eq!(
                        after.state().unwrap()["fatigue"],
                        before.state().unwrap()["fatigue"]
                    );
                }
                (37, "load") => {
                    require(&frames, 1, 37);
                    assert_eq!(after, before);
                }
                (39, "kill") => {
                    let death = require(&frames, 0, 38);
                    require(&frames, 0, 37);
                    assert_eq!(
                        xp_delta(&before, &after),
                        xp_delta(&source_before, &source_after),
                        "ordinary C39 XP actor {}",
                        u32::from_le_bytes(body[..4].try_into().unwrap())
                    );
                    let count = u16::from_le_bytes(death[2..4].try_into().unwrap()) as usize;
                    assert!(death.len() >= 4 + count * 161);
                    let map = metadata["Maps"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|m| m["Map"] == current_map)
                        .unwrap();
                    let actor = u32::from_le_bytes(body[..4].try_into().unwrap());
                    let actor = map["Actors"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|a| a["Id"] == actor)
                        .unwrap();
                    assert_eq!(actor["Level"], metadata["Level"]);
                    kills += 1;
                    if district {
                        let state = after.state().unwrap();
                        assert_eq!(
                            state["epic_hunt_counts"][quest_key.as_str()],
                            source_after.state().unwrap()["epic_hunt_counts"][quest_key.as_str()]
                        );
                        assert_eq!(state["epic_hunt_counts"][quest_key.as_str()][0], kills);
                        assert_eq!(require(&frames, 0, 561), require(&source_frames, 0, 561));
                        let quest_at = frames
                            .iter()
                            .position(|frame| packet_key(frame) == (0, 561))
                            .unwrap();
                        let ground_at = frames
                            .iter()
                            .position(|frame| packet_key(frame) == (0, 38))
                            .unwrap();
                        assert!(quest_at < ground_at);
                    }
                    for raw_drop in death[4..4 + count * 161].chunks_exact(161) {
                        let key = u32::from_le_bytes(raw_drop[..4].try_into().unwrap());
                        let item = u32::from_le_bytes(raw_drop[6..10].try_into().unwrap());
                        let amount = u32::from_le_bytes(raw_drop[10..14].try_into().unwrap());
                        assert!(
                            amount > 0
                                && (item == 0
                                    || metadata["Items"]
                                        .as_array()
                                        .unwrap()
                                        .iter()
                                        .any(|r| r["Item"] == item))
                        );
                        if !picked {
                            let pick_before = read_row(&mut db, id);
                            if dungeon == 7 {
                                let rev = store.account_snapshot(&account.id).unwrap().revision;
                                let document_before = document(&mut db);
                                let mut probe = IdleProbe::new();
                                probe.enable();
                                let rejected = peer.command(43, &key.to_le_bytes());
                                pickup_fault_attempts = probe.attempts();
                                assert_eq!(pickup_fault_attempts, 1);
                                drop(probe);
                                let source_failed = family["Pickups"][0]["Failed"]["Frames"]
                                    .as_array()
                                    .unwrap()
                                    .iter()
                                    .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                                    .collect::<Vec<_>>();
                                assert_eq!(
                                    require(&rejected, 1, 43),
                                    require(&source_failed, 1, 43)
                                );
                                assert_eq!(read_row(&mut db, id), pick_before);
                                assert_eq!(
                                    store.account_snapshot(&account.id).unwrap().revision,
                                    rev
                                );
                                assert_eq!(document(&mut db), document_before);
                            }
                            let received = peer.command(43, &key.to_le_bytes());
                            assert_eq!(require(&received, 1, 43), &[1]);
                            let saved = read_row(&mut db, id);
                            if item == 0 {
                                assert_eq!(gold(&saved) - gold(&pick_before), i64::from(amount));
                            } else {
                                assert_eq!(
                                    item_count(&saved, item) - item_count(&pick_before, item),
                                    i64::from(amount)
                                );
                            }
                            let receipt = saved.state().unwrap()["dungeon_reward_receipts"]
                                .as_object()
                                .unwrap()
                                .iter()
                                .find(|(k, v)| {
                                    k.starts_with("pickup:")
                                        && k.ends_with(&format!(":{key}"))
                                        && **v == true
                                })
                                .map(|(k, _)| k.clone())
                                .unwrap();
                            assert!(receipt.starts_with("pickup:"));
                            let repeated = peer.command(43, &key.to_le_bytes());
                            assert_eq!(require(&repeated, 1, 43), &[1]);
                            assert_eq!(read_row(&mut db, id), saved);
                            picked = true;
                        }
                    }
                }
                (39, "repeat-kill") => {
                    assert_eq!(require(&frames, 0, 38), require(&source_frames, 0, 38));
                    assert_eq!(before, after);
                    assert_eq!(
                        store.account_snapshot(&account.id).unwrap().revision,
                        rev_before
                    );
                }
                (46, "clear") => {
                    let reward = require(&frames, 0, 35);
                    let number = |offset: usize| {
                        u32::from_le_bytes(reward[offset..offset + 4].try_into().unwrap())
                    };
                    assert_eq!(
                        xp_delta(&before, &after),
                        xp_delta(&source_before, &source_after)
                    );
                    assert_eq!(require(&frames, 0, 37), require(&source_frames, 0, 37));
                    frozen = Some((number(168), number(164)));
                    paid_reward = Some((number(188), number(199)));
                    let order = frames.iter().map(|f| packet_key(f)).collect::<Vec<_>>();
                    assert!(
                        order.iter().position(|v| *v == (0, 34)).unwrap()
                            < order.iter().position(|v| *v == (0, 35)).unwrap()
                    );
                }
                (46, "repeat-clear") => {
                    assert!(frames.is_empty());
                    assert_eq!(before, after);
                }
                (69, "scroll") | (70, "card-layout") => assert_eq!(require(&frames, 1, op)[0], 1),
                (71, "free-card-sql-rejected") => {
                    assert_eq!(require(&frames, 1, 71), require(&source_frames, 1, 71));
                    assert_eq!(before, after);
                    assert_eq!(
                        store.account_snapshot(&account.id).unwrap().revision,
                        rev_before
                    );
                }
                (71, "free-card") => {
                    let (free, amount) = frozen.unwrap();
                    assert_eq!(require(&frames, 1, 71)[0], 1);
                    require_asset_delta(&before, &after, free, amount);
                }
                (71, "paid-card-sql-rejected") => {
                    assert_eq!(require(&frames, 1, 71), require(&source_frames, 1, 71));
                    assert_eq!(before, after);
                    assert_eq!(
                        store.account_snapshot(&account.id).unwrap().revision,
                        rev_before
                    );
                }
                (71, "paid-card") => {
                    let (item, cost) = paid_reward.unwrap();
                    assert_eq!(cost, 4000);
                    assert_eq!(require(&frames, 1, 71)[0], 1);
                    assert_eq!(gold(&before) - gold(&after), i64::from(cost));
                    assert_eq!(item_count(&after, item) - item_count(&before, item), 1);
                    assert!(
                        after.state().unwrap()["dungeon_reward_receipts"]
                            .as_object()
                            .unwrap()
                            .iter()
                            .any(|(k, v)| k.starts_with("paid-card:") && *v == true)
                    );
                }
                (71, "repeat-paid-card") => {
                    assert_eq!(require(&frames, 1, 71)[0], 1);
                    assert_eq!(before, after);
                    assert_eq!(
                        store.account_snapshot(&account.id).unwrap().revision,
                        rev_before
                    );
                }
                (71, "repeat-card") => {
                    assert_eq!(require(&frames, 1, 71)[0], 1);
                    assert_eq!(before, after);
                }
                (42, "exit") => {
                    assert_eq!(require(&frames, 1, 42), require(&source_frames, 1, 42));
                    assert_eq!(require(&frames, 0, 23), require(&source_frames, 0, 23));
                    assert_eq!(gold(&after), gold(&before));
                }
                _ => panic!("unhandled ordinary Source command C{op}:{name}"),
            }
        }
        let pickup = &family["Pickups"][0];
        let src_pick_before: CharacterRecord =
            serde_json::from_value(pickup["First"]["Before"]["Physical"].clone()).unwrap();
        let src_pick_after: CharacterRecord =
            serde_json::from_value(pickup["First"]["After"]["Physical"].clone()).unwrap();
        let picked_item = pickup["Item"].as_u64().unwrap() as u32;
        let picked_count = pickup["Count"].as_i64().unwrap();
        if picked_item == 0 {
            assert_eq!(gold(&src_pick_after) - gold(&src_pick_before), picked_count);
        } else {
            assert_eq!(
                item_count(&src_pick_after, picked_item)
                    - item_count(&src_pick_before, picked_item),
                picked_count
            );
        }
        assert_eq!(
            pickup["Replay"]["Before"]["Revision"],
            pickup["Replay"]["After"]["Revision"]
        );
        assert_eq!(kills, family["KillerCommands"].as_i64().unwrap());
        assert_eq!(
            (kills, visited.len(), picked),
            (expected_kills, expected_rooms, true)
        );
        assert_eq!(
            sql_fault_attempts,
            family["EntryFaultAttempts"].as_u64().unwrap()
        );
        assert_eq!(
            pickup_fault_attempts,
            family["PickupFaultAttempts"].as_u64().unwrap()
        );
        assert_eq!(
            card_fault_attempts,
            family["CardFaultAttempts"].as_u64().unwrap()
        );
        assert_eq!(
            paid_fault_attempts,
            family["PaidFaultAttempts"].as_u64().unwrap()
        );
        if matches!(dungeon, 9 | 1000) || district {
            assert_eq!((selector_count, rejected_progress), (2, 4));
        }
        if district {
            assert_eq!(power_attempts, family["PowerAttempts"].as_i64().unwrap());
            assert_eq!(power_exhausted, family["PowerExhausted"].as_i64().unwrap());
            assert_eq!(power_guards, 2);
            assert_eq!(
                power_attempts,
                match dungeon {
                    101 => 5,
                    102 | 103 => 23,
                    104 => 44,
                    190 => 15,
                    191 => 14,
                    192 => 12,
                    193 | 194 => 11,
                    _ => unreachable!(),
                }
            );
            let saved = read_row(&mut db, id);
            assert_eq!(
                saved.state().unwrap()["epic_hunt_counts"][quest_key.as_str()],
                serde_json::json!([kills, 1])
            );
            println!("NATIVE_{district_name}_HUNT_TCP_PASS dungeon={dungeon} kills={kills} boss=1");
            println!(
                "NATIVE_{district_name}_HOST_PASS dungeon={dungeon} attempts={power_attempts} exhausted={power_exhausted} observed-hits={power_hits} actual-tcp=true difficulty=4"
            );
        }
        drop(peer);
        host.stop();
        if dungeon == 1000 {
            let before = read_row(&mut db, id);
            let source_step = steps.last().unwrap();
            assert_eq!(source_step["Name"], "restart-select");
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let pending = Arc::new(PendingLogins::default());
            let auth = AuthService::new(store.clone(), pending.clone());
            let host = NativeGameServer::start_with_clock(
                listener,
                store.clone(),
                pending,
                NativeGameConfig {
                    public_address: Ipv4Addr::LOCALHOST,
                    relay_port: 20181,
                    roster_slots: 50,
                },
                Arc::new(Clock(AtomicU64::new(now))),
            )
            .unwrap();
            let (peer, _) = connect_mail_peer(address, &auth, &account, now, &select);
            let after = read_row(&mut db, id);
            assert_eq!(gold(&after), gold(&before));
            assert_eq!(
                after.effective_experience().unwrap(),
                before.effective_experience().unwrap()
            );
            assert_eq!(
                after.state().unwrap()["fatigue"],
                before.state().unwrap()["fatigue"]
            );
            assert_eq!(
                after.state().unwrap()["inventory"],
                before.state().unwrap()["inventory"]
            );
            assert_eq!(
                after.state().unwrap()["dungeon_reward_receipts"],
                before.state().unwrap()["dungeon_reward_receipts"]
            );
            drop(peer);
            host.stop();
            println!("NATIVE_ORDINARY_DUNGEON1000_RELOG_TCP_PASS assets-and-receipts=true");
        }
        println!(
            "NATIVE_ORDINARY_DUNGEON{dungeon}_TCP_PASS directory={} kills={kills} rooms={} actual-pickup=true fixed-normal={} paid-fatigue=1 repeat-kill=true repeat-clear=true repeat-card=true exit-original-position=true entry-sql-fault-attempts={sql_fault_attempts} pickup-sql-fault-attempts={pickup_fault_attempts} card-sql-fault-attempts={card_fault_attempts} paid-sql-fault-attempts={paid_fault_attempts} selectors-no-run={selector_count} stale-or-phase-guards={rejected_progress}",
            entries.len(),
            visited.len(),
            !district
        );
    }

    fn dungeon_entry_denial(dungeon: u32, minimum: u8, source_key: &str, exhausted: bool) {
        let source = source();
        let game = &source["Game"];
        let low = &game["OrdinaryThreeCardNetwork"][source_key];
        assert_eq!(low["Minimum"], minimum);
        assert_eq!(low["Exhausted"], exhausted);
        let account: AccountRecord =
            serde_json::from_value(game["InitialAccount"].clone()).unwrap();
        let origin = &low["EntrySeed"];
        let id = origin["SelectedId"].as_u64().unwrap() as u16;
        let row = origin["Rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["Id"] == id)
            .unwrap();
        let store = Arc::new(store());
        let mut db = sql();
        seed(
            &mut db,
            &account,
            &json!({"PhysicalBeforeRow":row,"SourceOwnerRoster":origin["Rows"],"BeforeRevision":origin["Revision"],"BeforeWorld":origin["World"],"BeforeDocumentRevision":origin["DocumentRevision"],"MailboxBefore":origin["Mailbox"]}),
        );
        let now = ((low["NowTicks"].as_i64().unwrap() - 621_355_968_000_000_000) / 10_000) as u64;
        let clock = Arc::new(Clock(AtomicU64::new(now)));
        let pending = Arc::new(PendingLogins::default());
        let auth = AuthService::new(store.clone(), pending.clone());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let host = NativeGameServer::start_with_clock(
            listener,
            store.clone(),
            pending,
            NativeGameConfig {
                public_address: Ipv4Addr::LOCALHOST,
                relay_port: 20181,
                roster_slots: 50,
            },
            clock,
        )
        .unwrap();
        let select = STANDARD.decode(low["Select"].as_str().unwrap()).unwrap();
        let (mut peer, _) = connect_mail_peer(address, &auth, &account, now, &select);
        peer.command(1715, &[]);
        peer.command(36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5]);
        peer.command(35, &[194, 1, 74, 1, 2, 0, 0]);
        peer.command(36, &[38, 0, 0, 0, 2, 44, 1, 250, 0, 5]);
        let before = read_row(&mut db, id);
        assert_eq!(before.level, if exhausted { minimum } else { minimum - 1 });
        if exhausted {
            assert_eq!(before.state().unwrap()["fatigue"], 0);
        }
        let rev = store.account_snapshot(&account.id).unwrap().revision;
        let frames = peer.command(16, &dungeon_request(dungeon, 0));
        let source_frames = low["Frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(require(&frames, 1, 16), require(&source_frames, 1, 16));
        assert_eq!(read_row(&mut db, id), before);
        assert_eq!(store.account_snapshot(&account.id).unwrap().revision, rev);
        let source_feedback = source_frames
            .iter()
            .filter(|f| packet_key(f) == (0, 488))
            .map(|f| &f[16..])
            .collect::<Vec<_>>();
        let feedback = frames
            .iter()
            .filter(|f| packet_key(f) == (0, 488))
            .map(|f| &f[16..])
            .collect::<Vec<_>>();
        assert_eq!(feedback, source_feedback);
        drop(peer);
        host.stop();
        println!(
            "NATIVE_ORDINARY_DUNGEON{dungeon}_{}_TCP_PASS level={} min={minimum} source-feedback=true no-write=true",
            if exhausted { "FATIGUE" } else { "LOW" },
            before.level
        );
    }
    #[test]
    #[ignore = "actual pinned C# ordinary pet acquisition, natural paid clears and native host TCP; dedicated Actions database only"]
    fn actual_source_ordinary_pet_growth_tcp() {
        struct RealClock(u64, Instant);
        impl HostClock for RealClock {
            fn unix_millis(&self) -> io::Result<u64> {
                Ok(self.0 + self.1.elapsed().as_millis() as u64)
            }
            fn monotonic_millis(&self) -> io::Result<i64> {
                Ok(self.1.elapsed().as_millis() as i64)
            }
        }
        let source: Value = serde_json::from_slice(
            &std::fs::read(std::env::var("ORDINARY_PET_GROWTH_SOURCE_JSON").unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            source["SourceCommit"],
            "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
        );
        assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
        assert_eq!(source["Paid"], 3);
        assert_eq!(source["Kills"], 96);
        let metadata: Value = serde_json::from_str(include_str!(
            "../resources/native-entry/ordinary-pet-growth.json"
        ))
        .unwrap();
        assert_eq!(source["Metadata"], metadata);
        let database = std::env::var("RUST_PET_GROWTH_DATABASE").unwrap();
        assert!(
            database
                .strip_prefix("dnf100_pet_growth_rust_")
                .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        );
        let user = std::env::var("CN100_DB_USER").unwrap();
        let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
        assert!(
            user.strip_prefix("audit_")
                .is_some_and(|v| v.len() == 12 && v.bytes().all(|b| b.is_ascii_hexdigit()))
        );
        assert!(password.len() == 48 && password.bytes().all(|b| b.is_ascii_hexdigit()));
        let store = Arc::new(
            NativeMysqlStore::initialize_empty(
                NativeMysqlConfig::local(
                    "127.0.0.1:33360".parse().unwrap(),
                    &database,
                    &user,
                    password.clone(),
                )
                .unwrap(),
            )
            .unwrap(),
        );
        let mut db = Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(33360)
                .prefer_socket(false)
                .db_name(Some(database))
                .user(Some(user))
                .pass(Some(password)),
        )
        .unwrap();
        let initial = &source["Initial"];
        for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
            db.query_drop(format!("DELETE FROM {table}")).unwrap();
        }
        let mut owner = None;
        for (ordinal, raw) in initial["Accounts"].as_array().unwrap().iter().enumerate() {
            let account: AccountRecord = serde_json::from_value(raw.clone()).unwrap();
            db.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ord,:row)",params!{"id"=>&account.id,"ord"=>ordinal as i32,"row"=>raw.to_string()}).unwrap();
            if account.id == std::env::var("ORDINARY_PET_GROWTH_TEST_OWNER").unwrap() {
                owner = Some(account);
            }
        }
        let account = owner.unwrap();
        let mut id = None;
        for (ordinal, raw) in initial["Characters"].as_array().unwrap().iter().enumerate() {
            let character: CharacterRecord = serde_json::from_value(raw.clone()).unwrap();
            db.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ord,:row)",params!{"id"=>character.id,"owner"=>&character.account_id,"slot"=>character.slot,"name"=>&character.name,"ord"=>ordinal as i32,"row"=>raw.to_string()}).unwrap();
            if character.account_id == account.id {
                assert!(id.replace(character.id).is_none());
            }
        }
        let id = id.unwrap();
        db.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:world WHERE singleton=1",params!{"rev"=>initial["Revision"].as_i64().unwrap(),"world"=>initial["Globals"].to_string()}).unwrap();
        for document in initial["Documents"].as_array().unwrap() {
            db.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:rev,:payload)",params!{"key"=>document["Key"].as_str().unwrap(),"rev"=>document["Revision"].as_i64().unwrap(),"payload"=>document["Payload"].to_string()}).unwrap();
        }
        let serial = source["Serial"].as_u64().unwrap();
        let pet = |db: &mut Conn| -> Value {
            read_row(db, id).state().unwrap()["pet_inventory"]
                .as_array()
                .unwrap()
                .iter()
                .find(|v| v["Serial"].as_u64() == Some(serial))
                .unwrap()
                .clone()
        };
        db.query_drop(
            "CREATE TABLE ordinary_pet_growth_attempts(marker INT NOT NULL) ENGINE=MyISAM",
        )
        .unwrap();
        let clock = Arc::new(RealClock(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64,
            Instant::now(),
        ));
        let pending = Arc::new(PendingLogins::default());
        let auth = AuthService::new(store.clone(), pending.clone());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let host = NativeGameServer::start_with_clock(
            listener,
            store,
            pending,
            NativeGameConfig {
                public_address: Ipv4Addr::LOCALHOST,
                relay_port: 20181,
                roster_slots: 50,
            },
            clock.clone(),
        )
        .unwrap();
        let (mut peer, _) =
            connect_roster_peer(address, &auth, &account, clock.unix_millis().unwrap());
        let mut paid = 0;
        let mut killed = 0;
        let mut growth = 0;
        let mut fault_attempts = 0;
        for step in source["Steps"].as_array().unwrap() {
            let name = step["Name"].as_str().unwrap();
            let op = step["Opcode"].as_u64().unwrap() as u16;
            assert_eq!(pet(&mut db), step["Before"], "{name}: original pet before");
            if name == "settle-1" {
                db.query_drop(format!("CREATE TRIGGER ordinary_pet_growth_write_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.pet_inventory[0].Exp') <> JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'$.pet_inventory[0].Exp') THEN INSERT INTO ordinary_pet_growth_attempts VALUES(1); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated pet growth save failure'; END IF; END")).unwrap();
            }
            let before = read_row(&mut db, id);
            let body = STANDARD.decode(step["Body"].as_str().unwrap()).unwrap();
            let frames = peer.command(op, &body);
            if name == "settle-1" {
                db.query_drop("DROP TRIGGER ordinary_pet_growth_write_fault")
                    .unwrap();
                fault_attempts = db
                    .query_first::<u64, _>("SELECT COUNT(*) FROM ordinary_pet_growth_attempts")
                    .unwrap()
                    .unwrap();
                assert_eq!(
                    fault_attempts, 1,
                    "actual pet-only save must roll back once"
                );
            }
            assert_eq!(
                pet(&mut db),
                step["After"],
                "{name}: actual native pet instance and all original fields"
            );
            if name == "existing-egg-hatch" || name == "existing-pet-wear" {
                assert_eq!(
                    require(&frames, 1, op)[0],
                    1,
                    "{name}: actual legal acquisition"
                );
            }
            if name.starts_with("entry-") {
                assert_eq!(require(&frames, 1, 16)[0], 1);
                let after = read_row(&mut db, id);
                assert_eq!(
                    before.state().unwrap()["fatigue"].as_i64().unwrap()
                        - after.state().unwrap()["fatigue"].as_i64().unwrap(),
                    1,
                    "actual paid entry"
                );
                assert_eq!(
                    step["FatigueBefore"].as_i64().unwrap()
                        - step["FatigueAfter"].as_i64().unwrap(),
                    1
                );
                paid += 1;
            }
            if name == "kill" {
                assert!(
                    frames.iter().any(|f| packet_key(f) == (0, 38)),
                    "actual ordinary actor death"
                );
                killed += 1;
            }
            if name.starts_with("settle-") {
                let source_frames = step["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| STANDARD.decode(v.as_str().unwrap()).unwrap())
                    .collect::<Vec<_>>();
                let original = source_frames.iter().position(|f| packet_key(f) == (0, 102));
                let actual = frames.iter().position(|f| packet_key(f) == (0, 102));
                assert_eq!(
                    actual.is_some(),
                    original.is_some(),
                    "{name}: growth publication"
                );
                if let (Some(i), Some(j)) = (original, actual) {
                    growth += 1;
                    let count = if name == "settle-3" { 3 } else { 2 };
                    for offset in 0..count {
                        assert_eq!(
                            packet_key(&frames[j + offset]),
                            packet_key(&source_frames[i + offset]),
                            "{name}: pet notice order"
                        );
                        assert_eq!(
                            &frames[j + offset][16..],
                            &source_frames[i + offset][16..],
                            "{name}: actual source pet notice"
                        );
                    }
                }
                if name != "settle-repeat" {
                    assert!(
                        frames.iter().any(|f| packet_key(f) == (0, 35)),
                        "actual normal result retained"
                    );
                }
            }
            if name == "exit" {
                assert_eq!(require(&frames, 1, 42)[0], 1);
            }
        }
        assert_eq!((paid, killed, growth, fault_attempts), (3, 96, 2, 1));
        let final_pet = pet(&mut db);
        assert_eq!(
            (
                final_pet["Item"].as_u64(),
                final_pet["Slot"].as_i64(),
                final_pet["Serial"].as_u64(),
                final_pet["Exp"].as_u64(),
                final_pet["Level"].as_u64()
            ),
            (Some(63008), Some(1000), Some(serial), Some(2), Some(2))
        );
        db.query_drop("DROP TABLE ordinary_pet_growth_attempts")
            .unwrap();
        drop(peer);
        host.stop();
        println!(
            "NATIVE_ORDINARY_PET_GROWTH_TCP_PASS paid=3 kills=96 pet-exp=2 pet-level=2 rollback=1"
        );
    }
}
