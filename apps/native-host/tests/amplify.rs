use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    amplify::{self, Context},
    ordinary3_combat::{DrawKind, LootRandom},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore, StoreError},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Source C# uses an opaque cryptographic RNG. For exact SQL/frame comparison
/// replay a representative draw *compatible with the observed source result*,
/// not a claim about its hidden random bits. Production TCP uses TrustedLootRandom.
struct ObservedRandom {
    draw: Option<(DrawKind, i64, i64, i64)>,
    calls: usize,
}
impl LootRandom for ObservedRandom {
    fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
        self.calls += 1;
        let expected = self
            .draw
            .take()
            .expect("unexpected draw in deterministic or rejected case");
        assert_eq!((kind, min, max), (expected.0, expected.1, expected.2));
        assert!((min..max).contains(&expected.3));
        Ok(expected.3)
    }
}
fn random_catalog() -> Value {
    serde_json::from_str(include_str!(
        "../resources/native-entry/amplify-random.json"
    ))
    .unwrap()
}
fn band_draw(catalog: &Value, book: i64, grade: i64) -> i64 {
    let bands = if book == catalog["SpecialGold"].as_i64().unwrap() {
        &catalog["SpecialBands"]
    } else {
        &catalog["RegularBands"]
    };
    let mut lower = 0;
    for b in bands.as_array().unwrap() {
        if b[1].as_i64().unwrap() == grade {
            return lower;
        }
        lower = b[0].as_i64().unwrap();
    }
    panic!("source RNG output outside the projected source bands: {book} {grade}");
}
#[test]
fn random_book_boundaries_and_exact_source_probability() {
    let c = random_catalog();
    assert_eq!(c["TypeRange"], serde_json::json!([1, 5]));
    assert_eq!(c["GoldBound"], 100);
    for id in c["GoldIds"].as_array().unwrap() {
        let item = id.as_i64().unwrap();
        let bands = if item == 490710306 {
            &c["SpecialBands"]
        } else {
            &c["RegularBands"]
        };
        let mut histogram = BTreeMap::<i32, i32>::new();
        for draw in 0..100 {
            let source = bands
                .as_array()
                .unwrap()
                .iter()
                .find(|b| draw < b[0].as_i64().unwrap())
                .unwrap()[1]
                .as_i64()
                .unwrap() as i32;
            let actual = amplify::gold_grade(item, draw).unwrap();
            assert_eq!(source, actual);
            *histogram.entry(actual).or_default() += 1;
        }
        let expected = if item == 490710306 {
            BTreeMap::from([(9, 45), (10, 45), (11, 8), (12, 2)])
        } else {
            BTreeMap::from([(3, 40), (4, 30), (5, 20), (6, 10)])
        };
        assert_eq!(histogram, expected);
        assert!(amplify::gold_grade(item, -1).is_err());
        assert!(amplify::gold_grade(item, 100).is_err());
    }
    println!("NATIVE_AMPLIFY_RANDOM_BOUNDARIES_PASS domains=1..5,0..100 weighted=exact");
}
struct FaultWriter {
    fail_after: i64,
    attempts: usize,
    frames: Vec<Vec<u8>>,
}
impl std::io::Write for FaultWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let index = self.attempts;
        self.attempts += 1;
        if self.fail_after == index as i64 {
            return Err(std::io::Error::other("Rust amplify transport fault"));
        }
        self.frames.push(bytes.to_vec());
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
fn activity_fixture(case: &Value, label: &str) -> (std::path::PathBuf, BTreeSet<u16>) {
    let path = std::path::PathBuf::from(std::env::var("AMPLIFY_SOURCE_JSON").unwrap())
        .with_extension(format!("{label}.activity.json"));
    std::fs::write(&path, case["Activity"].to_string()).unwrap();
    let actual = amplify::visible_book_events(Some(&path)).unwrap();
    let expected: BTreeSet<_> = case["VisibleEvents"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_u64().and_then(|n| u16::try_from(n).ok()))
        .filter(|id| {
            matches!(
                id,
                601 | 2557 | 2631 | 2520 | 2370 | 2636 | 615 | 4182 | 389
            )
        })
        .collect();
    assert_eq!(
        actual, expected,
        "{}: actual source visible amplify events",
        case["Name"]
    );
    (path, actual)
}
fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn sql_row(sql: &mut Conn, id: u16) -> CharacterRecord {
    let value: String = sql
        .exec_first(
            "SELECT snapshot_json FROM cn100_characters WHERE character_id=:id",
            params! {"id"=>id},
        )
        .unwrap()
        .unwrap();
    serde_json::from_str(&value).unwrap()
}
fn revision(sql: &mut Conn) -> i64 {
    sql.query_first("SELECT revision FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap()
}
fn setup(sql: &mut Conn, case: &Value) {
    sql.query_drop("DROP TRIGGER IF EXISTS amplify_fault")
        .unwrap();
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    let account: AccountRecord = serde_json::from_value(case["Account"].clone()).unwrap();
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:row)",
        params! {"id"=>&account.id,"row"=>serde_json::to_string(&account).unwrap()},
    )
    .unwrap();
    for (i, role) in [row(&case["Before"]), row(&case["BeforeSibling"])]
        .iter()
        .enumerate()
    {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>role.id,"owner"=>&role.account_id,"slot"=>role.slot,"name"=>&role.name,"ordinal"=>i as i32,"row"=>serde_json::to_string(role).unwrap()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>case["BeforeWorld"]["Revision"].as_i64().unwrap(),"globals"=>case["BeforeWorld"]["Globals"].to_string()}).unwrap();
}

#[test]
#[ignore = "actual source C205 amplify and isolated real MySQL; Actions only"]
fn actual_csharp_amplify_sql_materials_and_native_frames() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("AMPLIFY_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(
        source["RustCommit"].as_str().unwrap(),
        std::env::var("AMPLIFY_RUST_COMMIT").unwrap()
    );
    let rules: Value =
        serde_json::from_str(include_str!("../resources/native-entry/amplify-books.json")).unwrap();
    assert_eq!(rules.as_object().unwrap().len(), 152);
    assert_eq!(rules, source["Rules"]);
    assert!(rules.as_object().unwrap().values().all(|rule| rule[2] == 1));
    let rng_catalog = random_catalog();
    assert_eq!(rng_catalog["GoldIds"], source["GoldIds"]);
    let observations = source["RandomObserved"].as_array().unwrap();
    assert_eq!(observations.len(), 222);
    let mut observed_counts = BTreeMap::<(i64, i64), usize>::new();
    for obs in observations {
        let book = obs["Book"].as_i64().unwrap();
        let result = if book == 10316417 {
            let ty = obs["Type"].as_i64().unwrap();
            assert!((1..5).contains(&ty));
            ty
        } else {
            let grade = obs["Upgrade"].as_i64().unwrap();
            assert_eq!(
                amplify::gold_grade(book, band_draw(&rng_catalog, book, grade)).unwrap(),
                grade as i32
            );
            grade
        };
        *observed_counts.entry((book, result)).or_default() += 1;
    }
    println!("NATIVE_AMPLIFY_OBSERVED_SOURCE_RNG_PASS cases=222 observed={observed_counts:?}");
    assert_eq!(
        amplify::eligible_targets().unwrap(),
        serde_json::from_value::<Vec<(u32, u8)>>(source["EligibleTargets"].clone()).unwrap()
    );
    for c in source["Categories"].as_array().unwrap() {
        let item = c["Item"].as_i64().unwrap();
        assert_eq!(
            amplify::material_range(item).unwrap(),
            Some((
                c["Range"].as_i64().unwrap() as i32,
                c["End"].as_i64().unwrap() as i32
            )),
            "source effective book bag category {item}"
        );
        assert_eq!(
            amplify::event_of(item),
            c["Event"].as_u64().unwrap() as u16,
            "source book event {item}"
        );
    }
    let database = std::env::var("RUST_AMPLIFY_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_amplify_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            "cn100_audit",
            password.clone(),
        )
        .unwrap()
    };
    let store = match NativeMysqlStore::initialize_empty(config()) {
        Ok(store) => store,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(config()).unwrap(),
        Err(error) => panic!("{error}"),
    };
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(&database))
            .user(Some("cn100_audit"))
            .pass(Some(&password)),
    )
    .unwrap();
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 500);
    let mut success = 0;
    for case in cases {
        let name = case["Name"].as_str().unwrap();
        setup(&mut sql, case);
        let before = row(&case["Before"]);
        let selected = row(&case["SelectedBefore"]);
        let sibling = row(&case["BeforeSibling"]);
        let expected_after = row(&case["After"]);
        let request = STANDARD.decode(case["Request"].as_str().unwrap()).unwrap();
        let (_activity, events) = activity_fixture(case, "sql");
        let context = Context {
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            phase: case["Phase"].as_str().unwrap(),
            now: case["NowMs"].as_i64().unwrap() / 1000,
            ordinary_channel: case["OrdinaryChannel"].as_bool().unwrap(),
            visible_events: &events,
        };
        let fault = case["Fault"].as_bool().unwrap();
        if fault {
            sql.query_drop("CREATE TRIGGER amplify_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual Rust amplify failure'").unwrap();
        }
        let book = request
            .get(9..13)
            .map(|v| i64::from(u32::from_le_bytes(v.try_into().unwrap())))
            .unwrap_or(0);
        let observed = observations.iter().find(|o| o["Name"] == case["Name"]);
        let draw = if book == 10316417 {
            Some((
                DrawKind::NextRange,
                1,
                5,
                observed.map_or(1, |o| o["Type"].as_i64().unwrap()),
            ))
        } else if amplify::gold_book(book).unwrap() {
            let value = observed.map_or(0, |o| {
                band_draw(&rng_catalog, book, o["Upgrade"].as_i64().unwrap())
            });
            Some((DrawKind::NextMax, 0, 100, value))
        } else {
            None
        };
        let mut random = ObservedRandom { draw, calls: 0 };
        let outcome = amplify::execute_with_random(
            &store,
            Some(&selected),
            &request,
            &context,
            case["SelectedFixedRevision"].as_i64(),
            &mut random,
        )
        .unwrap();
        if observed.is_some()
            || matches!(
                name,
                "random-type-shared-fixed-stale-first"
                    | "random-type-save-fault-first"
                    | "gold-save-fault-first"
            )
        {
            assert_eq!(
                random.calls, 1,
                "{name}: exactly one source-domain draw before any character CAS"
            );
        } else {
            assert!(random.calls <= 1, "{name}");
        }
        if fault {
            sql.query_drop("DROP TRIGGER amplify_fault").unwrap();
        }
        assert_eq!(
            outcome.prepared.is_some(),
            case["ExpectedCommit"].as_bool().unwrap(),
            "{name}: expected commit branch"
        );
        assert_eq!(
            case["ReadyBefore"], case["ReadyAfter"],
            "{name}: deterministic books have no timer mutation"
        );
        let physical = sql_row(&mut sql, before.id);
        if let Some(prepared) = outcome.prepared.as_ref() {
            success += 1;
            assert_eq!(prepared.character, physical);
            let mut source_header = expected_after.clone();
            source_header.state_json = physical.state_json.clone();
            assert_eq!(physical, source_header, "{name}: physical row header");
            assert_eq!(
                physical.state().unwrap().to_string(),
                expected_after.state().unwrap().to_string(),
                "{name}: source physical property order"
            );
            let logical = dof100_native_host::selection_switch::source_selected_runtime(
                &prepared.snapshot,
                &prepared.character,
            )
            .unwrap();
            let original_logical = row(&case["SelectedAfter"]);
            assert_eq!(
                logical.state().unwrap().to_string(),
                original_logical.state().unwrap().to_string(),
                "{name}: original logical Selected projection and property order"
            );
            let mut header = original_logical;
            header.state_json = logical.state_json.clone();
            assert_eq!(logical, header, "{name}: original logical header");
            assert_eq!(
                physical.state().unwrap(),
                expected_after.state().unwrap(),
                "{name}: full original state"
            );
        } else {
            assert_eq!(physical, before, "{name}: no raw state change");
            assert_eq!(
                expected_after, before,
                "{name}: original rejection has no state change"
            );
        }
        let fail_after = case["SendFailureAfter"].as_i64().unwrap();
        let mut writer = dof100_wire::NativeServerWriter::new(FaultWriter {
            fail_after,
            attempts: 0,
            frames: Vec::new(),
        });
        let transport = amplify::publish(outcome, &context, |packet| {
            writer
                .write_packet(
                    dof100_wire::MessageKey {
                        class: packet.class,
                        opcode: packet.opcode,
                    },
                    &packet.body,
                    packet.compressed,
                )
                .map_err(|_| StoreError::Unavailable)
        });
        assert_eq!(
            transport.is_err(),
            fail_after >= 0,
            "{name}: transport fault"
        );
        assert_eq!(
            writer.failed(),
            case["TransportFailed"].as_bool().unwrap(),
            "{name}: failed writer"
        );
        let sent = writer.into_inner();
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(
            sent.frames.len(),
            frames.len(),
            "{name}: exact source send prefix"
        );
        if fail_after >= 0 {
            assert_eq!(
                sent.attempts,
                case["WriteAttempts"].as_u64().unwrap() as usize
            );
            assert_eq!(case["TransportError"], "IOException");
            assert_eq!(
                sql_row(&mut sql, before.id),
                physical,
                "{name}: commit survives send fault"
            );
            assert_eq!(
                row(&case["SelectedAfter"]),
                expected_after,
                "{name}: source adopts committed row"
            );
        }
        for (i, (actual, expected)) in sent.frames.iter().zip(frames).enumerate() {
            let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
            assert_eq!(&actual[..7], &expected[..7], "{name}: frame header {i}");
            assert_eq!(
                &actual[13..],
                &expected[13..],
                "{name}: complete frame body {i}"
            );
            if actual[15] == 0 {
                let source_sequence = u16::from_le_bytes(expected[11..13].try_into().unwrap());
                let rust_sequence = u16::from_le_bytes(actual[11..13].try_into().unwrap());
                assert_eq!(rust_sequence, i as u16);
                if i > 0 {
                    let previous = STANDARD.decode(frames[i - 1].as_str().unwrap()).unwrap();
                    let prev_sequence = u16::from_le_bytes(previous[11..13].try_into().unwrap());
                    assert_eq!(source_sequence, prev_sequence.wrapping_add(1));
                }
                assert_eq!(
                    dof100_wire::checksum(&actual[11..]),
                    u32::from_le_bytes(actual[7..11].try_into().unwrap())
                );
            }
        }
        assert_eq!(
            revision(&mut sql),
            case["AfterWorld"]["Revision"].as_i64().unwrap(),
            "{name}: source world revision"
        );
        assert_eq!(
            store.world_globals().unwrap(),
            case["AfterWorld"]["Globals"],
            "{name}: source world globals"
        );
        let account: String = sql
            .query_first(
                "SELECT snapshot_json FROM cn100_accounts WHERE account_id='amplify_account'",
            )
            .unwrap()
            .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&account).unwrap(),
            case["Account"],
            "{name}: independent account row"
        );
        assert_eq!(
            sql_row(&mut sql, sibling.id),
            row(&case["AfterSibling"]),
            "{name}: sibling unchanged"
        );
    }
    assert_eq!(success, 393);
    let open_cases = source["OpenCases"].as_array().unwrap();
    assert_eq!(open_cases.len(), 20);
    for case in open_cases {
        let name = case["Name"].as_str().unwrap();
        setup(&mut sql, case);
        let before = row(&case["Before"]);
        let selected = row(&case["SelectedBefore"]);
        let request = STANDARD.decode(case["Request"].as_str().unwrap()).unwrap();
        let (_activity, events) = activity_fixture(case, "sql");
        let context = Context {
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            phase: case["Phase"].as_str().unwrap(),
            now: case["NowMs"].as_i64().unwrap() / 1000,
            ordinary_channel: case["OrdinaryChannel"].as_bool().unwrap(),
            visible_events: &events,
        };
        assert_eq!(
            case["ReadyBefore"], case["ReadyAfter"],
            "{name}: opening starts no timer"
        );
        let replies = amplify::open_dialog(Some(&selected), &request, &context)
            .unwrap()
            .unwrap();
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(replies.len(), frames.len(), "{name}: frame count");
        for (reply, expected) in replies.iter().zip(frames) {
            let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
            assert_eq!(
                (reply.class, reply.opcode, reply.compressed),
                (
                    expected[0],
                    u16::from_le_bytes([expected[1], expected[2]]),
                    expected[15] != 0
                ),
                "{name}: frame kind"
            );
            assert_eq!(reply.body, expected[16..], "{name}: exact body");
        }
        assert_eq!(
            sql_row(&mut sql, before.id),
            before,
            "{name}: opening consumes nothing"
        );
        assert_eq!(
            before,
            row(&case["After"]),
            "{name}: source opening consumes nothing"
        );
        assert_eq!(
            revision(&mut sql),
            case["AfterWorld"]["Revision"].as_i64().unwrap(),
            "{name}"
        );
    }
    println!("NATIVE_AMPLIFY_OPEN_PASS cases=20 commits=0");
    println!(
        "NATIVE_AMPLIFY_SOURCE_PASS cases={} commits={success} real-mysql=true source-frames=exact",
        cases.len()
    );
}

#[test]
#[ignore = "actual native-host TCP C205 ordinary with real MySQL; Actions only"]
fn real_native_host_amplify_and_relogin() {
    real_native_host_variant("ordinary");
    real_native_host_variant("positive");
}
#[test]
#[ignore = "actual native-host TCP C205 enabled event and portable cooldown reset; Actions only"]
fn real_native_host_amplify_event_and_relogin() {
    real_native_host_variant("event");
}
#[test]
#[ignore = "actual native-host TCP random type with real MySQL; Actions only"]
fn real_native_host_amplify_random_type_and_relogin() {
    real_native_host_variant("random-type");
}
#[test]
#[ignore = "actual native-host TCP golden book with real MySQL; Actions only"]
fn real_native_host_amplify_gold_and_relogin() {
    real_native_host_variant("gold");
}
fn real_native_host_variant(variant: &str) {
    let event = matches!(variant, "event" | "gold");
    let random_type = variant == "random-type";
    let positive = variant == "positive";
    let gold = variant == "gold";
    use dof100_native_host::{
        auth::{AuthService, PendingLogins},
        auth_http::HostClock,
        game::{NativeGameConfig, NativeGameServer},
    };
    use std::{
        io::{self, Read, Write},
        net::{Ipv4Addr, TcpListener, TcpStream},
        sync::Arc,
        time::Duration,
    };
    struct Clock(u64, i64);
    impl HostClock for Clock {
        fn unix_millis(&self) -> io::Result<u64> {
            Ok(self.0)
        }
        fn monotonic_millis(&self) -> io::Result<i64> {
            Ok(self.1)
        }
    }
    fn send(stream: &mut TcpStream, opcode: u16, body: &[u8], sequence: &mut u16) {
        let mut frame = vec![0; 13];
        frame[0] = 1;
        frame[1..3].copy_from_slice(&opcode.to_le_bytes());
        frame[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
        frame[11..13].copy_from_slice(&sequence.to_le_bytes());
        *sequence = sequence.wrapping_add(1);
        frame.extend(body);
        let checksum = dof100_wire::checksum(&frame[11..]);
        frame[7..11].copy_from_slice(&checksum.to_le_bytes());
        stream.write_all(&frame).unwrap();
    }
    fn frame(stream: &mut TcpStream) -> Vec<u8> {
        let mut header = [0; 16];
        stream.read_exact(&mut header).unwrap();
        let size = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&size));
        let mut full = header.to_vec();
        full.resize(size, 0);
        stream.read_exact(&mut full[16..]).unwrap();
        if full[15] == 0 {
            assert_eq!(
                dof100_wire::checksum(&full[11..]),
                u32::from_le_bytes(full[7..11].try_into().unwrap())
            );
        }
        full
    }
    // A known C637 response marks the end of the preceding command stream:
    // read every frame before it, not merely the first success frame.
    fn through_barrier(stream: &mut TcpStream, sequence: &mut u16) -> Vec<Vec<u8>> {
        send(stream, 637, &[], sequence);
        let mut result = Vec::new();
        for _ in 0..400 {
            let frame = frame(stream);
            if frame[..3] == [1, 125, 2] {
                return result;
            }
            result.push(frame);
        }
        panic!("no C637 barrier");
    }
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("AMPLIFY_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let case = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| {
            case["Name"]
                == if event {
                    if gold {
                        "tcp-gold-clean-first"
                    } else {
                        "tcp-event-clean-first"
                    }
                } else if random_type {
                    "tcp-random-type-clean-first"
                } else if positive {
                    "shared-fixed-positive-tcp-first"
                } else {
                    "tcp-clean-first"
                }
        })
        .unwrap();
    let database = std::env::var("RUST_AMPLIFY_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_amplify_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            "cn100_audit",
            password.clone(),
        )
        .unwrap()
    };
    let store = Arc::new(match NativeMysqlStore::initialize_empty(config()) {
        Ok(store) => store,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(config()).unwrap(),
        Err(error) => panic!("{error}"),
    });
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(&database))
            .user(Some("cn100_audit"))
            .pass(Some(&password)),
    )
    .unwrap();
    setup(&mut sql, case);
    let initial = row(&case["Before"]);
    dof100_native_host::town_entry::validate_ordinary_entry_character(&initial).unwrap_or_else(
        |error| {
            panic!(
                "ordinary dev C4 cannot admit dedicated source TCP fixture: {error}; keys={:?}",
                initial
                    .state()
                    .unwrap()
                    .as_object()
                    .unwrap()
                    .keys()
                    .collect::<Vec<_>>()
            )
        },
    );
    let now = case["NowMs"].as_u64().unwrap();
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    assert_eq!(
        auth.login(
            br#"{"account":"amplify_account","password":"amplify-test-only","mac":"aabbccddee10"}"#,
            now
        )
        .unwrap()
        .status,
        200
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (activity_file, _) = activity_fixture(case, "tcp");
    let game = NativeGameServer::start_with_clock_and_activity_file(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        Arc::new(Clock(now, case["Tick"].as_i64().unwrap())),
        Some(activity_file.clone()),
    )
    .unwrap();
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let _ = frame(&mut stream);
    let mut sequence = 0;
    let request = STANDARD.decode(case["Request"].as_str().unwrap()).unwrap();
    send(&mut stream, 205, &request, &mut sequence);
    let rejected = through_barrier(&mut stream, &mut sequence);
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0][..3], [1, 205, 0]);
    assert_eq!(rejected[0][16..], [0, 20, 0]);
    assert_eq!(sql_row(&mut sql, initial.id), initial);
    let report = [vec![0; 8], b"aabbccddee10".to_vec()].concat();
    send(&mut stream, 585, &report, &mut sequence);
    let account = b"amplify_account";
    let mut login = Vec::new();
    login.extend((account.len() as u32).to_le_bytes());
    login.extend(account);
    login.push(0);
    login.extend(0u32.to_le_bytes());
    login.push(0);
    login.extend(0u32.to_le_bytes());
    login.extend(512u32.to_le_bytes());
    login.extend([0; 526]);
    send(&mut stream, 1, &login, &mut sequence);
    send(&mut stream, 8, &[], &mut sequence);
    let roster = through_barrier(&mut stream, &mut sequence);
    // Source C8 publishes the character roster as N2 (class 0), not an
    // ACK8. Require both authenticated C1 and the original roster frame.
    assert!(roster.iter().any(|f| f[..3] == [1, 1, 0] && f[16] == 1));
    assert!(roster.iter().any(|f| f[..3] == [0, 2, 0]));
    send(&mut stream, 4, &[0, 0], &mut sequence);
    let entry = through_barrier(&mut stream, &mut sequence);
    assert!(
        entry.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1),
        "C4 frames: {:?}",
        entry
            .iter()
            .map(|f| (&f[..3], f.get(16).copied()))
            .collect::<Vec<_>>()
    );
    let before = sql_row(&mut sql, initial.id);
    let open = source["OpenCases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| {
            c["Name"]
                == if event {
                    if gold {
                        "gold-490710306-open-active-first"
                    } else {
                        "open-event-active-first"
                    }
                } else if random_type {
                    "open-random-type-first"
                } else {
                    "open-basic-first"
                }
        })
        .unwrap();
    let opener = STANDARD.decode(open["Request"].as_str().unwrap()).unwrap();
    send(&mut stream, 44, &opener, &mut sequence);
    let open_frames = through_barrier(&mut stream, &mut sequence);
    assert_eq!(open_frames.len(), 2);
    for (actual, expected) in open_frames.iter().zip(open["Frames"].as_array().unwrap()) {
        let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
        assert_eq!(&actual[..3], &expected[..3]);
        assert_eq!(&actual[16..], &expected[16..]);
    }
    assert_eq!(sql_row(&mut sql, initial.id), before);
    let rev_before = revision(&mut sql);
    let long = [request.clone(), vec![0]].concat();
    let mut wrong_action = request.clone();
    wrong_action[0] = 2;
    for malformed in [&request[..13], &long[..], &wrong_action[..]] {
        send(&mut stream, 205, malformed, &mut sequence);
        let bad = through_barrier(&mut stream, &mut sequence);
        assert_eq!(bad.len(), 1);
        assert_eq!(bad[0][16..], [0, 20, 0]);
        assert_eq!(sql_row(&mut sql, initial.id), before);
        assert_eq!(revision(&mut sql), rev_before);
    }
    if event {
        let mut off = case["Activity"].clone();
        off["MasterEnabled"] = serde_json::json!(false);
        std::fs::write(&activity_file, off.to_string()).unwrap();
        send(&mut stream, 205, &request, &mut sequence);
        let denied = through_barrier(&mut stream, &mut sequence);
        assert_eq!(denied.len(), 1);
        assert_eq!(denied[0][16..], [0, 20, 0]);
        assert_eq!(sql_row(&mut sql, initial.id), before);
        assert_eq!(revision(&mut sql), rev_before);
        std::fs::write(&activity_file, case["Activity"].to_string()).unwrap();
    }
    send(&mut stream, 205, &request, &mut sequence);
    let frames = through_barrier(&mut stream, &mut sequence);
    let expected_frames = case["Frames"].as_array().unwrap();
    assert_eq!(frames.len(), expected_frames.len());
    let after = sql_row(&mut sql, initial.id);
    let state = after.state().unwrap();
    let actual_type = state["equipment_craft"]["9"]["Type"].as_u64().unwrap() as u8;
    let actual_upgrade = state["equipment_craft"]["9"]["Upgrade"].as_u64().unwrap() as u8;
    let source_state = row(&case["After"]).state().unwrap();
    let source_type = source_state["equipment_craft"]["9"]["Type"]
        .as_u64()
        .unwrap() as u8;
    let source_upgrade = source_state["equipment_craft"]["9"]["Upgrade"]
        .as_u64()
        .unwrap() as u8;
    if random_type {
        assert!((1..=4).contains(&actual_type) && (1..=4).contains(&source_type));
    } else {
        assert_eq!(actual_type, 2);
    }
    if gold {
        assert!((9..=12).contains(&actual_upgrade) && (9..=12).contains(&source_upgrade));
    } else {
        assert_eq!(actual_upgrade, source_upgrade);
    }
    for (actual, expected) in frames.iter().zip(expected_frames) {
        let mut expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
        assert_eq!(&actual[..3], &expected[..3]);
        if random_type && actual[..3] == [1, 205, 0] {
            assert_eq!(actual[26], actual_type);
            assert_eq!(expected[26], source_type);
            expected[26] = actual_type;
        }
        if actual[..3] == [0, 14, 0] && u16::from_le_bytes([actual[19], actual[20]]) == 9 {
            if random_type {
                assert_eq!(actual[38], actual_type);
                assert_eq!(expected[38], source_type);
                expected[38] = actual_type;
            }
            if gold {
                assert_eq!(actual[29], actual_upgrade);
                assert_eq!(expected[29], source_upgrade);
                expected[29] = actual_upgrade;
            }
        }
        assert_eq!(
            &actual[16..],
            &expected[16..],
            "only measured source-domain random fields may differ"
        );
    }
    let mut expected_craft = source_state["equipment_craft"]["9"].clone();
    if random_type {
        expected_craft["Type"] = serde_json::json!(actual_type);
    }
    if gold {
        expected_craft["Upgrade"] = serde_json::json!(actual_upgrade);
    }
    assert_eq!(state["equipment_craft"]["9"], expected_craft);
    let mut expected_state = source_state.clone();
    expected_state["equipment_craft"]["9"] = expected_craft;
    assert_eq!(
        state, expected_state,
        "first real random mutation matches source except independently observed draw"
    );
    assert_eq!(state["inventory"], source_state["inventory"]);
    let revision_after = revision(&mut sql);
    send(&mut stream, 205, &request, &mut sequence);
    let repeated = through_barrier(&mut stream, &mut sequence);
    assert_eq!(repeated.len(), 1);
    assert_eq!(repeated[0][16..], [0, 20, 0]);
    assert_eq!(sql_row(&mut sql, initial.id), after);
    assert_eq!(revision(&mut sql), revision_after);
    let next_case = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| {
            c["Name"]
                == if gold {
                    "tcp-gold-clean-retry"
                } else if random_type {
                    "tcp-random-type-clean-retry"
                } else if event {
                    "tcp-event-clean-retry"
                } else if positive {
                    "shared-fixed-positive-tcp-retry"
                } else {
                    "tcp-clean-retry"
                }
        })
        .unwrap();
    let second_request = STANDARD
        .decode(next_case["Request"].as_str().unwrap())
        .unwrap();
    if positive {
        let mut world = store.world_globals().unwrap();
        let old = world["AccountFixedMaterials"]["amplify_account"]["Revision"]
            .as_i64()
            .unwrap();
        world["AccountFixedMaterials"]["amplify_account"]["Revision"] = serde_json::json!(old + 2);
        sql.exec_drop(
            "UPDATE cn100_world SET revision=revision+2,globals_json=:world WHERE singleton=1",
            params! {"world"=>world.to_string()},
        )
        .unwrap();
        let before = sql_row(&mut sql, initial.id);
        let rev = revision(&mut sql);
        send(&mut stream, 205, &second_request, &mut sequence);
        let denied = through_barrier(&mut stream, &mut sequence);
        assert_eq!(denied.len(), 1);
        assert_eq!(denied[0][16..], [0, 20, 0]);
        assert_eq!(sql_row(&mut sql, initial.id), before);
        assert_eq!(revision(&mut sql), rev);
    }
    let mut retired_stream = stream;
    let mut retired_sequence = sequence;
    send(&mut retired_stream, 7, &[], &mut retired_sequence);
    let _ = through_barrier(&mut retired_stream, &mut retired_sequence);
    assert_eq!(
        auth.login(
            br#"{"account":"amplify_account","password":"amplify-test-only","mac":"aabbccddee10"}"#,
            now
        )
        .unwrap()
        .status,
        200
    );
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let _ = frame(&mut stream);
    let mut sequence = 0;
    send(&mut stream, 585, &report, &mut sequence);
    send(&mut stream, 1, &login, &mut sequence);
    send(&mut stream, 8, &[], &mut sequence);
    let roster = through_barrier(&mut stream, &mut sequence);
    assert!(roster.iter().any(|f| f[..3] == [1, 1, 0] && f[16] == 1));
    send(&mut stream, 4, &[0, 0], &mut sequence);
    let entry = through_barrier(&mut stream, &mut sequence);
    assert!(
        entry.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1),
        "amplify re-login C4"
    );
    let reopened = sql_row(&mut sql, initial.id);
    assert_eq!(
        reopened.state().unwrap()["equipment_craft"]["9"]["Type"],
        actual_type
    );
    assert_eq!(
        reopened.state().unwrap()["equipment_craft"]["9"]["Upgrade"],
        actual_upgrade
    );
    assert_eq!(
        reopened.state().unwrap()["inventory"],
        row(&case["After"]).state().unwrap()["inventory"]
    );
    let updated = frames
        .iter()
        .find(|f| f[..3] == [0, 14, 0] && f.get(19..21).is_some_and(|r| r == 9u16.to_le_bytes()))
        .expect("original target N14");
    let bag = entry
        .iter()
        .find(|f| {
            f[..3] == [0, 13, 0]
                && f.get(16) == Some(&0)
                && f.len() >= 21
                && (f.len() - 21) % 153 == 0
        })
        .expect("relogin main bag");
    assert!(
        bag[21..].chunks_exact(153).any(|r| r == &updated[19..]),
        "relogin shows exact first target"
    );
    let old_revision = revision(&mut sql);
    send(
        &mut retired_stream,
        205,
        &second_request,
        &mut retired_sequence,
    );
    let late = through_barrier(&mut retired_stream, &mut retired_sequence);
    assert_eq!(late.len(), 1);
    assert_eq!(late[0][..3], [1, 205, 0]);
    assert_eq!(late[0][16..], [0, 20, 0]);
    assert_eq!(sql_row(&mut sql, initial.id), reopened);
    assert_eq!(revision(&mut sql), old_revision);
    drop(retired_stream);
    send(&mut stream, 205, &second_request, &mut sequence);
    let fresh = through_barrier(&mut stream, &mut sequence);
    let expected_frames = next_case["Frames"].as_array().unwrap();
    assert_eq!(fresh.len(), expected_frames.len());
    let committed = sql_row(&mut sql, initial.id);
    let actual_state = committed.state().unwrap();
    let mut source_state = row(&next_case["After"]).state().unwrap();
    let ty = actual_state["equipment_craft"]["10"]["Type"]
        .as_u64()
        .unwrap() as u8;
    let grade = actual_state["equipment_craft"]["10"]["Upgrade"]
        .as_u64()
        .unwrap() as u8;
    let source_ty = source_state["equipment_craft"]["10"]["Type"]
        .as_u64()
        .unwrap() as u8;
    let source_grade = source_state["equipment_craft"]["10"]["Upgrade"]
        .as_u64()
        .unwrap() as u8;
    if random_type {
        assert!((1..=4).contains(&ty) && (1..=4).contains(&source_ty));
        source_state["equipment_craft"]["9"]["Type"] = serde_json::json!(actual_type);
        source_state["equipment_craft"]["10"]["Type"] = serde_json::json!(ty);
    } else {
        assert_eq!(ty, source_ty);
    }
    if gold {
        assert!((9..=12).contains(&grade) && (9..=12).contains(&source_grade));
        source_state["equipment_craft"]["9"]["Upgrade"] = serde_json::json!(actual_upgrade);
        source_state["equipment_craft"]["10"]["Upgrade"] = serde_json::json!(grade);
    } else {
        assert_eq!(grade, source_grade);
    }
    assert_eq!(
        actual_state, source_state,
        "second real source-domain draw normalizes only actually observed random fields"
    );
    for (actual, expected) in fresh.iter().zip(expected_frames) {
        let mut exp = STANDARD.decode(expected.as_str().unwrap()).unwrap();
        assert_eq!(&actual[..3], &exp[..3]);
        if random_type && actual[..3] == [1, 205, 0] {
            assert_eq!(actual[26], ty);
            assert_eq!(exp[26], source_ty);
            exp[26] = ty;
        }
        if actual[..3] == [0, 14, 0] && u16::from_le_bytes([actual[19], actual[20]]) == 10 {
            if random_type {
                assert_eq!(actual[38], ty);
                assert_eq!(exp[38], source_ty);
                exp[38] = ty;
            }
            if gold {
                assert_eq!(actual[29], grade);
                assert_eq!(exp[29], source_grade);
                exp[29] = grade;
            }
        }
        assert_eq!(
            &actual[16..],
            &exp[16..],
            "second real source-domain random fields only"
        );
    }
    send(&mut stream, 205, &second_request, &mut sequence);
    let deny = through_barrier(&mut stream, &mut sequence);
    assert_eq!(deny.len(), 1);
    assert_eq!(deny[0][16..], [0, 20, 0]);
    assert_eq!(sql_row(&mut sql, initial.id), committed);
    if random_type {
        println!(
            "NATIVE_AMPLIFY_RANDOM_TYPE_TCP_PASS actual-source-domain=true commits=2 repeated-rejected=true relogin=true retired-peer=true"
        );
    } else if gold {
        println!(
            "NATIVE_AMPLIFY_GOLD_TCP_PASS actual-source-domain=true commits=2 repeated-rejected=true relogin=true retired-peer=true"
        );
    } else if event {
        println!(
            "NATIVE_AMPLIFY_EVENT_TCP_PASS commits=2 repeated-rejected=true relogin=true retired-peer=true"
        );
    } else {
        println!(
            "NATIVE_AMPLIFY_TCP_PASS positive={positive} commits=2 repeated-rejected=true relogin=true retired-peer=true"
        );
    }
    drop(stream);
    game.stop();
}
