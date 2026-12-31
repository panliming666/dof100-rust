//! A077 natural first earned 312/389 daily reward; existing A075 prior independently repeated.
//! Original #820 is actual after #692/#819; no source state import, seeded history,
//! attachment redemption, runtime registration or claim of distinct 2636 notebook coverage.
use dof100_domain::native_encoded_name::{
    NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_native_host::{
    activity_control::ActivityControl,
    auth::{AuthService, PendingLogins},
    auth_http::{HostClock, SystemHostClock},
    festival::NativeFestivalCatalog,
    game::{NativeGameConfig, NativeGameServer},
    journey::service_day,
    journey_schedule::JourneySchedule,
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore, StoreError},
};
use mysql::{Conn, OptsBuilder, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
const SOURCE: &str = "fd72e69992bcdf9cf46257469944832420df8a28";
const BASELINE: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
fn default_auction() -> Result<Value, StoreError> {
    // Existing pinned local default document, not a source account snapshot.
    let root: Value = serde_json::from_str(include_str!(
        "../resources/native-entry/journey-catalog.json"
    ))
    .map_err(|_| StoreError::InvalidRecord)?;
    if root["Commit"] != BASELINE
        || !root["Auction"].is_object()
        || root["Auction"]["Festivals"] != json!({})
        || root["Auction"]["Mails"] != json!([])
    {
        return Err(StoreError::InvalidRecord);
    }
    Ok(root["Auction"].clone())
}
fn with_owned_book(mut doc: Value, owner: &str, book: Value) -> Result<Value, StoreError> {
    doc["Festivals"]
        .as_object_mut()
        .ok_or(StoreError::InvalidRecord)?
        .insert(owner.to_owned(), book);
    Ok(doc)
}

fn generated_hex(s: &str, size: usize) -> bool {
    s.len() == size
        && s.as_bytes()
            .iter()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c))
}

fn fixture_name() -> NativeEncodedRoleName {
    let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let name = NativeEncodedRoleName::from_decoded(profile, "旅程首登验").unwrap();
    assert_eq!(name.raw().len(), 10);
    assert!(name.decoded() == "旅程首登验");
    name
}

#[test]
fn native_journey_first_earned_daily_fixture_name_preflight() {
    let _ = fixture_name();
}
fn opcode(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}
fn key(frame: &[u8], class: u8, op: u16) -> bool {
    frame[0] == class && opcode(frame) == op
}
struct Client {
    stream: TcpStream,
    seq: u16,
}
impl Client {
    fn connect(address: SocketAddr) -> Self {
        let stream = TcpStream::connect(address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(30)))
            .unwrap();
        let mut client = Self { stream, seq: 0 };
        assert!(key(&client.frame(), 1, 1));
        client
    }
    fn frame(&mut self) -> Vec<u8> {
        let mut header = [0; 16];
        self.stream.read_exact(&mut header).unwrap();
        let length = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&length));
        let mut frame = vec![0; length];
        frame[..16].copy_from_slice(&header);
        self.stream.read_exact(&mut frame[16..]).unwrap();
        assert!(matches!(frame[15], 0 | 1));
        if frame[15] == 0 {
            assert!(dof100_wire::checksum(&frame[11..]).to_le_bytes() == frame[7..11]);
        }
        frame
    }
    fn send(&mut self, opcode: u16, body: &[u8]) {
        let mut frame = vec![1];
        frame.extend(opcode.to_le_bytes());
        frame.extend((13u32 + body.len() as u32).to_le_bytes());
        frame.extend([0; 4]);
        frame.extend(self.seq.to_le_bytes());
        self.seq = self.seq.wrapping_add(1);
        frame.extend(body);
        let checksum = dof100_wire::checksum(&frame[11..]);
        frame[7..11].copy_from_slice(&checksum.to_le_bytes());
        self.stream.write_all(&frame).unwrap();
    }
    fn exchange(&mut self, op: u16, body: &[u8]) -> Vec<Vec<u8>> {
        self.send(op, body);
        self.send(637, &[]); // Existing bounded read-only barrier.
        let mut frames = Vec::new();
        for _ in 0..512 {
            let frame = self.frame();
            if key(&frame, 1, 637) {
                return frames;
            }
            frames.push(frame);
        }
        panic!("native read-only barrier missing");
    }
    fn ready(&mut self) -> Vec<Vec<u8>> {
        let frames = self.exchange(1715, &[0; 16]);
        assert!(
            frames
                .iter()
                .any(|f| key(f, 1, 1715) && f[16..] == [1, 0, 0, 0, 0])
        );
        frames
    }
    fn select(&mut self) -> Vec<Vec<u8>> {
        let frames = self.exchange(4, &[0, 0]);
        assert!(frames.iter().any(|f| key(f, 1, 4) && f[16] == 1));
        frames
    }
    fn exit(&mut self) {
        self.send(3, &[0]);
        let ack = self.frame();
        assert!(key(&ack, 1, 3) && ack[16..] == [1, 0, 0, 0, 0]);
        assert!(self.stream.read(&mut [0; 1]).unwrap() == 0);
    }
}

#[derive(PartialEq)]
struct Snapshot {
    world: (i64, String),
    accounts: Vec<String>,
    roles: Vec<String>,
    documents: Vec<(String, i64, String)>,
}
fn capture(sql: &mut Conn) -> Snapshot {
    Snapshot {
        world: sql
            .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
            .unwrap()
            .unwrap(),
        accounts: sql
            .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
            .unwrap(),
        roles: sql
            .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
            .unwrap(),
        documents: sql
            .query(
                "SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",
            )
            .unwrap(),
    }
}
fn doc(image: &Snapshot) -> Option<&(String, i64, String)> {
    image
        .documents
        .iter()
        .find(|(key, _, _)| key == "auction-mailbox")
}
fn day_now() -> i32 {
    service_day((SystemHostClock.unix_millis().unwrap() / 1000) as i64).unwrap()
}

fn configure(control: &ActivityControl, active: bool) {
    let before = control.read().unwrap();
    let next = before
        .events
        .iter()
        .cloned()
        .map(|mut event| {
            event.enabled = active && event.id == 389;
            event
        })
        .collect::<Vec<_>>();
    let updated = control
        .update_validated(before.revision, active, &next, |candidate| {
            JourneySchedule::from_shared_json(
                &serde_json::to_string(candidate).map_err(std::io::Error::other)?,
            )
            .map(|_| ())
        })
        .unwrap();
    assert!(updated.revision == before.revision + 1 && updated.enabled(389) == active);
    assert!(updated.events.iter().all(|e| !e.enabled || e.id == 389));
    assert!(updated.events.iter().any(|e| e.id == 2403 && !e.enabled));
    for old in &before.events {
        let current = updated.events.iter().find(|e| e.id == old.id).unwrap();
        assert!(old.start_utc == current.start_utc && old.end_utc == current.end_utc);
    }
}

fn visibility(frames: &[Vec<u8>], active: bool, emits: bool) {
    let notices = frames.iter().filter(|f| key(f, 0, 108)).collect::<Vec<_>>();
    assert_eq!(notices.len(), usize::from(emits));
    if !emits {
        return;
    }
    assert_eq!(notices[0][15], 1);
    let mut raw = Vec::new();
    flate2::read::ZlibDecoder::new(&notices[0][16..])
        .take(512)
        .read_to_end(&mut raw)
        .unwrap();
    let ids: &[u16] = if active {
        &[312, 389, 414, 462, 482, 2449]
    } else {
        &[414, 462, 482, 2449]
    };
    let count = ids.len() as u16;
    assert!(raw.len() == 2 + 15 * usize::from(count) + 1 && raw[..2] == count.to_le_bytes());
    for (row, id) in raw[2..raw.len() - 1].chunks_exact(15).zip(ids) {
        assert!(row[..2] == id.to_le_bytes() && row[2] == 1 && row[3..].iter().all(|&x| x == 0));
    }
    assert!(raw.last() == Some(&0));
}

fn panels(frames: &[Vec<u8>], emits: bool) {
    panels_claimed(frames, emits, false, 0);
}
fn panels_claimed(frames: &[Vec<u8>], emits: bool, claimed: bool, seconds: u32) {
    let period = frames
        .iter()
        .filter(|f| key(f, 0, 1292))
        .collect::<Vec<_>>();
    let challenge = frames
        .iter()
        .filter(|f| key(f, 0, 1785))
        .collect::<Vec<_>>();
    assert_eq!(period.len(), usize::from(emits));
    assert_eq!(challenge.len(), usize::from(emits));
    if emits {
        let mut expected_period = [0; 37];
        expected_period[0] = 9;
        for (i, value) in [1u16, 0, 0, 1, 1, 0, 0, 0, 0].into_iter().enumerate() {
            expected_period[1 + 4 * i] = i as u8;
            expected_period[3 + 4 * i..5 + 4 * i].copy_from_slice(&value.to_le_bytes());
        }
        if claimed {
            expected_period[2] = 1;
        }
        let mut expected_challenge = [0; 78];
        expected_challenge[..4].copy_from_slice(&(if claimed { 30u32 } else { 0 }).to_le_bytes());
        expected_challenge[42..46].copy_from_slice(&seconds.to_le_bytes());
        expected_challenge[4..6].copy_from_slice(&1u16.to_le_bytes());
        expected_challenge[6..10].copy_from_slice(&1u32.to_le_bytes());
        assert!(period[0][15] == 0 && period[0][16..] == expected_period);
        assert!(challenge[0][15] == 0 && challenge[0][16..] == expected_challenge);
        let a = frames.iter().position(|f| key(f, 0, 1292)).unwrap();
        let b = frames.iter().position(|f| key(f, 0, 1785)).unwrap();
        assert!(a < b);
    }
}

fn heartbeat(
    client: &mut Client,
    active: bool,
    emits_visibility: bool,
    emits_panels: bool,
    day: i32,
) {
    let frames = client.ready();
    assert_eq!(day_now(), day);
    visibility(&frames, active, emits_visibility);
    panels(&frames, emits_panels);
    let ack = frames.iter().position(|f| key(f, 1, 1715)).unwrap();
    if emits_visibility {
        let changed = frames.iter().position(|f| key(f, 0, 108)).unwrap();
        assert!(ack < changed);
        if emits_panels {
            let period = frames.iter().position(|f| key(f, 0, 1292)).unwrap();
            assert!(changed < period);
        }
    }
    assert!(
        !frames
            .iter()
            .any(|f| matches!(opcode(f), 23 | 24 | 14 | 99) && f[0] == 0
                || matches!(opcode(f), 16 | 31 | 34 | 680 | 681) && f[0] == 1)
    );
}

fn location(selected: &[Vec<u8>], ready: &[Vec<u8>], id: u16) {
    assert!(selected.iter().chain(ready).any(|f| key(f, 0, 23)
        && f[15] == 0
        && f.len() == 29
        && u16::from_le_bytes(f[16..18].try_into().unwrap()) == id
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
}

fn first_only(before: &Snapshot, after: &Snapshot, expected: &Value) {
    assert!(
        before.world == after.world
            && before.accounts == after.accounts
            && before.roles == after.roles
    );
    let original = before
        .documents
        .iter()
        .filter(|(key, _, _)| key != "auction-mailbox")
        .collect::<Vec<_>>();
    let current = after
        .documents
        .iter()
        .filter(|(key, _, _)| key != "auction-mailbox")
        .collect::<Vec<_>>();
    assert!(original == current);
    let (_, rev, raw) = doc(after).expect("actual first owner Journey document");
    assert_eq!(*rev, doc(before).map_or(0, |(_, r, _)| *r) + 1);
    assert!(&serde_json::from_str::<Value>(raw).unwrap() == expected);
}

// All returned values are the real SystemHostClock results. Only the finite
// origin of the actual call is retained; a transient Backtrace is never logged,
// stored, or included in any receipt. No session or production hook is added.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    ConnectionWall,
    JourneyClaimTick,
    JourneyOtherTick,
    Other,
    Absent,
}
fn observed_origin() -> Origin {
    let transient = std::backtrace::Backtrace::force_capture().to_string();
    let mut frames = transient
        .lines()
        .filter_map(|line| {
            let (index, symbol) = line.trim().split_once(':')?;
            index.trim().parse::<u32>().ok()?;
            Some(symbol.trim())
        })
        .filter(|symbol| symbol.starts_with("dof100_native_host::"));
    let Some(direct) = frames.next() else {
        return Origin::Absent;
    };
    // The dispatch loop is within connection's single result closure.
    // Only direct dispatch clock observations can supply its actual now.
    if matches!(
        direct,
        "dof100_native_host::game::connection"
            | "dof100_native_host::game::connection::{{closure}}"
    ) {
        return Origin::ConnectionWall;
    }
    if direct != "dof100_native_host::game::journey_time" {
        return Origin::Other;
    }
    if frames.any(|symbol| symbol == "dof100_native_host::game::journey_claim") {
        Origin::JourneyClaimTick
    } else {
        Origin::JourneyOtherTick
    }
}
#[derive(Clone, Copy)]
enum ClockRead {
    Wall(i64),
    Tick(i64, Origin),
    Absent,
}
#[derive(Clone, Copy)]
struct ObservedSample {
    thread: std::thread::ThreadId,
    wall: i64,
    tick: i64,
    origin: Origin,
}
#[derive(Default)]
struct ObservedClock {
    recording: std::sync::atomic::AtomicBool,
    reads: Mutex<Vec<(std::thread::ThreadId, ClockRead)>>,
}
impl ObservedClock {
    fn recording(&self, enabled: bool) {
        self.recording
            .store(enabled, std::sync::atomic::Ordering::Relaxed);
    }
    fn position(&self) -> usize {
        self.reads.lock().unwrap().len()
    }
    fn remember(&self, read: ClockRead) {
        self.reads
            .lock()
            .unwrap()
            .push((std::thread::current().id(), read));
    }
    fn samples(&self, window: (usize, usize)) -> (Vec<ObservedSample>, bool) {
        let reads = self.reads.lock().unwrap();
        let mut wall = std::collections::HashMap::new();
        let mut result = Vec::new();
        let mut absent = false;
        for &(thread, entry) in &reads[window.0..window.1] {
            match entry {
                ClockRead::Wall(at) => {
                    wall.insert(thread, at);
                }
                ClockRead::Tick(tick, origin) => {
                    if let Some(&at) = wall.get(&thread) {
                        result.push(ObservedSample {
                            thread,
                            wall: at,
                            tick,
                            origin,
                        });
                    } else {
                        absent = true;
                    }
                }
                ClockRead::Absent => absent = true,
            }
        }
        (result, absent)
    }
}
impl HostClock for ObservedClock {
    fn unix_millis(&self) -> std::io::Result<u64> {
        let wall = SystemHostClock.unix_millis()?;
        if self.recording.load(std::sync::atomic::Ordering::Relaxed) {
            match observed_origin() {
                Origin::ConnectionWall => self.remember(ClockRead::Wall(
                    i64::try_from(wall).map_err(std::io::Error::other)?,
                )),
                Origin::Absent => self.remember(ClockRead::Absent),
                _ => {}
            }
        }
        Ok(wall)
    }
    fn monotonic_millis(&self) -> std::io::Result<i64> {
        let tick = SystemHostClock.monotonic_millis()?;
        if self.recording.load(std::sync::atomic::Ordering::Relaxed) {
            match observed_origin() {
                Origin::JourneyClaimTick => {
                    self.remember(ClockRead::Tick(tick, Origin::JourneyClaimTick))
                }
                Origin::JourneyOtherTick => {
                    self.remember(ClockRead::Tick(tick, Origin::JourneyOtherTick))
                }
                Origin::Absent => self.remember(ClockRead::Absent),
                _ => {}
            }
        }
        Ok(tick)
    }
}
fn dstr(mode: u8, text: &str) -> Vec<u8> {
    let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let bytes = profile.encode_text(text).unwrap();
    let mut result = vec![mode];
    result.extend((bytes.len() as u32).to_le_bytes());
    result.extend(bytes);
    result
}
struct ClaimExpectation<'a> {
    day: i32,
    claimed: bool,
    slot: i32,
    success: bool,
    reason: &'a str,
}
fn check_claim(
    client: &mut Client,
    sql: &mut Conn,
    clock: &ObservedClock,
    prior: (usize, usize),
    row: &CharacterRecord,
    expectation: ClaimExpectation<'_>,
) -> (Snapshot, (usize, usize), u32) {
    let ClaimExpectation {
        day,
        claimed,
        slot,
        success,
        reason,
    } = expectation;
    let before = capture(sql);
    let (_, revision, raw) = doc(&before).unwrap();
    let mut expected: Value = serde_json::from_str(raw).unwrap();
    let owner = &row.account_id;
    let old = &expected["Festivals"][owner]["Journey"];
    assert!(
        old["LoginDay"] == day
            && old["Progress"][0] == 1
            && old["Power"] == if claimed { 30 } else { 0 }
    );
    let start_wall = SystemHostClock.unix_millis().unwrap() as i64;
    let started = clock.position();
    let body = [312u32.to_le_bytes(), slot.to_le_bytes()].concat();
    let frames = client.exchange(680, &body);
    let end = clock.position();
    let finish_wall = SystemHostClock.unix_millis().unwrap() as i64;
    assert_eq!(day_now(), day);
    let after = capture(sql);
    assert!(
        before.world == after.world
            && before.accounts == after.accounts
            && before.roles == after.roles
    );
    assert!(
        before
            .documents
            .iter()
            .filter(|(key, _, _)| key != "auction-mailbox")
            .eq(after
                .documents
                .iter()
                .filter(|(key, _, _)| key != "auction-mailbox"))
    );
    let (_, saved_revision, saved_raw) = doc(&after).unwrap();
    let actual: Value = serde_json::from_str(saved_raw).unwrap();
    let old_time = &expected["Festivals"][owner]["ExploreTime"];
    let time = &actual["Festivals"][owner]["ExploreTime"];
    let mut next_prior = prior;
    let flush = old_time != time;
    let old_through = old_time["Through"].as_i64().unwrap();
    let (prior_observed, prior_absent) = clock.samples(prior);
    let (current_observed, current_absent) = clock.samples((started, end));
    if current_absent {
        println!("NATIVE_A077_CLOCK_ATTRIBUTION:current-absent");
    }
    assert!(
        !current_absent,
        "actual current clock attribution unavailable"
    );
    let current = current_observed
        .iter()
        .filter(|sample| sample.origin == Origin::JourneyClaimTick)
        .collect::<Vec<_>>();
    if current.len() != 1 {
        println!(
            "NATIVE_A077_CLOCK_ATTRIBUTION:{}",
            if current.is_empty() {
                "current-zero"
            } else {
                "current-multiple"
            }
        );
    }
    assert!(
        current.len() == 1,
        "one actual source-attributed journey_claim clock read required"
    );
    let current = *current[0];
    // A new selected session begins with no sample. The first attributed
    // non-claim journey_time read in the actual fresh C4 interval initializes
    // it; subsequent non-flush post-dispatch reads below 60 seconds cannot
    // replace it. For a prior committed flush the exact stored Through and
    // prior claim-origin observation uniquely identify the earlier sample.
    if prior_absent {
        println!("NATIVE_A077_CLOCK_ATTRIBUTION:prior-absent");
    }
    assert!(!prior_absent, "actual prior clock attribution unavailable");
    let prior_samples = if old_through == 0 {
        prior_observed
            .iter()
            .filter(|sample| {
                sample.thread == current.thread && sample.origin == Origin::JourneyOtherTick
            })
            .take(1)
            .collect::<Vec<_>>()
    } else {
        prior_observed
            .iter()
            .filter(|sample| {
                sample.thread == current.thread
                    && sample.origin == Origin::JourneyClaimTick
                    && sample.wall == old_through
            })
            .collect::<Vec<_>>()
    };
    if prior_samples.len() != 1 {
        println!(
            "NATIVE_A077_CLOCK_ATTRIBUTION:{}",
            if prior_samples.is_empty() {
                "prior-zero"
            } else {
                "prior-multiple"
            }
        );
    }
    assert!(
        prior_samples.len() == 1,
        "one actual source-attributed prior sample required"
    );
    let before_sample = *prior_samples[0];
    assert!(current.wall >= before_sample.wall && current.tick >= before_sample.tick);
    if flush {
        let end_at = time["Through"].as_i64().unwrap();
        let old_total = old_time["TotalMs"].as_i64().unwrap();
        let increase = time["TotalMs"].as_i64().unwrap() - old_total;
        assert!(increase > 0 && increase < 45000 && (start_wall..=finish_wall).contains(&end_at));
        // The original min(wall interval, monotonic interval), clipped by
        // durable Through, must still give exactly the actual persisted value.
        let matches = usize::from(
            current.thread == before_sample.thread
                && current.wall == end_at
                && current.tick > before_sample.tick
                && current.wall > before_sample.wall
                && current.tick - before_sample.tick < 45000
                && current.wall - before_sample.wall < 45000
                && current.wall
                    - before_sample
                        .wall
                        .max(current.wall - (current.tick - before_sample.tick))
                        .max(old_through)
                    == increase,
        );
        if matches != 1 {
            println!("NATIVE_A077_CLOCK_ATTRIBUTION:formula-zero");
        }
        assert!(
            matches == 1,
            "actual flush must bind a unique observed same-thread interval"
        );
        let old_today = if old_time["Day"] == day {
            old_time["TodayMs"].as_i64().unwrap()
        } else {
            0
        };
        assert!(
            *time
                == json!({"Through":end_at,"TotalMs":old_total+increase,"Day":day,"TodayMs":old_today+increase})
        );
        expected["Festivals"][owner]["ExploreTime"] = time.clone();
        next_prior = (started, end);
    } else {
        // The fixed source does not flush an equal wall or tick sample.
        let equal = current.wall == before_sample.wall || current.tick == before_sample.tick;
        if !equal {
            println!("NATIVE_A077_CLOCK_ATTRIBUTION:no-flush-mismatch");
        }
        assert!(equal, "equal real sample is required for no time flush");
    }
    if success {
        assert!(!claimed && slot == 0);
        let j = &mut expected["Festivals"][owner]["Journey"];
        assert!(
            j["Version"].as_i64() == Some(1) && j["PeriodClaims"] == json!([]) && j["Gifts"] == 0
        );
        j["Version"] = json!(2);
        j["Power"] = json!(30);
        j["PeriodClaims"] = json!([format!("D{day}/0")]);
        let id = expected["NextId"].as_u64().unwrap();
        assert!(expected["Mails"] == json!([]));
        let delivered = actual["Mails"].as_array().unwrap();
        assert_eq!(delivered.len(), 1);
        let created = delivered[0]["CreatedAt"].as_i64().unwrap();
        let expires = delivered[0]["ExpiresAt"].as_i64().unwrap();
        assert!(
            (start_wall / 1000..=finish_wall / 1000).contains(&created)
                && ((start_wall / 1000 + 30 * 86400)..=(finish_wall / 1000 + 30 * 86400))
                    .contains(&expires)
        );
        expected["Mails"] = json!([{"Id":id,"ToCharId":row.id,"ToAccount":owner,"Sender":"土罐","Title":"阿拉德流浪之旅","Body":"[与土罐携手 阿拉德流浪之旅]活动奖励已送达， 请注意查收。","Gold":0,"Cera":0,"Items":[{"RawItem":null,"Transfer":null,"ItemId":490026073,"Count":1,"Claimed":false}],"CreatedAt":created,"ExpiresAt":expires,"Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false}]);
        expected["NextId"] = json!(id + 1);
    }
    assert!(
        *saved_revision == *revision + (flush as i64) + (success as i64) && actual == expected,
        "exact separate time and reward revisions/full physical conservation"
    );
    let seconds = (actual["Festivals"][owner]["ExploreTime"]["TotalMs"]
        .as_i64()
        .unwrap()
        / 1000) as u32;
    let mut ack = vec![0; if success { 45 } else { 7 }];
    if success {
        ack[0] = 1;
        ack[1..5].copy_from_slice(&312u32.to_le_bytes());
    } else {
        ack[1..3].copy_from_slice(&19u16.to_le_bytes());
        ack[3..7].copy_from_slice(&312u32.to_le_bytes());
    }
    let relevant = frames
        .iter()
        .filter(|f| key(f, 0, 99) || key(f, 0, 488) || key(f, 1, 680))
        .collect::<Vec<_>>();
    let mut bodies = Vec::new();
    if success {
        let receipt = format!(
            "阿拉德流浪之旅 · 土罐的特制金币 ×1 已寄到「{}」邮箱",
            row.name
        );
        bodies.extend([
            (0, 99, vec![1, 0]),
            (0, 488, dstr(2, &receipt)),
            (0, 488, dstr(3, &receipt)),
            (0, 488, dstr(2, "阿拉德流浪之旅 · 探索度 +30，累计30。")),
        ]);
    } else {
        let feedback = format!("阿拉德流浪之旅 · {reason}");
        bodies.extend([(0, 488, dstr(2, &feedback)), (0, 488, dstr(3, &feedback))]);
    }
    bodies.push((1, 680, ack));
    assert_eq!(relevant.len(), bodies.len());
    assert!(
        relevant
            .iter()
            .zip(bodies)
            .all(|(frame, (class, opcode, body))| key(frame, class, opcode)
                && frame[15] == 0
                && frame[16..] == body)
    );
    panels_claimed(&frames, true, claimed || success, seconds);
    assert!(
        frames.iter().position(|f| key(f, 1, 680)).unwrap()
            < frames.iter().position(|f| key(f, 0, 1292)).unwrap()
            && !frames.iter().any(|f| key(f, 0, 14))
    );
    (after, next_prior, seconds)
}

#[test]
#[ignore = "isolated actual native only after original source proof; no imported state"]
fn actual_native_own_journey_first_earned_daily() {
    let env = |key| std::env::var(key).expect("generated isolated fixture required");
    assert_eq!(env("SOURCE_COMMIT"), SOURCE);
    assert_eq!(
        env("A077_JOURNEY_SOURCE_HEAD"),
        "ac929c72a881d61c50c99ded3fee50188ea91637"
    );
    assert_eq!(env("A077_JOURNEY_SOURCE_RUN"), "52966415873");
    assert_eq!(env("A077_JOURNEY_SOURCE_JOB"), "163991485885");
    assert!(generated_hex(&env("RUST_COMMIT"), 40));
    let day = day_now();
    let database = env("A077_JOURNEY_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a077_journey_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = env("RUST_AUTH_TEST_USER");
    assert!(
        user.strip_prefix("audit_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    let db_password = env("RUST_AUTH_TEST_PASSWORD");
    let owner = env("A077_JOURNEY_OWNER");
    let password = env("A077_JOURNEY_PASSWORD");
    let mac = env("A077_JOURNEY_MAC");
    assert!(
        generated_hex(&db_password, 48) && generated_hex(&password, 48) && generated_hex(&mac, 12)
    );
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    let private = PathBuf::from(env("A077_JOURNEY_PRIVATE"));
    let root = PathBuf::from(env("RUNNER_TEMP"));
    let suffix = private
        .file_name()
        .and_then(|v| v.to_str())
        .and_then(|v| v.strip_prefix("journey-first-daily-native-"))
        .expect("private generated native directory");
    assert!(
        root.is_absolute()
            && private.is_absolute()
            && private.parent() == Some(root.as_path())
            && suffix.len() == 6
            && suffix.bytes().all(|v| v.is_ascii_alphanumeric())
    );
    assert!(
        fs::symlink_metadata(&root).is_ok_and(|m| m.file_type().is_dir())
            && fs::canonicalize(&root).is_ok_and(|p| p == root)
            && fs::symlink_metadata(&private).is_ok_and(|m| {
                use std::os::unix::fs::PermissionsExt;
                m.file_type().is_dir() && m.permissions().mode() & 0o777 == 0o700
            })
            && fs::canonicalize(&private).is_ok_and(|p| p == private)
    );
    let activity_file = private.join("native-activities.json");
    assert!(!activity_file.exists());
    let control = ActivityControl::new(&activity_file);
    configure(&control, false);
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &user,
                db_password.clone(),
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
            .pass(Some(db_password)),
    )
    .unwrap();
    let empty = capture(&mut sql);
    assert!(empty.accounts.is_empty() && empty.roles.is_empty());
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let now = SystemHostClock.unix_millis().unwrap();
    assert!(
        auth.register(
            &serde_json::to_vec(&json!({"account":owner,"password":password})).unwrap(),
            (now / 1000) as i64
        )
        .unwrap()
        .status
            == 200
    );
    let row = store
        .create_character(&owner, &fixture_name(), 2, 1, 50, (now / 1000) as i64)
        .unwrap()
        .unwrap();
    assert!((row.level, row.job, row.slot) == (1, 2, 0) && row.account_id == owner);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let observer = Arc::new(ObservedClock::default());
    let game = NativeGameServer::start_with_clock_and_activity_file(
        listener,
        store,
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        observer.clone(),
        Some(activity_file),
    )
    .unwrap();
    let join = || {
        assert!(
            auth.login(
                &serde_json::to_vec(&json!({"account":owner,"password":password,"mac":mac}))
                    .unwrap(),
                SystemHostClock.unix_millis().unwrap()
            )
            .unwrap()
            .status
                == 200
        );
        let mut client = Client::connect(address);
        client.send(585, &[&[0; 8][..], mac.as_bytes()].concat());
        let mut login = (owner.len() as u32).to_le_bytes().to_vec();
        login.extend(owner.as_bytes());
        login.push(0);
        login.extend(0u32.to_le_bytes());
        login.push(0);
        login.extend(0u32.to_le_bytes());
        login.extend(512u32.to_le_bytes());
        login.extend([0; 512 + 12 + 2]);
        assert!(
            client
                .exchange(1, &login)
                .iter()
                .any(|f| key(f, 1, 1) && f[16] == 1)
        );
        assert!(client.exchange(8, &[]).iter().any(|f| key(f, 0, 2)));
        client
    };

    println!("NATIVE_A077_JOURNEY_STAGE:closed-auth");
    let mut client = join();
    let selected = client.select();
    visibility(&selected, false, true);
    panels(&selected, false);
    let before_ready = capture(&mut sql);
    let ready = client.ready();
    visibility(&ready, false, false);
    panels(&ready, false);
    location(&selected, &ready, row.id);
    let baseline = capture(&mut sql);
    assert!(before_ready == baseline && baseline.accounts.len() == 1 && baseline.roles.len() == 1);
    let physical: CharacterRecord = serde_json::from_str(&baseline.roles[0]).unwrap();
    assert!(
        (
            physical.id,
            physical.account_id.as_str(),
            physical.slot,
            physical.level,
            physical.job
        ) == (row.id, owner.as_str(), 0, 1, 2)
    );
    assert_eq!(physical.state().unwrap()["grow_type"], 1);
    let base = default_auction().unwrap();
    if let Some((_, rev, raw)) = doc(&baseline) {
        assert!(*rev > 0 && serde_json::from_str::<Value>(raw).unwrap() == base);
    }
    let mut book = NativeFestivalCatalog::pinned()
        .unwrap()
        .normalize_account(None)
        .unwrap();
    assert!(
        book["Journey"]
            == json!({"Version":0,"Day":-1,"Week":-1,"LoginDay":-1,"WeekLogins":0,"TodayProper":0,"WeekProper":0,"TodayMonsters":0,"WeekGrowth":0,"WeekRaids":0,"DismantledApplied":0,"LastCharacter":0,"LastEntry":0,"Progress":[0,0,0,0,0,0,0,0,0,0,0,0],"Taken":[0,0,0,0,0,0,0,0,0,0,0,0],"Power":0,"Gifts":0,"PeriodClaims":[]})
    );
    assert!(book["ExploreTime"] == json!({"Through":0,"TotalMs":0,"Day":-1,"TodayMs":0}));
    book["Journey"]["Version"] = json!(1);
    book["Journey"]["Day"] = json!(day);
    book["Journey"]["Week"] = json!((day - 3) / 7);
    book["Journey"]["LoginDay"] = json!(day);
    book["Journey"]["WeekLogins"] = json!(1);
    book["Journey"]["Progress"][0] = json!(1);
    let expected = with_owned_book(base, &owner, book).unwrap();
    heartbeat(&mut client, false, false, false, day);
    assert!(baseline == capture(&mut sql));
    configure(&control, true);
    let first = Instant::now();
    println!("NATIVE_A077_JOURNEY_STAGE:first-active-pulse");
    heartbeat(&mut client, true, true, true, day);
    let mut retained = capture(&mut sql);
    first_only(&baseline, &retained, &expected);
    println!("NATIVE_A077_JOURNEY_STAGE:repeat");
    heartbeat(&mut client, true, false, false, day);
    assert!(retained == capture(&mut sql));
    assert!(first.elapsed() < Duration::from_secs(45));
    configure(&control, false);
    heartbeat(&mut client, false, true, false, day);
    assert!(retained == capture(&mut sql));
    client.exit();
    assert!(retained == capture(&mut sql));

    configure(&control, true);
    let fresh_start = Instant::now();
    println!("NATIVE_A077_JOURNEY_STAGE:fresh-active-auth");
    let mut fresh = join();
    observer.recording(true);
    let prior_begin = observer.position();
    let selected = fresh.select();
    let prior_end = observer.position();
    visibility(&selected, true, true);
    panels(&selected, true);
    let notice = selected.iter().position(|f| key(f, 0, 108)).unwrap();
    let period = selected.iter().position(|f| key(f, 0, 1292)).unwrap();
    assert!(notice < period);
    assert!(retained == capture(&mut sql));
    let ready = fresh.ready();
    visibility(&ready, true, false);
    panels(&ready, false);
    location(&selected, &ready, row.id);
    assert!(retained == capture(&mut sql));
    heartbeat(&mut fresh, true, false, false, day);
    assert!(retained == capture(&mut sql));
    assert!(fresh_start.elapsed() < Duration::from_secs(45));
    let mut prior = (prior_begin, prior_end);
    let mut claimed = false;
    let mut seconds = 0;
    let mut saw_flush = false;
    for (slot, ok, reason) in [
        (1, false, "任务进度为0/3，尚未达标。"),
        (0, true, ""),
        (0, false, "今天已领取该任务奖励。"),
    ] {
        let phase = if slot == 1 {
            "unearned"
        } else if ok {
            "earned"
        } else {
            "claim-repeat"
        };
        println!("NATIVE_A077_JOURNEY_STAGE:{phase}");
        let (next, interval, read_seconds) = check_claim(
            &mut fresh,
            &mut sql,
            &observer,
            prior,
            &row,
            ClaimExpectation {
                day,
                claimed,
                slot,
                success: ok,
                reason,
            },
        );
        retained = next;
        saw_flush |= interval != prior;
        prior = interval;
        seconds = read_seconds;
        claimed |= ok;
    }
    observer.recording(false);
    assert!(claimed && saw_flush && fresh_start.elapsed() < Duration::from_secs(45));
    configure(&control, false);
    heartbeat(&mut fresh, false, true, false, day);
    assert!(retained == capture(&mut sql));
    fresh.exit();
    assert!(retained == capture(&mut sql));
    configure(&control, true);
    let valid_start = Instant::now();
    println!("NATIVE_A077_JOURNEY_STAGE:retention");
    let mut final_peer = join();
    let selected = final_peer.select();
    visibility(&selected, true, true);
    panels_claimed(&selected, true, true, seconds);
    let ready = final_peer.ready();
    location(&selected, &ready, row.id);
    visibility(&ready, true, false);
    panels(&ready, false);
    assert!(retained == capture(&mut sql) && valid_start.elapsed() < Duration::from_secs(45));
    heartbeat(&mut final_peer, true, false, false, day);
    assert!(retained == capture(&mut sql));
    configure(&control, false);
    heartbeat(&mut final_peer, false, true, false, day);
    final_peer.exit();
    game.stop();
    assert!(retained == capture(&mut sql) && day_now() == day);
    println!(
        "NATIVE_A077_NATURAL_FIRST_DAILY_PASS real_auth=3 natural_login_one=1 unearned_reject=1 earned=1 mail_one=1 repeat_reward_zero=1 actual_time_only=1 fresh_retention=1 no_attachment_claim=1"
    );
}
