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
        .expect("expected fixture frame")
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
    pending_peer(&mut receiver);
    retire(receiver, &game, member.id, 0);
    pending_peer(&mut sender);
    retire(sender, &game, founder.id, 0);
    game.stop();
    auth_host.stop();
    println!(
        "NATIVE_F080_JOIN_PASS actual_auth=2 native_founder=1 original_invite=1 original_join=1 rollback=1 repeat=1 reselect=1 no_envelope_or_claim=true"
    );
}
