//! Local operator activity configuration (A-001..A-003).
//!
//! The configuration file is local and access is controlled by the process's
//! filesystem permissions. This module is not a remote management endpoint.
//! It deliberately does not advertise or enable unimplemented game handlers.
//! Source behavior: ActivityControl.cs at 68d38fb.
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct ActivityEntry {
    pub id: u16,
    pub name: String,
    pub enabled: bool,
    #[serde(default)]
    pub start_utc: Option<String>,
    #[serde(default)]
    pub end_utc: Option<String>,
}

impl ActivityEntry {
    fn new(id: u16, name: &str, enabled: bool) -> Self {
        Self {
            id,
            name: name.to_owned(),
            enabled,
            start_utc: None,
            end_utc: None,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct ActivitySnapshot {
    pub revision: i64,
    pub master_enabled: bool,
    pub events: Vec<ActivityEntry>,
}

fn bad(reason: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

fn parse_date(value: Option<&str>) -> io::Result<Option<(i64, u32)>> {
    value
        .map(|raw| {
            crate::journey_schedule::parse_offset(raw)
                .ok_or_else(|| bad("invalid activity timestamp"))
        })
        .transpose()
}

fn validate(entries: &[ActivityEntry]) -> io::Result<()> {
    let mut ids = BTreeSet::new();
    if entries.len() > 256 {
        return Err(bad("too many activities"));
    }
    for entry in entries {
        if entry.id == 0
            || !ids.insert(entry.id)
            || entry.name.trim().is_empty()
            || entry.name.encode_utf16().count() > 80
        {
            return Err(bad("invalid activity ID or name"));
        }
        let start = parse_date(entry.start_utc.as_deref())?;
        let end = parse_date(entry.end_utc.as_deref())?;
        if matches!((start, end), (Some(a), Some(b)) if a >= b) {
            return Err(bad("activity start must precede end"));
        }
    }
    Ok(())
}
impl ActivitySnapshot {
    /// Parse and validate the stored representation without altering its
    /// contents. Existing specialized activity readers can use this as a
    /// common validation step without enabling an unsupported operation.
    pub fn parse(raw: &str) -> io::Result<Self> {
        let snapshot: Self =
            serde_json::from_str(raw).map_err(|_| bad("invalid activity configuration"))?;
        snapshot.validate()?;
        Ok(snapshot)
    }

    fn validate(&self) -> io::Result<()> {
        if self.revision < 0 {
            return Err(bad("invalid activity revision"));
        }
        validate(&self.events)
    }

    pub(crate) fn initial() -> Self {
        let events = [
            (368, "升级加速作战", true),
            (389, "与土罐携手·阿拉德流浪之旅", false),
            (427, "奇迹缝纫机", false),
            (601, "像素勇士大创造", false),
            (615, "土罐的特别袖珍罐商店", false),
            (851, "升级加速作战·任务奖励", true),
            (2107, "刃影之歌", false),
            (2208, "累计签到", false),
            (2347, "消暑果汁机", false),
            (2365, "骑士大竞猜", false),
            (2370, "赛丽亚的花篮", false),
            (2483, "DNF优享礼遇特权·主入口", true),
            (2484, "DNF优享礼遇特权", true),
            (2520, "阿拉德探险记", false),
            (2535, "云上长安战未央", true),
            (2552, "冥域时空", true),
            (2557, "飞空艇传说", false),
            (2615, "每周任务", false),
            (2636, "土罐的笔记本", false),
            (4171, "命运抉择Ⅱ：混沌的余响", false),
            (4180, "精灵战歌", false),
            (4181, "精灵宝戒", false),
            (4182, "精灵传说·世界树", false),
            (4188, "精灵之森大冒险", false),
        ]
        .into_iter()
        .map(|(id, name, enabled)| ActivityEntry::new(id, name, enabled))
        .collect();
        Self {
            revision: 0,
            master_enabled: false,
            events,
        }
    }

    fn migrate(&mut self) -> io::Result<()> {
        // Only fill missing entries; configured switches, dates and names
        // survive except for the two exact, known legacy aliases.
        let old_online = self
            .events
            .iter()
            .any(|entry| entry.id == 2347 && entry.enabled);
        for (id, name, enabled) in [
            (10003, "周年庆世界树城镇与任务", false),
            (320, "合金战士初上阵", false),
            (313, "累积在线得好礼", old_online),
            (2107, "成长加速作战", false),
            (2520, "阿拉德探险记", false),
            (143, "袖珍罐碎片不要扔", false),
            (2403, "黄金之沙 神秘之瞳", true),
            (2637, "萌萌熊猫对对胖", false),
            (2631, "魂·异界 - 彼方次元", false),
            (2646, "圣域降临", false),
        ] {
            if self.events.len() < 256 && !self.events.iter().any(|entry| entry.id == id) {
                self.events.push(ActivityEntry::new(id, name, enabled));
            }
        }
        for entry in &mut self.events {
            match (entry.id, entry.name.as_str()) {
                (2347, "在线福利") => entry.name = "消暑果汁机".into(),
                (2107, "刃影之歌") => entry.name = "成长加速作战".into(),
                _ => {}
            }
        }
        self.validate()
    }

    /// Historically recorded timestamps are not generic switches. Managed
    /// activities use their own period/anchor rules in addition to this gate.
    pub fn enabled(&self, id: u16) -> bool {
        self.master_enabled
            && self
                .events
                .iter()
                .any(|entry| entry.id == id && entry.enabled)
    }

    /// Compute the original rotation anchor; future or absent anchors use
    /// the Unix epoch. The timestamp tuple retains .NET's 100 ns precision.
    pub fn anchor(&self, id: u16, now: (i64, u32)) -> io::Result<(i64, u32)> {
        let start = self
            .events
            .iter()
            .find(|entry| entry.id == id)
            .and_then(|entry| entry.start_utc.as_deref());
        Ok(parse_date(start)?
            .filter(|from| *from <= now)
            .unwrap_or((0, 0)))
    }

    fn changed(
        &self,
        revision: i64,
        master_enabled: bool,
        changes: &[ActivityEntry],
    ) -> io::Result<Self> {
        if revision != self.revision {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "activity revision conflict",
            ));
        }
        validate(changes)?;
        let mut map = self
            .events
            .iter()
            .cloned()
            .map(|entry| (entry.id, entry))
            .collect::<BTreeMap<_, _>>();
        for mut change in changes.iter().cloned() {
            change.name = change.name.trim().into();
            if let Some(old) = map.get(&change.id) {
                // Legacy date ranges are historical and fixed rotation anchors.
                change.start_utc = old.start_utc.clone();
                change.end_utc = old.end_utc.clone();
            }
            map.insert(change.id, change);
        }
        let result = Self {
            revision: self
                .revision
                .checked_add(1)
                .ok_or_else(|| bad("activity revision overflow"))?,
            master_enabled,
            events: map.into_values().collect(),
        };
        result.validate()?;
        Ok(result)
    }
}

/// Local, on-disk operator configuration. Reads do not create or rewrite
/// files. An update locks the file, re-reads its current revision, and
/// publishes only by a same-directory atomic rename after durable write.
pub struct ActivityControl {
    path: PathBuf,
}

impl ActivityControl {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn read(&self) -> io::Result<ActivitySnapshot> {
        let mut snapshot = match fs::read_to_string(&self.path) {
            Ok(raw) => ActivitySnapshot::parse(&raw)?,
            Err(err) if err.kind() == io::ErrorKind::NotFound => ActivitySnapshot::initial(),
            Err(err) => return Err(err),
        };
        snapshot.migrate()?;
        Ok(snapshot)
    }

    // The caller must be an authorized local operator. No network-facing
    // endpoint should call this method without its own authorization check.
    pub fn update(
        &self,
        revision: i64,
        master_enabled: bool,
        changes: &[ActivityEntry],
    ) -> io::Result<ActivitySnapshot> {
        self.update_validated(revision, master_enabled, changes, |_| Ok(()))
    }

    /// The local administration entry point can preflight host support
    /// constraints before publishing any proposed configuration.
    pub fn update_validated(
        &self,
        revision: i64,
        master_enabled: bool,
        changes: &[ActivityEntry],
        validate_host: impl FnOnce(&ActivitySnapshot) -> io::Result<()>,
    ) -> io::Result<ActivitySnapshot> {
        let parent = self
            .path
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent)?;
        let lock_path = self.path.with_extension("activity.lock");
        let _lock = WorkFile::create(lock_path)?;
        let current = self.read()?;
        let next = current.changed(revision, master_enabled, changes)?;
        validate_host(&next)?;
        let raw =
            serde_json::to_vec_pretty(&next).map_err(|_| bad("activity serialization failed"))?;
        // The lock is held for the entirety of this operation. The unique
        // temporary name also guards against stale files after interruption.
        let mut nonce = [0u8; 16];
        getrandom::fill(&mut nonce)
            .map_err(|_| io::Error::other("cannot allocate temporary activity file"))?;
        let suffix = nonce.iter().map(|v| format!("{v:02x}")).collect::<String>();
        let mut temp =
            WorkFile::create(self.path.with_extension(format!("activity.{suffix}.tmp")))?;
        temp.file.write_all(&raw)?;
        temp.file.sync_all()?;
        fs::rename(&temp.path, &self.path)?;
        temp.remove_on_drop = false;
        Ok(next)
    }
}

struct WorkFile {
    path: PathBuf,
    file: fs::File,
    remove_on_drop: bool,
}
impl WorkFile {
    fn create(path: PathBuf) -> io::Result<Self> {
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        Ok(Self {
            path,
            file,
            remove_on_drop: true,
        })
    }
}
impl Drop for WorkFile {
    fn drop(&mut self) {
        if self.remove_on_drop {
            let _ = fs::remove_file(&self.path);
        }
    }
}
