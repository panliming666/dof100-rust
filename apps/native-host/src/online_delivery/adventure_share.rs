//! Read-only current-session actor projection for original account sharing.
//! The online registry and OwnerBinding remain the only owner authority.
use super::*;
use crate::{
    adventure_account::normalized_account,
    arad_packets::AradOverview,
    arad_state::AradAccountState,
    entry_actor::{ActorContext, detailed_actor, dungeon_detailed_actor},
};

#[derive(Clone)]
pub(crate) struct AdventureActorView {
    pub selected: CharacterRecord,
    pub phase: String,
    pub guild: (u32, u32),
    pub group: String,
}
fn invalid() -> io::Error {
    io::Error::other(StoreError::InvalidRecord)
}
impl PeerEndpoint {
    pub(crate) fn publish_adventure_actor(
        &self,
        view: Option<AdventureActorView>,
    ) -> Result<(), StoreError> {
        let mut state = self.state.lock().map_err(|_| StoreError::Unavailable)?;
        state.adventure_actor = view.filter(|view| {
            !self.writer.retired()
                && state.binding.as_ref().is_some_and(|binding| {
                    binding.account == view.selected.account_id
                        && binding.character == view.selected.id
                })
        });
        Ok(())
    }
    pub(crate) fn take_adventure_group(
        &self,
        account: &str,
        character: u16,
    ) -> Result<Option<String>, StoreError> {
        let mut state = self.state.lock().map_err(|_| StoreError::Unavailable)?;
        if self.writer.retired()
            || state
                .binding
                .as_ref()
                .is_none_or(|binding| binding.account != account || binding.character != character)
        {
            return Ok(None);
        }
        Ok(state.adventure_group_update.take())
    }
    /// Source ShareAdventureProfile, in recipient order. The retained actor
    /// row is never replaced by a fresh SQL role or fixed-material projection.
    pub(crate) fn share_profile(
        &self,
        binding: &OwnerBinding,
        snapshot: &NativeAccountSnapshot,
        now: i64,
        tick: i64,
    ) -> io::Result<bool> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| io::Error::other("online publication state"))?;
        if self.writer.retired()
            || state.binding.as_ref() != Some(binding)
            || binding.account != snapshot.account.id
        {
            return Ok(false);
        }
        let Some(prior) = state
            .adventure
            .as_ref()
            .filter(|cache| cache.owner == binding.character)
            .cloned()
        else {
            return Ok(false);
        };
        let view = state
            .adventure_actor
            .as_ref()
            .filter(|view| {
                view.selected.id == binding.character && view.selected.account_id == binding.account
            })
            .cloned()
            .ok_or_else(invalid)?;
        let profile =
            NativeAdventureProfile::from_snapshot(snapshot, now).map_err(io::Error::other)?;
        let progress = crate::adventure_session::AdventureProgress::read(snapshot, now)
            .map_err(io::Error::other)?;
        let data = normalized_account(
            snapshot
                .globals
                .get("AdventureAccounts")
                .and_then(|accounts| accounts.get(&binding.account)),
            now,
        )
        .map_err(io::Error::other)?;
        let level_changed = prior.progress.level != progress.level;
        let renamed = view.group != profile.name;
        if prior.progress.materials != progress.materials {
            let body = crate::inventory::arad_inventory_body(&progress.materials)
                .map_err(io::Error::other)?;
            self.writer.write_packet(
                MessageKey {
                    class: 0,
                    opcode: 13,
                },
                &body,
                false,
            )?;
        }
        // RememberAdventure precedes every subsequent write; retain the
        // challenge/mastery caches, and adopt even if N1363/N1331 later fails.
        let cache = state.adventure.as_mut().ok_or_else(invalid)?;
        cache.progress = progress;
        cache.day = data["LoginDay"]
            .as_i64()
            .and_then(|day| i32::try_from(day).ok())
            .ok_or_else(invalid)?;
        if let Some(actor) = state.adventure_actor.as_mut() {
            actor.group = profile.name.clone();
        }
        state.adventure_group_update = Some(profile.name.clone());
        #[cfg(test)]
        source_transport_fixture::observe_adventure_prefix(state.adventure.as_ref().unwrap());
        if renamed {
            self.writer.write_packet(
                MessageKey {
                    class: 0,
                    opcode: 1363,
                },
                &profile.name_body().map_err(io::Error::other)?,
                false,
            )?;
        }
        self.writer.write_packet(
            MessageKey {
                class: 0,
                opcode: 1331,
            },
            &profile
                .info_body(binding.character, false)
                .map_err(io::Error::other)?,
            false,
        )?;
        if level_changed {
            let arad = AradAccountState::read_native(data["AradState"].as_str())
                .map_err(io::Error::other)?;
            let today = i32::try_from(
                dof100_domain::FatigueDay::from_unix_seconds(now).ordinal() + 719_162,
            )
            .map_err(|_| invalid())?;
            let coins = data["Coins"]
                .as_i64()
                .and_then(|n| i32::try_from(n).ok())
                .ok_or_else(invalid)?;
            let overview = AradOverview {
                state: &arad,
                characters: &snapshot.characters,
                team_level: i32::from(profile.level),
                team_coins: coins,
                today,
                region: 99,
            };
            self.writer.write_packet(
                MessageKey {
                    class: 0,
                    opcode: 1878,
                },
                &overview.skills().map_err(io::Error::other)?,
                false,
            )?;
            if matches!(view.phase.as_str(), "Town" | "Dungeon") {
                let premium =
                    crate::premium_state::PremiumView::read(&snapshot.globals, &binding.account)
                        .map_err(io::Error::other)?;
                let context = ActorContext {
                    region: 99,
                    channel: 14,
                    adventure_name: &profile.name,
                    adventure_level: profile.level,
                    has_room: true,
                    black_diamond: false,
                    skill_contract: premium.skill_contract(now),
                    speech_standing: crate::social_state::standing(
                        &snapshot.globals,
                        &binding.account,
                        i32::from(binding.character),
                    )
                    .map_err(io::Error::other)?,
                    guild_id: view.guild.0,
                    guild_group: view.guild.1,
                };
                let body = if view.phase == "Dungeon" {
                    dungeon_detailed_actor(&view.selected, &context, now)
                } else {
                    detailed_actor(&view.selected, &context, true, now)
                }
                .map_err(io::Error::other)?;
                state.rest_profile_tick.get_or_insert(tick);
                self.writer.write_packet(
                    MessageKey {
                        class: 0,
                        opcode: 2,
                    },
                    &body,
                    false,
                )?;
            }
        }
        Ok(true)
    }
}
