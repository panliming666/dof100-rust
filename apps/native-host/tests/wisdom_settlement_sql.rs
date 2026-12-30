include!("aurora_rules.rs");
#[path = "support/wisdom_runtime.rs"]
mod wisdom_runtime;
use dof100_native_host::{
    adventure_session::AdventureSession,
    ordinary3_combat::{DrawKind, LootRandom},
    ordinary3_session::{OrdinaryCommandContext, OrdinarySessionState},
    ordinary3_settlement_session::SettlementClock,
    store::StoreError,
    wisdom_pillar::{dispatch, settlement},
};
struct Random {
    piece: i64,
    first: bool,
}
impl LootRandom for Random {
    fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
        if self.first {
            assert_eq!((kind, min, max), (DrawKind::NextMax, 0, 198));
            self.first = false;
            return Ok(self.piece);
        }
        Ok(min)
    }
}
fn piece_index(case: &Value, owner: &str) -> i64 {
    let before = &case["Before"]["Globals"]["AdventureAccounts"][owner]["EpicPieces"];
    let after = &case["After"]["Globals"]["AdventureAccounts"][owner]["EpicPieces"];
    let piece = after.as_object().and_then(|pieces| {
        pieces
            .iter()
            .find(|(key, count)| before.get(*key) != Some(*count))
    });
    piece.map_or(0, |(piece, _)| {
        settlement::metadata().unwrap()["Pieces"]
            .as_array()
            .unwrap()
            .iter()
            .position(|p| p.as_u64() == Some(piece.parse().unwrap()))
            .unwrap() as i64
    })
}
fn trigger(sql: &mut Conn, fault: u64, owner: &str) {
    assert!(
        owner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    );
    let condition = match fault {
        0 => format!("NOT(JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.{owner}.EpicPieces') <=> JSON_EXTRACT(OLD.globals_json,'$.AdventureAccounts.{owner}.EpicPieces'))"),
        1 => format!("NOT(JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.{owner}.Record.Recommended') <=> JSON_EXTRACT(OLD.globals_json,'$.AdventureAccounts.{owner}.Record.Recommended'))"),
        2 => "NOT(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.quest_clear_counts.\"9000\"') <=> JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'$.quest_clear_counts.\"9000\"'))".to_owned(),
        _ => panic!("unknown actual source fault"),
    };
    let table = if fault == 2 {
        "cn100_characters"
    } else {
        "cn100_world"
    };
    sql.query_drop(format!("CREATE TRIGGER wisdom_settlement_fault BEFORE UPDATE ON {table} FOR EACH ROW BEGIN IF {condition} THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated wisdom stage'; END IF; END")).unwrap();
}
#[test]
#[ignore = "actual fd72 cleared run C46 saves, original full dispatch and throwing publication"]
fn actual_fd72_wisdom_settlement_sql_and_original_failures() {
    let path = std::env::var("CSHARP_WISDOM_FLOW_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let database = std::env::var("RUST_WISDOM_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_wisdom_rust_")
            .is_some_and(|s| s.len() == 23 && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_WISDOM_SQL_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_wisdom_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = NativeMysqlStore::initialize_empty(
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            &user,
            password.clone(),
        )
        .unwrap(),
    )
    .unwrap();
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(&database))
            .user(Some(&user))
            .pass(Some(password)),
    )
    .unwrap();
    let mut cases = 0;
    for family in source["WisdomFlow"]["Families"].as_array().unwrap() {
        for case in family["Commands"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["Opcode"] == 46 || c["Opcode"] == 42)
        {
            seed(&mut sql, &case["Before"]);
            let selected = row(&case["Row"]);
            let snapshot = store.account_snapshot(&selected.account_id).unwrap();
            let now = case["Now"].as_i64().unwrap();
            if case["Opcode"] == 42 {
                let mut state = dof100_native_host::wisdom_pillar::session::State {
                    snapshot,
                    selected: selected.clone(),
                    runtime: wisdom_runtime::read(&case["RuntimeBefore"]),
                };
                let profile = dof100_native_host::adventure::NativeAdventureProfile::from_snapshot(
                    &state.snapshot,
                    now,
                )
                .unwrap();
                let actor = dof100_native_host::entry_actor::ActorContext {
                    region: 99,
                    channel: 14,
                    adventure_name: &profile.name,
                    adventure_level: profile.level,
                    has_room: true,
                    black_diamond: false,
                    skill_contract: false,
                    speech_standing: 0,
                    guild_id:
                        state.snapshot.globals["Guilds"]["People"][selected.id.to_string()]["Guild"]
                            .as_u64()
                            .unwrap_or(0) as u32,
                    guild_group: 0,
                };
                let expected = case["Published"].as_array().unwrap();
                let mut delivered = 0;
                dof100_native_host::wisdom_pillar::exit::execute_factory_core(
                    &store,
                    &mut state,
                    &dof100_native_host::wisdom_pillar::exit::Context {
                        current_owner: true,
                        now,
                        actor: &actor,
                        resume_policy: dof100_native_host::town_movement::resume::Policy {
                            channel_type: 22,
                            special_run_kind: 0,
                            blade_restricted: false,
                        },
                    },
                    |publication| {
                        if let Some(packet) = publication.packet {
                            let expected = expected
                                .get(delivered)
                                .expect("unexpected direct C42 packet");
                            let raw = decode(&expected["Frame"]);
                            assert_eq!(
                                (packet.class, packet.opcode),
                                (raw[0], u16::from_le_bytes(raw[1..3].try_into().unwrap()))
                            );
                            let mut body = raw[16..].to_vec();
                            let mut actual = packet.body.clone();
                            if packet.compressed {
                                let mut inflated = Vec::new();
                                flate2::read::ZlibDecoder::new(body.as_slice())
                                    .read_to_end(&mut inflated)
                                    .unwrap();
                                body = inflated;
                                let mut inflated = Vec::new();
                                flate2::read::ZlibDecoder::new(actual.as_slice())
                                    .read_to_end(&mut inflated)
                                    .unwrap();
                                actual = inflated;
                            }
                            assert_eq!(actual, body, "direct C42 original body index={delivered}");
                            compare(
                                &mut sql,
                                &expected["State"]["Sql"],
                                "direct C42 publication SQL",
                            );
                            assert_eq!(
                                publication.state.selected,
                                row(&expected["State"]["Selected"])
                            );
                            wisdom_runtime::compare(
                                &publication.state.runtime,
                                &expected["State"]["Runtime"],
                            );
                            assert_eq!(
                                publication.state.runtime.need_town_avatar_resend,
                                expected["State"]["Runtime"]["NeedTownAvatarResend"]
                            );
                            assert_eq!(
                                publication.state.runtime.town_avatar_refresh_pending,
                                expected["State"]["Runtime"]["TownAvatarRefreshPending"]
                            );
                            delivered += 1;
                        }
                        Ok(())
                    },
                )
                .unwrap();
                assert_eq!(delivered, expected.len());
                compare(&mut sql, &case["After"], "direct C42 final SQL");
                assert_eq!(case["Before"]["Revision"], case["After"]["Revision"]);
                assert!(!expected.iter().any(|p| u16::from_le_bytes(
                    decode(&p["Frame"])[1..3].try_into().unwrap()
                ) == 1140));
                assert_eq!(state.selected, row(&case["SelectedAfter"]));
                wisdom_runtime::compare(&state.runtime, &case["RuntimeAfter"]);
                cases += 1;
                continue;
            }
            let before = &case["AdventureBefore"];
            let mut adventure =
                AdventureSession::from_snapshot(&snapshot, selected.id, now).unwrap();
            adventure.owner = before["AdventureOwner"].as_u64().unwrap() as u16;
            adventure.day = before["AdventureDay"].as_i64().unwrap() as i32;
            adventure.progress = serde_json::from_value(before["Adventure"].clone()).unwrap();
            adventure.challenges = decode(&before["Challenge1763"]);
            adventure.mastery_level = before["ChallengeMasteryLevel"].as_u64().unwrap() as u32;
            adventure.last_mastery_experience = before["LastMasteryExperience"].as_u64().unwrap();
            assert_eq!(before["ChallengeAwardPending"], false);
            let state = OrdinarySessionState {
                snapshot,
                character: selected.clone(),
                runtime: wisdom_runtime::read(&case["RuntimeBefore"]),
                adventure,
                auction: None,
                journey_shown: None,
            };
            let body = decode(&case["Body"]);
            let rules = json!([]);
            let context = OrdinaryCommandContext::source_factory_default(
                46,
                &body,
                true,
                &rules,
                (
                    state.snapshot.globals["Guilds"]["People"][selected.id.to_string()]["Guild"]
                        .as_u64()
                        .unwrap_or(0) as u32,
                    0,
                ),
                before["AradRefreshAt"].as_i64().unwrap(),
            );
            let mut random = Random {
                piece: piece_index(case, &selected.account_id),
                first: true,
            };
            let fault = family["Fault"]
                .as_u64()
                .filter(|_| case["Name"] == "settle-pieces");
            if let Some(fault) = fault {
                trigger(&mut sql, fault, &selected.account_id);
            }
            let guild_fault = family["GuildFault"]
                .as_u64()
                .filter(|_| case["Name"] == "settle-pieces");
            if let Some(index @ 0..=1) = guild_fault {
                let timing = if index == 0 { "BEFORE" } else { "AFTER" };
                let id = selected.id;
                sql.query_drop(format!("CREATE TRIGGER wisdom_guild_fault {timing} UPDATE ON cn100_world FOR EACH ROW BEGIN IF NOT(JSON_EXTRACT(NEW.globals_json,'$.Guilds.People.\"{id}\".LastClear') <=> JSON_EXTRACT(OLD.globals_json,'$.Guilds.People.\"{id}\".LastClear')) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated wisdom guild'; END IF; END")).unwrap();
            }
            let expected = case["Published"].as_array().unwrap();
            let mut delivered = 0;
            // C46 samples wall time inside the handler. Use its actual input
            // interval and compare Source elapsed within that interval; all
            // other result bytes and every other packet remain exact.
            let ticks = case["ClockBefore"]
                .as_i64()
                .expect("original clock input required");
            let result = dispatch::execute_factory46(
                &store,
                state,
                &context,
                &mut random,
                || SettlementClock { now, ticks },
                |publication| {
                    for packet in publication.ordinary.packets {
                        if guild_fault == Some(2) && packet.opcode == 488 {
                            return Err(StoreError::Unavailable);
                        }
                        if family["Stop"]
                            .as_u64()
                            .is_some_and(|stop| delivered == stop as usize)
                        {
                            return Err(StoreError::Unavailable);
                        }
                        let expected = expected.get(delivered).expect("unexpected C46 frame");
                        let raw = decode(&expected["Frame"]);
                        assert_eq!(
                            (packet.class, packet.opcode),
                            (raw[0], u16::from_le_bytes(raw[1..3].try_into().unwrap()))
                        );
                        if packet.opcode == 34 {
                            let mut original = raw[16..].to_vec();
                            let elapsed = u32::from_le_bytes(original[1..5].try_into().unwrap());
                            let entered =
                                publication.ordinary.state.runtime.dungeon_entered_at_ticks;
                            if let (Some(start), Some(end)) =
                                (case["ClockBefore"].as_i64(), case["ClockAfter"].as_i64())
                            {
                                assert!(
                                    (start.saturating_sub(entered).div_euclid(10_000).max(0) as u32
                                        ..=end.saturating_sub(entered).div_euclid(10_000).max(0)
                                            as u32)
                                        .contains(&elapsed)
                                );
                            }
                            assert_eq!(
                                &original[1..5],
                                &original[11..15],
                                "original duplicated elapsed fields"
                            );
                            let elapsed_input = ticks
                                .saturating_sub(entered)
                                .div_euclid(10_000)
                                .clamp(0, i64::from(i32::MAX))
                                as u32;
                            assert_eq!(
                                &packet.body[1..5],
                                &elapsed_input.to_le_bytes(),
                                "native trusted clock result"
                            );
                            assert_eq!(
                                &packet.body[11..15],
                                &elapsed_input.to_le_bytes(),
                                "native duplicate trusted clock result"
                            );
                            original[1..5].copy_from_slice(&packet.body[1..5]);
                            original[11..15].copy_from_slice(&packet.body[11..15]);
                            assert_eq!(packet.body, original);
                        } else {
                            assert_eq!(packet.body, raw[16..]);
                        }
                        compare(
                            &mut sql,
                            &expected["State"]["Sql"],
                            "original C46 publication SQL",
                        );
                        assert_eq!(
                            publication.ordinary.state.character,
                            row(&expected["State"]["Selected"])
                        );
                        wisdom_runtime::compare(
                            &publication.ordinary.state.runtime,
                            &expected["State"]["Runtime"],
                        );
                        delivered += 1;
                    }
                    Ok(())
                },
            );
            if fault.is_some() {
                sql.query_drop("DROP TRIGGER wisdom_settlement_fault")
                    .unwrap();
            }
            if guild_fault.is_some_and(|f| f < 2) {
                sql.query_drop("DROP TRIGGER wisdom_guild_fault").unwrap();
            }
            assert_eq!(result.ordinary.close_transport, !case["Error"].is_null());
            assert_eq!(delivered, expected.len());
            compare(
                &mut sql,
                &case["After"],
                "original C46 final SQL including failed stages",
            );
            assert_eq!(result.ordinary.state.character, row(&case["SelectedAfter"]));
            wisdom_runtime::compare(&result.ordinary.state.runtime, &case["RuntimeAfter"]);
            assert_eq!(
                result.ordinary.state.adventure.challenges,
                decode(&case["AdventureAfter"]["Challenge1763"])
            );
            cases += 1;
        }
    }
    let expected = if source["InventoryBoundary"] == true {
        6
    } else if source["GuildFaults"] == true {
        5
    } else if source["GuildFlow"] == true {
        9
    } else if source["PetFlow"] == true && source["PublicationKind"] == "settlement-io" {
        15
    } else if source["PetFlow"] == true && source["PublicationKind"] == "settlement-faults" {
        6
    } else if source["PetFlow"] == true {
        12
    } else if source["WisdomFlow"]["Families"].as_array().unwrap().len() == 7 {
        7
    } else if source["WisdomFlow"]["Families"].as_array().unwrap().len() == 3 {
        6
    } else {
        4
    };
    assert_eq!(cases, expected);
    println!(
        "NATIVE_FD72_WISDOM_SETTLEMENT_SQL_PASS cases={cases} full-frames=true full-sql=true original-failures=true host=false"
    );
}
