//! Actual source-backed first-chance Panda lifecycle, only isolated native
//! HTTP/TCP and SQL. Import only original generated fresh BeforeAuth rows;
//! never source activity progress, board, RNG, receipts or earned letters.
//! Actual test clock is SystemHostClock, not an injected future clock.
use base64::Engine;
use dof100_native_host::{
    activity_control::ActivityControl,
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, SystemHostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::Arc,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
const EVENT: u32 = 2637;
const REVEAL: u64 = 5640;
const DURATION_MS: u64 = 30000;
struct Client {
    stream: TcpStream,
    outbound: u16,
}
impl Client {
    fn frame(&mut self) -> Vec<u8> {
        let mut head = [0u8; 16];
        self.stream.read_exact(&mut head).unwrap();
        let len = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&len));
        let mut f = vec![0; len];
        f[..16].copy_from_slice(&head);
        self.stream.read_exact(&mut f[16..]).unwrap();
        if f[15] == 0 {
            assert_eq!(dof100_wire::checksum(&f[11..]).to_le_bytes(), f[7..11]);
        }
        f
    }
    fn send(&mut self, opcode: u16, body: &[u8]) {
        let mut frame = vec![1];
        frame.extend(opcode.to_le_bytes());
        frame.extend((13u32 + body.len() as u32).to_le_bytes());
        frame.extend([0; 4]);
        frame.extend(self.outbound.to_le_bytes());
        self.outbound = self.outbound.wrapping_add(1);
        frame.extend(body);
        let sum = dof100_wire::checksum(&frame[11..]);
        frame[7..11].copy_from_slice(&sum.to_le_bytes());
        self.stream.write_all(&frame).unwrap();
    }
    fn exchange(&mut self, opcode: u16, body: &[u8]) -> Vec<Vec<u8>> {
        self.send(opcode, body);
        self.send(469, &[]);
        let mut out = vec![];
        for _ in 0..500 {
            let f = self.frame();
            if key(&f, 0, 402) {
                return out;
            }
            out.push(f);
        }
        panic!("native barrier missing")
    }
}
fn op(f: &[u8]) -> u16 {
    u16::from_le_bytes(f[1..3].try_into().unwrap())
}
fn key(f: &[u8], class: u8, code: u16) -> bool {
    f[0] == class && op(f) == code
}
fn body(f: &[u8]) -> &[u8] {
    assert_eq!(f[15], 0);
    &f[16..]
}
fn ack(frames: &[Vec<u8>], code: u16) -> &[u8] {
    body(frames.iter().find(|f| key(f, 1, code)).unwrap())
}
fn join(auth: SocketAddr, game: SocketAddr, owner: &str, password: &str, mac: &str) -> Client {
    let req = serde_json::to_vec(&json!({"account":owner,"password":password,"mac":mac})).unwrap();
    let mut http = TcpStream::connect(auth).unwrap();
    http.set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    write!(http,"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",req.len()).unwrap();
    http.write_all(&req).unwrap();
    let mut response = Vec::new();
    http.read_to_end(&mut response).unwrap();
    assert!(response.starts_with(b"HTTP/1.1 200"));
    let stream = TcpStream::connect(game).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let mut client = Client {
        stream,
        outbound: 0,
    };
    assert!(key(&client.frame(), 1, 1));
    let mut report = vec![0; 8];
    report.extend(mac.as_bytes());
    client.send(585, &report);
    client.send(8, &[]);
    let mut roster = false;
    for _ in 0..30 {
        let f = client.frame();
        if key(&f, 0, 2) {
            roster = true;
        }
        if key(&f, 0, 1767) {
            break;
        }
    }
    assert!(roster);
    let mut mid = (owner.len() as u32).to_le_bytes().to_vec();
    mid.extend(owner.as_bytes());
    mid.push(0);
    mid.extend(0u32.to_le_bytes());
    mid.push(0);
    mid.extend(0u32.to_le_bytes());
    mid.extend(512u32.to_le_bytes());
    mid.extend([0; 526]);
    client.send(1, &mid);
    let f = client.frame();
    assert!(key(&f, 1, 1) && f[16] == 1);
    client.send(4, &[0, 0]);
    client.send(469, &[]);
    let mut seen = 0;
    let mut selected = false;
    for _ in 0..500 {
        let f = client.frame();
        if key(&f, 1, 4) && f[16] == 1 {
            selected = true;
        }
        if key(&f, 0, 402) {
            seen += 1;
            if seen == 2 {
                break;
            }
        }
    }
    assert!(selected && seen == 2);
    client.exchange(1715, &[0; 16]);
    client
}
fn exit(mut client: Client) {
    client.send(3, &[0]);
    assert!(key(&client.frame(), 1, 3));
    assert_eq!(client.stream.read(&mut [0u8; 1]).unwrap(), 0);
}
fn capture(sql: &mut Conn) -> Value {
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
        .unwrap();
    let characters: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
        .unwrap();
    let documents: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    let (rev, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    json!({"Revision":rev,"Globals":serde_json::from_str::<Value>(&globals).unwrap(),"Accounts":accounts.into_iter().map(|s|serde_json::from_str::<Value>(&s).unwrap()).collect::<Vec<_>>(),"Characters":characters.into_iter().map(|s|serde_json::from_str::<Value>(&s).unwrap()).collect::<Vec<_>>(),"Documents":documents.into_iter().map(|(k,r,p)|json!({"Key":k,"Revision":r,"Payload":serde_json::from_str::<Value>(&p).unwrap()})).collect::<Vec<_>>()})
}
fn seed(sql: &mut Conn, initial: &Value) {
    assert_eq!(initial["Accounts"].as_array().unwrap().len(), 1);
    assert_eq!(initial["Characters"].as_array().unwrap().len(), 1);
    let raw = &initial["Accounts"][0];
    let account: AccountRecord = serde_json::from_value(raw.clone()).unwrap();
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:raw)",
        params! {"id"=>account.id,"raw"=>raw.to_string()},
    )
    .unwrap();
    let raw = &initial["Characters"][0];
    let row: CharacterRecord = serde_json::from_value(raw.clone()).unwrap();
    sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,0,:raw)",params!{"id"=>row.id,"owner"=>row.account_id,"slot"=>row.slot,"name"=>row.name,"raw"=>raw.to_string()}).unwrap();
    for doc in initial["Documents"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:rev,:raw)",params!{"key"=>doc["Key"].as_str().unwrap(),"rev"=>doc["Revision"].as_i64().unwrap(),"raw"=>doc["Payload"].to_string()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",params!{"rev"=>initial["Revision"].as_i64().unwrap(),"globals"=>initial["Globals"].to_string()}).unwrap();
}
fn row(s: &Value) -> CharacterRecord {
    serde_json::from_value(s["Characters"][0].clone()).unwrap()
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis()
        .try_into()
        .unwrap()
}
fn doc(s: &Value) -> &Value {
    s["Documents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["Key"] == "auction-mailbox")
        .unwrap()
}
fn panda<'a>(s: &'a Value, owner: &str) -> &'a Value {
    &doc(s)["Payload"]["Festivals"][owner]["Panda03"]
}
fn no_assets(a: &Value, b: &Value) {
    for k in ["Accounts", "Characters", "Revision", "Globals"] {
        assert!(a[k] == b[k], "physical state changed");
    }
    let others = |s: &Value| {
        s["Documents"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|d| d["Key"] != "auction-mailbox")
            .cloned()
            .collect::<Vec<_>>()
    };
    assert!(others(a) == others(b), "unrelated document changed");
}
fn state_doc_only(a: &Value, b: &Value, owner: &str, reward: bool) {
    no_assets(a, b);
    assert_eq!(
        doc(b)["Revision"].as_i64().unwrap(),
        doc(a)["Revision"].as_i64().unwrap() + 1
    );
    let mut x = doc(a)["Payload"].clone();
    let mut y = doc(b)["Payload"].clone();
    x["Festivals"][owner]
        .as_object_mut()
        .unwrap()
        .remove("Panda03");
    y["Festivals"][owner]
        .as_object_mut()
        .unwrap()
        .remove("Panda03");
    if reward {
        y["Mails"] = x["Mails"].clone();
        y["NextId"] = x["NextId"].clone();
    }
    assert!(x == y, "unrelated auction or activity state changed");
}
fn view(p: &Value) -> Vec<u8> {
    let mut b = vec![];
    b.extend((p["Score"].as_i64().unwrap() as i32).to_le_bytes());
    let r = &p["Round"];
    b.push(u8::from(!r.is_null()));
    b.extend(i32::from(p["Spent"].as_bool().unwrap()).to_le_bytes());
    b.extend((p["Proper"].as_i64().unwrap() as i32).to_le_bytes());
    b.push(u8::from(p["Reset"].as_bool().unwrap()));
    for i in 0..12 {
        b.extend((r["Faces"][i].as_i64().unwrap_or(0) as i32).to_le_bytes());
        b.extend((r["Abilities"][i].as_i64().unwrap_or(0) as i32).to_le_bytes());
        b.extend(i32::from(r["Matched"].as_i64().is_some_and(|m| m & (1 << i) != 0)).to_le_bytes());
    }
    assert_eq!(b.len(), 158);
    b
}
fn command(action: i32) -> Vec<u8> {
    let mut b = EVENT.to_le_bytes().to_vec();
    b.extend(action.to_le_bytes());
    b.extend(action.to_le_bytes());
    b
}
fn visible_groups(reveal: &[u8]) -> Vec<Vec<usize>> {
    assert_eq!(reveal.len(), 158);
    let faces: Vec<i32> = (0..12)
        .map(|i| i32::from_le_bytes(reveal[14 + i * 12..18 + i * 12].try_into().unwrap()))
        .collect();
    let mut groups: Vec<Vec<usize>> = vec![];
    for i in 0..12 {
        if let Some(g) = groups.iter_mut().find(|g| faces[g[0]] == faces[i]) {
            g.push(i);
        } else {
            groups.push(vec![i]);
        }
    }
    assert_eq!(groups.len(), 6);
    assert!(groups.iter().all(|g| g.len() == 2));
    groups
}
fn pair(reveal: &[u8], a: usize, b: usize) -> Vec<u8> {
    assert!(reveal.len() == 158 && a < 12 && b < 12 && a != b);
    let mut out = EVENT.to_le_bytes().to_vec();
    out.extend(2i32.to_le_bytes());
    for i in [a, b] {
        out.extend(&reveal[14 + i * 12..18 + i * 12]);
        out.extend((i as i32).to_le_bytes());
    }
    out.extend(2i32.to_le_bytes());
    out
}
fn expected_ack(cmd: &[u8], success: bool) -> Vec<u8> {
    let mut b = vec![0; if success { 45 } else { 47 }];
    b[0] = u8::from(success);
    let i = if success {
        1
    } else {
        b[1..3].copy_from_slice(&19u16.to_le_bytes());
        3
    };
    b[i..i + 4].copy_from_slice(&EVENT.to_le_bytes());
    b[i + 4..i + cmd.len() - 4].copy_from_slice(&cmd[4..cmd.len() - 4]);
    b
}
fn panel(frames: &[Vec<u8>], p: &Value) -> Vec<u8> {
    let n: Vec<_> = frames.iter().filter(|f| key(f, 0, 2166)).collect();
    assert_eq!(n.len(), 1);
    let b = body(n[0]);
    assert_eq!(b, view(p));
    b.to_vec()
}
fn board(p: &Value, id: u16, start: u64, end: u64) {
    assert!(p["Spent"] == true && p["Proper"] == 0 && p["Reset"] == false && p["Score"] == 0);
    let r = &p["Round"];
    assert!(
        r["Owner"] == id
            && r["Token"].as_str().is_some_and(|t| t.len() == 36)
            && r["Matched"] == 0
            && r["Pairs"] == 0
            && r["Bonus"] == 0
            && r["CompletedPaid"] == false
    );
    let began = r["Began"].as_u64().unwrap();
    assert!((start..=end).contains(&began));
    let faces = r["Faces"].as_array().unwrap();
    let abilities = r["Abilities"].as_array().unwrap();
    assert_eq!(faces.len(), 12);
    assert_eq!(abilities.len(), 12);
    let mut group = std::collections::BTreeMap::new();
    for (i, v) in faces.iter().enumerate() {
        let f = v.as_i64().unwrap();
        assert!((1..=14).contains(&f));
        group.entry(f).or_insert(Vec::new()).push(i);
    }
    assert_eq!(group.len(), 6);
    assert!(group.values().all(|g| g.len() == 2));
    let marked: Vec<_> = (0..12).filter(|i| abilities[*i] != 0).collect();
    assert_eq!(marked.len(), 2);
    assert!(
        faces[marked[0]] == faces[marked[1]]
            && abilities[marked[0]] == abilities[marked[1]]
            && abilities[marked[0]]
                .as_i64()
                .is_some_and(|n| (1..=5).contains(&n))
    );
}
fn source_frames(raw: &Value) -> Vec<Vec<u8>> {
    raw.as_array()
        .unwrap()
        .iter()
        .map(|v| {
            base64::engine::general_purpose::STANDARD
                .decode(v.as_str().unwrap())
                .unwrap()
        })
        .collect()
}
struct OriginalWire {
    default_panel: Vec<u8>,
    visibility: Vec<u8>,
    active_start_shape: Vec<u8>,
    start_ack: Vec<u8>,
    finish_ack: Vec<u8>,
    finish_panel: Vec<u8>,
}
fn normalized_start_panel(b: &[u8]) -> Vec<u8> {
    assert_eq!(b.len(), 158);
    // Normalize only the independent random placement/face/ability data;
    // matched flags, source progress prefix and all fixed fields stay exact.
    let mut out = b.to_vec();
    let mut face_counts = std::collections::BTreeMap::<i32, usize>::new();
    let mut abilities = std::collections::BTreeMap::<i32, usize>::new();
    for i in 0..12 {
        let at = 14 + i * 12;
        let face = i32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        let ability = i32::from_le_bytes(b[at + 4..at + 8].try_into().unwrap());
        assert!((1..=14).contains(&face) && (0..=5).contains(&ability));
        *face_counts.entry(face).or_default() += 1;
        *abilities.entry(ability).or_default() += 1;
        out[at..at + 8].fill(0);
    }
    assert_eq!(face_counts.len(), 6);
    assert!(face_counts.values().all(|v| *v == 2));
    assert_eq!(abilities.len(), 2);
    assert_eq!(abilities.get(&0), Some(&10));
    assert!(abilities.iter().any(|(a, n)| *a > 0 && *n == 2));
    out
}
fn visibility_raw(f: &[u8]) -> Vec<u8> {
    assert!(key(f, 0, 108));
    if f[15] == 0 {
        return f[16..].to_vec();
    }
    let mut decoded = Vec::new();
    flate2::read::ZlibDecoder::new(&f[16..])
        .read_to_end(&mut decoded)
        .unwrap();
    decoded
}
fn original_wire(source: &Value, owner: &str) -> OriginalWire {
    let entries = source_frames(&source["EntryViews"]);
    let revision = source_frames(&source["SameActiveRevision"]);
    assert_eq!(ack(&revision, 1715), &[1, 0, 0, 0, 0]);
    assert!(!revision.iter().any(|p| key(p, 0, 2166) || key(p, 0, 108)));
    let visibility = entries
        .iter()
        .find(|f| key(f, 0, 108))
        .map(|f| visibility_raw(f))
        .unwrap();
    let default_panel = entries
        .iter()
        .find(|f| key(f, 0, 2166) && body(f) == [0; 158])
        .map(|f| body(f).to_vec())
        .unwrap();
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 9);
    for case in cases {
        let cmd = base64::engine::general_purpose::STANDARD
            .decode(case["Body"].as_str().unwrap())
            .unwrap();
        let frames = source_frames(&case["Frames"]);
        assert_eq!(
            ack(&frames, 681),
            expected_ack(&cmd, case["Success"].as_bool().unwrap())
        );
        panel(&frames, panda(&case["After"], owner));
    }
    let start = source_frames(&cases[0]["Frames"]);
    let finish = source_frames(&cases[8]["Frames"]);
    let start_view = panel(&start, panda(&cases[0]["After"], owner));
    let finish_panel = panel(&finish, panda(&cases[8]["After"], owner));
    let mail = &source["Mailbox"];
    let opened = source_frames(&mail["Opened"]);
    let visible = visible_claims(&opened, 2);
    let granted = source_frames(&mail["Granted"]);
    assert_eq!(ack(&granted, 95), claim_ack(&visible));
    let mut counts = visible.iter().map(|r| (r.2, r.3)).collect::<Vec<_>>();
    counts.sort_unstable();
    assert_eq!(counts, [(490026238, 3), (490026239, 3)]);
    OriginalWire {
        default_panel,
        visibility,
        active_start_shape: normalized_start_panel(&start_view),
        start_ack: ack(&start, 681).to_vec(),
        finish_ack: ack(&finish, 681).to_vec(),
        finish_panel,
    }
}
struct Fixture<'a> {
    owner: &'a str,
    original: &'a OriginalWire,
    id: u16,
    sql: &'a mut Conn,
}
impl Fixture<'_> {
    fn action(
        &mut self,
        client: &mut Client,
        label: &str,
        cmd: &[u8],
        ok: bool,
        reward: bool,
    ) -> (Value, Vec<Vec<u8>>) {
        eprintln!("NATIVE_PANDA_STAGE:{label}");
        let a = capture(self.sql);
        let frames = client.exchange(681, cmd);
        let b = capture(self.sql);
        assert_eq!(ack(&frames, 681), expected_ack(cmd, ok));
        panel(&frames, panda(&b, self.owner));
        assert!(
            frames.iter().position(|f| key(f, 0, 2166)).unwrap()
                < frames.iter().position(|f| key(f, 1, 681)).unwrap()
        );
        assert!(!frames.iter().any(|f| key(f, 0, 14) || key(f, 0, 53)));
        if ok {
            state_doc_only(&a, &b, self.owner, reward);
        } else {
            assert!(a == b, "source failure made physical write");
        }
        if !reward {
            assert!(!frames.iter().any(|f| key(f, 0, 99)));
        }
        (b, frames)
    }
    fn no_mail(&mut self) {
        assert!(
            doc(&capture(self.sql))["Payload"]["Mails"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }
    fn start(&mut self, client: &mut Client) -> (Value, Vec<u8>) {
        let before = now_ms();
        let (b, frames) = self.action(client, "start", &command(1), true, false);
        board(panda(&b, self.owner), self.id, before, now_ms());
        let reveal = panel(&frames, panda(&b, self.owner));
        assert_eq!(ack(&frames, 681), self.original.start_ack);
        assert_eq!(
            normalized_start_panel(&reveal),
            self.original.active_start_shape
        );
        (b, reveal)
    }
}
fn reward_mail(
    s: &Value,
    owner: &str,
    id: u16,
    expected: &[(u32, u32)],
    earliest: u64,
    latest: u64,
) {
    let mails = doc(s)["Payload"]["Mails"].as_array().unwrap();
    assert_eq!(mails.len(), expected.len());
    for (m, &(item, count)) in mails.iter().zip(expected) {
        assert!(
            m["ToAccount"] == owner
                && m["ToCharId"] == id
                && m["Sender"] == "胖萌熊猫侠"
                && m["Title"] == "萌萌熊猫对对胖"
                && m["Body"] == "[萌萌熊猫对对胖]活动奖励已送达， 请注意查收。"
                && m["Cera"] == 0
                && m["Gold"] == 0
                && m["Read"] == false
                && m["Claimed"] == false
                && m["GoldClaimed"] == false
                && m["Saved"] == false
        );
        let at = m["CreatedAt"].as_u64().unwrap();
        let exp = m["ExpiresAt"].as_u64().unwrap();
        assert!((earliest / 1000..=latest / 1000).contains(&at));
        assert_eq!(exp - at, 30 * 86400);
        assert_eq!(m["Items"].as_array().unwrap().len(), 1);
        assert!(
            m["Items"][0]["ItemId"] == item
                && m["Items"][0]["Count"] == count
                && m["Items"][0]["Claimed"] == false
        );
    }
}
fn visible_claims(frames: &[Vec<u8>], n: usize) -> Vec<(u64, u64, u32, u32)> {
    let f = frames.iter().find(|f| key(f, 0, 97)).unwrap();
    let b = body(f);
    assert_eq!(b[0] as usize, n);
    assert_eq!(b[1], 0);
    let mut i = 2;
    fn read<const N: usize>(b: &[u8], at: &mut usize) -> [u8; N] {
        let out = b[*at..*at + N].try_into().unwrap();
        *at += N;
        out
    }
    let mut rows = vec![];
    for _ in 0..n {
        let cid = u64::from_le_bytes(read(b, &mut i));
        assert_eq!(u32::from_le_bytes(read(b, &mut i)), 0);
        let size = u32::from_le_bytes(read(b, &mut i)) as usize;
        assert!(size <= 29);
        i += size;
        assert_eq!(u32::from_le_bytes(read(b, &mut i)), 0);
        let item = u32::from_le_bytes(read(b, &mut i));
        i += 16;
        let row = read::<153>(b, &mut i);
        assert_eq!(u32::from_le_bytes(row[2..6].try_into().unwrap()), item);
        let count = u32::from_le_bytes(row[6..10].try_into().unwrap());
        assert!(u32::from_le_bytes(read(b, &mut i)) > 0);
        let mail = u64::from_le_bytes(read(b, &mut i));
        assert_eq!(cid, mail * 1000 + 1);
        assert_eq!(b[i], 0);
        i += 1;
        rows.push((cid, mail, item, count));
    }
    rows
}
fn claim_request(ids: &[u64]) -> Vec<u8> {
    let mut b = (ids.len() as u32).to_le_bytes().to_vec();
    for id in ids {
        b.extend(id.to_le_bytes());
    }
    b
}
fn claim_ack(rows: &[(u64, u64, u32, u32)]) -> Vec<u8> {
    let mut b = vec![1];
    b.extend((rows.len() as u32).to_le_bytes());
    for &(cid, mail, _, _) in rows {
        b.extend(mail.to_le_bytes());
        b.extend(cid.to_le_bytes());
        b.extend(0u32.to_le_bytes());
    }
    b
}
fn claim_world(before: &Value, after: &Value, owner: &str, rows: &[(u64, u64, u32, u32)]) {
    assert_eq!(
        after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
        rows.len() as i64
    );
    assert!(before["Accounts"] == after["Accounts"]);
    let mut g = before["Globals"].clone();
    let material = &mut g["AdventureAccounts"][owner]["Materials"]["Festival"];
    assert!(material["PandaCoin"] == 0 && material["BambooCoin"] == 0);
    for &(_, _, item, count) in rows {
        let field = if item == 490026238 {
            "PandaCoin"
        } else {
            assert_eq!(item, 490026239);
            "BambooCoin"
        };
        material[field] = json!(count);
    }
    assert!(
        g == after["Globals"],
        "only genuine own festival material fields"
    );
    let a = row(before);
    let b = row(after);
    let mut identity = a.clone();
    identity.state_json = b.state_json.clone();
    assert!(identity == b);
    let mut state = a.state().unwrap();
    let mut receipt = serde_json::Map::new();
    for &(_, mail, _, _) in rows {
        let m = doc(before)["Payload"]["Mails"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["Id"] == mail)
            .unwrap();
        receipt.insert(
            format!("{mail}/{}/0", m["CreatedAt"].as_u64().unwrap()),
            m["ExpiresAt"].clone(),
        );
    }
    assert!(
        state
            .get("mail_receipts")
            .is_none_or(|r| r.is_null() || r.as_object().is_some_and(|m| m.is_empty()))
    );
    state["mail_receipts"] = Value::Object(receipt);
    assert!(
        state == b.state().unwrap(),
        "only original physical mail receipts"
    );
}
fn claim_headers(before: &Value, after: &Value) {
    assert_eq!(
        doc(after)["Revision"].as_i64().unwrap() - doc(before)["Revision"].as_i64().unwrap(),
        1
    );
    let mut expected = doc(before)["Payload"].clone();
    for m in expected["Mails"].as_array_mut().unwrap() {
        m["Read"] = json!(true);
        m["Claimed"] = json!(true);
        m["Items"][0]["Claimed"] = json!(true);
    }
    assert!(
        expected == doc(after)["Payload"],
        "exact source header flags only"
    );
}
fn claim_mail(
    f: &mut Fixture<'_>,
    client: &mut Client,
    expected: &[(u32, u32)],
    with_faults: bool,
) -> Vec<u8> {
    let before = capture(f.sql);
    let opened = client.exchange(96, &[]);
    assert_eq!(ack(&opened, 96), &[1, 0, 0]);
    let rows = visible_claims(&opened, expected.len());
    let mut items: Vec<_> = rows.iter().map(|r| (r.2, r.3)).collect();
    items.sort_unstable();
    assert_eq!(items, expected);
    assert!(capture(f.sql) == before);
    let wrong = rows[0].0 + 1;
    assert!(rows.iter().all(|r| r.0 != wrong));
    let malformed = client.exchange(95, &claim_request(&[wrong]));
    assert_eq!(ack(&malformed, 95), claim_ack(&[]));
    assert!(capture(f.sql) == before);
    let request = claim_request(&rows.iter().map(|r| r.0).collect::<Vec<_>>());
    if with_faults {
        eprintln!("NATIVE_PANDA_STAGE:mail-world-rollback");
        f.sql.query_drop("CREATE TRIGGER panda_world_fault AFTER UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated Panda material rollback'").unwrap();
        let denied = client.exchange(95, &request);
        f.sql.query_drop("DROP TRIGGER panda_world_fault").unwrap();
        assert_eq!(ack(&denied, 95)[0], 0);
        assert!(capture(f.sql) == before);
        eprintln!("NATIVE_PANDA_STAGE:mail-header-rollback");
        f.sql.query_drop("CREATE TRIGGER panda_header_fault AFTER UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated Panda header rollback'").unwrap();
    }
    let actual = client.exchange(95, &request);
    if with_faults {
        f.sql.query_drop("DROP TRIGGER panda_header_fault").unwrap();
    }
    assert_eq!(ack(&actual, 95), claim_ack(&rows));
    assert!(
        actual
            .iter()
            .any(|p| key(p, 0, 53) && body(p) == [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
    );
    let pending = capture(f.sql);
    claim_world(&before, &pending, f.owner, &rows);
    if with_faults {
        assert!(doc(&pending) == doc(&before));
    } else {
        claim_headers(&before, &pending);
    }
    let ui = client.exchange(96, &[]);
    assert_eq!(ack(&ui, 96), &[1, 0, 0]);
    assert!(visible_claims(&ui, 0).is_empty());
    let final_state = capture(f.sql);
    claim_world(&before, &final_state, f.owner, &rows);
    claim_headers(&before, &final_state);
    let duplicate = client.exchange(95, &request);
    assert_eq!(ack(&duplicate, 95), claim_ack(&[]));
    assert!(capture(f.sql) == final_state);
    request
}
const ORIGINAL_FIXTURE_NAME: &str = "PandaOwner";

#[test]
fn actual_fixture_name_encoding() {
    let profile = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    let name = dof100_domain::native_encoded_name::NativeEncodedRoleName::from_decoded(
        profile,
        ORIGINAL_FIXTURE_NAME,
    )
    .unwrap();
    assert_eq!(name.raw(), ORIGINAL_FIXTURE_NAME.as_bytes());
    assert_eq!(name.decoded(), ORIGINAL_FIXTURE_NAME);
}
#[test]
#[ignore = "actual source-generated fresh fixture and native isolated Panda lifecycle"]
fn actual_native_panda_lifecycle() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("PCLAIM_SOURCE_RECEIPT").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(
        source["Scope"],
        "original-own-earned-panda-bamboo-mail-claim-only"
    );
    assert!(source["Complete"] == true && source["ActualSourceTcp"] == true);
    let owner = std::env::var("PCLAIM_OWNER").unwrap();
    let pw = std::env::var("PCLAIM_PASSWORD").unwrap();
    let mac = std::env::var("PCLAIM_MAC").unwrap();
    assert_eq!(source["Owner"], owner);
    let original = original_wire(&source, &owner);
    let mode = std::env::var("PANDA_MODE").unwrap();
    assert!(matches!(
        mode.as_str(),
        "full" | "timeout-one" | "timeout-zero" | "cancel" | "abandon"
    ));
    let database = std::env::var("PANDA_NATIVE_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_panda_rust_")
            .is_some_and(|s| s.len() == 23 && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("PCLAIM_SQL_USER").unwrap();
    let pass = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    assert!(
        user.strip_prefix("cn100_pclaim_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &user,
                pass.clone(),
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
            .pass(Some(pass)),
    )
    .unwrap();
    let initial = &source["BeforeAuth"];
    let initial_row = row(initial);
    assert!(
        initial_row.account_id == owner
            && initial_row.name == ORIGINAL_FIXTURE_NAME
            && initial_row.level == 1
            && initial_row.job == 0
            && initial["Documents"].as_array().unwrap().is_empty()
    );
    seed(&mut sql, initial);
    let path = std::path::PathBuf::from(std::env::var("PANDA_NATIVE_ACTIVITY_FILE").unwrap());
    assert!(!path.exists());
    let control = ActivityControl::new(&path);
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let auth_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let auth_addr = auth_listener.local_addr().unwrap();
    let clock = Arc::new(SystemHostClock);
    let auth = AuthHttpServer::start_with_clock(
        auth_listener,
        Arc::new(AuthService::new(store.clone(), pending.clone())),
        clock.clone(),
    )
    .unwrap();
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
        Some(path),
    )
    .unwrap();
    let mut client = join(auth_addr, addr, &owner, &pw, &mac);
    let off = capture(&mut sql);
    let disabled = client.exchange(681, &command(1));
    assert_eq!(ack(&disabled, 681), expected_ack(&command(1), false));
    assert!(!disabled.iter().any(|f| key(f, 0, 2166)));
    assert!(capture(&mut sql) == off);
    let prior = control.read().unwrap();
    assert!(!prior.master_enabled);
    let changes = prior
        .events
        .iter()
        .cloned()
        .map(|mut e| {
            e.enabled = e.id == 2637;
            e
        })
        .collect::<Vec<_>>();
    control.update(prior.revision, true, &changes).unwrap();
    let enabled = client.exchange(1715, &[0; 16]);
    let baseline = capture(&mut sql);
    assert_eq!(
        panel(&enabled, panda(&baseline, &owner)),
        original.default_panel
    );
    assert!(panda(&baseline, &owner)["Spent"] == false);
    assert_eq!(
        enabled
            .iter()
            .find(|f| key(f, 0, 108))
            .map(|f| visibility_raw(f))
            .unwrap(),
        original.visibility
    );
    let previous_config = control.read().unwrap();
    let same = control
        .update(previous_config.revision, true, &previous_config.events)
        .unwrap();
    assert_eq!(same.revision, previous_config.revision + 1);
    assert_eq!(same.events, previous_config.events);
    let revision = client.exchange(1715, &[0; 16]);
    assert_eq!(ack(&revision, 1715), &[1, 0, 0, 0, 0]);
    assert!(!revision.iter().any(|p| key(p, 0, 2166) || key(p, 0, 108)));
    assert!(capture(&mut sql) == baseline);
    // A rejected roster index is not a new selection. It must not erase
    // the actual ready current-owner same-active source panel marker.
    let invalid_selection = client.exchange(4, &[0xff, 0xff]);
    assert_eq!(ack(&invalid_selection, 4), &[0, 20, 0]);
    assert!(
        !invalid_selection
            .iter()
            .any(|p| key(p, 0, 2166) || key(p, 0, 108))
    );
    assert!(capture(&mut sql) == baseline);
    let after_invalid = client.exchange(1715, &[0; 16]);
    assert_eq!(ack(&after_invalid, 1715), &[1, 0, 0, 0, 0]);
    assert!(
        !after_invalid
            .iter()
            .any(|p| key(p, 0, 2166) || key(p, 0, 108))
    );
    assert!(capture(&mut sql) == baseline);
    let mut fixture = Fixture {
        owner: &owner,
        original: &original,
        id: initial_row.id,
        sql: &mut sql,
    };
    let (started, reveal) = fixture.start(&mut client);
    let began = panda(&started, &owner)["Round"]["Began"].as_u64().unwrap();
    let (_, dup) = fixture.action(&mut client, "duplicate-start", &command(1), false, false);
    assert!(!dup.is_empty());
    let real = Instant::now();
    let mut claim = None;
    match mode.as_str() {
        "abandon" => {
            thread::sleep(Duration::from_millis(5800));
            assert!(real.elapsed().as_millis() >= u128::from(REVEAL));
            let groups = visible_groups(&reveal);
            let old_pair = pair(&reveal, groups[0][0], groups[0][1]);
            exit(client);
            client = join(auth_addr, addr, &owner, &pw, &mac);
            let p = capture(fixture.sql);
            assert!(panda(&p, &owner)["Spent"] == true && panda(&p, &owner)["Round"].is_null());
            fixture.no_mail();
            fixture.action(
                &mut client,
                "abandon-old-visible-pair",
                &old_pair,
                false,
                false,
            );
            fixture.action(&mut client, "abandon-repeat", &command(1), false, false);
        }
        "cancel" => {
            thread::sleep(Duration::from_millis(5800));
            assert!(now_ms() - began < 30_000);
            let (p, _) = fixture.action(&mut client, "cancel", &command(5), true, false);
            assert!(panda(&p, &owner)["Round"].is_null() && panda(&p, &owner)["Score"] == 0);
            let groups = visible_groups(&reveal);
            let old_pair = pair(&reveal, groups[0][0], groups[0][1]);
            fixture.action(
                &mut client,
                "cancel-old-visible-pair",
                &old_pair,
                false,
                false,
            );
            fixture.action(&mut client, "cancel-repeat", &command(5), false, false);
            fixture.no_mail();
        }
        "timeout-zero" => {
            fixture.action(&mut client, "early-timeout", &command(3), false, false);
            let until = REVEAL + DURATION_MS + 360;
            if real.elapsed().as_millis() < u128::from(until) {
                thread::sleep(Duration::from_millis(
                    until - real.elapsed().as_millis() as u64,
                ));
            }
            assert!(now_ms() - began >= REVEAL + DURATION_MS);
            let (p, _) = fixture.action(&mut client, "zero-timeout", &command(3), true, false);
            assert!(panda(&p, &owner)["Round"].is_null() && panda(&p, &owner)["Score"] == 0);
            fixture.no_mail();
        }
        "full" | "timeout-one" => {
            thread::sleep(Duration::from_millis(5800));
            assert!(real.elapsed().as_millis() >= u128::from(REVEAL));
            let groups = visible_groups(&reveal);
            // Distinct real revealed faces: no hidden state or invalid RNG
            // input. Source rejects the mismatch before any state change.
            let mismatch = pair(&reveal, groups[0][0], groups[1][0]);
            fixture.action(&mut client, "visible-mismatch", &mismatch, false, false);
            let take = if mode == "full" { 6 } else { 1 };
            let mut bonus = 0u64;
            let mut last = vec![];
            for (i, g) in groups.iter().take(take).enumerate() {
                thread::sleep(Duration::from_millis(900));
                assert!(now_ms() - began < REVEAL + DURATION_MS + bonus);
                last = pair(&reveal, g[0], g[1]);
                let final_pair = i == 5;
                if final_pair {
                    fixture.sql.query_drop("CREATE TRIGGER panda_game_fault AFTER UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated Panda final-pair rollback'").unwrap();
                    fixture.action(&mut client, "final-pair-rollback", &last, false, false);
                    fixture
                        .sql
                        .query_drop("DROP TRIGGER panda_game_fault")
                        .unwrap();
                }
                let before = now_ms();
                let (p, _) = fixture.action(&mut client, "visible-pair", &last, true, final_pair);
                if !final_pair
                    && i32::from_le_bytes(
                        reveal[18 + 12 * g[1]..22 + 12 * g[1]].try_into().unwrap(),
                    ) == 3
                {
                    bonus += 5000;
                }
                assert!(
                    panda(&p, &owner)["Round"]["Pairs"] == i + 1
                        && panda(&p, &owner)["Round"]["Bonus"] == bonus
                );
                if i == 0 {
                    fixture.action(
                        &mut client,
                        "duplicate-first-visible-pair",
                        &last,
                        false,
                        false,
                    );
                }
                if final_pair {
                    assert!(panda(&p, &owner)["Round"]["CompletedPaid"] == true);
                    reward_mail(
                        &p,
                        &owner,
                        initial_row.id,
                        &[(490026238, 3), (490026239, 3)],
                        before,
                        now_ms(),
                    );
                }
            }
            if mode == "full" {
                fixture.action(&mut client, "duplicate-final", &last, false, false);
                let (p, finish) =
                    fixture.action(&mut client, "paid-finish", &command(3), true, false);
                assert_eq!(ack(&finish, 681), original.finish_ack);
                assert_eq!(panel(&finish, panda(&p, &owner)), original.finish_panel);
            } else {
                let until = REVEAL + DURATION_MS + bonus + 360;
                if real.elapsed().as_millis() < u128::from(until) {
                    thread::sleep(Duration::from_millis(
                        until - real.elapsed().as_millis() as u64,
                    ));
                }
                assert!(now_ms() - began >= REVEAL + DURATION_MS + bonus);
                let expired_pair = pair(&reveal, groups[1][0], groups[1][1]);
                fixture.action(
                    &mut client,
                    "expired-visible-pair",
                    &expired_pair,
                    false,
                    false,
                );
                fixture.sql.query_drop("CREATE TRIGGER panda_game_fault AFTER UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated Panda timeout rollback'").unwrap();
                fixture.action(&mut client, "timeout-rollback", &command(3), false, false);
                fixture
                    .sql
                    .query_drop("DROP TRIGGER panda_game_fault")
                    .unwrap();
                let before = now_ms();
                let (p, _) = fixture.action(&mut client, "earned-timeout", &command(3), true, true);
                reward_mail(
                    &p,
                    &owner,
                    initial_row.id,
                    &[(490026238, 1)],
                    before,
                    now_ms(),
                );
            }
            fixture.action(&mut client, "finish-repeat", &command(3), false, false);
            let expected = if mode == "full" {
                vec![(490026238, 3), (490026239, 3)]
            } else {
                vec![(490026238, 1)]
            };
            claim = Some(claim_mail(
                &mut fixture,
                &mut client,
                &expected,
                mode == "full",
            ));
        }
        _ => unreachable!(),
    }
    let ended = capture(fixture.sql);
    exit(client);
    let mut fresh = join(auth_addr, addr, &owner, &pw, &mac);
    let resumed = capture(fixture.sql);
    assert!(
        resumed == ended,
        "fresh C4 may not lose completed receipt or reset spent"
    );
    fixture.action(&mut fresh, "fresh-start", &command(1), false, false);
    if let Some(request) = claim {
        let ui = fresh.exchange(96, &[]);
        assert!(visible_claims(&ui, 0).is_empty());
        let duplicate = fresh.exchange(95, &request);
        assert_eq!(ack(&duplicate, 95), claim_ack(&[]));
        assert!(capture(fixture.sql) == resumed);
    } else {
        fixture.no_mail();
    }
    exit(fresh);
    game.stop();
    auth.stop();
    eprintln!(
        "NATIVE_PANDA_LIFECYCLE_PASS mode={mode} actual-owner=true actual-clock=true complete=true no-other-assets=true"
    );
}
