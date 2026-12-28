use dof100_native_host::{
    activity_control::{ActivityControl, ActivityEntry, ActivitySnapshot},
    journey_schedule::JourneySchedule,
};
use serde_json::json;
use std::{
    fs,
    io::ErrorKind,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

static TEST_ID: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    path: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let id = TEST_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("dof100-activity-{}-{id}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self { path: dir.join("activities.json") }
    }

    fn write(&self, raw: &str) {
        fs::write(&self.path, raw).unwrap();
    }

    fn control(&self) -> ActivityControl {
        ActivityControl::new(self.path.clone())
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.path.parent().unwrap());
    }
}
fn entry(id: u16, name: &str, enabled: bool) -> ActivityEntry {
    ActivityEntry { id, name: name.to_owned(), enabled, start_utc: None, end_utc: None }
}

#[test]
fn reads_missing_configuration_without_creating_it_and_preserves_defaults() {
    let fixture = Fixture::new();
    let actual = fixture.control().read().unwrap();
    assert_eq!(actual.revision, 0);
    assert!(!actual.master_enabled);
    let ids = actual.events.iter().map(|event| event.id).collect::<Vec<_>>();
    assert_eq!(ids, [
        368, 389, 427, 601, 615, 851, 2107, 2208, 2347, 2365, 2370, 2483, 2484,
        2520, 2535, 2552, 2557, 2615, 2636, 4171, 4180, 4181, 4182, 4188,
        10003, 320, 313, 143, 2403, 2637, 2631, 2646,
    ]);
    assert!(!actual.enabled(368));
    assert!(actual.events.iter().find(|event| event.id == 368).unwrap().enabled);
    assert!(!fixture.path.exists());
}

#[test]
fn migrates_legacy_entries_without_rewriting_or_overriding_configuration() {
    let fixture = Fixture::new();
    let raw = json!({
        "Revision": 17, "MasterEnabled": true, "Events": [
            {"Id": 2347, "Name": "在线福利", "Enabled": true},
            {"Id": 2107, "Name": "刃影之歌", "Enabled": false},
            {"Id": 320, "Name": "自定义名称", "Enabled": true},
            {"Id": 2403, "Name": "既有祈愿", "Enabled": false},
        ]
    }).to_string();
    fixture.write(&raw);
    let snapshot = fixture.control().read().unwrap();
    assert_eq!(snapshot.revision, 17);
    assert!(snapshot.enabled(313));
    assert!(snapshot.enabled(320));
    assert!(!snapshot.enabled(2107));
    assert!(!snapshot.enabled(2403));
    assert_eq!(snapshot.events[0].name, "消暑果汁机");
    assert_eq!(snapshot.events[1].name, "成长加速作战");
    assert_eq!(snapshot.events[2].name, "自定义名称");
    assert_eq!(fs::read_to_string(&fixture.path).unwrap(), raw);
}

#[test]
fn commits_revision_checked_changes_and_preserves_historical_dates() {
    let fixture = Fixture::new();
    let old_start = "2024-01-01T00:00:00+08:00";
    let old_end = "2024-02-01T00:00:00+08:00";
    fixture.write(&json!({"Revision": 5, "MasterEnabled": false, "Events": [
        {"Id": 2208, "Name": "累计签到", "Enabled": false, "StartUtc": old_start, "EndUtc": old_end}
    ]}).to_string());
    let mut update = entry(2208, "  累计签到  ", true);
    update.start_utc = Some("2026-01-01T00:00:00Z".into());
    update.end_utc = Some("2026-02-01T00:00:00Z".into());
    let control = fixture.control();
    let next = control.update(5, true, &[update, entry(60000, "新配置", false)]).unwrap();
    assert_eq!(next.revision, 6);
    let weekly = next.events.iter().find(|event| event.id == 2208).unwrap();
    assert_eq!(weekly.name, "累计签到");
    assert_eq!(weekly.start_utc.as_deref(), Some(old_start));
    assert_eq!(weekly.end_utc.as_deref(), Some(old_end));
    assert!(next.events.windows(2).all(|pair| pair[0].id < pair[1].id));
    assert!(next.enabled(2208));
    assert_eq!(next.anchor(2208, (2_000_000_000, 0)).unwrap(), (1_704_038_400, 0));
    assert_eq!(next.anchor(2208, (1_000_000_000, 0)).unwrap(), (0, 0));
    assert_eq!(fixture.control().read().unwrap(), next);
    let original = fs::read(&fixture.path).unwrap();
    assert_eq!(fixture.control().update(5, false, &[]).unwrap_err().kind(), ErrorKind::AlreadyExists);
    assert_eq!(fs::read(&fixture.path).unwrap(), original);
    assert_eq!(fs::read_dir(fixture.path.parent().unwrap()).unwrap().count(), 1);
}

#[test]
fn rejects_malformed_configuration_at_load_and_rolls_back_invalid_updates() {
    let invalid = [
        json!({"Revision": -1, "MasterEnabled": true, "Events": []}),
        json!({"Revision": 0, "MasterEnabled": true, "Events": [{"Id": 0, "Name": "x", "Enabled": true}]}),
        json!({"Revision": 0, "MasterEnabled": true, "Events": [{"Id": 1, "Name": "x", "Enabled": true}, {"Id": 1, "Name": "y", "Enabled": false}]}),
        json!({"Revision": 0, "MasterEnabled": false, "Events": [{"Id": 1, "Name": " ", "Enabled": false}]}),
        json!({"Revision": 0, "MasterEnabled": false, "Events": [{"Id": 1, "Name": "x", "Enabled": false, "StartUtc": "2024-02-30T00:00:00Z"}]}),
        json!({"Revision": 0, "MasterEnabled": false, "Events": [{"Id": 1, "Name": "x", "Enabled": false, "StartUtc": "2024-02-01T08:00:00+08:00", "EndUtc": "2024-02-01T00:00:00Z"}]}),
    ];
    for doc in invalid {
        let raw = doc.to_string();
        assert!(ActivitySnapshot::parse(&raw).is_err(), "{raw}");
        assert!(JourneySchedule::from_shared_json(&raw).is_err(), "{raw}");
    }
    let fixture = Fixture::new();
    let control = fixture.control();
    control.update(0, false, &[]).unwrap();
    let original = fs::read(&fixture.path).unwrap();
    assert!(control.update(1, true, &[entry(1, " ", true)]).is_err());
    assert!(control.update(1, true, &[entry(1, "x", true), entry(1, "x", false)]).is_err());
    assert_eq!(fs::read(&fixture.path).unwrap(), original);
}

#[test]
fn concurrent_local_writers_cannot_replace_one_anothers_changes() {
    let fixture = Fixture::new();
    let control = fixture.control();
    control.update(0, false, &[]).unwrap();
    let second = fixture.control();
    let barrier = std::sync::Barrier::new(2);
    let (a, b) = std::thread::scope(|scope| {
        let first = scope.spawn(|| {
            barrier.wait();
            control.update(1, true, &[entry(2208, "累计签到", true)])
        });
        barrier.wait();
        let b = second.update(1, true, &[entry(389, "与土罐携手·阿拉德流浪之旅", true)]);
        (first.join().unwrap(), b)
    });
    assert_ne!(a.is_ok(), b.is_ok());
    let next = fixture.control().read().unwrap();
    assert_eq!(next.revision, 2);
    assert_ne!(next.enabled(2208), next.enabled(389));
}

#[test]
#[ignore = "actual C# activity configuration; GitHub Actions only"]
fn actual_csharp_activity_control_read_update_and_reopen() {
    let path = std::env::var("CSHARP_ACTIVITY_CONTROL_JSON").unwrap();
    let source: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let fixture = Fixture::new();
    let source_snapshot = |field: &str| -> ActivitySnapshot {
        serde_json::from_value(source[field].clone()).unwrap()
    };
    assert_eq!(fixture.control().read().unwrap(), source_snapshot("Initial"));
    assert!(!fixture.path.exists());
    assert_eq!(source["NoInitialWrite"], true);

    let legacy = source["Legacy"].as_str().unwrap();
    fixture.write(legacy);
    assert_eq!(fixture.control().read().unwrap(), source_snapshot("Migrated"));
    assert_eq!(fs::read_to_string(&fixture.path).unwrap(), legacy);
    assert_eq!(source["NoMigrationWrite"], true);

    let changes: Vec<ActivityEntry> = serde_json::from_value(source["Changes"].clone()).unwrap();
    let next = fixture.control().update(17, true, &changes).unwrap();
    assert_eq!(next, source_snapshot("Next"));
    let persisted = fs::read_to_string(&fixture.path).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&persisted).unwrap(),
        serde_json::from_str::<serde_json::Value>(source["Persisted"].as_str().unwrap()).unwrap()
    );
    assert_eq!(fixture.control().read().unwrap(), source_snapshot("Reopened"));
    assert!(fixture.control().update(17, false, &[]).is_err());
    assert!(fixture.control().update(18, false, &[entry(1, " ", true)]).is_err());
    assert_eq!(source["StaleRejected"], true);
    assert_eq!(source["InvalidRejected"], true);
    assert_eq!(fs::read_to_string(&fixture.path).unwrap(), persisted);
    println!("ACTIVITY_CONTROL_CSHARP_PARITY_PASS");
}
