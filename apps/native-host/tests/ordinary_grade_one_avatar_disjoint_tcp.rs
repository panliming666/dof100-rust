//! Exact source R025: actually pay with the previously verified C64 route,
//! then consume that same normal held avatar. No preheld avatar/emblem seed.
include!("ordinary_grade_one_avatar_paid_tcp.rs");
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_native_host::avatar_disjoint_grade_one_catalog::Catalog as DisjointCatalog;

fn disjoint_scope(frame: &[u8]) -> bool {
    (frame[0] == 1 && op(frame) == 202) || (frame[0] == 0 && matches!(op(frame), 14 | 488))
}
fn compare_disjoint_failure(actual: &[Vec<u8>], original: &Value) {
    let got = actual
        .iter()
        .filter(|f| disjoint_scope(f))
        .collect::<Vec<_>>();
    let want = original["Frames"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| disjoint_scope(&decode(f)))
        .collect::<Vec<_>>();
    assert_eq!(got.len(), want.len());
    for (a, b) in got.into_iter().zip(want) {
        compare_frame(a, b);
    }
}
fn notice_body(text: &str, short: bool) -> Vec<u8> {
    let encoded = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .unwrap()
        .encode_text(text)
        .unwrap();
    let mut b = vec![if short { 3 } else { 2 }];
    b.extend((encoded.len() as u32).to_le_bytes());
    b.extend(encoded);
    b
}

#[test]
#[ignore = "actual source ordinary paid C64 and same held C202; isolated SQL only"]
fn source_ordinary_grade_one_avatar_disjoint_native() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_AVATAR_DISJOINT_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["ControlledBalanceOnly"], true);
    assert_eq!(source["PaidOrdinaryAvatar"], true);
    assert_eq!(source["Complete"], true);
    assert_eq!(source["PaidOnly"], false);
    let owner = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    assert_eq!(source["Owner"], owner);
    let original = gear_role(&source["Initial"]);
    assert_eq!(
        (original.account_id.as_str(), original.job, original.level),
        (owner.as_str(), 0, 1)
    );
    let initial = original.state().unwrap();
    assert_eq!(initial["cera"], 1320);
    assert_eq!(initial["avatar_inventory"], json!([]));
    let db = std::env::var("RUST_AVATAR_DISJOINT_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_avatar_disjoint_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_audit_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    assert!(password.len() == 48 && password.bytes().all(|b| b.is_ascii_hexdigit()));
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &db,
        &user,
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(db))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    seed(&mut sql, &source);
    let cases = source["Cases"].as_array().unwrap();
    let case = |label: &str| cases.iter().find(|s| s["Label"] == label).unwrap();
    let buy = case("paid-avatar");
    let paid_source = role_state(&buy["After"]);
    let avatar = &paid_source["avatar_inventory"][0];
    let timestamp = avatar[3].as_u64().unwrap();
    assert_eq!(avatar, &json!([0, 39000, 3, timestamp, 1, 0]));
    let clock = Arc::new(Clock(
        AtomicU64::new(timestamp * 1000),
        AtomicU64::new(1_000_000),
    ));
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let auth_address = listener.local_addr().unwrap();
    let auth = AuthHttpServer::start_with_clock(
        listener,
        Arc::new(AuthService::new(store.clone(), pending.clone())),
        clock.clone(),
    )
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock_and_activity_file(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock,
        None,
    )
    .unwrap();
    let original_disjoint = case("disjoint");
    let body = decode(&original_disjoint["Body"]);
    assert_eq!(&body, &[0, 0, 88, 152, 0, 0]);
    let pool = DisjointCatalog::pinned().unwrap();
    assert_eq!(pool.ordered_rows().len(), 40);
    eprintln!("AVATAR_DISJOINT_STAGE:selection");
    let mut client = paid_connection(auth_address, address);
    client.exchange(4, &[0, 0]);
    client.exchange(1715, &[0; 16]);
    let empty = snapshot(&mut sql);
    assert_eq!(role_state(&empty)["avatar_inventory"], json!([]));
    // Original C202 no held target is a zero-write refusal, no source entitlement.
    let no_target = client.exchange(202, &body);
    assert!(
        no_target
            .iter()
            .any(|f| f[0] == 1 && op(f) == 202 && f[16] == 0)
    );
    assert_eq!(snapshot(&mut sql), empty);
    eprintln!("AVATAR_DISJOINT_STAGE:paid-avatar");
    compare_paid(&client.exchange(64, &decode(&buy["Body"])), buy);
    let paid = snapshot(&mut sql);
    let prior = role_state(&paid);
    assert_eq!(prior["avatar_inventory"], paid_source["avatar_inventory"]);
    assert_eq!(prior["cera"], 0);
    assert_eq!(
        paid["Revision"].as_i64().unwrap() - empty["Revision"].as_i64().unwrap(),
        1
    );
    eprintln!("AVATAR_DISJOINT_STAGE:wrong-target");
    let malformed = case("malformed-disjoint");
    compare_disjoint_failure(
        &client.exchange(202, &decode(&malformed["Body"])),
        malformed,
    );
    assert_eq!(snapshot(&mut sql), paid);
    let wrong = case("wrong-avatar");
    compare_disjoint_failure(&client.exchange(202, &decode(&wrong["Body"])), wrong);
    assert_eq!(snapshot(&mut sql), paid);
    eprintln!("AVATAR_DISJOINT_STAGE:rollback");
    sql.query_drop("CREATE TRIGGER avatar_disjoint_native_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic avatar disjoint failure'").unwrap();
    let rejected = client.exchange(202, &body);
    sql.query_drop("DROP TRIGGER avatar_disjoint_native_fault")
        .unwrap();
    compare_disjoint_failure(&rejected, case("source-rollback"));
    assert_eq!(snapshot(&mut sql), paid);
    eprintln!("AVATAR_DISJOINT_STAGE:disjoint");
    let all = client.exchange(202, &body);
    let frames = all.iter().filter(|f| disjoint_scope(f)).collect::<Vec<_>>();
    let ack = frames.first().unwrap();
    assert_eq!((ack[0], op(ack)), (1, 202));
    let ack = &ack[16..];
    assert_eq!(ack[0], 1);
    assert_eq!(u16::from_le_bytes(ack[1..3].try_into().unwrap()), 0);
    let count = u16::from_le_bytes(ack[3..5].try_into().unwrap()) as usize;
    assert!((1..=4).contains(&count));
    assert_eq!(ack.len(), 5 + count * 10);
    let mut gains = Vec::new();
    for (i, row) in ack[5..].chunks_exact(10).enumerate() {
        let slot = u16::from_le_bytes(row[..2].try_into().unwrap());
        let item = u32::from_le_bytes(row[2..6].try_into().unwrap());
        let qty = u32::from_le_bytes(row[6..10].try_into().unwrap());
        assert_eq!(slot, 289 + i as u16);
        assert!((1..=4).contains(&qty));
        assert!(
            pool.ordered_rows()
                .iter()
                .any(|v| v.item == item && v.grade == 2)
        );
        assert!(!gains.iter().any(|(_, old, _)| *old == item));
        gains.push((slot, item, qty));
    }
    assert_eq!(gains.iter().map(|(_, _, qty)| *qty).sum::<u32>(), 4);
    let source_frames = original_disjoint["Frames"].as_array().unwrap();
    let source_avatar = source_frames
        .iter()
        .find(|f| {
            let b = decode(f);
            b[0] == 0 && op(&b) == 14 && b[16] == 1
        })
        .unwrap();
    compare_frame(frames[1], source_avatar);
    let source_emblem = source_frames
        .iter()
        .find(|f| {
            let b = decode(f);
            b[0] == 0 && op(&b) == 14 && b[16] == 0
        })
        .unwrap();
    for (i, (slot, item, qty)) in gains.iter().enumerate() {
        let mut expect = decode(source_emblem);
        expect[19..21].copy_from_slice(&slot.to_le_bytes());
        expect[21..25].copy_from_slice(&item.to_le_bytes());
        expect[25..29].copy_from_slice(&qty.to_le_bytes());
        compare_frame(frames[i + 2], &json!(STANDARD.encode(expect)));
    }
    let mut notices = Vec::new();
    for (_, item, qty) in &gains {
        let name = &pool
            .ordered_rows()
            .iter()
            .find(|row| row.item == *item)
            .unwrap()
            .name;
        let message = format!("装扮分解 · {} ×{} 已存入徽章栏。", name, qty);
        notices.push(notice_body(&message, false));
        if count == 1 {
            notices.push(notice_body(&message, true));
        }
    }
    if count > 1 {
        notices.push(notice_body("装扮分解 · 4 枚徽章已入徽章栏。", true));
    }
    assert_eq!(frames.len(), 2 + count + notices.len());
    for (frame, notice) in frames[2 + count..].iter().zip(notices) {
        assert_eq!((frame[0], op(frame)), (0, 488));
        assert_eq!(&frame[16..], notice);
    }
    let after = snapshot(&mut sql);
    let mut desired = prior;
    desired["avatar_inventory"] = json!([]);
    let bag = desired["inventory"].as_array_mut().unwrap();
    for (slot, item, qty) in &gains {
        bag.push(json!([slot, item, qty]));
    }
    assert_eq!(role_state(&after), desired);
    assert_eq!(world(&after), world(&paid));
    assert_eq!(after["Accounts"], paid["Accounts"]);
    assert_eq!(after["Documents"], paid["Documents"]);
    assert_eq!(
        after["Revision"].as_i64().unwrap() - paid["Revision"].as_i64().unwrap(),
        1
    );
    eprintln!("AVATAR_DISJOINT_STAGE:repeat-reconnect");
    compare_disjoint_failure(&client.exchange(202, &body), case("repeat"));
    assert_eq!(snapshot(&mut sql), after);
    client.send(3, &[0]);
    assert_eq!(client.frame()[..3], [1, 3, 0]);
    drop(client);
    let mut fresh = paid_connection(auth_address, address);
    let selection = fresh.exchange(4, &[0, 0]);
    let ready = fresh.exchange(1715, &[0; 16]);
    let entry = source["Entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["Label"] == "fresh")
        .unwrap();
    let original_avatars = entry["Selection"]
        .as_array()
        .unwrap()
        .iter()
        .chain(entry["Ready"].as_array().unwrap())
        .filter(|v| avatar_bag_frame(&decode(v)))
        .collect::<Vec<_>>();
    let native_avatars = selection
        .iter()
        .chain(&ready)
        .filter(|f| avatar_bag_frame(f))
        .collect::<Vec<_>>();
    assert!(!original_avatars.is_empty());
    assert_eq!(native_avatars.len(), original_avatars.len());
    for (got, want) in native_avatars.into_iter().zip(original_avatars) {
        compare_frame(got, want);
    }
    // Reselect must display every actual independently drawn receipt as well.
    for (slot, item, qty) in &gains {
        assert!(
            selection
                .iter()
                .chain(&ready)
                .filter(|f| f[0] == 0 && op(f) == 13 && f[15] == 0 && f.len() >= 21 && f[16] == 0)
                .any(|f| {
                    let count = u16::from_le_bytes(f[19..21].try_into().unwrap()) as usize;
                    f.len() == 21 + 153 * count
                        && f[21..].chunks_exact(153).any(|r| {
                            u16::from_le_bytes(r[..2].try_into().unwrap()) == *slot
                                && u32::from_le_bytes(r[2..6].try_into().unwrap()) == *item
                                && u32::from_le_bytes(r[6..10].try_into().unwrap()) == *qty
                        })
                })
        );
    }
    let resumed = snapshot(&mut sql);
    assert_eq!(role_state(&resumed)["avatar_inventory"], json!([]));
    assert_eq!(role_state(&resumed)["inventory"], desired["inventory"]);
    compare_disjoint_failure(&fresh.exchange(202, &body), case("fresh-repeat"));
    assert_eq!(snapshot(&mut sql), resumed);
    fresh.send(3, &[0]);
    assert_eq!(fresh.frame()[..3], [1, 3, 0]);
    drop(fresh);
    drop(game);
    drop(auth);
    println!(
        "NATIVE_GRADE_ONE_AVATAR_DISJOINT_PASS paid-C64=1 same-owner=1 C202=1 draws=4 source-pool=40 rollback=1 repeat=1 reload=1 no-extra-state=1"
    );
}
