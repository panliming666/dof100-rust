include!("mail_extract.rs");

#[test]
#[ignore = "actual original cold loader eight cases; ordinary and receipt-aware loader, zero database writes"]
fn actual_fd72_mail_extract_cold_defaults_foreign_and_invalid_records_zero_write() {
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
    let cfg = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        &user,
        password.clone(),
    )
    .unwrap();
    let store = NativeMysqlStore::initialize_empty(cfg).unwrap();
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
    assert_eq!(cases.len(), 8);
    for (index, case) in cases.iter().enumerate() {
        seed(&mut sql, &case["Before"]);
        let snapshot = store.account_snapshot("mailextract_owner").unwrap();
        for receipt_aware in [false, true] {
            let mut cache = None;
            let actual = if receipt_aware {
                dof100_native_host::classic_jar::session::initialize_auction_cache(
                    &store, &snapshot, &mut cache,
                )
                .map(|caught| assert!(caught.is_empty()))
            } else {
                dof100_native_host::ordinary3_session::initialize_shared_auction_cache(
                    &store, &snapshot, &mut cache,
                )
            };
            assert_eq!(
                actual.is_ok(),
                case["Error"].is_null(),
                "actual Source cold read {index} receipt-aware={receipt_aware}"
            );
            if actual.is_ok() {
                assert_eq!(
                    cache.as_ref().unwrap().document.as_ref(),
                    Some(&case["Cache"]),
                    "entire Source typed cache {index}"
                );
            } else {
                assert!(cache.is_none(), "failed read retains uninitialized cache");
            }
            compare(
                &mut sql,
                &case["After"],
                &format!("source zero write cold read {index}/{receipt_aware}"),
            );
        }
    }
    println!("\nNATIVE_FD72_MAIL_EXTRACT_COLD_PASS cases=8 loaders=2 zero-writes=true");
}
