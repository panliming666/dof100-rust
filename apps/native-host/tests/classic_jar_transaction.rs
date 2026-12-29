include!("aurora_rules.rs");
use dof100_native_host::{
    classic_jar::session::{self, Callbacks, Context, Stage, State},
    ordinary3_combat::{DrawKind, LootRandom},
    store::{JourneyDocument, StoreError},
};
use std::collections::VecDeque;

struct ObservedRandom(VecDeque<i64>);
impl LootRandom for ObservedRandom {
    fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
        assert_eq!(kind.name(), "NextMax");
        assert_eq!((min, max), (0, 100_000));
        Ok(self.0.pop_front().unwrap_or(0))
    }
}
fn observed(change: &Value) -> ObservedRandom {
    let table: Value = serde_json::from_slice(include_bytes!(
        "../resources/native-entry/jar-request-catalog.json"
    ))
    .unwrap();
    let mut values = VecDeque::new();
    let boundary = |pool: &Value, entry: &Value| {
        let mut start = 0;
        for candidate in pool.as_array().unwrap() {
            if candidate == entry {
                return start;
            }
            start += candidate["Weight"].as_i64().unwrap();
        }
        panic!("original observed loot must belong to its exact source catalog")
    };
    for draw in change["Added"]["Festivals"]["classic_owner"]["LastClassic"]["Draws"]
        .as_array()
        .unwrap()
    {
        let grades = &table["Classic"]["Grades"];
        let grade = grades
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["Name"] == draw["Grade"])
            .unwrap();
        values.push_back(boundary(grades, grade));
        values.push_back(boundary(&table["Classic"]["Goods"], &draw["Goods"]));
        values.push_back(boundary(&grade["Items"], &draw["Item"]));
    }
    ObservedRandom(values)
}
fn mailbox(snapshot: &Value) -> &Value {
    snapshot["Documents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["Key"] == "auction-mailbox")
        .unwrap()
}
fn with_trace(mut snapshot: Value, trace: &Value) -> Value {
    let index = snapshot["Documents"]
        .as_array()
        .unwrap()
        .iter()
        .position(|d| d["Key"] == "auction-mailbox")
        .unwrap();
    snapshot["Documents"][index]["Revision"] = trace["Revision"].clone();
    snapshot["Documents"][index]["Payload"] = trace["Payload"].clone();
    snapshot
}

#[test]
#[ignore = "actual fd72 full-dispatch original17 and isolated classic MySQL trigger/receipt/restart stages"]
fn actual_fd72_classic_jar_pending_receipt_flatten_and_reopened_recovery() {
    let path = std::env::var("CSHARP_CLASSIC_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let database = std::env::var("RUST_CLASSIC_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_classic_rust_")
            .is_some_and(|s| s.len() == 23 && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_CLASSIC_SQL_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_classic_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let configuration = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            &user,
            password.clone(),
        )
        .unwrap()
    };
    let store = NativeMysqlStore::initialize_empty(configuration()).unwrap();
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(&database))
            .user(Some(&user))
            .pass(Some(&password)),
    )
    .unwrap();
    let cases = source["Classic"]["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 18);
    let settings: dof100_native_host::activity_control::ActivitySnapshot =
        serde_json::from_value(source["Classic"]["Settings"].clone()).unwrap();
    let mut commits = 0;
    for case in cases {
        seed(&mut sql, &case["Before"]);
        let before = row(&case["Row"]);
        let now = case["Now"].as_i64().unwrap();
        let snapshot = store.account_snapshot(&before.account_id).unwrap();
        let state = State {
            snapshot,
            selected: Some(before),
            auction: Some(JourneyDocument {
                revision: mailbox(&case["Before"])["Revision"].as_i64().unwrap(),
                document: Some(case["CacheBefore"].clone()),
            }),
            reminder: case["ClockBefore"]["Reminder"].as_i64().unwrap(),
            queued_bytes: case["ClockBefore"]["QueuedBytes"].as_i64().unwrap() as i32,
            before_reply: case["BeforeReply"].as_bool().unwrap(),
            clock_character: Some(case["ClockBefore"]["Character"].as_u64().unwrap() as u16),
        };
        let context = Context {
            current_owner: true,
            phase: "Town",
            special_kind: 0,
            special_party: 0,
            raid_channel: false,
            fixed_revision: case["FixedRevision"].as_i64(),
        };
        let fault = case["Fault"].as_str().unwrap();
        match fault{
            "document"=>sql.query_drop("CREATE TRIGGER classic_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated classic document failure'").unwrap(),
            "role"=>sql.query_drop("CREATE TRIGGER classic_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated classic role failure'").unwrap(),
            "flatten"=>sql.query_drop("CREATE TRIGGER classic_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND JSON_EXTRACT(NEW.payload,'$.Pending') IS NULL THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated classic flatten failure'; END IF; END").unwrap(),
            "role+flatten"=>{
                sql.query_drop("CREATE TRIGGER classic_fault_role BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated classic unpaid role failure'").unwrap();
                sql.query_drop("CREATE TRIGGER classic_fault_flatten BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND JSON_EXTRACT(NEW.payload,'$.Pending') IS NULL THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated classic unpaid cleanup failure'; END IF; END").unwrap();
            },
            ""=>{},_=>panic!("unknown original fixture fault")
        }
        let trace = case["Trace"].as_array().unwrap();
        let change = trace.first().map(|t| &t["Payload"]["Pending"]);
        let mut random = change.map_or_else(|| ObservedRandom(VecDeque::new()), observed);
        let receipt = change.map(|c| c["Key"].as_str().unwrap());
        let mut frames = 0;
        let mut stages = Vec::new();
        let actual = session::execute_with_random(
            &store,
            state,
            &decode(&case["Body"]),
            &context,
            Callbacks {
                clock: || Ok(now),
                configuration: || Ok(settings.clone()),
                mark_reply: || Ok(0),
                publish:
                    |out: &session::Outcome,
                     stage,
                     packets: &[dof100_native_host::town_entry::EntryPacket]| {
                        stages.push(stage);
                        match stage {
                            Stage::Pending => compare(
                                &mut sql,
                                &with_trace(case["Before"].clone(), &trace[0]),
                                "original durable pending before receipt",
                            ),
                            Stage::Receipt => {
                                let image = if case["Saved"] == true {
                                    case["After"].clone()
                                } else {
                                    case["Before"].clone()
                                };
                                compare(
                                    &mut sql,
                                    &with_trace(image, &trace[0]),
                                    "original receipt independent of flatten",
                                );
                            }
                            Stage::Flatten | Stage::Adopted => compare(
                                &mut sql,
                                &case["After"],
                                "original flatten attempted boundary",
                            ),
                            _ => {}
                        }
                        for packet in packets {
                            let expected = decode(&case["Frames"][frames]);
                            assert_eq!(packet.class, expected[0]);
                            assert_eq!(
                                packet.opcode,
                                u16::from_le_bytes([expected[1], expected[2]])
                            );
                            assert!(!packet.compressed);
                            assert_eq!(
                                packet.body,
                                expected[16..],
                                "entire ordered original C1956 body {}",
                                case["Name"]
                            );
                            frames += 1;
                        }
                        if stage == Stage::Adopted {
                            assert_eq!(
                                out.state.selected.as_ref().unwrap(),
                                &row(&case["SelectedAfter"])
                            );
                        }
                        Ok(())
                    },
            },
            &mut random,
            receipt,
        );
        if fault == "role+flatten" {
            sql.query_drop("DROP TRIGGER classic_fault_role").unwrap();
            sql.query_drop("DROP TRIGGER classic_fault_flatten")
                .unwrap();
        } else if !fault.is_empty() {
            sql.query_drop("DROP TRIGGER classic_fault").unwrap();
        }
        assert!(
            actual.failure.is_none(),
            "native source prefix {}: {:?}",
            case["Name"],
            actual.failure
        );
        assert_eq!(actual.prepared.is_some(), case["Saved"].as_bool().unwrap());
        assert_eq!(frames, case["Frames"].as_array().unwrap().len());
        assert_eq!(
            actual.state.selected.as_ref().unwrap(),
            &row(&case["SelectedAfter"])
        );
        assert_eq!(
            actual.state.auction.as_ref().unwrap().document.as_ref(),
            Some(&case["CacheAfter"])
        );
        assert_eq!(
            actual.state.reminder,
            case["ClockAfterCommand"]["Reminder"].as_i64().unwrap()
        );
        assert_eq!(
            actual.state.queued_bytes as i64,
            case["ClockAfterCommand"]["QueuedBytes"].as_i64().unwrap()
        );
        compare(
            &mut sql,
            &case["After"],
            "entire original final role/world/document/foreign-owner image",
        );
        commits += usize::from(case["Saved"] == true);
    }
    assert_eq!(commits, 5);
    let recovery = &source["Classic"]["Recovery"];
    seed(&mut sql, &recovery["Before"]);
    drop(store);
    let reopened = NativeMysqlStore::open(configuration()).unwrap();
    let snapshot = reopened.account_snapshot("classic_owner").unwrap();
    let mut cache = None;
    assert!(
        session::initialize_auction_cache(&reopened, &snapshot, &mut cache)
            .unwrap()
            .is_empty()
    );
    compare(&mut sql, &recovery["After"], "real reopen receipt recovery");
    assert_eq!(
        cache.as_ref().unwrap().document.as_ref(),
        Some(&recovery["CacheAfter"])
    );
    assert!(
        session::initialize_auction_cache(&reopened, &snapshot, &mut cache)
            .unwrap()
            .is_empty()
    );
    compare(&mut sql, &recovery["After"], "recovery only once per cache");
    drop(reopened);
    let reopened = NativeMysqlStore::open(configuration()).unwrap();
    let mut next = None;
    assert!(
        session::initialize_auction_cache(&reopened, &snapshot, &mut next)
            .unwrap()
            .is_empty()
    );
    compare(
        &mut sql,
        &recovery["After"],
        "second actual reopen no replay",
    );
    drop(reopened);
    let unpaid = &source["Classic"]["UnpaidRecovery"];
    seed(&mut sql, &unpaid["Before"]);
    let reopened = NativeMysqlStore::open(configuration()).unwrap();
    let snapshot = reopened.account_snapshot("classic_owner").unwrap();
    let mut unpaid_cache = None;
    assert!(
        session::initialize_auction_cache(&reopened, &snapshot, &mut unpaid_cache)
            .unwrap()
            .is_empty()
    );
    compare(
        &mut sql,
        &unpaid["After"],
        "real reopen discards unpaid proposal without regrant or debit",
    );
    assert_eq!(
        unpaid_cache.as_ref().unwrap().document.as_ref(),
        Some(&unpaid["CacheAfter"])
    );
    assert!(
        session::initialize_auction_cache(&reopened, &snapshot, &mut unpaid_cache)
            .unwrap()
            .is_empty()
    );
    compare(
        &mut sql,
        &unpaid["After"],
        "unpaid recovery repeated zero write",
    );
    println!("\nNATIVE_FD72_CLASSIC_JAR_SQL_PASS cases=18 commits=5 recovery=2 zero-repeat=3");
}
