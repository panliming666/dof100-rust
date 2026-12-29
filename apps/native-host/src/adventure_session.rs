//! Cached account HUD and challenge changes after committed tutorial commands.
use crate::{
    adventure::{NativeAdventureProfile, team_balance},
    adventure_account::{account_challenges, normalized_account},
    arad_catalog::AradCatalog,
    arad_packets::AradOverview,
    arad_state::AradAccountState,
    challenges::ChallengeCatalog,
    entry_actor::{ActorContext, detailed_actor, dungeon_detailed_actor},
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use dof100_domain::{FatigueDay, native_adventure_progress::ADVENTURE_POINT_INTERVAL};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn packet(opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class: 0,
        opcode,
        body,
        compressed: false,
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct AdventureProgress {
    pub level: u8,
    pub experience: u64,
    pub next: u64,
    pub capsule: u64,
    pub points: i32,
    pub point_units: u64,
    pub glory: i32,
    pub coins: i32,
    pub materials: Value,
}
impl AdventureProgress {
    pub fn read(snapshot: &NativeAccountSnapshot, now: i64) -> Result<Self, StoreError> {
        let profile = NativeAdventureProfile::from_snapshot(snapshot, now)?;
        let data = normalized_account(
            snapshot
                .globals
                .get("AdventureAccounts")
                .and_then(|v| v.get(&snapshot.account.id)),
            now,
        )?;
        let int = |key: &str| {
            data[key]
                .as_i64()
                .and_then(|v| i32::try_from(v).ok())
                .ok_or_else(invalid)
        };
        Ok(Self {
            level: profile.level,
            experience: profile.experience,
            next: profile.next,
            capsule: profile.capsule,
            points: profile.points,
            point_units: data["Settled"].as_u64().ok_or_else(invalid)?.max(
                team_balance(
                    &snapshot.globals,
                    &snapshot.account.id,
                    &snapshot.characters,
                )? / ADVENTURE_POINT_INTERVAL,
            ),
            glory: int("Glory")?,
            coins: int("Coins")?,
            materials: data["Materials"].clone(),
        })
    }
    pub fn update_body(&self, actor: u16) -> Vec<u8> {
        let mut body = actor.to_le_bytes().to_vec();
        body.extend(40u32.to_le_bytes());
        body.extend(i32::from(self.level).to_le_bytes());
        body.extend([0; 4]);
        body.extend(self.experience.to_le_bytes());
        body.extend(self.next.to_le_bytes());
        body.extend(self.capsule.to_le_bytes());
        body.extend([0; 8]);
        body.extend([0; 4]);
        body
    }
}
#[derive(Clone)]
pub struct AdventureSession {
    pub owner: u16,
    pub day: i32,
    pub progress: AdventureProgress,
    pub challenges: Vec<u8>,
    pub mastery_level: u32,
    pub last_mastery_experience: u64,
    pub challenge_award_pending: bool,
    pub last_challenge_state: String,
}
impl AdventureSession {
    pub fn from_snapshot(
        snapshot: &NativeAccountSnapshot,
        owner: u16,
        now: i64,
    ) -> Result<Self, StoreError> {
        let data = normalized_account(
            snapshot
                .globals
                .get("AdventureAccounts")
                .and_then(|v| v.get(&snapshot.account.id)),
            now,
        )?;
        Ok(Self {
            challenge_award_pending: false,
            last_challenge_state: data["ChallengeState"].as_str().unwrap_or("").to_owned(),
            owner,
            day: service_day(now)?,
            progress: AdventureProgress::read(snapshot, now)?,
            challenges: ChallengeCatalog::pinned()?.notification1763(&data, false)?,
            mastery_level: snapshot
                .characters
                .iter()
                .find(|row| row.id == owner)
                .map(|row| mastery_level(snapshot, row))
                .transpose()?
                .unwrap_or(0),
            last_mastery_experience: snapshot
                .characters
                .iter()
                .find(|row| row.id == owner)
                .map(|row| crate::tutorial_combat::character_mastery(&snapshot.globals, row))
                .transpose()?
                .unwrap_or(0),
        })
    }
}
fn mastery_level(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
) -> Result<u32, StoreError> {
    if row.level < 100 {
        return Ok(0);
    }
    let state = row.state()?;
    let grow = state
        .get("grow_type")
        .map_or(Some(0), Value::as_u64)
        .and_then(|v| u8::try_from(v).ok())
        .ok_or_else(invalid)?;
    let eligible = if matches!(row.job, 9 | 10) {
        (grow >> 4) & 7 >= 1
    } else {
        grow & 15 > 0
            && crate::premium_reconcile::ReconcileCatalog::pinned()?.has_branch(row.job, grow & 15)
    };
    let total = if eligible {
        snapshot
            .globals
            .get("AdventureAccounts")
            .and_then(|v| v.get(&row.account_id))
            .and_then(|v| v.get("MasteryByCharacter"))
            .and_then(|v| v.get(row.id.to_string()))
            .map_or(Some(0), Value::as_u64)
            .ok_or_else(invalid)?
    } else {
        0
    };
    Ok(
        dof100_domain::native_adventure_mastery_level_display::observe_mastery_level(Some(total))
            .map_err(|_| invalid())?
            .displayed_level,
    )
}
fn service_day(now: i64) -> Result<i32, StoreError> {
    i32::try_from(FatigueDay::from_unix_seconds(now).ordinal() + 719_162).map_err(|_| invalid())
}
// Both inputs are this implementation's normal owner-list projection. The
// seven-byte rows and recent-category tail are the original packet schema.
struct ChallengeRows<'a> {
    rows: Vec<(u8, Vec<u8>)>,
    tail: &'a [u8],
}
fn challenge_rows(body: &[u8]) -> Result<ChallengeRows<'_>, StoreError> {
    if body.first() != Some(&5) {
        return Err(invalid());
    }
    let mut at = 1usize;
    let mut rows = Vec::new();
    for tab in 1..5 {
        if body.get(at) != Some(&tab) {
            return Err(invalid());
        }
        at += 1;
        let count = u16::from_le_bytes(
            body.get(at..at + 2)
                .ok_or_else(invalid)?
                .try_into()
                .map_err(|_| invalid())?,
        );
        at += 2;
        for _ in 0..count {
            let row = body.get(at..at + 7).ok_or_else(invalid)?;
            rows.push((tab, row.to_vec()));
            at += 7;
        }
    }
    let tail = body
        .get(at..)
        .filter(|v| v.len() >= 6)
        .ok_or_else(invalid)?;
    let count = u16::from_le_bytes(tail[..2].try_into().map_err(|_| invalid())?) as usize;
    if tail.len() != 2 + 2 * count + 4 {
        return Err(invalid());
    }
    Ok(ChallengeRows { rows, tail })
}
pub(crate) fn challenge_changes(
    before: &[u8],
    after: &[u8],
) -> Result<Vec<EntryPacket>, StoreError> {
    let ChallengeRows {
        rows: prior,
        tail: old_tail,
    } = challenge_rows(before)?;
    let ChallengeRows {
        rows: current,
        tail,
    } = challenge_rows(after)?;
    let key = |row: &[u8]| i16::from_le_bytes([row[0], row[1]]);
    let old: BTreeMap<_, _> = prior
        .iter()
        .map(|(tab, row)| (key(row), (*tab, row)))
        .collect();
    if old.len() != current.len()
        || old_tail[old_tail.len() - 4..] != tail[tail.len() - 4..]
        || current
            .iter()
            .any(|(tab, row)| old.get(&key(row)).is_none_or(|p| p.0 != *tab))
    {
        return Ok(vec![packet(1763, after.to_vec())]);
    }
    let mut packets = Vec::new();
    for (tab, row) in current {
        if old.get(&key(&row)).is_some_and(|p| *p.1 == row) {
            continue;
        }
        let mut body = vec![tab];
        body.extend(row);
        body.extend(&tail[..tail.len() - 4]);
        packets.push(packet(1765, body));
    }
    Ok(packets)
}
pub struct AdventureCommandContext<'a> {
    pub before: &'a CharacterRecord,
    pub runtime: &'a RoomRuntime,
    pub cache: &'a AdventureSession,
    pub now: i64,
    pub guild: (u32, u32),
}
pub struct AdventureCommandPlan {
    pub globals: Value,
    pub cache: AdventureSession,
    pub packets: Vec<EntryPacket>,
}
pub fn after_tutorial_command(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    context: &AdventureCommandContext<'_>,
) -> Result<AdventureCommandPlan, StoreError> {
    let mut plan = AdventureCommandPlan {
        globals: snapshot.globals.clone(),
        cache: context.cache.clone(),
        packets: Vec::new(),
    };
    if context.cache.owner != row.id
        || context.before.id != row.id
        || row.account_id != snapshot.account.id
    {
        return Ok(plan);
    }
    // Long-lived service-day transitions have their own login/favor hooks.
    if context.cache.day != service_day(context.now)? {
        return Err(invalid());
    }
    let mut next = NativeAccountSnapshot {
        revision: snapshot.revision,
        globals: snapshot.globals.clone(),
        account: snapshot.account.clone(),
        characters: snapshot.characters.clone(),
    };
    let progress = AdventureProgress::read(&next, context.now)?;
    let prior = &context.cache.progress;
    let publish = progress.materials != prior.materials
        || progress.points != prior.points
        || progress.level != prior.level
        || progress.glory != prior.glory
        || progress.coins != prior.coins;
    let mastery = mastery_level(&next, row)?;
    if row.level != context.before.level || publish || mastery != context.cache.mastery_level {
        let refreshed = ChallengeCatalog::pinned()?.refresh_roster(
            &next,
            context.now,
            AradCatalog::pinned()?,
        )?;
        if refreshed.changed {
            let previous = next
                .globals
                .get("AdventureAccounts")
                .and_then(|v| v.get(&row.account_id));
            next.globals["AdventureAccounts"][&row.account_id] =
                account_challenges(previous, &refreshed.account, context.now)?;
        }
    }
    let data = normalized_account(
        next.globals
            .get("AdventureAccounts")
            .and_then(|v| v.get(&row.account_id)),
        context.now,
    )?;
    let body = ChallengeCatalog::pinned()?.notification1763(&data, false)?;
    plan.packets
        .extend(challenge_changes(&context.cache.challenges, &body)?);
    plan.cache.challenges = body;
    plan.cache.mastery_level = mastery;
    if progress != *prior {
        if progress.materials == prior.materials {
            plan.packets
                .push(packet(1337, progress.update_body(row.id)));
        }
        if publish {
            if progress.materials != prior.materials {
                plan.packets.push(packet(
                    13,
                    crate::inventory::arad_inventory_body(&data["Materials"])?,
                ));
            }
            let profile = NativeAdventureProfile::from_snapshot(&next, context.now)?;
            plan.packets
                .push(packet(1331, profile.info_body(row.id, false)?));
            if progress.level != prior.level {
                let arad = AradAccountState::read_native(data["AradState"].as_str())?;
                let overview = AradOverview {
                    state: &arad,
                    characters: &next.characters,
                    team_level: i32::from(progress.level),
                    team_coins: progress.coins,
                    today: service_day(context.now)?,
                    region: 99,
                };
                plan.packets.push(packet(1878, overview.skills()?));
                let premium =
                    crate::premium_state::PremiumView::read(&next.globals, &row.account_id)?;
                let actor = ActorContext {
                    region: 99,
                    channel: 14,
                    adventure_name: &profile.name,
                    adventure_level: profile.level,
                    has_room: true,
                    black_diamond: false,
                    skill_contract: premium.skill_contract(context.now),
                    speech_standing: crate::social_state::standing(
                        &next.globals,
                        &row.account_id,
                        i32::from(row.id),
                    )?,
                    guild_id: context.guild.0,
                    guild_group: context.guild.1,
                };
                if context.runtime.phase == "Dungeon" {
                    plan.packets
                        .push(packet(2, dungeon_detailed_actor(row, &actor, context.now)?));
                } else if context.runtime.phase == "Town" {
                    plan.packets
                        .push(packet(2, detailed_actor(row, &actor, true, context.now)?));
                }
            }
        }
        plan.cache.progress = progress;
    }
    plan.globals = next.globals;
    Ok(plan)
}
