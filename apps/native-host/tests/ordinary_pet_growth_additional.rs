//! Real local-only extra old pet-form proof. Reuses the already verified
//! ordinary growth source receipts and the existing authorized host fixture,
//! without changing shared combat test or any production combat path.
#[path = "support/synthetic_fixture.rs"]
mod synthetic_fixture;
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::Arc,
    time::{Duration, Instant},
};
fn read_row(sql: &mut Conn, id: u16) -> CharacterRecord {
    let raw: String = sql
        .exec_first(
            "SELECT snapshot_json FROM cn100_characters WHERE character_id=:id",
            params! {"id"=>id},
        )
        .unwrap()
        .unwrap();
    serde_json::from_str(&raw).unwrap()
}
fn packet_key(frame: &[u8]) -> (u8, u16) {
    (
        frame[0],
        u16::from_le_bytes(frame[1..3].try_into().unwrap()),
    )
}
struct Peer {
    stream: TcpStream,
    incoming: u16,
    outgoing: u16,
}
impl Peer {
    fn read(&mut self) -> Vec<u8> {
        let mut header = [0u8; 16];
        self.stream.read_exact(&mut header).unwrap();
        let size = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&size));
        let mut frame = vec![0; size];
        frame[..16].copy_from_slice(&header);
        self.stream.read_exact(&mut frame[16..]).unwrap();
        if frame[15] == 1 {
            assert_eq!(&frame[7..16], &[1, 0, 0, 0, 0, 0, 0, 0, 1]);
        } else {
            assert_eq!(
                u16::from_le_bytes(frame[11..13].try_into().unwrap()),
                self.incoming
            );
            self.incoming = self.incoming.wrapping_add(1);
            assert_eq!(
                u32::from_le_bytes(frame[7..11].try_into().unwrap()),
                dof100_wire::checksum(&frame[11..])
            );
        }
        frame
    }
    fn send(&mut self, opcode: u16, body: &[u8]) {
        let size = 13 + body.len();
        let mut frame = vec![0; size];
        frame[0] = 1;
        frame[1..3].copy_from_slice(&opcode.to_le_bytes());
        frame[3..7].copy_from_slice(&(size as u32).to_le_bytes());
        frame[11..13].copy_from_slice(&self.outgoing.to_le_bytes());
        frame[13..].copy_from_slice(body);
        self.outgoing = self.outgoing.wrapping_add(1);
        let checksum = dof100_wire::checksum(&frame[11..]);
        frame[7..11].copy_from_slice(&checksum.to_le_bytes());
        self.stream.write_all(&frame).unwrap();
    }
    fn command(&mut self, opcode: u16, body: &[u8]) -> Vec<Vec<u8>> {
        self.send(opcode, body);
        self.send(637, &[]);
        self.send(637, &[]);
        let mut fences = 0;
        let mut frames: Vec<Vec<u8>> = Vec::new();
        while fences < 2 {
            let frame = self.read();
            if packet_key(&frame) == (1, 637) {
                assert!(
                    matches!(&frame[16..], [1, 0] | [0, 1, 0]),
                    "C{opcode} fence denied {:?}; prior frames {:?}",
                    &frame[16..],
                    frames.iter().map(|f| packet_key(f)).collect::<Vec<_>>()
                );
                fences += 1;
            } else {
                frames.push(frame);
                assert!(frames.len() < 4096, "C{opcode}: bounded real TCP response");
            }
        }
        frames
    }
}
fn require(frames: &[Vec<u8>], class: u8, opcode: u16) -> &[u8] {
    let mut found = frames.iter().filter(|p| packet_key(p) == (class, opcode));
    let frame = found.next().unwrap_or_else(|| {
        panic!(
            "missing {class}:{opcode}; keys={:?}",
            frames.iter().map(|f| packet_key(f)).collect::<Vec<_>>()
        )
    });
    assert!(found.next().is_none(), "duplicate {class}:{opcode}");
    &frame[16..]
}
fn connect_roster_peer(
    address: std::net::SocketAddr,
    auth: &AuthService<NativeMysqlStore>,
    account: &AccountRecord,
    now: u64,
) -> (Peer, Vec<Vec<u8>>) {
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":account.id,"password":synthetic_fixture::login_secret(),"mac":"aabbccddee77"})
            )
            .unwrap(),
            now
        )
        .unwrap()
        .status,
        200
    );
    let stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let mut peer = Peer {
        stream,
        incoming: 0,
        outgoing: 0,
    };
    assert_eq!(packet_key(&peer.read()), (1, 1));
    let mut login = vec![0; 8];
    login.extend(b"aabbccddee77");
    peer.command(585, &login);
    let roster = peer.command(8, &[]);
    (peer, roster)
}
#[test]
#[ignore = "actual pinned C# ordinary pet acquisition, natural paid clears and native host TCP; dedicated Actions database only"]
fn actual_source_ordinary_additional_pet_growth_tcp() {
    run_source_ordinary_pet_growth(false, false, None);
}

#[test]
#[ignore = "actual original controlled-prior automatic evolution and normal native paid settlement; isolated database only"]
fn actual_source_ordinary_controlled_pet_evolution_tcp() {
    run_source_ordinary_pet_growth(true, false, None);
}

#[test]
#[ignore = "actual ordinary owner avatar fallback after original paid return; isolated database only"]
fn actual_source_ordinary_c31_avatar_fallback_tcp() {
    run_source_ordinary_pet_growth_variant(true, false, None, true);
}

#[test]
#[ignore = "actual original 63006 controlled-prior automatic evolution and normal native paid settlement; isolated database only"]
fn actual_source_ordinary_controlled_pet_evolution_63006_tcp() {
    run_source_ordinary_pet_growth(true, true, None);
}

// Diagnostic only. The fixed original WornSnapshot13 body has a list-3
// header and 153-byte rows. Original WornUpdate14 uses the two current
// durability bytes at row offset 11. CombatWear can independently wear the
// weapon/offhand and original five armor positions; no pet, talisman or
// other row is exempted here. Full equality below remains mandatory.
fn worn_combat_durability_observation(source: &[u8], native: &[u8]) -> (bool, bool, bool) {
    fn row_count(body: &[u8]) -> Option<usize> {
        if body.len() < 3 || body[0] != 3 {
            return None;
        }
        let count = usize::from(u16::from_le_bytes([body[1], body[2]]));
        (body.len() == 3 + count * 153).then_some(count)
    }
    let (Some(source_count), Some(native_count)) = (row_count(source), row_count(native)) else {
        return (false, false, false);
    };
    if source_count != native_count || source[..3] != native[..3] {
        return (false, false, false);
    }
    let mut non_durability_equal = true;
    let mut durability_diff = false;
    for (a, b) in source[3..]
        .chunks_exact(153)
        .zip(native[3..].chunks_exact(153))
    {
        if a[..2] != b[..2] {
            return (false, false, false);
        }
        let slot = u16::from_le_bytes([a[0], a[1]]);
        if matches!(slot, 12 | 24 | 15 | 14 | 18 | 16 | 17) {
            non_durability_equal &= a[..11] == b[..11] && a[13..] == b[13..];
            durability_diff |= a[11..13] != b[11..13];
        } else {
            non_durability_equal &= a == b;
        }
    }
    (true, non_durability_equal, durability_diff)
}

// A source-side private receipt supplies the fixed original max and its
// own observed pre/post durability. Read the actual native owned physical
// state independently; only canonical normal combat wear can differ.
fn verify_controlled_worn_combat_observation(
    source: &[u8],
    native: &[u8],
    evidence: &Value,
    native_before: &CharacterRecord,
    native_after: &CharacterRecord,
    now: i64,
) {
    let (shape, non_durability_equal, _) = worn_combat_durability_observation(source, native);
    assert!(
        shape && non_durability_equal,
        "original worn nonrandom fields mismatch"
    );
    assert!(
        native_before.id == native_after.id && native_before.account_id == native_after.account_id,
        "original owned equipment identity mismatch"
    );
    let (own_worn, _) =
        dof100_native_host::worn_inventory::ordinary_worn13_and_weapon14(native_after, now)
            .unwrap();
    assert!(
        native == own_worn.as_slice(),
        "native worn is not own physical projection"
    );

    fn owned_current(row: &CharacterRecord, part: i32, item: u32, maximum: u16) -> u16 {
        let state = row.state().unwrap();
        let equipment = state["equipment"].as_array().unwrap();
        let mut matches = equipment
            .iter()
            .filter(|r| r[0].as_i64() == Some(i64::from(part)));
        let equipped = matches.next().unwrap();
        assert!(
            matches.next().is_none() && equipped[1].as_u64() == Some(u64::from(item)),
            "native physical worn template/slot mismatch"
        );
        let key = 65536 + part;
        let key_string = key.to_string();
        let mut current = maximum;
        if let Some(raw) = state.get("durability").filter(|v| !v.is_null()) {
            for (raw_key, value) in raw.as_object().unwrap() {
                if raw_key.parse::<i32>().ok() == Some(key) {
                    assert!(raw_key == &key_string, "noncanonical controlled wear key");
                    let observed = value.as_i64().unwrap();
                    assert!(observed >= 0, "negative controlled wear value");
                    current = observed.min(i64::from(maximum)) as u16;
                }
            }
        }
        current
    }
    let facts = evidence.as_array().unwrap();
    let mut observed_count = 0;
    for (a, b) in source[3..]
        .chunks_exact(153)
        .zip(native[3..].chunks_exact(153))
    {
        let slot = u16::from_le_bytes([a[0], a[1]]);
        let part = match slot {
            12 => 11,
            24 => 25,
            15 => 12,
            14 => 13,
            18 => 14,
            16 => 15,
            17 => 16,
            _ => continue,
        };
        let mut matching = facts
            .iter()
            .filter(|v| v["Slot"].as_u64() == Some(u64::from(slot)));
        let fact = matching.next().unwrap();
        assert!(matching.next().is_none() && fact["Part"].as_i64() == Some(i64::from(part)));
        let item = u32::from_le_bytes(a[2..6].try_into().unwrap());
        assert!(fact["Item"].as_u64() == Some(u64::from(item)) && a[2..6] == b[2..6]);
        let maximum = u16::try_from(fact["Max"].as_u64().unwrap()).unwrap();
        let source_before = u16::try_from(fact["Before"].as_u64().unwrap()).unwrap();
        let source_after = u16::try_from(fact["After"].as_u64().unwrap()).unwrap();
        let native_current_before = owned_current(native_before, part, item, maximum);
        let native_current_after = owned_current(native_after, part, item, maximum);
        assert!(
            source_after <= source_before
                && source_before <= maximum
                && source_before - source_after <= 6
                && u16::from_le_bytes([a[11], a[12]]) == source_after,
            "original source current wear proof mismatch"
        );
        assert!(
            native_current_before == source_before
                && native_current_after <= native_current_before
                && native_current_before - native_current_after <= 6
                && u16::from_le_bytes([b[11], b[12]]) == native_current_after,
            "native actual current wear proof mismatch"
        );
        observed_count += 1;
    }
    assert!(
        observed_count > 0 && observed_count == facts.len(),
        "original worn evidence coverage mismatch"
    );
}

// The original single weapon refresh is the same owned actor12/internal11
// row as the already verified full worn snapshot. Require both sides'
// entire row to match their respective physical-state-bound snapshot.
fn worn_main_weapon(body: &[u8]) -> Option<&[u8]> {
    if body.len() < 3 || body[0] != 3 {
        return None;
    }
    let count = usize::from(u16::from_le_bytes([body[1], body[2]]));
    if body.len() != 3 + count * 153 {
        return None;
    }
    let mut rows = body[3..]
        .chunks_exact(153)
        .filter(|row| u16::from_le_bytes([row[0], row[1]]) == 12);
    let weapon = rows.next()?;
    rows.next().is_none().then_some(weapon)
}

// Original PetInventory.Actor walks mode1 rows from byte 134, with
// source row count at 133. This controlled ordinary fixture contains only
// the already verified physical combat equipment and one grown pet. No
// emblem or unseal expansion is admitted here. Later player EXP changes
// cannot be used to rebuild the actor; compare its actual captured body.
fn mode1_owned_wear(
    source: &[u8],
    native: &[u8],
    source_worn: &[u8],
    native_worn: &[u8],
    evidence: &Value,
) {
    fn positions(body: &[u8], worn: &[u8], facts: &[Value]) -> Option<Vec<usize>> {
        if body.len() < 134 || body[0] != 1 || usize::from(body[133]) != facts.len() + 1 {
            return None;
        }
        if worn.len() < 3 || worn[0] != 3 || (worn.len() - 3) % 153 != 0 {
            return None;
        }
        let mut pos = 134;
        let mut positions = Vec::new();
        let mut slots = std::collections::BTreeSet::new();
        for _ in 0..facts.len() {
            let row = body.get(pos..pos + 115)?;
            let slot = row[0];
            if !slots.insert(slot) || row[35] != 0 || row[38] != 0 {
                return None;
            }
            let mut matching = facts
                .iter()
                .filter(|v| v["Slot"].as_u64() == Some(u64::from(slot)));
            let fact = matching.next()?;
            if matching.next().is_some()
                || fact["Item"].as_u64()
                    != Some(u64::from(u32::from_le_bytes(row[1..5].try_into().ok()?)))
            {
                return None;
            }
            let mut observed = worn[3..]
                .chunks_exact(153)
                .filter(|r| u16::from_le_bytes([r[0], r[1]]) == u16::from(slot));
            let own = observed.next()?;
            if observed.next().is_some() || row[1..5] != own[2..6] || row[10..12] != own[11..13] {
                return None;
            }
            positions.push(pos + 10);
            pos += 115;
        }
        if body.get(pos..pos + 119)?.first().copied() != Some(26) {
            return None;
        }
        Some(positions)
    }

    let facts = evidence.as_array().unwrap();
    let source_positions = positions(source, source_worn, facts);
    let native_positions = positions(native, native_worn, facts);
    let shape = source_positions.is_some()
        && source_positions == native_positions
        && source.len() == native.len();
    let mut nonrandom_equal = false;
    let mut durability_diff = false;
    if let Some(positions) = source_positions.filter(|_| shape) {
        let mut end = 0;
        nonrandom_equal = true;
        for pos in positions {
            nonrandom_equal &= source[end..pos] == native[end..pos];
            durability_diff |= source[pos..pos + 2] != native[pos..pos + 2];
            end = pos + 2;
        }
        nonrandom_equal &= source[end..] == native[end..];
    }
    eprintln!(
        "ordinary controlled pet evolution mode1: shape={} non_durability_equal={} durability_diff={}",
        u8::from(shape),
        u8::from(nonrandom_equal),
        u8::from(durability_diff)
    );
    assert!(
        shape && nonrandom_equal,
        "original mode1 own physical durability or nonrandom fields mismatch"
    );
}

// Detached byte-only negative control: two independently observed wear
// values are valid, but changing either actor's durability away from its
// own prior observation must fail even when all other captured bytes agree.
#[test]
fn mode1_rejects_detached_durability_not_equal_to_own_observation() {
    fn synthetic(durability: u16) -> (Vec<u8>, Vec<u8>) {
        let mut actor = vec![0; 134 + 115 + 119 + 26];
        actor[0] = 1;
        actor[133] = 2;
        actor[134] = 12;
        actor[135..139].copy_from_slice(&1u32.to_le_bytes());
        actor[144..146].copy_from_slice(&durability.to_le_bytes());
        actor[249] = 26;
        let mut worn = vec![0; 3 + 153];
        worn[..3].copy_from_slice(&[3, 1, 0]);
        worn[3..5].copy_from_slice(&12u16.to_le_bytes());
        worn[5..9].copy_from_slice(&1u32.to_le_bytes());
        worn[14..16].copy_from_slice(&durability.to_le_bytes());
        (actor, worn)
    }
    let (source, source_worn) = synthetic(9);
    let (mut native, native_worn) = synthetic(8);
    let evidence = json!([{"Slot":12,"Item":1}]);
    mode1_owned_wear(&source, &native, &source_worn, &native_worn, &evidence);
    native[144..146].copy_from_slice(&9u16.to_le_bytes());
    assert!(
        std::panic::catch_unwind(|| {
            mode1_owned_wear(&source, &native, &source_worn, &native_worn, &evidence);
        })
        .is_err()
    );
}

#[test]
#[ignore = "three actual original controlled-prior automatic evolutions; independent isolated database per case"]
fn actual_source_ordinary_controlled_pet_evolution_batch_tcp() {
    let egg = match std::env::var("ORDINARY_PET_EVOLUTION_BATCH_EGG")
        .unwrap()
        .as_str()
    {
        "63018" => 63018,
        "63031" => 63031,
        "63028" => 63028,
        _ => panic!("unknown fixed original evolution case"),
    };
    run_source_ordinary_pet_growth(true, false, Some(egg));
}

fn run_source_ordinary_pet_growth(evolution: bool, evolution63006: bool, batch_egg: Option<u32>) {
    run_source_ordinary_pet_growth_variant(evolution, evolution63006, batch_egg, false);
}

fn run_source_ordinary_pet_growth_variant(
    evolution: bool,
    evolution63006: bool,
    batch_egg: Option<u32>,
    avatar_fallback: bool,
) {
    assert!(!avatar_fallback || (evolution && !evolution63006 && batch_egg.is_none()));
    assert!(!evolution63006 || evolution);
    assert!(batch_egg.is_none() || (evolution && !evolution63006));
    // The same three source-only cases already proved their original route.
    let batch_shape: Option<(u64, u64, u64, u64, u64)> = match batch_egg {
        Some(63018) => Some((63018, 63019, 63020, 20, 315)),
        Some(63031) => Some((63031, 63032, 63033, 20, 315)),
        Some(63028) => Some((63028, 63027, 63029, 22, 388)),
        None => None,
        _ => panic!("unknown fixed original evolution case"),
    };
    let observed_wear = evolution63006 || batch_shape.is_some();
    if evolution {
        eprintln!("ordinary controlled pet evolution phase: source");
    }
    struct RealClock(u64, Instant);
    impl HostClock for RealClock {
        fn unix_millis(&self) -> io::Result<u64> {
            Ok(self.0 + self.1.elapsed().as_millis() as u64)
        }
        fn monotonic_millis(&self) -> io::Result<i64> {
            Ok(self.1.elapsed().as_millis() as i64)
        }
    }
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("ORDINARY_PET_GROWTH_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    if avatar_fallback {
        assert_eq!(source["AvatarFallback"], true);
    } else {
        assert!(source.get("AvatarFallback").is_none());
    }
    let adult = if evolution {
        assert!(std::env::var("ORDINARY_PET_GROWTH_ADULT").is_err());
        assert_eq!(source["ControlledEvolutionPrior"], true);
        if let Some((egg, adult, _, _, _)) = batch_shape {
            assert_eq!(source["ControlledEvolutionBatch"], egg);
            assert!(source.get("ControlledEvolution63006").is_none());
            adult
        } else if evolution63006 {
            assert_eq!(source["ControlledEvolution63006"], true);
            63000
        } else {
            assert!(source.get("ControlledEvolution63006").is_none());
            63036
        }
    } else {
        assert!(source.get("ControlledEvolutionPrior").is_none());
        std::env::var("ORDINARY_PET_GROWTH_ADULT")
            .unwrap()
            .parse::<u64>()
            .unwrap()
    };
    let artifact_mode = std::env::var("ORDINARY_PET_GROWTH_ZERO_ARTIFACT").ok();
    let zero_artifact = artifact_mode.as_deref() == Some("2747170");
    assert!(artifact_mode.is_none() || (!evolution && zero_artifact && adult == 63040));
    if zero_artifact {
        assert_eq!(source["ZeroArtifact"], 2747170);
    } else {
        assert!(source.get("ZeroArtifact").is_none());
    }
    const EXACT_ADDITIONAL_FORMS: [(u64, u64); 107] = [
        (63040, 63039),
        (63042, 63041),
        (63044, 63043),
        (63046, 63045),
        (63048, 63047),
        (63052, 63051),
        (63054, 63053),
        (63056, 63055),
        (63062, 63061),
        (63064, 63063),
        (63066, 63065),
        (63068, 63067),
        (63072, 63071),
        (63074, 63073),
        (63076, 63075),
        (63078, 63077),
        (63080, 63079),
        (63082, 63081),
        (63088, 63087),
        (63090, 63089),
        (63092, 63091),
        (63094, 63093),
        (63096, 63095),
        (63098, 63097),
        (63100, 63099),
        (63102, 63101),
        (63104, 63103),
        (63106, 63105),
        (63108, 63107),
        (63110, 63109),
        (63112, 63111),
        (63114, 63113),
        (63144, 63143),
        (63146, 63145),
        (63148, 63147),
        (63150, 63149),
        (63152, 63151),
        (63154, 63153),
        (63156, 63155),
        (63164, 63163),
        (63166, 63165),
        (63168, 63167),
        (63170, 63169),
        (63172, 63171),
        (63174, 63173),
        (63176, 63175),
        (63178, 63177),
        (63198, 63209),
        (63199, 63210),
        (63245, 63244),
        (63246, 63247),
        (63248, 63249),
        (63270, 63271),
        (63272, 63273),
        (63274, 63275),
        (63276, 63277),
        (63278, 63279),
        (63280, 63281),
        (63282, 63283),
        (63284, 63285),
        (63286, 63287),
        (63288, 63289),
        (63310, 63348),
        (63311, 63349),
        (63312, 63350),
        (63313, 63351),
        (63314, 63352),
        (63315, 63353),
        (63316, 63354),
        (63317, 63355),
        (63318, 63356),
        (63319, 63357),
        (63320, 63358),
        (63321, 63359),
        (63322, 63360),
        (63323, 63361),
        (63324, 63362),
        (63325, 63363),
        (63326, 63364),
        (63327, 63365),
        (63328, 63366),
        (63329, 63367),
        (63330, 63368),
        (63331, 63369),
        (63332, 63370),
        (63333, 63371),
        (63334, 63372),
        (63335, 63373),
        (63336, 63374),
        (63337, 63375),
        (63338, 63376),
        (63339, 63377),
        (63340, 63378),
        (63341, 63379),
        (63342, 63380),
        (63343, 63381),
        (63344, 63382),
        (63345, 63383),
        (63346, 63384),
        (63347, 63385),
        (63405, 63403),
        (63406, 63404),
        (63423, 63421),
        (63424, 63422),
        (63474, 63477),
        (63475, 63478),
        (63476, 63479),
    ];
    let expected_egg = if evolution {
        if let Some((egg, _, _, _, _)) = batch_shape {
            egg
        } else if evolution63006 {
            63006
        } else {
            63035
        }
    } else {
        EXACT_ADDITIONAL_FORMS
            .iter()
            .find(|pair| pair.0 == adult)
            .expect("exact ordinary adult and egg pair")
            .1
    };
    assert_eq!(source["Adult"], adult);
    assert_eq!(source["Egg"], expected_egg);
    assert_eq!(source["Paid"], if evolution { 1 } else { 3 });
    assert_eq!(source["Kills"], if evolution { 32 } else { 96 });
    let metadata: Value = serde_json::from_str(include_str!(
        "../resources/native-entry/ordinary-pet-growth.json"
    ))
    .unwrap();
    assert_eq!(source["Metadata"], metadata);
    if evolution {
        eprintln!("ordinary controlled pet evolution phase: store");
    }
    let database = std::env::var("RUST_PET_GROWTH_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_pet_growth_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("CN100_DB_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    assert!(
        user.strip_prefix("audit_")
            .is_some_and(|v| v.len() == 12 && v.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    assert!(password.len() == 48 && password.bytes().all(|b| b.is_ascii_hexdigit()));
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
    let mut db = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    if evolution {
        eprintln!("ordinary controlled pet evolution phase: fixture");
    }
    let initial = &source["Initial"];
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        db.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    let mut owner = None;
    for (ordinal, raw) in initial["Accounts"].as_array().unwrap().iter().enumerate() {
        let account: AccountRecord = serde_json::from_value(raw.clone()).unwrap();
        db.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ord,:row)",params!{"id"=>&account.id,"ord"=>ordinal as i32,"row"=>raw.to_string()}).unwrap();
        if account.id == std::env::var("ORDINARY_PET_GROWTH_TEST_OWNER").unwrap() {
            owner = Some(account);
        }
    }
    let account = owner.unwrap();
    let mut id = None;
    for (ordinal, raw) in initial["Characters"].as_array().unwrap().iter().enumerate() {
        let character: CharacterRecord = serde_json::from_value(raw.clone()).unwrap();
        db.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ord,:row)",params!{"id"=>character.id,"owner"=>&character.account_id,"slot"=>character.slot,"name"=>&character.name,"ord"=>ordinal as i32,"row"=>raw.to_string()}).unwrap();
        if character.account_id == account.id {
            assert!(id.replace(character.id).is_none());
        }
    }
    let id = id.unwrap();
    db.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:world WHERE singleton=1",params!{"rev"=>initial["Revision"].as_i64().unwrap(),"world"=>initial["Globals"].to_string()}).unwrap();
    for document in initial["Documents"].as_array().unwrap() {
        db.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:rev,:payload)",params!{"key"=>document["Key"].as_str().unwrap(),"rev"=>document["Revision"].as_i64().unwrap(),"payload"=>document["Payload"].to_string()}).unwrap();
    }
    let serial = source["Serial"].as_u64().unwrap();
    // The source alone creates both synthetic accounts before actual
    // commands. Never construct a live/real account or modify a selected
    // role during the current evolution case.
    let foreign = if evolution {
        let other = std::env::var("ORDINARY_PET_EVOLUTION_OTHER_OWNER").unwrap();
        assert_eq!(source["OtherOwner"], other);
        assert_ne!(other, account.id);
        assert!(
            other
                .strip_prefix("pgr_")
                .is_some_and(|v| { v.len() == 12 && v.bytes().all(|c| c.is_ascii_hexdigit()) })
        );
        assert_eq!(initial["Accounts"].as_array().unwrap().len(), 2);
        assert_eq!(initial["Characters"].as_array().unwrap().len(), 2);
        let foreign_id = u16::try_from(source["OtherRole"].as_u64().unwrap()).unwrap();
        assert_ne!(foreign_id, id);
        assert_eq!(read_row(&mut db, foreign_id).account_id, other);
        let foreign_account: String = db
            .exec_first(
                "SELECT snapshot_json FROM cn100_accounts WHERE account_id=:id",
                params! {"id"=>&other},
            )
            .unwrap()
            .unwrap();
        let foreign_row = read_row(&mut db, foreign_id);
        Some((other, foreign_id, foreign_account, foreign_row))
    } else {
        None
    };
    let check_foreign = |db: &mut Conn| {
        if let Some((other, foreign_id, expected_account, expected_row)) = &foreign {
            let actual_account: String = db
                .exec_first(
                    "SELECT snapshot_json FROM cn100_accounts WHERE account_id=:id",
                    params! {"id"=>other},
                )
                .unwrap()
                .unwrap();
            assert!(actual_account == *expected_account);
            assert!(read_row(db, *foreign_id) == *expected_row);
        }
    };
    let exact_evolution_pet = |db: &mut Conn| {
        let row = read_row(db, id);
        assert!(row.id == id && row.account_id == account.id);
        let state = row.state().unwrap();
        let pets = state["pet_inventory"].as_array().unwrap();
        assert_eq!(pets.len(), 1);
        assert_eq!(pets[0]["Serial"].as_u64(), Some(serial));
    };
    let physical = |db: &mut Conn| {
        let characters: Vec<(u16, String)> = db
            .query("SELECT character_id,snapshot_json FROM cn100_characters ORDER BY character_id")
            .unwrap();
        let accounts: Vec<(String, String)> = db
            .query("SELECT account_id,snapshot_json FROM cn100_accounts ORDER BY account_id")
            .unwrap();
        let documents: Vec<(String, i64, String)> = db
            .query(
                "SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",
            )
            .unwrap();
        let world: (i64, String) = db
            .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
            .unwrap()
            .unwrap();
        (characters, accounts, documents, world)
    };
    if evolution {
        exact_evolution_pet(&mut db);
        check_foreign(&mut db);
    }
    let pet = |db: &mut Conn| -> Value {
        read_row(db, id).state().unwrap()["pet_inventory"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["Serial"].as_u64() == Some(serial))
            .unwrap()
            .clone()
    };
    let artifact = |db: &mut Conn| -> Value {
        let row = read_row(db, id);
        let state = row.state().unwrap();
        let mut found = state["pet_inventory"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v["Serial"].as_u64() == Some(713));
        let original = found.next().unwrap().clone();
        assert!(found.next().is_none());
        assert_eq!(original["Item"], 2747170);
        original
    };
    let pair_owner = account.id.clone();
    let exact_pair = |db: &mut Conn| {
        let row = read_row(db, id);
        assert!(row.id == id && row.account_id == pair_owner);
        let state = row.state().unwrap();
        let raw = state["pet_inventory"].as_array().unwrap();
        assert_eq!(raw.len(), 2, "only the two original stored pet instances");
        let mut actual: Vec<_> = raw.iter().map(|p| p["Serial"].as_u64().unwrap()).collect();
        actual.sort_unstable();
        let mut original = [serial, 713];
        original.sort_unstable();
        assert_eq!(actual.as_slice(), original.as_slice());
    };
    let initial_artifact = if zero_artifact {
        exact_pair(&mut db);
        let original = artifact(&mut db);
        assert_eq!(original["Slot"], 162);
        Some(original)
    } else {
        None
    };
    if evolution {
        let initial_pet = pet(&mut db);
        assert_eq!(
            (
                initial_pet["Item"].as_u64(),
                initial_pet["Slot"].as_i64(),
                initial_pet["Level"].as_u64(),
                initial_pet["Exp"].as_u64()
            ),
            if let Some((_, adult, _, level, exp)) = batch_shape {
                (Some(adult), Some(0), Some(level - 1), Some(exp - 1))
            } else if evolution63006 {
                (Some(63000), Some(0), Some(19), Some(314))
            } else {
                (Some(63036), Some(0), Some(9), Some(70))
            }
        );
    } else {
        db.query_drop(
            "CREATE TABLE ordinary_pet_growth_attempts(marker INT NOT NULL) ENGINE=MyISAM",
        )
        .unwrap();
    }
    let clock = Arc::new(RealClock(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64,
        Instant::now(),
    ));
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let host = NativeGameServer::start_with_clock(
        listener,
        store,
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
    )
    .unwrap();
    if evolution {
        eprintln!("ordinary controlled pet evolution phase: auth");
    }
    let (mut peer, _) = connect_roster_peer(address, &auth, &account, clock.unix_millis().unwrap());
    if evolution {
        eprintln!("ordinary controlled pet evolution phase: current");
    }
    let mut paid = 0;
    let mut killed = 0;
    let mut growth = 0;
    let mut fault_attempts = 0;
    let mut worn = 0;
    let mut wear_before_entry = None;
    let mut avatar_return_detail: Option<Vec<u8>> = None;
    let mut avatar_stage = 0u8;
    let avatar_notice =
        |frame: &[u8], mode| packet_key(frame) == (0, 2) && frame.get(16) == Some(&mode);
    for step in source["Steps"].as_array().unwrap() {
        let name = step["Name"].as_str().unwrap();
        eprintln!("ordinary additional pet growth stage: {name}");
        let op = step["Opcode"].as_u64().unwrap() as u16;
        if evolution {
            exact_evolution_pet(&mut db);
            check_foreign(&mut db);
        }
        if evolution {
            assert!(
                pet(&mut db) == step["Before"],
                "source controlled pet before mismatch"
            );
        } else {
            assert_eq!(pet(&mut db), step["Before"], "{name}: original pet before");
        }
        if zero_artifact {
            exact_pair(&mut db);
            assert_eq!(
                artifact(&mut db),
                step["ArtifactBefore"],
                "{name}: original artifact before"
            );
        }
        if !evolution && name == "settle-1" {
            db.query_drop(format!("CREATE TRIGGER ordinary_pet_growth_write_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.pet_inventory[0].Exp') <> JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'$.pet_inventory[0].Exp') THEN INSERT INTO ordinary_pet_growth_attempts VALUES(1); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated pet growth save failure'; END IF; END")).unwrap();
        }
        let before = read_row(&mut db, id);
        if observed_wear && name == "entry-1" {
            wear_before_entry = Some(before.clone());
        }
        let repeated_before = (evolution && name == "settle-repeat").then(|| physical(&mut db));
        let avatar_probe = avatar_fallback
            && (matches!(name, "avatar-fallback-first" | "avatar-fallback-repeat")
                || (name == "town-ready" && avatar_stage == 2));
        if avatar_probe {
            let state = before.state().unwrap();
            for key in ["accepted_quests", "completed_quests"] {
                if let Some(quests) = state.get(key) {
                    assert!(
                        quests
                            .as_array()
                            .expect("ordinary private history")
                            .iter()
                            .all(|quest| quest.as_u64() != Some(29999))
                    );
                }
            }
        }
        let avatar_before = avatar_probe.then(|| physical(&mut db));
        let body = STANDARD.decode(step["Body"].as_str().unwrap()).unwrap();
        let evolution_settle = evolution && name == "settle-1";
        if evolution_settle {
            eprintln!("ordinary controlled pet evolution settle: response");
        }
        let frames = peer.command(op, &body);
        if avatar_fallback && name == "exit" {
            let mut details = frames.iter().filter(|f| avatar_notice(f, 1));
            avatar_return_detail =
                Some(details.next().expect("own returned detail")[16..].to_vec());
            assert!(details.next().is_none());
        }
        if let Some(expected) = avatar_before {
            assert!(
                physical(&mut db) == expected,
                "ordinary avatar fallback changed physical state"
            );
            if name == "avatar-fallback-first" {
                assert_eq!(avatar_stage, 0);
                assert_eq!(frames.len(), 2);
                assert!(avatar_notice(&frames[0], 1));
                assert!(
                    frames[0][16..]
                        == *avatar_return_detail
                            .as_deref()
                            .expect("own returned detail")
                );
                assert_eq!(packet_key(&frames[1]), (1, 31));
                assert!(
                    frames[1][16..] == [0, 20, 0],
                    "original absent quest refusal"
                );
                assert!(step["Frames"].as_array().is_some_and(Vec::is_empty));
            } else if name == "avatar-fallback-repeat" {
                assert_eq!(avatar_stage, 1);
                assert_eq!(frames.len(), 1);
                assert_eq!(packet_key(&frames[0]), (1, 31));
                assert!(
                    frames[0][16..] == [0, 20, 0],
                    "original absent quest refusal"
                );
                assert!(step["Frames"].as_array().is_some_and(Vec::is_empty));
            } else {
                assert_eq!(avatar_stage, 2);
                assert_eq!(frames.iter().filter(|f| avatar_notice(f, 0)).count(), 1);
                assert_eq!(frames.iter().filter(|f| avatar_notice(f, 1)).count(), 1);
            }
            avatar_stage += 1;
        }
        if evolution_settle {
            eprintln!("ordinary controlled pet evolution settle: growth-projection");
        }
        if !evolution && name == "settle-1" {
            db.query_drop("DROP TRIGGER ordinary_pet_growth_write_fault")
                .unwrap();
            fault_attempts = db
                .query_first::<u64, _>("SELECT COUNT(*) FROM ordinary_pet_growth_attempts")
                .unwrap()
                .unwrap();
            assert_eq!(
                fault_attempts, 1,
                "actual pet-only save must roll back once"
            );
        }
        if evolution {
            assert!(
                pet(&mut db) == step["After"],
                "source controlled pet after mismatch"
            );
        } else {
            assert_eq!(
                pet(&mut db),
                step["After"],
                "{name}: actual native pet instance and all original fields"
            );
        }
        if evolution {
            if evolution_settle {
                eprintln!("ordinary controlled pet evolution settle: physical-custody");
            }
            exact_evolution_pet(&mut db);
            check_foreign(&mut db);
            if matches!(name, "select" | "reselect") {
                assert_eq!(require(&frames, 1, 4)[0], 1);
            }
            if let Some(expected) = repeated_before {
                eprintln!("ordinary controlled pet evolution settle: repeat-snapshot");
                assert!(
                    physical(&mut db) == expected,
                    "repeat physical state changed"
                );
            }
        }
        if zero_artifact {
            exact_pair(&mut db);
            let original = artifact(&mut db);
            assert_eq!(
                original, step["ArtifactAfter"],
                "{name}: original artifact after"
            );
            let mut expected = initial_artifact.as_ref().unwrap().clone();
            if name == "existing-zero-artifact-wear" {
                assert_eq!(
                    require(&frames, 1, op)[0],
                    1,
                    "original ordinary artifact wear"
                );
                assert_eq!(worn, 0);
                worn += 1;
                assert_eq!(pet(&mut db)["Slot"], 1000);
                let stored = read_row(&mut db, id);
                let snapshot = stored.state().unwrap();
                assert_eq!(snapshot["pet_inventory"][0]["Serial"], serial);
            }
            if worn == 1 {
                expected["Slot"] = 1027.into();
            }
            assert_eq!(original, expected, "{name}: all artifact fields preserved");
        }
        if name == "existing-egg-hatch" || name == "existing-pet-wear" {
            assert_eq!(
                require(&frames, 1, op)[0],
                1,
                "{name}: actual legal acquisition"
            );
        }
        if name.starts_with("entry-") {
            assert_eq!(require(&frames, 1, 16)[0], 1);
            let after = read_row(&mut db, id);
            assert_eq!(
                before.state().unwrap()["fatigue"].as_i64().unwrap()
                    - after.state().unwrap()["fatigue"].as_i64().unwrap(),
                1,
                "actual paid entry"
            );
            assert_eq!(
                step["FatigueBefore"].as_i64().unwrap() - step["FatigueAfter"].as_i64().unwrap(),
                1
            );
            paid += 1;
        }
        if name == "kill" {
            assert!(
                frames.iter().any(|f| packet_key(f) == (0, 38)),
                "actual ordinary actor death"
            );
            killed += 1;
        }
        if name.starts_with("settle-") {
            if evolution_settle {
                eprintln!("ordinary controlled pet evolution settle: notice-presence");
            }
            let source_frames = step["Frames"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| STANDARD.decode(v.as_str().unwrap()).unwrap())
                .collect::<Vec<_>>();
            let original = source_frames.iter().position(|f| packet_key(f) == (0, 102));
            let actual = frames.iter().position(|f| packet_key(f) == (0, 102));
            if evolution_settle {
                eprintln!(
                    "ordinary controlled pet evolution growth: source={} native={}",
                    u8::from(original.is_some()),
                    u8::from(actual.is_some())
                );
            }
            assert_eq!(
                actual.is_some(),
                original.is_some(),
                "{name}: growth publication"
            );
            if let (Some(i), Some(j)) = (original, actual) {
                growth += 1;
                let count = if evolution {
                    assert_eq!(name, "settle-1");
                    9
                } else if name == "settle-3" {
                    3
                } else {
                    2
                };
                for offset in 0..count {
                    if evolution_settle {
                        eprintln!(
                            "ordinary controlled pet evolution notice: ordinal={offset} check=kind"
                        );
                    }
                    assert_eq!(
                        packet_key(&frames[j + offset]),
                        packet_key(&source_frames[i + offset]),
                        "{name}: pet notice order"
                    );
                    if evolution {
                        if observed_wear && evolution_settle && offset == 3 {
                            let (shape, non_durability, durability_diff) =
                                worn_combat_durability_observation(
                                    &source_frames[i + offset][16..],
                                    &frames[j + offset][16..],
                                );
                            eprintln!(
                                "ordinary controlled pet evolution worn: shape={} non_durability_equal={} durability_diff={}",
                                u8::from(shape),
                                u8::from(non_durability),
                                u8::from(durability_diff)
                            );
                        }
                        if evolution_settle {
                            eprintln!(
                                "ordinary controlled pet evolution notice: ordinal={offset} check=body"
                            );
                        }
                        if observed_wear && evolution_settle && offset == 3 {
                            verify_controlled_worn_combat_observation(
                                &source_frames[i + offset][16..],
                                &frames[j + offset][16..],
                                &step["WornDurability"],
                                wear_before_entry.as_ref().unwrap(),
                                &read_row(&mut db, id),
                                i64::try_from(clock.unix_millis().unwrap() / 1000).unwrap(),
                            );
                            eprintln!(
                                "NATIVE_ORDINARY_PET_EVOLUTION_WORN_PHYSICAL_PASS own_projection=1 current_durability=1 nonrandom_equal=1 wear_bound=1"
                            );
                        } else if observed_wear && evolution_settle && offset == 4 {
                            let source_weapon = &source_frames[i + offset][16..];
                            let native_weapon = &frames[j + offset][16..];
                            let is_weapon = |body: &[u8]| {
                                body.len() == 156
                                    && body[..3] == [3, 1, 0]
                                    && u16::from_le_bytes([body[3], body[4]]) == 12
                            };
                            let (shape, non_durability, durability_diff) =
                                worn_combat_durability_observation(source_weapon, native_weapon);
                            let (_, own_weapon) =
                                dof100_native_host::worn_inventory::ordinary_worn13_and_weapon14(
                                    &read_row(&mut db, id),
                                    i64::try_from(clock.unix_millis().unwrap() / 1000).unwrap(),
                                )
                                .unwrap();
                            let own_projection = native_weapon == own_weapon.as_slice();
                            eprintln!(
                                "ordinary controlled pet evolution weapon: shape={} non_durability_equal={} durability_diff={} own_projection={}",
                                u8::from(
                                    shape && is_weapon(source_weapon) && is_weapon(native_weapon)
                                ),
                                u8::from(non_durability),
                                u8::from(durability_diff),
                                u8::from(own_projection)
                            );
                            assert!(
                                shape
                                    && is_weapon(source_weapon)
                                    && is_weapon(native_weapon)
                                    && non_durability
                                    && own_projection,
                                "original weapon nonrandom/own projection mismatch"
                            );
                            assert!(
                                worn_main_weapon(&source_frames[i + 3][16..])
                                    == Some(&source_weapon[3..])
                                    && worn_main_weapon(&frames[j + 3][16..])
                                        == Some(&native_weapon[3..]),
                                "actual weapon does not retain its own verified worn slot/field values"
                            );
                            eprintln!(
                                "NATIVE_ORDINARY_PET_EVOLUTION_WEAPON_PHYSICAL_PASS own_projection=1 nonrandom_equal=1 wear_bound=1"
                            );
                        } else if observed_wear && evolution_settle && offset == 6 {
                            mode1_owned_wear(
                                &source_frames[i + offset][16..],
                                &frames[j + offset][16..],
                                &source_frames[i + 3][16..],
                                &frames[j + 3][16..],
                                &step["WornDurability"],
                            );
                            eprintln!(
                                "NATIVE_ORDINARY_PET_EVOLUTION_MODE1_PHYSICAL_PASS own_projection=1 nonrandom_equal=1 wear_bound=1"
                            );
                        } else {
                            assert!(
                                frames[j + offset][16..] == source_frames[i + offset][16..],
                                "source controlled pet notice mismatch"
                            );
                        }
                    } else {
                        assert_eq!(
                            &frames[j + offset][16..],
                            &source_frames[i + offset][16..],
                            "{name}: actual source pet notice"
                        );
                    }
                }
            }
            if name != "settle-repeat" {
                if evolution_settle {
                    eprintln!("ordinary controlled pet evolution settle: normal-result");
                }
                assert!(
                    frames.iter().any(|f| packet_key(f) == (0, 35)),
                    "actual normal result retained"
                );
            }
        }
        if name == "exit" {
            assert_eq!(require(&frames, 1, 42)[0], 1);
        }
    }
    assert_eq!(
        (paid, killed, growth, fault_attempts),
        if evolution {
            (1, 32, 1, 0)
        } else {
            (3, 96, 2, 1)
        }
    );
    assert_eq!(worn, usize::from(zero_artifact));
    if avatar_fallback {
        assert_eq!(avatar_stage, 3);
        println!(
            "NATIVE_C31_AVATAR_FALLBACK_PASS exit=1 first-detail=1 repeat-detail=0 rejected=2 zero-write=2 later-ready=1 no-task-change=true"
        );
    }
    if zero_artifact {
        let mut expected = initial_artifact.unwrap();
        expected["Slot"] = 1027.into();
        assert_eq!(artifact(&mut db), expected);
        println!(
            "NATIVE_ORDINARY_ZERO_ARTIFACT_TCP_PASS worn=1 rate=0 paid=3 kills=96 pet-exp=2 rollback=1"
        );
    }
    if evolution {
        eprintln!("ordinary controlled pet evolution phase: final");
        eprintln!("ordinary controlled pet evolution settle: final-state");
    }
    let final_pet = pet(&mut db);
    assert_eq!(
        (
            final_pet["Item"].as_u64(),
            final_pet["Slot"].as_i64(),
            final_pet["Serial"].as_u64(),
            final_pet["Exp"].as_u64(),
            final_pet["Level"].as_u64()
        ),
        if evolution {
            if let Some((_, _, target, level, exp)) = batch_shape {
                (
                    Some(target),
                    Some(1000),
                    Some(serial),
                    Some(exp),
                    Some(level),
                )
            } else if evolution63006 {
                (Some(63001), Some(1000), Some(serial), Some(315), Some(20))
            } else {
                (Some(63037), Some(1000), Some(serial), Some(71), Some(10))
            }
        } else {
            (Some(adult), Some(1000), Some(serial), Some(2), Some(2))
        }
    );
    if !evolution {
        db.query_drop("DROP TABLE ordinary_pet_growth_attempts")
            .unwrap();
    }
    drop(peer);
    host.stop();
    if evolution {
        check_foreign(&mut db);
        if let Some((egg, adult, target, level, exp)) = batch_shape {
            println!(
                "NATIVE_ORDINARY_PET_EVOLUTION_BATCH_PASS egg={egg} adult={adult} target={target} synthetic_prior=1 paid=1 kills=32 evolved=1 level={level} exp={exp} notices=9 repeat_zero_write=1 reselect=1 same_serial=1 other_unchanged=1"
            );
        } else if evolution63006 {
            println!(
                "NATIVE_ORDINARY_PET_EVOLUTION_63006_PASS synthetic_prior=1 paid=1 kills=32 evolved=1 level=20 exp=315 notices=9 repeat_zero_write=1 reselect=1 same_serial=1 other_unchanged=1"
            );
        } else {
            println!(
                "NATIVE_ORDINARY_PET_EVOLUTION_CONTROLLED_PASS synthetic_prior=1 paid=1 kills=32 evolved=1 notices=9 repeat_zero_write=1 reselect=1 same_serial=1 other_unchanged=1"
            );
        }
    } else {
        println!(
            "NATIVE_ORDINARY_ADDITIONAL_PET_GROWTH_TCP_PASS adult={adult} paid=3 kills=96 pet-exp=2 pet-level=2 rollback=1"
        );
    }
}
