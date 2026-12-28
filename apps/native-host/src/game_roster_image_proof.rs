//! Normal authenticated loopback roster choice, no grant or external service.
use super::game_weekly_roster_proof::{barrier, join, request};
use super::*;
use crate::{auth::AuthService, store::NativeMysqlConfig};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};
struct Clock(AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}
fn exchange(stream: &mut TcpStream, seq: &mut u16, op: u16, body: &[u8]) -> Vec<Vec<u8>> {
    request(stream, seq, op, body);
    barrier(stream, seq)
}
fn images(frames: &[Vec<u8>]) -> Vec<&[u8]> {
    frames
        .iter()
        .filter(|f| f[0] == 0 && f[1..3] == 1767u16.to_le_bytes())
        .map(|f| &f[16..])
        .collect()
}
fn image_choice(stream: &mut TcpStream, seq: &mut u16, group: u8, number: u16) -> Vec<u8> {
    let mut body = vec![group];
    body.extend(number.to_le_bytes());
    let frames = exchange(stream, seq, 1724, &body);
    let got = images(&frames);
    assert_eq!(got.len(), 1);
    got[0].to_vec()
}
#[test]
#[ignore = "synthetic own-account roster display, actual native loopback and isolated MySQL only"]
fn native_roster_image_tcp_and_cache() {
    let db = std::env::var("RUST_ROSTER_IMAGES_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_roster_images_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &db,
            "cn100_audit",
            password.clone(),
        )
        .unwrap()
    };
    let store = Arc::new(NativeMysqlStore::initialize_empty(config()).unwrap());
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let owner = "weekly_roster_owner";
    let now = 1_798_300_800_000u64;
    let now_seconds = (now / 1000) as i64;
    for (account, secret) in [
        (owner, "economy-test-only"),
        ("fixture-other", "other-test-only"),
    ] {
        assert_eq!(
            auth.register(
                &serde_json::to_vec(&json!({"account":account,"password":secret})).unwrap(),
                now_seconds
            )
            .unwrap()
            .status,
            200
        );
    }
    let name = NativeEncodedRoleName::from_decoded(
        VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap(),
        "ImageA",
    )
    .unwrap();
    store
        .create_character(owner, &name, 0, 0, 50, now_seconds)
        .unwrap()
        .unwrap();
    let mut doc = crate::mailbox::default_document();
    let catalog = crate::journey::NativeJourneyCatalog::pinned().unwrap();
    doc["Festivals"][owner] = catalog.festival(&doc, owner).unwrap();
    doc["Festivals"][owner]["DestinyImageUntil"] = json!(now_seconds + 60);
    doc["Festivals"]["fixture-other"] = catalog.festival(&doc, "fixture-other").unwrap();
    doc["Festivals"]["fixture-other"]["HasForestImage"] = json!(true);
    doc["Festivals"]["fixture-other"]["RosterImageGroup"] = json!(1);
    doc["Festivals"]["fixture-other"]["RosterImageNumber"] = json!(8);
    let foreign = doc["Festivals"]["fixture-other"].clone();
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(db.clone()))
            .user(Some("cn100_audit"))
            .pass(Some(password.clone())),
    )
    .unwrap();
    sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES('auction-mailbox',1,:doc)",params!{"doc"=>doc.to_string()}).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(now)));
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending.clone(),
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
    )
    .unwrap();
    let (mut stream, mut seq) = join(addr, store.clone(), pending.clone(), "aabbccddee91", now);
    let world = store.world_revision().unwrap();
    let initial = store.load_journey_document().unwrap();
    assert!(images(&exchange(&mut stream, &mut seq, 1724, &[0, 1])).is_empty());
    let denied = image_choice(&mut stream, &mut seq, 1, 8);
    assert_eq!(
        denied,
        crate::roster_image::view(initial.document.as_ref(), owner, now_seconds).unwrap()
    );
    assert_eq!(store.load_journey_document().unwrap(), initial);
    let chosen = image_choice(&mut stream, &mut seq, 1, 5);
    assert_eq!(&chosen[..4], &[1, 5, 0, 1]);
    let saved = store.load_journey_document().unwrap();
    assert_eq!(saved.revision, initial.revision + 1);
    assert_eq!(
        saved.document.as_ref().unwrap()["Festivals"][owner]["RosterImageNumber"],
        5
    );
    assert_eq!(
        saved.document.as_ref().unwrap()["Festivals"]["fixture-other"],
        foreign
    );
    assert_eq!(
        store.world_revision().unwrap(),
        world,
        "preference never writes character/world"
    );
    assert_eq!(image_choice(&mut stream, &mut seq, 1, 5), chosen);
    assert_eq!(store.load_journey_document().unwrap(), saved);
    sql.query_drop("CREATE TRIGGER roster_image_write_failure BEFORE UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='local image preference rollback'").unwrap();
    assert_eq!(image_choice(&mut stream, &mut seq, 0, 3), chosen);
    assert_eq!(store.load_journey_document().unwrap(), saved);
    sql.query_drop("DROP TRIGGER roster_image_write_failure")
        .unwrap();
    let basic = image_choice(&mut stream, &mut seq, 0, 3);
    assert_eq!(&basic[..4], &[0, 3, 0, 1]);
    let selected = exchange(&mut stream, &mut seq, 4, &[0, 0]);
    assert!(
        selected.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1),
        "supported image fields cannot block selection"
    );
    let still = store.load_journey_document().unwrap();
    assert!(images(&exchange(&mut stream, &mut seq, 1724, &[0, 2, 0])).is_empty());
    assert_eq!(store.load_journey_document().unwrap(), still);
    let roster = exchange(&mut stream, &mut seq, 7, &[]);
    assert_eq!(images(&roster), vec![basic.as_slice()]);
    clock.0.store(now + 60_000, Ordering::SeqCst);
    let expired = image_choice(&mut stream, &mut seq, 1, 5);
    assert_eq!(expired, vec![0, 3, 0, 0]);
    let chosen = image_choice(&mut stream, &mut seq, 0, 4);
    assert_eq!(chosen, vec![0, 4, 0, 0]);
    let before_stale = store.load_journey_document().unwrap();
    let mut external = before_stale.document.clone().unwrap();
    external["Festivals"][owner]["RosterImageNumber"] = json!(0);
    sql.exec_drop("UPDATE cn100_documents SET revision=revision+1,payload=:doc WHERE document_key='auction-mailbox'",params!{"doc"=>external.to_string()}).unwrap();
    let external = store.load_journey_document().unwrap();
    assert_eq!(
        image_choice(&mut stream, &mut seq, 0, 2),
        chosen,
        "stale save keeps old cache display"
    );
    assert_eq!(
        store.load_journey_document().unwrap(),
        external,
        "stale cache must not overwrite durable newer version"
    );
    drop(stream);
    game.stop();
    let reopened = Arc::new(NativeMysqlStore::open(config()).unwrap());
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
        reopened.clone(),
        pending.clone(),
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock,
    )
    .unwrap();
    let (mut stream, mut seq) = join(
        addr,
        reopened.clone(),
        pending,
        "aabbccddee92",
        now + 60_000,
    );
    let roster = exchange(&mut stream, &mut seq, 8, &[]);
    assert_eq!(images(&roster), vec![&[0, 0, 0, 0][..]]);
    assert_eq!(reopened.load_journey_document().unwrap(), external);
    drop(stream);
    game.stop();
    println!(
        "NATIVE_ROSTER_IMAGE_TCP_PASS owner=true existing-entitlement=true expiry=true duplicate=true write-failure=true cache-cas=true selected-guard=true reopen=true"
    );
}
