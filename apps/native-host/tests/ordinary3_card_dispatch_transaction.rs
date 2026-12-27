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
        time::Duration,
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
            let mut frames = Vec::new();
            while fences < 2 {
                let frame = self.read();
                if packet_key(&frame) == (1, 637) {
                    assert!(matches!(&frame[16..], [1, 0] | [0, 1, 0]));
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
        for variant in 0..=1 {
            let family = &families[variant];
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
            assert_eq!(auth.login(&serde_json::to_vec(&json!({"account":account.id,"password":"tcp-test-only","mac":"aabbccddee77"})).unwrap(), now).unwrap().status, 200);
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
}
