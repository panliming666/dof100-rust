//! Original first branch C1880, separate role and adventure publication stages.
use crate::{
    adventure::NativeAdventureProfile,
    adventure_session::{AdventureProgress, AdventureSession, challenge_changes},
    entry_actor::{ActorContext, detailed_actor, scene_actor},
    premium_reconcile::{ReconcileCatalog, grant_first_branch},
    quest_abandon::ConfiguredQuestActivity,
    selection_session::{RequestedRoster, fixed_view_revision},
    selection_switch::{commit_projection, source_selected_physical, source_selected_runtime},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use std::io;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BranchAudience {
    Solo,
    StableAccountPeers,
    Unsupported,
}
pub struct BranchScope<'a> {
    pub selected: Option<&'a CharacterRecord>,
    pub authority: Option<&'a RequestedRoster>,
    pub account: Option<&'a str>,
    pub phase: &'a str,
    pub current_owner: bool,
    pub body: &'a [u8],
    pub now: i64,
    pub blade_song_open: bool,
    /// Ordinary unchanged-profile, no-timer account scope. A verified
    /// current selected sibling has the original separate Arad/HUD fanout.
    pub audience: BranchAudience,
    pub adventure: Option<&'a AdventureSession>,
    pub guild: (u32, u32),
    pub activity: &'a ConfiguredQuestActivity,
}
pub struct BranchResult {
    pub saved: Option<PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn rejected() -> BranchResult {
    BranchResult {
        saved: None,
        packets: vec![packet(1, 1880, vec![0, 7, 0])],
    }
}
fn core_packets(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    scope: &BranchScope<'_>,
) -> Result<Vec<EntryPacket>, StoreError> {
    let profile = NativeAdventureProfile::from_snapshot(snapshot, scope.now)?;
    let premium = crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?;
    let context = ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &profile.name,
        adventure_level: profile.level,
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(scope.now),
        speech_standing: crate::social_state::standing(
            &snapshot.globals,
            &row.account_id,
            i32::from(row.id),
        )?,
        guild_id: scope.guild.0,
        guild_group: scope.guild.1,
    };
    let quests = crate::quests::NativeQuestCatalog::pinned()?;
    let environment = scope.activity.view();
    Ok(vec![
        packet(1, 1880, vec![1]),
        packet(0, 2, scene_actor(row, &context, scope.now)?),
        packet(0, 2, detailed_actor(row, &context, true, scope.now)?),
        packet(
            0,
            19,
            crate::skills::skill19_body(
                row,
                crate::skills::NativeTpCatalog::pinned()?,
                premium.skill_contract(scope.now),
            )?,
        ),
        packet(
            0,
            21,
            quests
                .entry_view(row, &environment)?
                .available_quest21()
                .to_vec(),
        ),
    ])
}
pub(crate) fn prospective_adventure(
    snapshot: &NativeAccountSnapshot,
    next: &CharacterRecord,
    cache: &AdventureSession,
    now: i64,
    peers: bool,
) -> Result<(), StoreError> {
    if cache.owner != next.id || cache.day != crate::journey::service_day(now)? {
        return Err(StoreError::InvalidRecord);
    }
    let catalog = crate::challenges::ChallengeCatalog::pinned()?;
    let original = crate::adventure_account::normalized_account(
        snapshot
            .globals
            .get("AdventureAccounts")
            .and_then(|v| v.get(&next.account_id)),
        now,
    )?;
    // Source would handle a previous pending grant/refresh before the branch
    // roster sync; this independent route does not invent a reward.
    if catalog.has_unclaimed_awards(&original)?
        || catalog.notification1763(&original, false)? != cache.challenges
    {
        return Err(StoreError::InvalidRecord);
    }
    let mut candidate = snapshot.clone();
    *candidate
        .characters
        .iter_mut()
        .find(|r| r.id == next.id)
        .ok_or(StoreError::InvalidRecord)? = next.clone();
    let refreshed =
        catalog.refresh_roster(&candidate, now, crate::arad_catalog::AradCatalog::pinned()?)?;
    if catalog.has_unclaimed_awards(&refreshed.account)?
        || AdventureProgress::read(&candidate, now)? != cache.progress
        || peers && catalog.notification1763(&refreshed.account, false)? != cache.challenges
    {
        return Err(StoreError::InvalidRecord);
    }
    Ok(())
}
pub fn execute(
    store: &NativeMysqlStore,
    scope: BranchScope<'_>,
) -> Result<BranchResult, StoreError> {
    let Some(row) = scope.selected.filter(|row| {
        scope.current_owner
            && scope.phase == "Town"
            && scope.account == Some(row.account_id.as_str())
    }) else {
        return Ok(rejected());
    };
    if scope.body.len() != 14 || scope.body[13] == 0 || scope.blade_song_open {
        return Ok(rejected());
    }
    let branch = scope.body[13];
    if !ReconcileCatalog::pinned()?.has_branch(row.job, branch) {
        return Ok(rejected());
    }
    let logical = scope.authority.map_or(row, |a| &a.row);
    let current = crate::skills::normalized_grow(logical)?;
    if current != 0 && current != branch {
        return Ok(rejected());
    }
    let snapshot = store.account_snapshot(&row.account_id)?;
    if current == branch {
        // Idempotent original ACK+panels uses the selected cached row and
        // does not attempt any physical or hidden-revision CAS.
        return Ok(BranchResult {
            saved: None,
            packets: core_packets(&snapshot, logical, &scope)?,
        });
    }
    let attempt = (|| {
        if scope.audience == BranchAudience::Unsupported
            || logical.state_json.contains("\"skill_switch_cn\"")
            || fixed_view_revision(&snapshot, &row.account_id)?
                != scope.authority.and_then(|a| a.fixed_revision)
        {
            return Err(StoreError::RevisionConflict);
        }
        let before = snapshot
            .characters
            .iter()
            .find(|p| p.id == row.id)
            .ok_or(StoreError::RevisionConflict)?;
        if source_selected_physical(&snapshot, logical)? != *before
            || (row != before && source_selected_physical(&snapshot, row)? != *before)
        {
            return Err(StoreError::RevisionConflict);
        }
        let next = grant_first_branch(logical, branch)?.ok_or(StoreError::InvalidRecord)?;
        let next = source_selected_physical(&snapshot, &next)?;
        let next = commit_projection(&snapshot, before, &next, scope.now)?;
        if let Some(cache) = scope.adventure {
            prospective_adventure(
                &snapshot,
                &next,
                cache,
                scope.now,
                scope.audience == BranchAudience::StableAccountPeers,
            )?;
        }
        // Validate the known supported projection before the irrevocable
        // role commit; packets are still built again from the actual saved row.
        let mut candidate = snapshot.clone();
        *candidate
            .characters
            .iter_mut()
            .find(|p| p.id == next.id)
            .ok_or(StoreError::InvalidRecord)? = next.clone();
        let logical = source_selected_runtime(&candidate, &next)?;
        core_packets(&candidate, &logical, &scope)?;
        store.save_native_character_no_cera_delta_stage(&snapshot, &next)
    })();
    match attempt {
        Ok(saved) => {
            // Never send a rejected ACK for a role which actually committed.
            let logical = source_selected_runtime(&saved.snapshot, &saved.character)?;
            let packets = core_packets(&saved.snapshot, &logical, &scope)?;
            Ok(BranchResult {
                saved: Some(saved),
                packets,
            })
        }
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            Ok(rejected())
        }
        Err(error) => Err(error),
    }
}
/// The source calls AradAction(1395) after the core branch ACK/actor/skill/
/// quest frames, then publishes the Adventure profile with a forced roster
/// challenge refresh. These are separate original save/send boundaries.
pub enum BranchPeerPublication<'a> {
    Arad(&'a [EntryPacket]),
    ChangedChallenges,
    Profile,
}
pub fn publish_adventure(
    store: &NativeMysqlStore,
    snapshot: &mut NativeAccountSnapshot,
    cache: &mut AdventureSession,
    row: &CharacterRecord,
    now: i64,
    mut send: impl FnMut(&EntryPacket) -> io::Result<()>,
    mut share: impl FnMut(BranchPeerPublication<'_>, &NativeAccountSnapshot) -> io::Result<()>,
) -> io::Result<()> {
    if cache.owner != row.id {
        return Ok(());
    }
    let logical = source_selected_runtime(snapshot, row).map_err(io::Error::other)?;
    // The source's in-memory FileDb keeps the logical fixed-material
    // rows while physical SQL strips them. Verify the matching projection
    // at the actual Arad save lock, never mistake the shapes for staleness.
    match store.prepare_arad_overview_selected(row, &logical, now, true, 0) {
        Ok(prepared) => {
            *snapshot = prepared.snapshot;
            let mut arad = Vec::new();
            for op in [1880, 1879] {
                let body = prepared
                    .notifications
                    .iter()
                    .find(|n| n.opcode == op)
                    .ok_or_else(|| io::Error::other("original Arad notification"))?
                    .body
                    .clone();
                // The original self/peer SendToSession wrapper catches
                // transport errors for these two Arad frames. A retired
                // writer refuses later bytes, but the following original
                // Challenge/Profile stage still executes.
                arad.push(packet(0, op, body));
                let _ = send(arad.last().expect("just appended original Arad frame"));
            }
            share(BranchPeerPublication::Arad(&arad), snapshot)?;
        }
        Err(StoreError::RevisionConflict | StoreError::InvalidRecord) => {}
        Err(e) => return Err(io::Error::other(e)),
    }
    let catalog = crate::challenges::ChallengeCatalog::pinned().map_err(io::Error::other)?;
    let plan = catalog
        .refresh_roster(
            snapshot,
            now,
            crate::arad_catalog::AradCatalog::pinned().map_err(io::Error::other)?,
        )
        .map_err(io::Error::other)?;
    if catalog
        .has_unclaimed_awards(&plan.account)
        .map_err(io::Error::other)?
    {
        return Err(io::Error::other("unadmitted branch challenge grant"));
    }
    if plan.changed {
        let mut globals = snapshot.globals.clone();
        globals["AdventureAccounts"][&row.account_id] = plan.account.clone();
        *snapshot = store
            .save_ordinary3_adventure(snapshot, row, &globals)
            .map_err(io::Error::other)?
            .snapshot;
    }
    let body = catalog
        .notification1763(&plan.account, false)
        .map_err(io::Error::other)?;
    let changed = challenge_changes(&cache.challenges, &body).map_err(io::Error::other)?;
    for p in &changed {
        send(p)?;
    }
    cache.challenges = body;
    if !changed.is_empty() {
        share(BranchPeerPublication::ChangedChallenges, snapshot)?;
    }
    let progress = AdventureProgress::read(snapshot, now).map_err(io::Error::other)?;
    if progress != cache.progress {
        return Err(io::Error::other(
            "unadmitted branch adventure role level change",
        ));
    }
    let profile = NativeAdventureProfile::from_snapshot(snapshot, now).map_err(io::Error::other)?;
    cache.progress = progress;
    send(&packet(
        0,
        1331,
        profile.info_body(row.id, false).map_err(io::Error::other)?,
    ))?;
    share(BranchPeerPublication::Profile, snapshot)
}
