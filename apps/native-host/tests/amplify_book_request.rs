include!("skill_training.rs");
use dof100_native_host::{
    amplify::{self, Context},
    ordinary3_combat::{DrawKind, LootRandom},
    store::StoreError,
};
use std::collections::BTreeSet;

fn named(action: u8, text: &[u8], tail: usize) -> Vec<u8> {
    let mut body = vec![0; 18 + text.len() + tail];
    body[0] = action;
    body[14..18].copy_from_slice(&(text.len() as i32).to_le_bytes());
    body[18..18 + text.len()].copy_from_slice(text);
    body
}

#[test]
fn legacy_shapes_keep_their_old_action_boundary() {
    for action in 0..=3 {
        let mut body = vec![0; 14];
        body[0] = action;
        assert_eq!(amplify::valid_book_request(&body), action < 2);
        body.extend([0, 0]);
        assert_eq!(amplify::valid_book_request(&body), action < 2);
        body[15] = 1;
        assert!(!amplify::valid_book_request(&body));
    }
}

#[test]
fn names_use_cp936_without_adding_control_or_blank_restrictions() {
    assert!(amplify::valid_book_request(&named(2, &[], 0)));
    assert!(amplify::valid_book_request(&named(
        2,
        &[1, 9, 10, 13, 31],
        0
    )));
    assert!(amplify::valid_book_request(&named(
        2,
        &[0xbd, 0xc7, 0xc9, 0xab],
        0
    )));
    for invalid in [vec![0], vec![129], vec![129, 48, 129, 48], vec![65, 0, 66]] {
        assert!(!amplify::valid_book_request(&named(2, &invalid, 0)));
    }
}

#[test]
fn count_and_alignment_are_source_bounds() {
    assert!(amplify::valid_book_request(&named(2, &[], 14)));
    assert!(!amplify::valid_book_request(&named(2, &[], 13)));
    assert!(!amplify::valid_book_request(&named(2, &[], 30)));
    assert!(amplify::valid_book_request(&named(2, &[65; 512], 0)));
    assert!(!amplify::valid_book_request(&named(2, &[65; 513], 0)));
    let mut negative = named(2, &[], 0);
    negative[14..18].copy_from_slice(&(-1_i32).to_le_bytes());
    assert!(!amplify::valid_book_request(&negative));
}

#[test]
#[ignore = "actual c1 CP936 metadata and original ValidBookRequest; GitHub Actions only"]
fn actual_csharp_amplify_book_request_shapes() {
    let path = std::env::var("CSHARP_AMPLIFY_BOOK_REQUEST_METADATA_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["CodePage"], 936);
    let mut profile = decode(&source["Singles"]);
    profile.extend(decode(&source["Pairs"]));
    assert_eq!(
        profile.as_slice(),
        &include_bytes!("../resources/native-entry/amplify-book-request-cp936.bin")[..]
    );
    let one = decode(&source["ShapeSingles"]);
    let two = decode(&source["ShapePairs"]);
    assert_eq!((one.len(), two.len()), (32, 8192));
    for first in 0..=255 {
        let valid = one[first / 8] & (1 << (first % 8)) != 0;
        assert_eq!(
            amplify::valid_book_request(&named(0, &[first as u8], 0)),
            valid
        );
        for second in 0..=255 {
            let index = first * 256 + second;
            let valid = two[index / 8] & (1 << (index % 8)) != 0;
            assert_eq!(
                amplify::valid_book_request(&named(0, &[first as u8, second as u8], 0)),
                valid,
                "actual original CP936 two-byte request predicate"
            );
        }
    }
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 1024);
    for case in cases {
        assert_eq!(
            amplify::valid_book_request(&decode(&case["Body"])),
            case["Valid"].as_bool().unwrap()
        );
    }
    println!(
        "NATIVE_AMPLIFY_BOOK_REQUEST_SHAPES_PASS singles=256 pairs=65536 shapes=1024 codepage=936"
    );
}

// The original golden-book RNG is opaque. Use a representative member of the
// exact original band that produced the observed source grade, not its hidden
// random bits. The actual listener continues to use TrustedLootRandom.
struct BookRandom {
    draw: i64,
    allowed: bool,
    calls: usize,
}
impl LootRandom for BookRandom {
    fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
        assert!(self.allowed, "validation must precede the gold RNG");
        assert_eq!((kind, min, max), (DrawKind::NextMax, 0, 100));
        self.calls += 1;
        assert_eq!(self.calls, 1);
        Ok(self.draw)
    }
}
fn source_gold_draw(book: i64, grade: i64) -> i64 {
    let bands: &[(i64, i64)] = if book == 490710306 {
        &[(9, 0), (10, 45), (11, 90), (12, 98)]
    } else {
        &[(3, 0), (4, 40), (5, 70), (6, 90)]
    };
    let draw = bands.iter().find(|row| row.0 == grade).unwrap().1;
    assert_eq!(i64::from(amplify::gold_grade(book, draw).unwrap()), grade);
    draw
}

fn book_frames(actual: &[Vec<u8>], expected: &Value) {
    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(expected) {
        let expected = decode(expected);
        let sequence = u16::from_le_bytes(actual[11..13].try_into().unwrap());
        let expected = encode_native_server_packet(
            MessageKey {
                class: expected[0],
                opcode: opcode(&expected),
            },
            sequence,
            &expected[16..],
            false,
        )
        .unwrap();
        assert_eq!(
            actual, &expected,
            "complete original deterministic TCP frame"
        );
    }
}

fn drain_book(stream: &mut TcpStream, sequence: &mut u16, selected: bool) -> Vec<Vec<u8>> {
    request(stream, sequence, 637, &[]);
    let mut frames = Vec::new();
    for _ in 0..1000 {
        let packet = frame(stream).unwrap();
        if packet[0] == 1 && opcode(&packet) == 637 {
            assert_eq!(
                &packet[16..],
                if selected {
                    &[0, 1, 0][..]
                } else {
                    &[1, 0][..]
                }
            );
            return frames;
        }
        frames.push(packet);
    }
    panic!("missing real C637 command completion barrier");
}

#[test]
#[ignore = "actual c1 C205 original SQL/frames, stochastic band projection and native TCP; Actions only"]
fn actual_csharp_amplify_book_request_sql_and_native_tcp() {
    let path = std::env::var("CSHARP_AMPLIFY_BOOK_REQUEST_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let old_rules: Value = serde_json::from_slice(include_bytes!(
        "../resources/native-entry/amplify-books.json"
    ))
    .unwrap();
    assert_eq!(
        source["Rules"], old_rules,
        "new source validates the unchanged book catalogue"
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 39);
    let account: AccountRecord = serde_json::from_value(source["Account"].clone()).unwrap();
    let database = std::env::var("RUST_AMPLIFY_BOOK_REQUEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_amplify_request_rust_")
            .is_some_and(|suffix| !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                "cn100_audit",
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap(),
    );
    let mut sql = connect(&database, &password);
    let mut saves = 0;
    for (index, case) in cases.iter().enumerate() {
        println!("FIXTURE_CHECKPOINT amplify_book_request_case index={index}");
        let before = seed(&mut sql, &account, case);
        let selected = (!case["SelectedBefore"].is_null()).then(|| row(&case["SelectedBefore"]));
        let events: BTreeSet<u16> = serde_json::from_value(case["VisibleEvents"].clone()).unwrap();
        let context = Context {
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            phase: case["Phase"].as_str().unwrap(),
            ordinary_channel: case["OrdinaryChannel"].as_bool().unwrap(),
            visible_events: &events,
            now: case["Now"].as_i64().unwrap(),
        };
        let book = case["Book"].as_i64().unwrap();
        let gold = amplify::gold_book(book).unwrap();
        let after: Vec<CharacterRecord> =
            serde_json::from_value(case["AfterRows"].clone()).unwrap();
        let success = case["Success"].as_bool().unwrap();
        let mut random = BookRandom {
            draw: if gold && success {
                source_gold_draw(
                    book,
                    after[0].state().unwrap()["equipment_craft"]["9"]["Upgrade"]
                        .as_i64()
                        .unwrap(),
                )
            } else {
                0
            },
            allowed: gold && (success || case["Name"] == "gold-save-failure-0"),
            calls: 0,
        };
        if case["Fault"] == true {
            sql.query_drop("CREATE TRIGGER amplify_book_request_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic Rust amplify request failure'").unwrap();
        }
        let outcome = amplify::execute_with_random(
            &store,
            selected.as_ref(),
            &decode(&case["Body"]),
            &context,
            case["FixedRevision"].as_i64(),
            &mut random,
        )
        .unwrap();
        if case["Fault"] == true {
            sql.query_drop("DROP TRIGGER amplify_book_request_fault")
                .unwrap();
        }
        assert_eq!(outcome.prepared.is_some(), success);
        assert_eq!(random.calls, usize::from(random.allowed));
        let mut selected_after = selected;
        let mut roster: Vec<CharacterRecord> =
            serde_json::from_value(case["RosterBefore"].clone()).unwrap();
        if let Some(saved) = outcome.prepared.as_ref() {
            saves += 1;
            selected_after = Some(saved.character.clone());
            *roster
                .iter_mut()
                .find(|row| row.id == saved.character.id)
                .unwrap() = saved.character.clone();
        }
        let mut frames = Vec::new();
        amplify::publish(outcome, &context, |packet| -> Result<(), StoreError> {
            expected_frame(
                &packet.body,
                &case["Frames"][frames.len()],
                packet.class,
                packet.opcode,
            );
            frames.push((packet.class, packet.opcode));
            Ok(())
        })
        .unwrap();
        assert_eq!(frames.len(), case["Frames"].as_array().unwrap().len());
        assert_eq!(
            store.world_revision().unwrap(),
            case["AfterRevision"].as_i64().unwrap()
        );
        assert_eq!(store.world_globals().unwrap(), case["AfterGlobals"]);
        let actual = store.characters(&account.id).unwrap();
        assert_eq!(actual.len(), after.len());
        for (actual, expected) in actual.iter().zip(after) {
            same(actual.clone(), expected);
        }
        if !success {
            assert_eq!(actual, before, "rejected request leaves raw rows intact");
        }
        if let Some(selected) = selected_after {
            same(selected, row(&case["SelectedAfter"]));
        } else {
            assert!(case["SelectedAfter"].is_null());
        }
        let expected_roster: Vec<CharacterRecord> =
            serde_json::from_value(case["RosterAfter"].clone()).unwrap();
        assert_eq!(roster.len(), expected_roster.len());
        for (actual, expected) in roster.into_iter().zip(expected_roster) {
            same(actual, expected);
        }
    }
    assert_eq!(saves, 13);
    println!("NATIVE_AMPLIFY_BOOK_REQUEST_SQL_PASS cases=39 representative-source-band=true");
    native_book_tcp(&store, &mut sql, &account, cases);
}

fn native_book_tcp(
    store: &Arc<NativeMysqlStore>,
    sql: &mut Conn,
    account: &AccountRecord,
    cases: &[Value],
) {
    for (index, name) in ["long-fixed-0", "action2-same-type-0"].iter().enumerate() {
        println!("FIXTURE_CHECKPOINT amplify_book_request_tcp index={index}");
        let initial = cases.iter().find(|case| case["Name"] == *name).unwrap();
        seed(sql, account, initial);
        let now = initial["Now"].as_u64().unwrap() * 1000;
        let pending = Arc::new(PendingLogins::default());
        let auth = AuthService::new(store.clone(), pending.clone());
        assert_eq!(auth.login(&serde_json::to_vec(&json!({"account":account.id,"password":synthetic_fixture::login_secret(),"mac":"aabbccddee77"})).unwrap(), now).unwrap().status, 200);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let game = NativeGameServer::start_with_clock(
            listener,
            store.clone(),
            pending,
            NativeGameConfig {
                public_address: Ipv4Addr::LOCALHOST,
                relay_port: 20181,
                roster_slots: 50,
            },
            Arc::new(Clock(now)),
        )
        .unwrap();
        let mut stream = TcpStream::connect(address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        let _welcome = frame(&mut stream).unwrap();
        let mut sequence = 0;
        request(
            &mut stream,
            &mut sequence,
            585,
            &[&[0u8; 8][..], b"aabbccddee77"].concat(),
        );
        request(&mut stream, &mut sequence, 8, &[]);
        assert!(
            drain_book(&mut stream, &mut sequence, false)
                .iter()
                .any(|p| p[0] == 0 && opcode(p) == 2)
        );
        request(&mut stream, &mut sequence, 205, &decode(&initial["Body"]));
        let frames = drain_book(&mut stream, &mut sequence, false);
        let unselected = cases
            .iter()
            .find(|case| case["Name"] == "unselected-0")
            .unwrap();
        book_frames(&frames, &unselected["Frames"]);
        request(&mut stream, &mut sequence, 4, &[0, 0]);
        assert!(
            drain_book(&mut stream, &mut sequence, true)
                .iter()
                .any(|p| p[0] == 1 && opcode(p) == 4 && p[16] == 1)
        );
        let before = store.characters(&account.id).unwrap();
        let revision = store.world_revision().unwrap();
        sql.query_drop("CREATE TRIGGER amplify_request_tcp_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic native C205 rejected'").unwrap();
        request(&mut stream, &mut sequence, 205, &decode(&initial["Body"]));
        let frames = drain_book(&mut stream, &mut sequence, true);
        sql.query_drop("DROP TRIGGER amplify_request_tcp_fault")
            .unwrap();
        let failure = cases
            .iter()
            .find(|case| case["Name"] == "save-failure-0")
            .unwrap();
        book_frames(&frames, &failure["Frames"]);
        assert_eq!(store.world_revision().unwrap(), revision);
        assert_eq!(store.characters(&account.id).unwrap(), before);
        request(&mut stream, &mut sequence, 205, &decode(&initial["Body"]));
        let frames = drain_book(&mut stream, &mut sequence, true);
        let after = store.characters(&account.id).unwrap();
        assert_eq!(store.world_revision().unwrap(), revision + 1);
        let gold = initial["Action"] == 2;
        if gold {
            gold_tcp_frames(&frames, initial, initial, &before[0], &after[0]);
        } else {
            book_frames(&frames, &initial["Frames"]);
        }
        let revision = store.world_revision().unwrap();
        request(&mut stream, &mut sequence, 205, &decode(&initial["Body"]));
        let frames = drain_book(&mut stream, &mut sequence, true);
        let final_rows = store.characters(&account.id).unwrap();
        if gold {
            let repeated = cases
                .iter()
                .find(|case| case["Name"] == "action2-same-type-1")
                .unwrap();
            gold_tcp_frames(&frames, repeated, initial, &after[0], &final_rows[0]);
            assert_eq!(store.world_revision().unwrap(), revision + 1);
            request(&mut stream, &mut sequence, 205, &decode(&initial["Body"]));
            let frames = drain_book(&mut stream, &mut sequence, true);
            let empty = cases
                .iter()
                .find(|case| case["Name"] == "action2-same-type-2")
                .unwrap();
            book_frames(&frames, &empty["Frames"]);
            assert_eq!(store.world_revision().unwrap(), revision + 1);
            assert_eq!(store.characters(&account.id).unwrap(), final_rows);
        } else {
            assert_eq!(frames.len(), 1);
            assert_eq!(
                (frames[0][0], opcode(&frames[0]), &frames[0][16..]),
                (1, 205, &[0, 20, 0][..])
            );
            assert_eq!(store.world_revision().unwrap(), revision);
            assert_eq!(final_rows, after);
        }
        request(&mut stream, &mut sequence, 7, &[]);
        assert!(
            drain_book(&mut stream, &mut sequence, false)
                .iter()
                .any(|p| p[0] == 1 && opcode(p) == 7)
        );
        request(&mut stream, &mut sequence, 4, &[0, 0]);
        let reentry = drain_book(&mut stream, &mut sequence, true);
        assert!(
            reentry
                .iter()
                .any(|p| p[0] == 1 && opcode(p) == 4 && p[16] == 1)
        );
        let main = reentry
            .iter()
            .find(|p| p[0] == 0 && opcode(p) == 13 && p[16] == 0)
            .unwrap();
        let body = &main[16..];
        let count = usize::from(u16::from_le_bytes(body[3..5].try_into().unwrap()));
        assert_eq!(body.len(), 5 + count * 153);
        let target = body[5..]
            .chunks_exact(153)
            .find(|row| u16::from_le_bytes(row[..2].try_into().unwrap()) == 9)
            .unwrap();
        assert_eq!(u32::from_le_bytes(target[2..6].try_into().unwrap()), 10135);
        assert_eq!(
            i64::from(target[10]),
            final_rows[0].state().unwrap()["equipment_craft"]["9"]["Upgrade"]
                .as_i64()
                .unwrap()
        );
        assert_eq!(
            store.characters(&account.id).unwrap()[0].state().unwrap()["equipment_craft"],
            final_rows[0].state().unwrap()["equipment_craft"]
        );
        drop(stream);
        game.stop();
    }
    println!(
        "NATIVE_AMPLIFY_BOOK_REQUEST_SOURCE_PASS cases=39 tcp=legacy-fixed,extended,gold-action2,repeat,empty,sql-failure,c7-reselect source=c1a8d2"
    );
}

// Actual TCP retains host RNG. Match the complete source packet templates,
// changing only the two original Upgrade byte fields and the source's explicit
// no-change target-delta branch. This is a band/serialization proof, not a claim
// that independent cryptographic random draws have the same hidden value.
fn gold_tcp_frames(
    actual: &[Vec<u8>],
    source: &Value,
    first: &Value,
    before: &CharacterRecord,
    after: &CharacterRecord,
) {
    let old_grade = before.state().unwrap()["equipment_craft"]["9"]["Upgrade"]
        .as_i64()
        .unwrap();
    let new_grade = after.state().unwrap()["equipment_craft"]["9"]["Upgrade"]
        .as_i64()
        .unwrap();
    source_gold_draw(source["Book"].as_i64().unwrap(), new_grade);
    let original = source["Frames"].as_array().unwrap();
    let mut ack = decode(&original[0]);
    assert_eq!(ack.len(), 30);
    assert_eq!(&ack[..3], &[1, 205, 0]);
    ack[29] = u8::try_from(new_grade).unwrap();
    let mut expected = vec![ack];
    if old_grade != new_grade {
        let mut target = decode(&first["Frames"][1]);
        assert_eq!(target.len(), 172);
        assert_eq!(u16::from_le_bytes(target[19..21].try_into().unwrap()), 9);
        target[29] = u8::try_from(new_grade).unwrap();
        expected.push(target);
    }
    let book = decode(original.last().unwrap());
    assert_eq!(book.len(), 172);
    assert_eq!(u16::from_le_bytes(book[19..21].try_into().unwrap()), 65);
    expected.push(book);
    let expected = json!(
        expected
            .iter()
            .map(|frame| STANDARD.encode(frame))
            .collect::<Vec<_>>()
    );
    book_frames(actual, &expected);
}
