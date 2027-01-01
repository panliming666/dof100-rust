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
        Self {
            path: dir.join("activities.json"),
        }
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
    ActivityEntry {
        id,
        name: name.to_owned(),
        enabled,
        start_utc: None,
        end_utc: None,
    }
}

#[test]
fn reads_missing_configuration_without_creating_it_and_preserves_defaults() {
    let fixture = Fixture::new();
    let actual = fixture.control().read().unwrap();
    assert_eq!(actual.revision, 0);
    assert!(!actual.master_enabled);
    let ids = actual
        .events
        .iter()
        .map(|event| event.id)
        .collect::<Vec<_>>();
    assert_eq!(
        ids,
        [
            368, 389, 427, 601, 615, 851, 2107, 2208, 2347, 2365, 2370, 2483, 2484, 2520, 2535,
            2552, 2557, 2615, 2636, 4171, 4180, 4181, 4182, 4188, 10003, 320, 313, 143, 2403, 2637,
            2631, 2646,
        ]
    );
    assert!(!actual.enabled(368));
    assert!(
        actual
            .events
            .iter()
            .find(|event| event.id == 368)
            .unwrap()
            .enabled
    );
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
    })
    .to_string();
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
    let next = control
        .update(5, true, &[update, entry(60000, "新配置", false)])
        .unwrap();
    assert_eq!(next.revision, 6);
    let weekly = next.events.iter().find(|event| event.id == 2208).unwrap();
    assert_eq!(weekly.name, "累计签到");
    assert_eq!(weekly.start_utc.as_deref(), Some(old_start));
    assert_eq!(weekly.end_utc.as_deref(), Some(old_end));
    assert!(next.events.windows(2).all(|pair| pair[0].id < pair[1].id));
    assert!(next.enabled(2208));
    assert_eq!(
        next.anchor(2208, (2_000_000_000, 0)).unwrap(),
        (1_704_038_400, 0)
    );
    assert_eq!(next.anchor(2208, (1_000_000_000, 0)).unwrap(), (0, 0));
    assert_eq!(fixture.control().read().unwrap(), next);
    let original = fs::read(&fixture.path).unwrap();
    assert_eq!(
        fixture.control().update(5, false, &[]).unwrap_err().kind(),
        ErrorKind::AlreadyExists
    );
    assert_eq!(fs::read(&fixture.path).unwrap(), original);
    assert_eq!(
        fs::read_dir(fixture.path.parent().unwrap())
            .unwrap()
            .count(),
        1
    );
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
    assert!(
        control
            .update(1, true, &[entry(1, "x", true), entry(1, "x", false)])
            .is_err()
    );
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
    assert_eq!(
        fixture.control().read().unwrap(),
        source_snapshot("Initial")
    );
    assert!(!fixture.path.exists());
    assert_eq!(source["NoInitialWrite"], true);

    let legacy = source["Legacy"].as_str().unwrap();
    fixture.write(legacy);
    assert_eq!(
        fixture.control().read().unwrap(),
        source_snapshot("Migrated")
    );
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
    assert_eq!(
        fixture.control().read().unwrap(),
        source_snapshot("Reopened")
    );
    assert!(fixture.control().update(17, false, &[]).is_err());
    assert!(
        fixture
            .control()
            .update(18, false, &[entry(1, " ", true)])
            .is_err()
    );
    assert_eq!(source["StaleRejected"], true);
    assert_eq!(source["InvalidRejected"], true);
    assert_eq!(fs::read_to_string(&fixture.path).unwrap(), persisted);
    println!("ACTIVITY_CONTROL_CSHARP_PARITY_PASS");
}

#[test]
fn authorized_local_cli_reads_and_updates_file_without_starting_services() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let fixture = Fixture::new();
    let command = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_dof100-native-host"));
        cmd.env_clear();
        cmd.env("DNF100_ACTIVITIES_FILE", &fixture.path);
        cmd
    };
    let read = command().arg("--activities-read").output().unwrap();
    assert!(
        read.status.success(),
        "{}",
        String::from_utf8_lossy(&read.stderr)
    );
    let current: ActivitySnapshot = serde_json::from_slice(&read.stdout).unwrap();
    assert_eq!(current.revision, 0);
    assert!(!fixture.path.exists());
    let apply = |revision: &str, body: &serde_json::Value| {
        let mut child = command()
            .args(["--activities-update", revision])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(body.to_string().as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    };
    let updated = apply(
        "0",
        &json!({
            "MasterEnabled": true,
            "Changes": [{"Id": 601, "Name": "像素勇士大创造", "Enabled": true}]
        }),
    );
    assert!(
        updated.status.success(),
        "{}",
        String::from_utf8_lossy(&updated.stderr)
    );
    let next: ActivitySnapshot = serde_json::from_slice(&updated.stdout).unwrap();
    assert_eq!(next.revision, 1);
    assert!(next.enabled(601));
    assert_eq!(fixture.control().read().unwrap(), next);

    let saved = fs::read(&fixture.path).unwrap();
    assert!(
        !apply("0", &json!({"MasterEnabled": false, "Changes": []}))
            .status
            .success()
    );
    // This mixed enabled Journey profile is unsupported. Preflight must
    // reject it without changing the existing operator file.
    assert!(
        !apply(
            "1",
            &json!({"MasterEnabled": true, "Changes": [
                {"Id": 389, "Name": "与土罐携手·阿拉德流浪之旅", "Enabled": true}
            ]})
        )
        .status
        .success()
    );
    assert_eq!(fs::read(&fixture.path).unwrap(), saved);
    assert_eq!(
        fs::read_dir(fixture.path.parent().unwrap())
            .unwrap()
            .count(),
        1
    );

    let without_path = Command::new(env!("CARGO_BIN_EXE_dof100-native-host"))
        .env_clear()
        .arg("--activities-read")
        .output()
        .unwrap();
    assert!(!without_path.status.success());
}

#[test]
fn original_read_only_anchor_compares_equal_instants_at_tick_precision() {
    // Detached local configuration description only. Do not read or
    // update an operator file, enable any activity, or change a clock.
    let raw = json!({
        "Revision": 9,
        "MasterEnabled": false,
        "Events": [
            {"Id": 2208, "Name": "observed-A", "Enabled": false,
             "StartUtc": "2020-01-01T08:00:00.0000001+08:00"},
            {"Id": 2347, "Name": "observed-B", "Enabled": false,
             "StartUtc": "2020-01-01T00:00:00.0000001Z"},
            {"Id": 2370, "Name": "observed-C", "Enabled": false}
        ]
    });
    let observed = ActivitySnapshot::parse(&raw.to_string()).unwrap();
    let before = observed.clone();
    let exact = (1_577_836_800, 1);
    for id in [2208, 2347] {
        assert_eq!(observed.anchor(id, (exact.0, 0)).unwrap(), (0, 0));
        assert_eq!(observed.anchor(id, exact).unwrap(), exact);
        assert_eq!(observed.anchor(id, (exact.0, 2)).unwrap(), exact);
    }
    assert_eq!(observed.anchor(2370, exact).unwrap(), (0, 0));
    assert_eq!(observed.anchor(0, exact).unwrap(), (0, 0));
    assert_eq!(observed, before);
}

#[test]
fn original_read_only_config_numeric_and_utf16_bounds() {
    // All descriptions remain dormant. No operator file, configuration
    // update, event activation, or actual service is involved.
    let name_at_limit = "😀".repeat(40); // 80 UTF-16 code units.
    let name_over_limit = format!("{name_at_limit}A");
    let doc = |revision: i64, entries: Vec<serde_json::Value>| {
        json!({"Revision":revision,"MasterEnabled":false,"Events":entries}).to_string()
    };
    let row = |id: i64, name: &str| json!({"Id":id,"Name":name,"Enabled":false});
    let known = ActivitySnapshot::parse(&doc(i64::MAX, vec![row(65535, &name_at_limit)])).unwrap();
    assert_eq!(known.revision, i64::MAX);
    assert_eq!(known.events[0].id, u16::MAX);
    assert_eq!(known.events[0].name, name_at_limit);
    assert!(ActivitySnapshot::parse(&doc(0, vec![row(65536, "x")])).is_err());
    assert!(ActivitySnapshot::parse(&doc(0, vec![row(-1, "x")])).is_err());
    assert!(ActivitySnapshot::parse(&doc(0, vec![row(1, &name_over_limit)])).is_err());
    let entries = |count: i64| (1..=count).map(|id| row(id, "x")).collect();
    assert_eq!(
        ActivitySnapshot::parse(&doc(0, entries(256)))
            .unwrap()
            .events
            .len(),
        256
    );
    assert!(ActivitySnapshot::parse(&doc(0, entries(257))).is_err());
}
