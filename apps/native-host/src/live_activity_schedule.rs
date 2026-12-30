//! Runtime view for the existing supported activities. A local operator file
//! can change without reconnecting players; only a validated supported
//! snapshot is ever made visible or used by the existing reward handlers.
use crate::journey_schedule::JourneySchedule;
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::Mutex,
};

const CONFIG_LIMIT: u64 = 1_048_576;

fn read_profile(path: &Path) -> io::Result<JourneySchedule> {
    let mut file = fs::File::open(path)?;
    let mut raw = String::new();
    file.by_ref()
        .take(CONFIG_LIMIT + 1)
        .read_to_string(&mut raw)?;
    if raw.len() as u64 > CONFIG_LIMIT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "activity configuration exceeds size limit",
        ));
    }
    JourneySchedule::from_shared_json(&raw)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveActivityView {
    pub schedule: JourneySchedule,
    /// Changes even on invalid/rollback transitions; session time samples
    /// must never join two distinct configuration intervals.
    pub generation: u64,
    pub rejected: bool,
}
struct State {
    last_valid: JourneySchedule,
    view: LiveActivityView,
}

pub struct LiveActivitySchedule {
    source: Option<PathBuf>,
    state: Mutex<State>,
}
impl LiveActivitySchedule {
    pub fn new(
        source: Option<PathBuf>,
        override_profile: Option<JourneySchedule>,
    ) -> io::Result<Self> {
        // Fixed fixture/test overrides keep their original semantics.
        let source = if override_profile.is_some() {
            None
        } else {
            source
        };
        let initial = if let Some(profile) = override_profile {
            profile
        } else if let Some(path) = source.as_deref() {
            match read_profile(path) {
                Ok(profile) => profile,
                Err(error) if error.kind() == io::ErrorKind::NotFound => JourneySchedule::default(),
                Err(error) => return Err(error),
            }
        } else {
            JourneySchedule::default()
        };
        let view = LiveActivityView {
            schedule: initial.clone(),
            generation: 0,
            rejected: false,
        };
        Ok(Self {
            source,
            state: Mutex::new(State {
                last_valid: initial,
                view,
            }),
        })
    }
    /// Read the stable activity view during an already serialized command.
    /// A poisoned cache is closed rather than granting an activity.
    pub fn current(&self) -> JourneySchedule {
        self.state
            .lock()
            .map(|state| state.view.schedule.clone())
            .unwrap_or_default()
    }
    /// Reload at the host's command boundary, never during a multi-stage
    /// durable operation. A bad, missing-after-activation or stale revision
    /// fails closed until a valid operator snapshot is present.
    pub fn refresh(&self) -> io::Result<LiveActivityView> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| io::Error::other("activity schedule lock"))?;
        let Some(path) = self.source.as_deref() else {
            return Ok(state.view.clone());
        };
        let candidate = match read_profile(path) {
            Ok(profile) => Some(profile),
            Err(error)
                if error.kind() == io::ErrorKind::NotFound
                    && state.last_valid == JourneySchedule::default() =>
            {
                Some(JourneySchedule::default())
            }
            Err(_) => None,
        };
        let validated = candidate.filter(|candidate| {
            candidate.revision > state.last_valid.revision || *candidate == state.last_valid
        });
        let (schedule, rejected) = if let Some(profile) = validated {
            state.last_valid = profile.clone();
            (profile, false)
        } else {
            (
                JourneySchedule {
                    revision: state.last_valid.revision,
                    ..JourneySchedule::default()
                },
                true,
            )
        };
        if rejected && !state.view.rejected {
            eprintln!("activity configuration invalid or stale; supported activities are closed");
        }
        if schedule != state.view.schedule || rejected != state.view.rejected {
            let generation = state
                .view
                .generation
                .checked_add(1)
                .ok_or_else(|| io::Error::other("activity generation exhausted"))?;
            state.view = LiveActivityView {
                schedule,
                generation,
                rejected,
            };
        }
        Ok(state.view.clone())
    }
}

/// Source inactive N108 encoding is retained exactly. Active profiles use the
/// already verified native visibility builder, not a new activity catalogue.
pub fn visibility_body(schedule: &JourneySchedule) -> io::Result<Vec<u8>> {
    if schedule.enabled || schedule.weekly_enabled || schedule.classic_enabled {
        schedule.visibility()
    } else {
        STANDARD
            .decode("eJxjYZjHyMiABM6hch+hcidyonAZAHHzAvQ=")
            .map_err(io::Error::other)
    }
}

/// Event 2484 is disclosed only in the roster of the authenticated owner of
/// a verified live contract. It is never advertised in selected-town N108.
pub(crate) fn roster_visibility_body(
    schedule: &JourneySchedule,
    owned: bool,
) -> io::Result<Vec<u8>> {
    if schedule.privilege_read_only && owned {
        schedule.visibility_for_roster(true)
    } else {
        visibility_body(schedule)
    }
}

#[derive(Default)]
pub struct ActivitySession {
    seen_generation: Option<u64>,
    weekly_seen: bool,
    weekly_pending: bool,
    // This transient marker never affects eligibility or receipts.
    assault_gift_shown: Option<(u16, i32)>,
    golden_dust_shown: Option<(u16, i32)>,
    jar_shop_ready_closed_role: Option<u16>,
    jar_shop_shown: Option<(u16, i32, i64)>,
    // A068 observes only a real closed-ready pulse on the same selected role.
    jar_progress_ready_closed_role: Option<u16>,
    jar_progress_shown: Option<(u16, i32)>,
    jar_progress_initial_unverified_role: Option<u16>,
    last_display: Option<Vec<u8>>,
}
impl ActivitySession {
    /// Returns whether this session must break its old online-time sample.
    pub fn observe(&mut self, view: &LiveActivityView) -> bool {
        if self.seen_generation == Some(view.generation) {
            return false;
        }
        let changed = self.seen_generation.is_some();
        self.seen_generation = Some(view.generation);
        if view.schedule.weekly_enabled && !self.weekly_seen {
            self.weekly_pending = true;
        } else if !view.schedule.weekly_enabled {
            self.weekly_pending = false;
        }
        self.weekly_seen = view.schedule.weekly_enabled;
        if !view.schedule.assault_gift_read_only {
            self.clear_assault_gift();
        }
        if !view.schedule.golden_dust_read_only {
            self.clear_golden_dust();
        }
        if view.rejected
            || (!view.schedule.jar_shop_default_closed && !view.schedule.jar_shop_default_read_only)
        {
            self.clear_jar_shop();
        } else if view.schedule.jar_shop_default_closed {
            self.jar_shop_shown = None;
        }
        if view.rejected
            || (!view.schedule.jar_progress_default_closed
                && !view.schedule.jar_progress_default_read_only)
        {
            // No valid prior closed-ready observation survives invalid or
            // mixed config. An unsupported initial active selection remains
            // blocked until actual role retirement/reselection.
            self.jar_progress_ready_closed_role = None;
            self.jar_progress_shown = None;
        }
        // A068 uses original Added(143) on a real ready pulse, not a
        // same-active revision change. Only a *closed ready pulse* clears
        // the shown marker, never an unrelated command's config refresh.
        changed
    }
    pub fn weekly_pending(&self) -> bool {
        self.weekly_pending
    }
    pub fn weekly_published(&mut self) {
        self.weekly_pending = false;
    }
    pub(crate) fn assault_gift_pending(&self, role: u16, day: i32) -> bool {
        self.assault_gift_shown
            .is_none_or(|(shown_role, shown_day)| shown_role != role || day > shown_day)
    }
    pub(crate) fn assault_gift_published(&mut self, role: u16, day: i32) {
        self.assault_gift_shown = Some((role, day));
    }
    pub(crate) fn clear_assault_gift(&mut self) {
        self.assault_gift_shown = None;
    }
    pub(crate) fn golden_dust_pending(&self, role: u16, day: i32) -> bool {
        self.golden_dust_shown != Some((role, day))
    }
    pub(crate) fn golden_dust_published(&mut self, role: u16, day: i32) {
        self.golden_dust_shown = Some((role, day));
    }
    pub(crate) fn clear_golden_dust(&mut self) {
        self.golden_dust_shown = None;
    }
    pub(crate) fn jar_shop_observe_closed(&mut self, role: u16) {
        self.jar_shop_ready_closed_role = Some(role);
        self.jar_shop_shown = None;
    }
    pub(crate) fn jar_shop_pending(&self, role: u16, day: i32, revision: i64) -> bool {
        self.jar_shop_ready_closed_role == Some(role)
            && self
                .jar_shop_shown
                .is_none_or(|(shown_role, shown_day, shown_revision)| {
                    shown_role == role
                        && day >= shown_day
                        && revision >= shown_revision
                        && (day > shown_day || revision > shown_revision)
                })
    }
    pub(crate) fn jar_shop_published(&mut self, role: u16, day: i32, revision: i64) {
        self.jar_shop_shown = Some((role, day, revision));
    }
    pub(crate) fn clear_jar_shop(&mut self) {
        self.jar_shop_ready_closed_role = None;
        self.jar_shop_shown = None;
    }
    pub(crate) fn jar_progress_observe_closed(&mut self, role: u16) {
        if self.jar_progress_initial_unverified_role != Some(role) {
            self.jar_progress_ready_closed_role = Some(role);
            self.jar_progress_shown = None;
        }
    }
    pub(crate) fn jar_progress_mark_unverified_selection(&mut self, role: u16) {
        // A successful selection outside an explicit valid closed profile
        // may have required source Day normalization. Do not fabricate a
        // prior closed-ready fact, even when the config later closes.
        self.jar_progress_initial_unverified_role = Some(role);
        self.jar_progress_ready_closed_role = None;
        self.jar_progress_shown = None;
    }
    pub(crate) fn jar_progress_observe_active(&mut self, role: u16) {
        if self.jar_progress_ready_closed_role != Some(role) {
            // The source's initial active entering path can persist the
            // normalized day. This narrow read-only path cannot claim that
            // prerequisite; wait for a new actual closed selection.
            self.jar_progress_mark_unverified_selection(role);
        }
    }
    pub(crate) fn jar_progress_pending(&self, role: u16, day: i32) -> bool {
        self.jar_progress_initial_unverified_role != Some(role)
            && self.jar_progress_ready_closed_role == Some(role)
            && self
                .jar_progress_shown
                .is_none_or(|(shown_role, shown_day)| shown_role == role && day > shown_day)
    }
    pub(crate) fn jar_progress_published(&mut self, role: u16, day: i32) {
        self.jar_progress_shown = Some((role, day));
    }
    pub(crate) fn clear_jar_progress(&mut self) {
        self.jar_progress_ready_closed_role = None;
        self.jar_progress_shown = None;
        self.jar_progress_initial_unverified_role = None;
    }
    pub fn display_changed(&self, body: &[u8]) -> bool {
        self.last_display.as_deref() != Some(body)
    }
    pub fn display_published(&mut self, body: Vec<u8>) {
        self.last_display = Some(body);
    }
}
