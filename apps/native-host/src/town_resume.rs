//! Original TownResume rules and the single RememberTown save boundary.
//! The host must call remember before clearing Selected or unregistering C7.
use crate::{
    quests::NativeQuestCatalog,
    selection_switch::{commit_projection, source_selected_runtime},
    store::{CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeSet, sync::OnceLock};

const SOURCE: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Position {
    pub town: u32,
    pub area: u32,
    pub x: i32,
    pub y: i32,
    pub dir: u8,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BoxArea {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Region {
    level: u8,
    quest: u32,
    walkable: Vec<BoxArea>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Entry {
    town: u32,
    area: u32,
    public: bool,
    rule: Region,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Exit {
    town: u32,
    position: Position,
}
/// Construct only from NativeTownResumeOracle.Metadata() on the pinned Source.
/// No inferred map or permissive fallback table is embedded in this module.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct TownResumeCatalog {
    schema: u8,
    source_commit: String,
    regions: Vec<Entry>,
    exits: Vec<Exit>,
    blade_allowed_towns: Vec<u32>,
}
impl TownResumeCatalog {
    /// The verified, pinned Source metadata is part of native-host resources.
    /// Runtime neither executes C# nor reads oracle fixtures.
    pub fn pinned() -> Result<&'static Self, StoreError> {
        static DATA: OnceLock<Result<TownResumeCatalog, StoreError>> = OnceLock::new();
        DATA.get_or_init(|| {
            Self::from_source_json(include_bytes!(
                "../resources/native-entry/town-resume-catalog.json"
            ))
        })
        .as_ref()
        .map_err(|error| *error)
    }

    pub fn contains_public_region(&self, town: u32, area: u32) -> bool {
        self.regions
            .iter()
            .any(|entry| entry.public && entry.town == town && entry.area == area)
    }
    /// Match Source's Regions-or-PrivilegeOnly doorway sample check. Unknown
    /// areas return false; this helper does not grant admission to an area.
    pub fn outside_street(&self, town: u32, area: u32, x: i32, y: i32) -> bool {
        self.regions
            .iter()
            .find(|entry| entry.town == town && entry.area == area)
            .is_some_and(|entry| {
                !entry.rule.walkable.iter().any(|b| {
                    i64::from(x) >= i64::from(b.x)
                        && i64::from(x) <= i64::from(b.x) + i64::from(b.width)
                        && i64::from(y) >= i64::from(b.y)
                        && i64::from(y) <= i64::from(b.y) + i64::from(b.height)
                })
            })
    }
    pub fn blade_town_allowed(&self, town: u32) -> bool {
        self.blade_allowed_towns.is_empty() || self.blade_allowed_towns.contains(&town)
    }
    pub fn from_source_json(bytes: &[u8]) -> Result<Self, StoreError> {
        if bytes.len() > 1_048_576 {
            return Err(invalid());
        }
        let data: Self = serde_json::from_slice(bytes).map_err(|_| invalid())?;
        let keys: BTreeSet<_> = data.regions.iter().map(|e| (e.town, e.area)).collect();
        if data.schema != 1
            || data.source_commit != SOURCE
            || data.regions.len() != 92
            || data.regions.iter().filter(|e| e.public).count() != 82
            || keys.len() != data.regions.len()
            || data.exits.len() != 20
            || data.exits.iter().any(|e| e.position.town != e.town)
            || data.regions.iter().any(|e| e.rule.walkable.is_empty())
            || data
                .exits
                .iter()
                .map(|e| e.town)
                .collect::<BTreeSet<_>>()
                .len()
                != 20
        {
            return Err(invalid());
        }
        Ok(data)
    }
    pub fn allowed(&self, row: &CharacterRecord, position: Position) -> Result<bool, StoreError> {
        if position.dir > 7 || position.x <= 0 || position.y <= 0 {
            return Ok(false);
        }
        let Some(entry) = self
            .regions
            .iter()
            .find(|e| e.public && e.town == position.town && e.area == position.area)
        else {
            return Ok(false);
        };
        if row.level < entry.rule.level
            || !entry.rule.walkable.iter().any(|b| {
                i64::from(position.x) >= i64::from(b.x)
                    && i64::from(position.x) <= i64::from(b.x) + i64::from(b.width)
                    && i64::from(position.y) >= i64::from(b.y)
                    && i64::from(position.y) <= i64::from(b.y) + i64::from(b.height)
            })
        {
            return Ok(false);
        }
        Ok(entry.rule.quest == 0
            || NativeQuestCatalog::pinned()?
                .effective_completed(row)?
                .contains(&entry.rule.quest))
    }
    pub fn seria_exit(
        &self,
        row: &CharacterRecord,
        last: Position,
    ) -> Result<Option<Position>, StoreError> {
        if !self.allowed(row, last)? {
            return Ok(None);
        }
        if matches!(last.town, 17 | 60 | 92) {
            let done = NativeQuestCatalog::pinned()?.effective_completed(row)?;
            if last.town == 17 && done.contains(&6359)
                || last.town == 60 && !done.contains(&6201) && !done.contains(&6212)
                || last.town == 92 && !done.contains(&12353) && !done.contains(&12363)
            {
                return Ok(None);
            }
        }
        let Some(exit) = self.exits.iter().find(|e| e.town == last.town) else {
            return Ok(None);
        };
        Ok(self.allowed(row, exit.position)?.then_some(exit.position))
    }
    pub fn can_use(&self, policy: Policy, town: u32) -> bool {
        policy.channel_type == 22
            && policy.special_run_kind == 0
            && (!policy.blade_restricted || self.blade_town_allowed(town))
    }
}
/// The dispatcher supplies its actual login channel and event-aware BladeSong
/// restriction, rather than treating an unknown channel as ordinary.
#[derive(Clone, Copy)]
pub struct Policy {
    pub channel_type: u8,
    pub special_run_kind: i32,
    pub blade_restricted: bool,
}
pub fn read(row: &CharacterRecord) -> Option<Position> {
    let root: Value = serde_json::from_str(&row.state_json).ok()?;
    serde_json::from_value(
        root.get("last_public_town")?
            .as_object()
            .map(|o| Value::Object(o.clone()))?,
    )
    .ok()
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct Runtime {
    pub phase: String,
    pub position: Position,
    pub in_login_room: bool,
    pub seria_entry_town: u32,
}
pub struct State {
    pub snapshot: NativeAccountSnapshot,
    pub selected: Option<CharacterRecord>,
    pub runtime: Runtime,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RememberOutcome {
    Skipped,
    Unchanged,
    Saved,
    WriteConflict,
    InvalidState,
    /// Source keeps Selected after the save throws. The host may separately
    /// retire transport when the SQL commit result cannot be established.
    CommitOutcomeUnknown,
}
pub struct RememberPlan {
    pub next: CharacterRecord,
    pub attempted: bool,
}
pub fn plan(
    catalog: &TownResumeCatalog,
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    position: Position,
    now: i64,
) -> Result<RememberPlan, StoreError> {
    // This guard occurs before CAS, exactly as RememberTown: disallowed and
    // already remembered positions return the very same selected object.
    if !catalog.allowed(selected, position)? || read(selected) == Some(position) {
        return Ok(RememberPlan {
            next: selected.clone(),
            attempted: false,
        });
    }
    let physical = snapshot
        .characters
        .iter()
        .find(|r| r.id == selected.id && r.account_id == selected.account_id)
        .ok_or(invalid())?;
    if source_selected_runtime(snapshot, physical)?.state_json != selected.state_json {
        return Err(StoreError::RevisionConflict);
    }
    // CommitCharacterState's CAS owns only id/account/raw StateJson. The
    // replacement header is copied from expected, not from a fresh SQL row.
    let mut next = selected.clone();
    let mut state = physical.state()?;
    state["last_public_town"] = serde_json::to_value(position).map_err(|_| invalid())?;
    next.state_json = state.to_string();
    next = commit_projection(snapshot, physical, &next, now)?;
    Ok(RememberPlan {
        next,
        attempted: true,
    })
}
/// The source catches JSON/shape errors and declined SQL writes, preserving
/// Selected. The caller still proceeds with C7 after receiving these outcomes.
pub fn remember(
    store: &NativeMysqlStore,
    catalog: &TownResumeCatalog,
    state: &mut State,
    policy: Policy,
    current_owner: bool,
    now: i64,
) -> Result<RememberOutcome, StoreError> {
    if state.runtime.position.town != 38 || state.runtime.position.area != 1 {
        state.runtime.in_login_room = false;
    }
    let Some(selected) = state.selected.as_ref() else {
        return Ok(RememberOutcome::Skipped);
    };
    if state.runtime.phase != "Town"
        || !current_owner
        || !catalog.can_use(policy, state.runtime.position.town)
    {
        return Ok(RememberOutcome::Skipped);
    }
    let plan = match plan(
        catalog,
        &state.snapshot,
        selected,
        state.runtime.position,
        now,
    ) {
        Ok(plan) => plan,
        Err(StoreError::RevisionConflict) => return Ok(RememberOutcome::WriteConflict),
        Err(StoreError::InvalidRecord) => return Ok(RememberOutcome::InvalidState),
        Err(error) => return Err(error),
    };
    if !plan.attempted {
        return Ok(RememberOutcome::Unchanged);
    }
    let saved = match store.save_native_world_stage(
        &state.snapshot,
        &plan.next,
        &state.snapshot.globals,
        true,
    ) {
        Ok(saved) => saved,
        Err(StoreError::CommitOutcomeUnknown) => return Ok(RememberOutcome::CommitOutcomeUnknown),
        Err(_) => return Ok(RememberOutcome::WriteConflict),
    };
    state.selected = Some(source_selected_runtime(&saved.snapshot, &saved.character)?);
    state.snapshot = saved.snapshot;
    Ok(RememberOutcome::Saved)
}
/// Pure world saves refresh physical authority; they never refresh Source's
/// unrelated Selected object. Use after a successful wallet/global SaveFile.
pub fn adopt_world_save(state: &mut State, snapshot: NativeAccountSnapshot) {
    state.snapshot = snapshot;
}

pub fn exit_seria(
    catalog: &TownResumeCatalog,
    row: &CharacterRecord,
    runtime: &Runtime,
    policy: Policy,
) -> Result<Position, StoreError> {
    if let Some(last) = read(row).filter(|last| {
        (runtime.in_login_room || runtime.seria_entry_town == last.town)
            && catalog.can_use(policy, last.town)
    }) {
        if let Some(home) = catalog.seria_exit(row, last)? {
            return Ok(home);
        }
    }
    Ok(Position {
        town: 38,
        area: 0,
        x: 622,
        y: 196,
        dir: 5,
    })
}
/// C36's first ordinary login-room departure; returns whether it redirected.
#[allow(clippy::too_many_arguments)] // Original location/body gates stay explicit at this isolated boundary.
pub fn resolve_login_room_exit(
    catalog: &TownResumeCatalog,
    row: Option<&CharacterRecord>,
    runtime: &mut Runtime,
    policy: Policy,
    current_owner: bool,
    from_town: u32,
    from_area: u32,
    body: &[u8],
) -> Result<bool, StoreError> {
    if !runtime.in_login_room
        || from_town != 38
        || from_area != 1
        || runtime.position.town != 38
        || runtime.position.area != 0
        || !(570..=781).contains(&runtime.position.x)
        || !(171..=252).contains(&runtime.position.y)
        || body.len() >= 20
            && !matches!(
                u32::from_le_bytes(
                    body[16..20]
                        .try_into()
                        .expect("checked source packet length")
                ),
                0 | u32::MAX
            )
        || runtime.phase != "Town"
        || !current_owner
    {
        return Ok(false);
    }
    let Some(row) = row else {
        return Ok(false);
    };
    if row
        .state()
        .ok()
        .and_then(|state| state.get("tutorial_finished").and_then(Value::as_bool))
        != Some(true)
    {
        return Ok(false);
    }
    let Some(last) = read(row).filter(|last| catalog.can_use(policy, last.town)) else {
        return Ok(false);
    };
    let Some(home) = catalog.seria_exit(row, last)? else {
        return Ok(false);
    };
    runtime.position = home;
    Ok(true)
}

/// The source Selected object owns its own hidden fixed-material revision.
/// A C8 roster refresh may replace RequestedRoster rows without replacing
/// Selected. Do not derive this authority from the latest world read.
#[derive(Clone)]
pub struct SelectedResumeView {
    selected: CharacterRecord,
    logical: crate::selection_session::RequestedRoster,
}
impl SelectedResumeView {
    /// Capture only after an actual selected role adoption (C4 or the
    /// successful RememberTown save). The host still uses its physical rows
    /// for other existing gameplay storage paths.
    pub fn capture(
        snapshot: &NativeAccountSnapshot,
        selected: &CharacterRecord,
    ) -> Result<Option<Self>, StoreError> {
        let Some(physical) = snapshot
            .characters
            .iter()
            .find(|r| r.id == selected.id && r.account_id == selected.account_id)
        else {
            return Ok(None);
        };
        if selected.account_id != snapshot.account.id {
            return Ok(None);
        }
        let mut logical =
            crate::selection_session::RequestedRoster::from_physical(snapshot, physical)?;
        if selected.state_json != physical.state_json
            && selected.state_json != logical.row.state_json
        {
            return Ok(None);
        }
        // Source CAS keeps the expected header. Do not silently adopt a
        // newly fetched role header while deriving the cached logical view.
        let mut row = selected.clone();
        row.state_json = logical.row.state_json;
        logical.row = row;
        Ok(Some(Self {
            selected: selected.clone(),
            logical,
        }))
    }
    pub fn matches_selected(&self, selected: &CharacterRecord) -> bool {
        self.selected == *selected
    }
    pub fn unchanged_logical(&self, selected: &CharacterRecord, logical: &CharacterRecord) -> bool {
        self.matches_selected(selected) && self.logical.row == *logical
    }
    /// Match the already acquired hidden token AND raw logical StateJson.
    /// No positive-pool debit, ABA, or unrelated roster refresh can turn
    /// a stale selected role into a fresh write.
    pub fn authorized(
        &self,
        snapshot: &NativeAccountSnapshot,
        selected: &CharacterRecord,
    ) -> Result<Option<CharacterRecord>, StoreError> {
        if !self.matches_selected(selected) || snapshot.account.id != selected.account_id {
            return Ok(None);
        }
        let Some(current) = snapshot
            .characters
            .iter()
            .find(|r| r.id == selected.id && r.account_id == selected.account_id)
        else {
            return Ok(None);
        };
        let current = crate::selection_session::RequestedRoster::from_physical(snapshot, current)?;
        Ok((self.logical.fixed_revision == current.fixed_revision
            && self.logical.row.state_json == current.row.state_json)
            .then(|| self.logical.row.clone()))
    }
    pub fn fixed_revision(&self) -> Option<i64> {
        self.logical.fixed_revision
    }
}

/// The pinned source C1715 projection can commit a changed role before its
/// packets while retaining the exact selected fixed-material view. Only the
/// proven skills-order normalization is admitted here, not arbitrary grants,
/// fresh retry, unchanged projection, or a newer shared-pool revision.
pub(crate) fn after_completion_reorder(
    prior_snapshot: &NativeAccountSnapshot,
    prior_selected: &CharacterRecord,
    prior_view: &SelectedResumeView,
    saved_snapshot: &NativeAccountSnapshot,
    saved: &CharacterRecord,
) -> Result<Option<SelectedResumeView>, StoreError> {
    if prior_view
        .authorized(prior_snapshot, prior_selected)?
        .is_none()
        || saved_snapshot.revision <= prior_snapshot.revision
        || prior_snapshot.account.id != saved_snapshot.account.id
        || prior_snapshot.globals["AccountFixedMaterials"].get(&prior_selected.account_id)
            != saved_snapshot.globals["AccountFixedMaterials"].get(&prior_selected.account_id)
        || prior_snapshot.globals["AccountFixedMaterialBlocks"].get(&prior_selected.account_id)
            != saved_snapshot.globals["AccountFixedMaterialBlocks"].get(&prior_selected.account_id)
        || prior_view.fixed_revision()
            != crate::selection_session::fixed_view_revision(saved_snapshot, &saved.account_id)?
    {
        return Ok(None);
    }
    let mut old_header = prior_selected.clone();
    old_header.state_json = saved.state_json.clone();
    if old_header != *saved {
        return Ok(None);
    }
    let mut before = prior_selected.state()?;
    let mut after = saved.state()?;
    let old = before.as_object_mut().and_then(|r| r.remove("skills"));
    let new = after.as_object_mut().and_then(|r| r.remove("skills"));
    if before != after {
        return Ok(None);
    }
    let (Some(Value::Array(mut old)), Some(Value::Array(new))) = (old, new) else {
        return Ok(None);
    };
    if old == new {
        return Ok(None);
    }
    let key = |row: &Value| {
        row.as_array()
            .filter(|r| r.len() == 3)
            .and_then(|r| r[0].as_i64())
            .filter(|id| *id > 0)
    };
    if old.iter().any(|r| key(r).is_none()) || new.iter().any(|r| key(r).is_none()) {
        return Ok(None);
    }
    old.sort_by_key(key);
    if old.windows(2).any(|pair| key(&pair[0]) == key(&pair[1])) || old != new {
        return Ok(None);
    }
    SelectedResumeView::capture(saved_snapshot, saved)
}

/// Legacy zero-revision rows already use exact physical StateJson in the
/// host. Preserve that existing path. A nonzero/positive fixed view requires
/// the captured selected token, even if all counts have since fallen to zero.
pub fn host_selected(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    cached: Option<&SelectedResumeView>,
) -> Result<Option<CharacterRecord>, StoreError> {
    let current = crate::selection_session::fixed_view_revision(snapshot, &selected.account_id)?;
    if current.is_none() && cached.is_none_or(|v| v.fixed_revision().is_none()) {
        return Ok(Some(selected.clone()));
    }
    cached.map_or(Ok(None), |v| v.authorized(snapshot, selected))
}
