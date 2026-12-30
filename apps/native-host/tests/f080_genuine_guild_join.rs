// Source #534 two generated originally unguilded roles. Native founder creation
// and ordinary invitation acceptance are actual current-owner operations.
// No envelope purchase/send/claim, guild membership or authorization is seeded.
include!("ordinary_owned_reconnect_tcp.rs");

use dof100_native_host::store::{AccountRecord, CharacterRecord};
use mysql::params;

fn source_case<'a>(source: &'a Value, label: &str) -> &'a Value {
    source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["Label"] == label)
        .unwrap()
}

fn raw_source_frame(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}

fn payload(frame: &[u8]) -> Vec<u8> {
    assert!(frame.len() >= 16);
    match frame[15] {
        0 => frame[16..].to_vec(),
        1 => {
            let mut bytes = Vec::new();
            flate2::read::ZlibDecoder::new(&frame[16..])
                .take(2_097_153)
                .read_to_end(&mut bytes)
                .unwrap();
            assert!(bytes.len() <= 2_097_152);
            bytes
        }
        _ => panic!("unexpected fixture frame encoding"),
    }
}

fn select_frame(frames: &[Vec<u8>], class: u8, opcode: u16) -> &Vec<u8> {
    frames
        .iter()
        .rfind(|frame| frame[0] == class && op(frame) == opcode)
        .unwrap_or_else(|| {
            // Only known fixture opcodes are diagnostic metadata; never
            // expose any packet body, identifier or owner-specific value.
            if matches!(
                (class, opcode),
                (1, 1298 | 1294 | 1296 | 352)
                    | (
                        0,
                        14 | 53 | 70 | 127 | 283 | 488 | 1819 | 1821 | 1912 | 1914
                    )
            ) {
                println!("NATIVE_F080_MISSING_FRAME:{class}:{opcode}");
            }
            panic!("expected fixture frame")
        })
}

fn source_frame(case: &Value, class: u8, opcode: u16) -> Vec<u8> {
    case["Frames"]
        .as_array()
        .unwrap()
        .iter()
        .map(raw_source_frame)
        .rfind(|f| f[0] == class && op(f) == opcode)
        .expect("original observed frame")
}

fn source_body(case: &Value) -> Vec<u8> {
    raw_source_frame(&case["Body"])
}

fn guild_state(store: &NativeMysqlStore) -> Value {
    store.world_globals().unwrap()["Guilds"].clone()
}

// Only fixed source schema labels are emitted on a mismatch; no dynamic
// account/guild/character key, source value, or physical snapshot is printed.
fn guild_structure_diagnostic(actual: &Value, expected: &Value) {
    if actual == expected {
        return;
    }
    for field in [
        "Serial",
        "Groups",
        "People",
        "Applications",
        "EnvelopeAccounts",
    ] {
        if actual.get(field) != expected.get(field) {
            println!("F080_JOIN_GUILD_DIFF:top.{field}");
        }
    }
    const GROUP: &[&str] = &[
        "Id",
        "Name",
        "Leader",
        "Created",
        "Notice",
        "Xp",
        "Funds",
        "Crystals",
        "Tier",
        "Promotion",
        "Wins",
        "Introduction",
        "JoinMode",
        "Tags",
        "Extension",
    ];
    const MEMBER: &[&str] = &[
        "Guild",
        "Left",
        "Login",
        "Speech",
        "Week",
        "Points",
        "Month",
        "Monthly",
        "ClaimedMonth",
        "Due",
        "LastClear",
        "SoloGoal",
        "Memo",
        "Bought",
        "ScrollDay",
        "Scrolls",
        "ElixirUntil",
        "ElixirNext",
        "HallDay",
        "Timed",
        "Total",
    ];
    const EXTENSION: &[&str] = &[
        "Revision",
        "Grades",
        "GradeNames",
        "Permissions",
        "Facilities",
        "Circles",
        "NextCircle",
        "Envelopes",
        "NextEnvelope",
        "Benefits",
        "Receipts",
        "Trainer",
    ];
    for (tag, section, fields) in [("group", "Groups", GROUP), ("member", "People", MEMBER)] {
        let (Some(a), Some(b)) = (
            actual.get(section).and_then(Value::as_object),
            expected.get(section).and_then(Value::as_object),
        ) else {
            println!("F080_JOIN_GUILD_DIFF:{tag}.shape");
            continue;
        };
        if a.keys().ne(b.keys()) {
            println!("F080_JOIN_GUILD_DIFF:{tag}.keys");
        }
        for (key, left) in a {
            let Some(right) = b.get(key) else {
                continue;
            };
            for field in fields {
                if left.get(*field) != right.get(*field) {
                    println!("F080_JOIN_GUILD_DIFF:{tag}.{field}");
                }
            }
            if tag == "group" {
                let (left, right) = (&left["Extension"], &right["Extension"]);
                for field in EXTENSION {
                    if left.get(*field) != right.get(*field) {
                        println!("F080_JOIN_GUILD_DIFF:extension.{field}");
                    }
                }
            }
        }
    }
}

// Original C# GuildAction.Create and native guild_create both use real
// Unix seconds. Observe each independent actual command's wall interval,
// compare physical stamps to that interval, then reconcile ONLY Created.
// N147 and N70 source serializers also encode the same persisted stamp.
struct GuildBirth {
    key: String,
    original: u32,
    native: u32,
}

fn wall_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("actual local wall time")
        .as_secs()
}

impl GuildBirth {
    fn observed(case: &Value, native: &Value, before: u64, after: u64) -> Self {
        let original = source_guild(case, "After");
        let groups = original["Groups"].as_object().unwrap();
        assert!(groups.len() == 1);
        let (key, group) = groups.iter().next().unwrap();
        let stamp = u32::try_from(group["Created"].as_u64().unwrap()).unwrap();
        let native_stamp =
            u32::try_from(native["Groups"][key]["Created"].as_u64().unwrap()).unwrap();
        let source_before = case["At"].as_u64().unwrap();
        let source_after = case["EndedAt"].as_u64().unwrap();
        assert!(
            source_before <= u64::from(stamp) && u64::from(stamp) <= source_after,
            "original physical creation real command wall interval"
        );
        assert!(
            before <= u64::from(native_stamp) && u64::from(native_stamp) <= after,
            "native physical creation real command wall interval"
        );
        Self {
            key: key.clone(),
            original: stamp,
            native: native_stamp,
        }
    }
    fn same_book(&self, actual: &Value, expected: &Value) -> bool {
        assert!(actual["Groups"][&self.key]["Created"].as_u64() == Some(u64::from(self.native)));
        assert!(
            expected["Groups"][&self.key]["Created"].as_u64() == Some(u64::from(self.original))
        );
        let mut comparable = actual.clone();
        comparable["Groups"][&self.key]["Created"] = json!(self.original);
        guild_structure_diagnostic(&comparable, expected);
        comparable == *expected
    }
    fn same_packet(&self, opcode: u16, actual: &[u8], expected: &[u8]) -> bool {
        let mut a = payload(actual);
        let b = payload(expected);
        if a.len() != b.len() {
            return false;
        }
        let tail = match opcode {
            // Original Packets.GuildApplications.Invitation: Created, cap, tier, level.
            147 => 16,
            // Original Packets.Guild.GuildInfo: Created, tier, level, xp(u64),
            // reserved, Funds, Crystals, final byte.
            70 => 33,
            _ => return a == b,
        };
        let at = a
            .len()
            .checked_sub(tail)
            .expect("source defined timestamp field");
        assert!(
            u32::from_le_bytes(a[at..at + 4].try_into().unwrap()) == self.native,
            "native packet creation equals real native physical metadata"
        );
        assert!(
            u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) == self.original,
            "original packet creation equals real original physical metadata"
        );
        a[at..at + 4].copy_from_slice(&self.original.to_le_bytes());
        a == b
    }
}

fn source_guild<'a>(case: &'a Value, moment: &str) -> &'a Value {
    &case[moment]["Globals"]["Guilds"]
}

fn fixture_row(store: &NativeMysqlStore, account: &str, role: u16) -> CharacterRecord {
    store
        .account_snapshot(account)
        .unwrap()
        .characters
        .into_iter()
        .find(|row| row.id == role && row.account_id == account)
        .expect("current own physical role")
}

fn cera(row: &CharacterRecord) -> i64 {
    row.state().unwrap()["cera"].as_i64().unwrap_or(0)
}

fn initial_role(source: &Value, owner: &str) -> CharacterRecord {
    source["BeforeAuth"]["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| serde_json::from_value::<CharacterRecord>(v.clone()).unwrap())
        .find(|row| row.account_id == owner)
        .unwrap()
}

fn invite_actual(sender: &mut Client, receiver: &mut Client, source: &Value, birth: &GuildBirth) {
    assert!(has(
        &sender.exchange(151, &source_body(source_case(source, "invite"))),
        151,
        &[1]
    ));
    let incoming = pending_peer(receiver); // drain the real peer publication with an existing barrier
    let expected = raw_source_frame(&source["InvitationNotice"]);
    assert!(
        birth.same_packet(147, select_frame(&incoming, 0, 147), &expected),
        "original current recipient invitation"
    );
}

// Use a one-command barrier request without inserting another ordinary command.
fn pending_peer(peer: &mut Client) -> Vec<Vec<u8>> {
    peer.send(637, &[]);
    peer.until_barrier()
}

#[test]
#[ignore = "actual current-source owner guild join prerequisite; private loopback only"]
fn actual_native_source_guild_join_prerequisite() {
    actual_join(false, false);
}

#[test]
#[ignore = "actual source/native two member paid send, no recipient claim"]
fn actual_native_source_two_member_envelope_send() {
    actual_join(true, false);
}

#[test]
#[ignore = "actual source/native first distinct member claim from genuine paid send"]
fn actual_native_source_first_recipient_claim() {
    actual_join(true, true);
}

fn actual_join(paid_send: bool, recipient_claim: bool) {
    let required = |name: &str| std::env::var(name).expect("isolated test environment required");
    let source: Value =
        serde_json::from_slice(&std::fs::read(required("F080_SOURCE_RECEIPT")).unwrap()).unwrap();
    assert!(source["SourceCommit"] == "fd72e69992bcdf9cf46257469944832420df8a28");
    assert!(source["RustCommit"] == required("RUST_COMMIT"));
    assert!(source["Complete"] == true && source["ActualSourceTcp"] == true);
    assert!(source["ActualInvitation"] == true);
    assert!(source["Scope"] == "original-paid-envelope-one-own-recipient");
    let owner = required("F080_OWNER");
    let recipient = required("F080_RECIPIENT");
    let owner_password = required("F080_PASSWORD");
    let recipient_password = required("F080_RECIPIENT_PASSWORD");
    let owner_mac = required("F080_MAC");
    let recipient_mac = required("F080_RECIPIENT_MAC");
    let database = required("F080_NATIVE_DATABASE");
    let user = required("F080_SQL_USER");
    let password = required("F080_SQL_PASSWORD");
    assert!(temporary(&owner, "f080_", 12) && temporary(&recipient, "f080_", 12));
    assert!(owner != recipient && source["Owner"] == owner && source["Recipient"] == recipient);
    assert!(temporary(&owner_password, "", 48) && temporary(&recipient_password, "", 48));
    assert!(owner_password != recipient_password);
    assert!(temporary(&owner_mac, "", 12) && temporary(&recipient_mac, "", 12));
    assert!(owner_mac != recipient_mac && temporary(&user, "cn100_f080_", 12));
    assert!(temporary(&password, "", 48));
    assert!(
        database
            .strip_prefix("dnf100_f080_join_rust_")
            .is_some_and(|s| s.len() == 23 && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let initial = &source["BeforeAuth"];
    let founder = initial_role(&source, &owner);
    let member = initial_role(&source, &recipient);
    assert!(founder.id != member.id && founder.level == 20 && member.level == 1);
    assert!(founder.job == 0 && member.job == 2 && cera(&founder) == 5000 && cera(&member) == 0);
    for row in [&founder, &member] {
        let state = row.state().unwrap();
        assert!(
            state["inventory"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r[1] != 490003266)
        );
    }
    assert!(
        initial["Globals"]["Guilds"]["Groups"]
            .as_object()
            .is_none_or(|g| g.is_empty())
    );
    assert!(
        initial["Globals"]["Guilds"]["People"]
            .as_object()
            .is_none_or(|g| g.is_empty())
    );
    assert!(
        initial["Accounts"].as_array().unwrap().len() == 2
            && initial["Characters"].as_array().unwrap().len() == 2
    );
    assert!(initial["Documents"].as_array().unwrap().is_empty());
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
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    assert!(
        snapshot(&mut sql)["Accounts"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    for (ordinal, value) in initial["Accounts"].as_array().unwrap().iter().enumerate() {
        let row: AccountRecord = serde_json::from_value(value.clone()).unwrap();
        assert!(row.id == owner || row.id == recipient);
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:json)", params!{"id"=>row.id,"ordinal"=>ordinal,"json"=>value.to_string()}).unwrap();
    }
    for (ordinal, value) in initial["Characters"].as_array().unwrap().iter().enumerate() {
        let row: CharacterRecord = serde_json::from_value(value.clone()).unwrap();
        assert!(row.id == founder.id || row.id == member.id);
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",
            params!{"id"=>row.id,"owner"=>row.account_id,"slot"=>row.slot,"name"=>row.name,"ordinal"=>ordinal,"json"=>value.to_string()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",
        params!{"rev"=>initial["Revision"].as_i64().unwrap(),"globals"=>initial["Globals"].to_string()}).unwrap();

    let clock = Arc::new(SystemHostClock);
    let pending = Arc::new(PendingLogins::default());
    let auth_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let auth_address = auth_listener.local_addr().unwrap();
    let auth_host = AuthHttpServer::start_with_clock(
        auth_listener,
        Arc::new(AuthService::new(store.clone(), pending.clone())),
        clock.clone(),
    )
    .unwrap();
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
        clock,
    )
    .unwrap();

    println!("NATIVE_F080_JOIN_STAGE:founder");
    let mut sender = authenticated(auth_address, address, &owner, &owner_password, &owner_mac);
    select(&mut sender, &game, founder.id);
    let before = snapshot(&mut sql);
    sender.exchange(17, &source_body(source_case(&source, "create-quote")));
    assert!(snapshot(&mut sql) == before, "founder quote no mutation");
    std::thread::sleep(Duration::from_secs(2));
    let native_before = wall_seconds();
    sender.exchange(17, &source_body(source_case(&source, "create")));
    let after = snapshot(&mut sql);
    let native_after = wall_seconds();
    assert!(after["Revision"].as_i64().unwrap() == before["Revision"].as_i64().unwrap() + 1);
    let birth = GuildBirth::observed(
        source_case(&source, "create"),
        &guild_state(&store),
        native_before,
        native_after,
    );
    assert!(
        birth.same_book(
            &guild_state(&store),
            source_guild(source_case(&source, "create"), "After")
        ),
        "actual native founder source state"
    );
    assert!(
        fixture_row(&store, &recipient, member.id) == member,
        "recipient unchanged by founder"
    );
    pending_peer(&mut sender);
    retire(sender, &game, founder.id, 0);

    println!("NATIVE_F080_JOIN_STAGE:current-owners");
    let mut sender = authenticated(auth_address, address, &owner, &owner_password, &owner_mac);
    select(&mut sender, &game, founder.id);
    let mut receiver = authenticated(
        auth_address,
        address,
        &recipient,
        &recipient_password,
        &recipient_mac,
    );
    select(&mut receiver, &game, member.id);
    assert!(
        birth.same_book(
            &guild_state(&store),
            source_guild(source_case(&source, "invite"), "Before")
        ),
        "actual current own founder with unguilded newborn"
    );
    assert!(cera(&fixture_row(&store, &recipient, member.id)) == 0);
    let before_invite = snapshot(&mut sql);
    if recipient_claim {
        let original = source_case(&source, "unguilded-reject");
        let actual = receiver.exchange(1298, &source_body(original));
        assert!(
            payload(select_frame(&actual, 1, 1298)) == payload(&source_frame(original, 1, 1298))
        );
        assert!(snapshot(&mut sql) == before_invite);
    }
    invite_actual(&mut sender, &mut receiver, &source, &birth);
    assert!(
        snapshot(&mut sql) == before_invite,
        "invitation no mutation"
    );

    println!("NATIVE_F080_JOIN_STAGE:rollback");
    sql.query_drop("CREATE TRIGGER f080_join_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated join rollback'").unwrap();
    let rejected = receiver.exchange(152, &[1]);
    sql.query_drop("DROP TRIGGER f080_join_fault").unwrap();
    assert!(
        has(&rejected, 152, &[0, 103, 0]),
        "actual original fault denial"
    );
    assert!(
        snapshot(&mut sql) == before_invite,
        "join SQL rollback no member or wallet write"
    );
    let failed_result = pending_peer(&mut sender);
    let expected_result = payload(&raw_source_frame(&source["InvitationResult"]));
    assert!(
        payload(select_frame(&failed_result, 0, 148)) != expected_result,
        "failure not published as successful invitation"
    );

    println!("NATIVE_F080_JOIN_STAGE:accepted");
    invite_actual(&mut sender, &mut receiver, &source, &birth);
    assert!(snapshot(&mut sql) == before_invite);
    let frames = receiver.exchange(152, &[1]);
    let expected = source_case(&source, "join");
    for (class, opcode) in [(1, 152), (0, 58), (0, 70)] {
        assert!(
            birth.same_packet(
                opcode,
                select_frame(&frames, class, opcode),
                &source_frame(expected, class, opcode)
            ),
            "actual source join response"
        );
    }
    let sender_frames = pending_peer(&mut sender);
    assert!(payload(select_frame(&sender_frames, 0, 148)) == expected_result);
    let saved = snapshot(&mut sql);
    assert!(
        saved["Revision"].as_i64().unwrap() - before_invite["Revision"].as_i64().unwrap()
            == expected["After"]["Revision"].as_i64().unwrap()
                - expected["Before"]["Revision"].as_i64().unwrap()
    );
    assert!(
        birth.same_book(&guild_state(&store), source_guild(expected, "After")),
        "exact actual source guild member and permission state"
    );
    assert!(cera(&fixture_row(&store, &recipient, member.id)) == 0);
    let expected_global = source_guild(expected, "After");
    assert!(
        expected_global["Groups"]["1"]["Extension"]["Envelopes"]
            .as_array()
            .is_none_or(|v| v.is_empty())
    );
    assert!(
        has(&receiver.exchange(152, &[1]), 152, &[0, 103, 0]),
        "consumed invitation rejects"
    );
    assert!(
        has(
            &sender.exchange(151, &source_body(source_case(&source, "invite"))),
            151,
            &[0, 39, 0]
        ),
        "already member invite rejected"
    );
    assert!(
        snapshot(&mut sql) == saved,
        "repeat invitation and accept no mutation"
    );

    println!("NATIVE_F080_JOIN_STAGE:reselect");
    pending_peer(&mut receiver);
    retire(receiver, &game, member.id, 0);
    let mut receiver = authenticated(
        auth_address,
        address,
        &recipient,
        &recipient_password,
        &recipient_mac,
    );
    select(&mut receiver, &game, member.id);
    assert!(
        birth.same_book(&guild_state(&store), source_guild(expected, "After")),
        "same native role reselect retains original guild"
    );
    assert!(cera(&fixture_row(&store, &recipient, member.id)) == 0);
    if paid_send {
        // Reauth the same owner after the actual invitation and member
        // reselect. This is not a preloaded membership or paid receipt.
        println!("NATIVE_F080_SEND_STAGE:current-owner");
        pending_peer(&mut sender);
        retire(sender, &game, founder.id, 0);
        sender = authenticated(auth_address, address, &owner, &owner_password, &owner_mac);
        select(&mut sender, &game, founder.id);
        let pair = F080Pair {
            store: &store,
            source: &source,
            birth: &birth,
            owner: &owner,
            recipient: &recipient,
            founder: &founder,
            member: &member,
        };
        two_member_send(&mut sql, &mut sender, &mut receiver, &pair);
        println!("NATIVE_F080_SEND_STAGE:fresh-reselect");
        let committed = snapshot(&mut sql);
        pending_peer(&mut receiver);
        retire(receiver, &game, member.id, 0);
        pending_peer(&mut sender);
        retire(sender, &game, founder.id, 0);
        sender = authenticated(auth_address, address, &owner, &owner_password, &owner_mac);
        select(&mut sender, &game, founder.id);
        receiver = authenticated(
            auth_address,
            address,
            &recipient,
            &recipient_password,
            &recipient_mac,
        );
        select(&mut receiver, &game, member.id);
        assert!(
            snapshot(&mut sql) == committed,
            "fresh same-day owner reselect no extra state"
        );
        let repeat = sender.exchange(1297, &source_body(source_case(&source, "send")));
        assert!(has(&repeat, 1297, &[0, 34, 0, 0, 0, 0, 0]));
        assert!(
            snapshot(&mut sql) == committed
                && cera(&fixture_row(&store, &recipient, member.id)) == 0
        );
        if recipient_claim {
            let amount = first_recipient_claim(&mut sql, &mut sender, &mut receiver, &pair);
            println!("NATIVE_F080_CLAIM_STAGE:fresh-reselect");
            let claimed = snapshot(&mut sql);
            pending_peer(&mut receiver);
            retire(receiver, &game, member.id, 0);
            receiver = authenticated(
                auth_address,
                address,
                &recipient,
                &recipient_password,
                &recipient_mac,
            );
            select(&mut receiver, &game, member.id);
            assert!(
                snapshot(&mut sql) == claimed
                    && cera(&fixture_row(&store, &recipient, member.id)) == amount
            );
            let case = source_case(&source, "fresh-repeat");
            let repeat = receiver.exchange(1298, &source_body(case));
            verify_refusal(&repeat, case);
            assert!(snapshot(&mut sql) == claimed);
            verify_claim_readback(&mut receiver, &source, &store, &birth, &recipient, amount);
            assert!(snapshot(&mut sql) == claimed);
        }
    }
    pending_peer(&mut receiver);
    retire(receiver, &game, member.id, 0);
    pending_peer(&mut sender);
    retire(sender, &game, founder.id, 0);
    game.stop();
    auth_host.stop();
    if recipient_claim {
        println!(
            "NATIVE_F080_CLAIM_PASS actual_join=1 paid=5000 held-debit=1 claim=1 rng-observed=1 rollback=3 repeat=1 reselect=1 no_other_credit=true"
        );
    } else if paid_send {
        println!(
            "NATIVE_F080_SEND_PASS actual_join=1 paid=5000 held-debit=1 shares=5 total=4000 rollback=2 repeat=1 no_recipient_claim=true"
        );
    } else {
        println!(
            "NATIVE_F080_JOIN_PASS actual_auth=2 native_founder=1 original_invite=1 original_join=1 rollback=1 repeat=1 reselect=1 no_envelope_or_claim=true"
        );
    }
}

fn same_sender_delta(before: &Value, after: &Value, owner: &str, paid: bool) {
    for key in ["Accounts", "Documents"] {
        assert!(before[key] == after[key], "unrelated table changed");
    }
    let mut b: Value = serde_json::from_str(before["Globals"].as_str().unwrap()).unwrap();
    let a: Value = serde_json::from_str(after["Globals"].as_str().unwrap()).unwrap();
    if paid {
        assert!(b["AccountCera"][owner] == 5000);
        b["AccountCera"][owner] = json!(0);
    } else {
        b["Guilds"] = a["Guilds"].clone();
    }
    assert!(b == a, "unrelated world changed");
    let parse = |v: &Value| serde_json::from_str::<CharacterRecord>(v.as_str().unwrap()).unwrap();
    let old = before["Characters"].as_array().unwrap();
    let new = after["Characters"].as_array().unwrap();
    assert!(old.len() == 2 && new.len() == 2);
    for (b, a) in old.iter().zip(new) {
        let mut br = parse(b);
        let ar = parse(a);
        if br.account_id != owner {
            assert!(br == ar, "recipient physical unchanged");
            continue;
        }
        let mut bs = br.state().unwrap();
        let mut as_ = ar.state().unwrap();
        br.state_json = ar.state_json.clone();
        assert!(br == ar, "payer identity unchanged");
        let bag = |state: &mut Value| state.as_object_mut().unwrap().remove("inventory").unwrap();
        let ob = bag(&mut bs);
        let ab = bag(&mut as_);
        let others = |v: &Value| {
            v.as_array()
                .unwrap()
                .iter()
                .filter(|r| r[1] != 490003266)
                .cloned()
                .collect::<Vec<_>>()
        };
        assert!(others(&ob) == others(&ab), "other bag assets unchanged");
        let own = |v: &Value| {
            v.as_array()
                .unwrap()
                .iter()
                .filter(|r| r[1] == 490003266)
                .cloned()
                .collect::<Vec<_>>()
        };
        let (empty, held) = if paid {
            (own(&ob), own(&ab))
        } else {
            (own(&ab), own(&ob))
        };
        assert!(
            empty.is_empty() && held.len() == 1 && held[0][2] == 1,
            "one actual held item"
        );
        if paid {
            assert!(bs["cera"] == 5000 && as_["cera"] == 0);
            bs["cera"] = json!(0);
        }
        assert!(bs == as_, "unrelated role assets unchanged");
    }
}

#[derive(Clone, Copy)]
struct F080Pair<'a> {
    store: &'a NativeMysqlStore,
    source: &'a Value,
    birth: &'a GuildBirth,
    owner: &'a str,
    recipient: &'a str,
    founder: &'a CharacterRecord,
    member: &'a CharacterRecord,
}

fn two_member_send(
    sql: &mut Conn,
    sender: &mut Client,
    receiver: &mut Client,
    pair: &F080Pair<'_>,
) {
    let F080Pair {
        store,
        source,
        birth,
        owner,
        recipient,
        founder,
        member,
    } = *pair;
    let buy = source_case(source, "buy");
    let give = source_case(source, "send");
    let before = snapshot(sql);
    assert!(birth.same_book(&guild_state(store), source_guild(buy, "Before")));
    assert!(cera(&fixture_row(store, owner, founder.id)) == 5000);
    assert!(cera(&fixture_row(store, recipient, member.id)) == 0);
    pending_peer(receiver);
    println!("NATIVE_F080_SEND_STAGE:preheld-reject");
    let no_held = sender.exchange(1297, &source_body(give));
    assert!(has(&no_held, 1297, &[0, 34, 0, 0, 0, 0, 0]));
    assert!(snapshot(sql) == before);
    println!("NATIVE_F080_SEND_STAGE:buy-rollback");
    sql.query_drop("CREATE TRIGGER f080_send_fault AFTER UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated payer rollback'").unwrap();
    let failed = sender.exchange(64, &source_body(buy));
    sql.query_drop("DROP TRIGGER f080_send_fault").unwrap();
    assert!(payload(select_frame(&failed, 1, 64))[0] == 0);
    assert!(snapshot(sql) == before);
    println!("NATIVE_F080_SEND_STAGE:paid");
    let frames = sender.exchange(64, &source_body(buy));
    let paid = snapshot(sql);
    assert!(paid["Revision"].as_i64().unwrap() == before["Revision"].as_i64().unwrap() + 1);
    same_sender_delta(&before, &paid, owner, true);
    for (class, op) in [(1, 64), (0, 916), (0, 53)] {
        assert!(
            payload(select_frame(&frames, class, op)) == payload(&source_frame(buy, class, op))
        );
    }
    assert!(birth.same_book(&guild_state(store), source_guild(buy, "After")));
    let repeat = sender.exchange(64, &source_body(buy));
    assert!(payload(select_frame(&repeat, 1, 64))[0] == 0);
    assert!(snapshot(sql) == paid);
    println!("NATIVE_F080_SEND_STAGE:give-rollback");
    sql.query_drop("CREATE TRIGGER f080_send_fault AFTER UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated payer rollback'").unwrap();
    let failed = sender.exchange(1297, &source_body(give));
    sql.query_drop("DROP TRIGGER f080_send_fault").unwrap();
    assert!(has(&failed, 1297, &[0, 34, 0, 0, 0, 0, 0]));
    assert!(snapshot(sql) == paid);
    println!("NATIVE_F080_SEND_STAGE:give");
    let started = wall_seconds();
    let actual = sender.exchange(1297, &source_body(give));
    let ended = wall_seconds();
    let sent = snapshot(sql);
    assert!(sent["Revision"].as_i64().unwrap() == paid["Revision"].as_i64().unwrap() + 1);
    same_sender_delta(&paid, &sent, owner, false);
    let mut book = guild_state(store);
    let mut original = source_guild(give, "After").clone();
    let ext = &mut book["Groups"][&birth.key]["Extension"];
    let src_ext = &mut original["Groups"][&birth.key]["Extension"];
    let e = &mut ext["Envelopes"][0];
    let src_e = &src_ext["Envelopes"][0];
    let ends = e["Ends"].as_u64().unwrap();
    let source_ends = src_e["Ends"].as_u64().unwrap();
    assert!((started + 86400..=ended + 86400).contains(&ends));
    assert!(
        (give["At"].as_u64().unwrap() + 86400..=give["EndedAt"].as_u64().unwrap() + 86400)
            .contains(&source_ends)
    );
    assert!(e["Id"] == 1 && e["Total"] == 4000 && e["Shares"] == 5 && e["Takes"] == json!([]));
    e["Ends"] = json!(source_ends);
    // Both independently generated receipt keys are volatile; the exact
    // single operation input, result, and message must still match.
    for ext in [ext, src_ext] {
        let receipts = ext["Receipts"].as_object().unwrap();
        assert!(receipts.len() == 1);
        ext["Receipts"] = json!(receipts.values().cloned().collect::<Vec<_>>());
    }
    assert!(birth.same_book(&book, &original));
    for (class, op) in [
        (1, 1297),
        (0, 14),
        (0, 127),
        (0, 70),
        (0, 283),
        (0, 1819),
        (0, 1821),
        (0, 1912),
        (0, 1914),
        (1, 352),
    ] {
        assert!(
            birth.same_packet(
                op,
                select_frame(&actual, class, op),
                &source_frame(give, class, op)
            ),
            "exact source sender frame"
        );
    }
    // Current recipient may get the original normal guild view refresh;
    // never receives asset wallet or claim feedback for someone else's send.
    let peer = pending_peer(receiver);
    assert!(
        peer.iter()
            .all(|f| !(f[0] == 0 && matches!(op(f), 53 | 14) || f[0] == 1 && op(f) == 1298))
    );
    assert!(cera(&fixture_row(store, recipient, member.id)) == 0);
    let repeat = sender.exchange(1297, &source_body(give));
    assert!(has(&repeat, 1297, &[0, 34, 0, 0, 0, 0, 0]));
    assert!(snapshot(sql) == sent);
}

fn verify_refusal(actual: &[Vec<u8>], original: &Value) {
    for (class, op) in [(1, 1298), (0, 488)] {
        assert!(
            payload(select_frame(actual, class, op)) == payload(&source_frame(original, class, op))
        );
    }
}
fn guild_normalized_receipts(ext: &mut Value) {
    let mut vals = serde_json::Map::new();
    for r in ext["Receipts"].as_object().unwrap().values() {
        let key = r["Input"].as_str().unwrap().to_owned();
        assert!(vals.insert(key, r.clone()).is_none());
    }
    ext["Receipts"] = Value::Object(vals);
}
struct ClaimObserved {
    amount: i64,
    start: u64,
    end: u64,
}
fn verify_claim_source_book(
    actual: &Value,
    original: &Value,
    old: &Value,
    pair: &F080Pair<'_>,
    observed: ClaimObserved,
    original_case: &Value,
) {
    let F080Pair {
        birth,
        recipient: owner,
        ..
    } = *pair;
    let ClaimObserved { amount, start, end } = observed;
    let mut a = actual.clone();
    let mut b = original.clone();
    let ae = &mut a["Groups"][&birth.key]["Extension"];
    let be = &mut b["Groups"][&birth.key]["Extension"];
    let old_e = &old["Groups"][&birth.key]["Extension"];
    assert!(ae["Envelopes"][0]["Ends"] == old_e["Envelopes"][0]["Ends"]);
    let old_receipts = old_e["Receipts"].as_object().unwrap();
    let receipts = ae["Receipts"].as_object().unwrap();
    assert!(old_receipts.len() == 1 && receipts.len() == 2);
    assert!(old_receipts.iter().all(|(k, v)| receipts.get(k) == Some(v)));
    let added = receipts
        .iter()
        .find(|(k, _)| !old_receipts.contains_key(*k))
        .unwrap()
        .1;
    assert!(added["Value"] == amount && added["Message"] == "红包奖励已保存到账号点券。");
    let source_input = added["Input"].as_str().unwrap().to_owned();
    let t = &mut ae["Envelopes"][0]["Takes"];
    let st = &be["Envelopes"][0]["Takes"];
    assert!(t.as_array().unwrap().len() == 1 && st.as_array().unwrap().len() == 1);
    let at = t[0]["At"].as_u64().unwrap();
    let source_at = st[0]["At"].as_u64().unwrap();
    let source_amount = st[0]["Amount"].as_i64().unwrap();
    assert!((start..=end).contains(&at));
    assert!(
        (original_case["At"].as_u64().unwrap()..=original_case["EndedAt"].as_u64().unwrap())
            .contains(&source_at)
    );
    assert!((1..1600).contains(&amount) && (1..1600).contains(&source_amount));
    assert!(t[0]["Amount"] == amount && t[0]["Account"] == owner);
    t[0]["At"] = json!(source_at);
    t[0]["Amount"] = json!(source_amount);
    // Ends independently validated during actual paid send; conserve exact
    // own value and normalize only the known cross-run clock offset.
    ae["Envelopes"][0]["Ends"] = be["Envelopes"][0]["Ends"].clone();
    guild_normalized_receipts(ae);
    guild_normalized_receipts(be);
    ae["Receipts"][&source_input]["Value"] = json!(source_amount);
    assert!(birth.same_book(&a, &b), "exact only source claim mutations");
}

fn first_recipient_claim(
    sql: &mut Conn,
    sender: &mut Client,
    receiver: &mut Client,
    pair: &F080Pair<'_>,
) -> i64 {
    let F080Pair {
        store,
        source,
        birth,
        owner,
        recipient,
        founder,
        member,
    } = *pair;
    let before = snapshot(sql);
    let old_book = guild_state(store);
    let case = source_case(source, "claim");
    assert!(cera(&fixture_row(store, recipient, member.id)) == 0);
    assert!(cera(&fixture_row(store, owner, founder.id)) == 0);
    pending_peer(sender);
    println!("NATIVE_F080_CLAIM_STAGE:invalid");
    let wrong = source_case(source, "invalid-envelope");
    verify_refusal(&receiver.exchange(1298, &source_body(wrong)), wrong);
    assert!(snapshot(sql) == before);
    // Scope deliberately excludes the payer's own claim; no source-wide
    // statement is made about otherwise valid sender participation.
    let denied = sender.exchange(1298, &source_body(case));
    assert!(has(&denied, 1298, &[0, 34, 0, 0, 0, 0, 0]));
    assert!(snapshot(sql) == before);
    println!("NATIVE_F080_CLAIM_STAGE:rollback");
    let fault = source_case(source, "claim-rollback");
    sql.query_drop("CREATE TRIGGER f080_claim_fault AFTER UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated recipient rollback'").unwrap();
    let rejected = receiver.exchange(1298, &source_body(fault));
    sql.query_drop("DROP TRIGGER f080_claim_fault").unwrap();
    verify_refusal(&rejected, fault);
    assert!(snapshot(sql) == before);
    println!("NATIVE_F080_CLAIM_STAGE:actual");
    let start = wall_seconds();
    let frames = receiver.exchange(1298, &source_body(case));
    let end = wall_seconds();
    let after = snapshot(sql);
    assert!(after["Revision"].as_i64().unwrap() == before["Revision"].as_i64().unwrap() + 1);
    let amount = cera(&fixture_row(store, recipient, member.id));
    assert!((1..1600).contains(&amount));
    assert!(cera(&fixture_row(store, owner, founder.id)) == 0);
    for field in ["Accounts", "Documents"] {
        assert!(before[field] == after[field]);
    }
    let mut bw: Value = serde_json::from_str(before["Globals"].as_str().unwrap()).unwrap();
    let aw: Value = serde_json::from_str(after["Globals"].as_str().unwrap()).unwrap();
    assert!(bw["AccountCera"][recipient] == 0 && aw["AccountCera"][recipient] == amount);
    bw["AccountCera"][recipient] = json!(amount);
    bw["Guilds"] = aw["Guilds"].clone();
    assert!(bw == aw, "only current recipient wallet and guild changed");
    let before_rows = before["Characters"].as_array().unwrap();
    let after_rows = after["Characters"].as_array().unwrap();
    assert!(before_rows.len() == 2 && after_rows.len() == 2);
    for (b, a) in before_rows.iter().zip(after_rows) {
        let old: CharacterRecord = serde_json::from_str(b.as_str().unwrap()).unwrap();
        let mut next: CharacterRecord = serde_json::from_str(a.as_str().unwrap()).unwrap();
        if old.account_id == recipient {
            assert!(old.id == member.id);
            let mut st = next.state().unwrap();
            st["cera"] = json!(0);
            assert!(st == old.state().unwrap());
            next.state_json = old.state_json.clone();
        }
        assert!(old == next, "unchanged nonrecipient/identity/assets");
    }
    let saved_book = guild_state(store);
    verify_claim_source_book(
        &saved_book,
        source_guild(case, "After"),
        &old_book,
        pair,
        ClaimObserved { amount, start, end },
        case,
    );
    println!("NATIVE_F080_CLAIM_STAGE:durable");
    let mut actual_ack = payload(select_frame(&frames, 1, 1298));
    let original_ack = payload(&source_frame(case, 1, 1298));
    let src_amt =
        source_guild(case, "After")["Groups"][&birth.key]["Extension"]["Envelopes"][0]["Takes"][0]
            ["Amount"]
            .as_i64()
            .unwrap();
    assert!(actual_ack.len() == 13 && original_ack.len() == 13);
    assert!(u32::from_le_bytes(actual_ack[9..13].try_into().unwrap()) == amount as u32);
    assert!(u32::from_le_bytes(original_ack[9..13].try_into().unwrap()) == src_amt as u32);
    actual_ack[9..13].copy_from_slice(&(src_amt as u32).to_le_bytes());
    assert!(actual_ack == original_ack);
    println!("NATIVE_F080_CLAIM_STAGE:ack");
    for (class, op) in [
        (0, 127),
        (0, 70),
        (0, 283),
        (0, 1819),
        (0, 1821),
        (0, 1912),
        (0, 1914),
    ] {
        assert!(birth.same_packet(
            op,
            select_frame(&frames, class, op),
            &source_frame(case, class, op)
        ));
    }
    // The actual original recipient is default grade4, which has no
    // Approve bit. The founder has it. Do not expose the application-list
    // packet to this recipient; assert original and native both omit it.
    assert!(!frames.iter().any(|f| f[0] == 1 && op(f) == 352));
    assert!(
        !case["Frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(raw_source_frame)
            .any(|f| f[0] == 1 && op(&f) == 352)
    );
    println!("NATIVE_F080_CLAIM_STAGE:recipient-packets");
    // Source C1298 has no inventory/gold/wallet delta notification.
    assert!(
        frames
            .iter()
            .all(|f| !(f[0] == 0 && matches!(op(f), 14 | 53)))
    );
    let peer = pending_peer(sender);
    assert!(
        peer.iter().filter(|f| f[0] == 1 && op(f) == 352).count() == 1,
        "actual current founder still gets own approval-list view"
    );
    assert!(
        peer.iter()
            .all(|f| !(f[0] == 0 && matches!(op(f), 14 | 53) || f[0] == 1 && op(f) == 1298))
    );
    let repeat = source_case(source, "repeat-claim");
    verify_refusal(&receiver.exchange(1298, &source_body(repeat)), repeat);
    assert!(snapshot(sql) == after);
    amount
}
fn verify_claim_readback(
    receiver: &mut Client,
    source: &Value,
    store: &NativeMysqlStore,
    birth: &GuildBirth,
    owner: &str,
    amount: i64,
) {
    println!("NATIVE_F080_CLAIM_STAGE:readback");
    let saved = guild_state(store);
    let envelope = &saved["Groups"][&birth.key]["Extension"]["Envelopes"][0];
    assert!(
        saved["EnvelopeAccounts"][owner]["Taken"] == 1 && envelope["Takes"][0]["Amount"] == amount
    );
    let list = source_case(source, "fresh-list");
    let frames = receiver.exchange(1294, &source_body(list));
    let mut a = payload(select_frame(&frames, 1, 1294));
    let b = payload(&source_frame(list, 1, 1294));
    assert!(a.len() == 59 && b.len() == 59);
    assert!(u32::from_le_bytes(a[7..11].try_into().unwrap()) == 1);
    let ae = envelope["Ends"].as_u64().unwrap() as u32;
    let be = source_guild(list, "After")["Groups"][&birth.key]["Extension"]["Envelopes"][0]["Ends"]
        .as_u64()
        .unwrap() as u32;
    assert!(
        u32::from_le_bytes(a[55..59].try_into().unwrap()) == ae
            && u32::from_le_bytes(b[55..59].try_into().unwrap()) == be
    );
    a[55..59].copy_from_slice(&be.to_le_bytes());
    assert!(a == b);
    let hist = source_case(source, "fresh-history");
    let frames = receiver.exchange(1296, &source_body(hist));
    let mut a = payload(select_frame(&frames, 1, 1296));
    let b = payload(&source_frame(hist, 1, 1296));
    assert!(a.len() == 41 && b.len() == 41);
    let src=source_guild(hist,"After")["Groups"][&birth.key]["Extension"]["Envelopes"][0]["Takes"][0]["Amount"].as_u64().unwrap() as u32;
    assert!(
        u32::from_le_bytes(a[36..40].try_into().unwrap()) == amount as u32
            && u32::from_le_bytes(b[36..40].try_into().unwrap()) == src
    );
    a[36..40].copy_from_slice(&src.to_le_bytes());
    assert!(a == b);
}
