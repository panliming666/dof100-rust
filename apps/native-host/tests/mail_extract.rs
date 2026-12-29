include!("aurora_rules.rs");
use dof100_native_host::store::JourneyDocument;
use std::collections::BTreeSet;

#[test]
#[ignore = "fd72 actual C95 full Source18 and isolated MySQL role/header failures with retained live cache"]
fn actual_fd72_mail_extract_all_denied_partial_and_receipt_retries() {
    let path = std::env::var("CSHARP_MAIL_EXTRACT_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let database = std::env::var("RUST_MAIL_EXTRACT_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_mailextract_rust_")
            .is_some_and(|v| v.len() == 23 && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_MAIL_EXTRACT_SQL_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_mailextract_")
            .is_some_and(|v| v.len() == 12 && v.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let configuration = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        &user,
        password.clone(),
    )
    .unwrap();
    let store = NativeMysqlStore::initialize_empty(configuration).unwrap();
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
    let cases = source["MailExtract"]["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 18);
    let pending_set = |value: &Value| {
        value
            .as_array()
            .unwrap()
            .iter()
            .map(|v| {
                (
                    v["Character"].as_u64().unwrap() as u16,
                    v["Account"].as_str().unwrap().to_owned(),
                )
            })
            .collect::<BTreeSet<_>>()
    };
    for (index, case) in cases.iter().enumerate() {
        seed(&mut sql, &case["Before"]);
        let input = row(&case["Row"]);
        let document = case["Before"]["Documents"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["Key"] == "auction-mailbox")
            .unwrap();
        let mut shared = Some(JourneyDocument {
            revision: document["Revision"].as_i64().unwrap(),
            document: Some(case["CacheBefore"].clone()),
        });
        let mut pending = pending_set(&case["PendingBefore"]);
        let fault = case["Fault"].as_str().unwrap();
        match fault {
            "world" => sql.query_drop("CREATE TRIGGER mailextract_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated mail role failure'").unwrap(),
            "document" => sql.query_drop("CREATE TRIGGER mailextract_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated mail header failure'").unwrap(),
            "" => {}, _ => panic!("unknown original fault")
        }
        let result = dof100_native_host::mailbox_commands::claim_mail_shared(
            &store,
            Some(&input),
            &decode(&case["Body"]),
            case["Now"].as_i64().unwrap(),
            &mut shared,
            &mut pending,
        )
        .unwrap()
        .expect("source cases use existing supported wallet/material families");
        if !fault.is_empty() {
            sql.query_drop("DROP TRIGGER mailextract_fault").unwrap();
        }
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(
            result.packets.len(),
            expected.len(),
            "entire Source batch {index} {}",
            case["Name"]
        );
        for (at, (packet, expected)) in result.packets.iter().zip(expected).enumerate() {
            let expected = decode(expected);
            assert_eq!(packet.class, expected[0], "class {index}/{at}");
            assert_eq!(
                packet.opcode,
                u16::from_le_bytes([expected[1], expected[2]]),
                "opcode {index}/{at}"
            );
            assert_eq!(
                packet.compressed,
                expected[15] == 1,
                "compression {index}/{at}"
            );
            assert_eq!(
                packet.body,
                expected[16..],
                "complete Source body {index}/{at} {}",
                case["Name"]
            );
        }
        let selected = result.prepared.as_ref().map_or(&input, |p| &p.character);
        assert_eq!(
            selected,
            &row(&case["SelectedAfter"]),
            "exact logical selected {index}"
        );
        assert_eq!(
            shared.as_ref().unwrap().document.as_ref(),
            Some(&case["CacheAfter"]),
            "source live cache {index}"
        );
        assert_eq!(
            pending,
            pending_set(&case["PendingAfter"]),
            "same-revision pending headers {index}"
        );
        compare(
            &mut sql,
            &case["After"],
            &format!("entire source durable mailbox image {index}"),
        );
        if index <= 3 || matches!(index, 10 | 13 | 14) {
            assert_eq!(result.packets[0].body, [0, 20, 0]);
            assert!(result.prepared.is_none());
            assert!(
                !result
                    .packets
                    .iter()
                    .any(|p| p.class == 0 && p.opcode == 13)
            );
        }
    }
    println!(
        "\nNATIVE_FD72_MAIL_EXTRACT_PASS cases=18 full-bodies=true role-and-header-faults=true"
    );
}
