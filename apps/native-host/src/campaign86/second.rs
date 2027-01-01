//! CN100 second awakening. The quest graph, profession and opponent IDs come
//! from AwakeningProfiles, SoulTournament.Pvf and extended-quest-rooms at
//! 2eeba68f. All 63 branches were checked against the staged PVF. Keep the
//! two solo tournaments out of ordinary map settlement and card issuance.
use super::*;
use crate::room_loading::RoomRuntime;
use dof100_domain::native_awakening_source_metadata::raw_awakening_profile;
mod arena;
pub(crate) use arena::start;

pub(super) const YELLOW: u32 = 123;
pub(super) const BLUE: u32 = 124;

#[derive(Default)]
pub(super) struct Catalog {
    steps: BTreeMap<u32, (u8, u8, usize)>,
    arenas: BTreeMap<u32, Ordinary3Layout>,
}

fn branches() -> impl Iterator<Item = (u8, u8, &'static [u32])> {
    (0..16).flat_map(|job| {
        (0..=5).filter_map(move |branch| {
            let profile = raw_awakening_profile(job, branch, 2).ok()?;
            let [route] = profile.routes? else {
                return None;
            };
            Some((job, branch, *route))
        })
    })
}

impl Campaign {
    pub(super) fn install_second_awakening(&mut self) -> Result<(), StoreError> {
        for (job, branch, route) in branches() {
            if route.len() != 6 {
                return Err(INVALID);
            }
            for (index, &id) in route.iter().enumerate() {
                if self.nodes.contains_key(&id)
                    || self.second.steps.insert(id, (job, branch, index)).is_some()
                {
                    return Err(INVALID);
                }
                let (kind, data) = match index {
                    0 => ("[meet npc]", vec![126]),
                    1 => ("[seeking]", vec![3051, 10]),
                    2 => ("[clear map]", vec![95265]),
                    3 => ("[seeking]", vec![3052, 40]),
                    4 => ("[clear map]", vec![95266]),
                    5 => ("[clear map]", vec![95264]),
                    _ => return Err(INVALID),
                };
                if matches!(index, 2 | 4) {
                    let map = data[0] as u32;
                    self.second.arenas.insert(
                        id,
                        Ordinary3Layout {
                            dungeon: if index == 2 { YELLOW } else { BLUE },
                            quest: id,
                            first: map,
                            boss: map,
                            target: map,
                            maze: 0,
                            secondary: false,
                            rooms: vec![Ordinary3Cell {
                                id: map,
                                x: 0,
                                y: 0,
                                layer: false,
                            }],
                        },
                    );
                }
                if index == 5 {
                    self.grids.insert(id, vec!["BBFFFFEE".into()]);
                }
                self.nodes.insert(
                    id,
                    Node {
                        level: 75,
                        kind: kind.into(),
                        data,
                        sub: -1,
                        npc: if index == 0 { vec![(11, 0)] } else { vec![] },
                        hunt: vec![],
                    },
                );
                self.awards.insert_second_step(id, index == 5)?;
            }
        }
        if self.second.steps.len() != 63 * 6 {
            return Err(INVALID);
        }
        for (id, monsters) in [
            (95261, vec![]),
            (95262, vec![[402, 63461, 75, 0, 0, 255]]),
            (95263, vec![[403, 63458, 75, 0, 0, 255]]),
            (95264, vec![[404, 63464, 75, 3, 0, 255]]),
        ] {
            let room = Room {
                id,
                enemies: monsters.iter().map(|m| m[0]).collect(),
                monsters,
                teams: Default::default(),
                indexes: Default::default(),
            };
            if self.rooms.insert(id, room).is_some() {
                return Err(INVALID);
            }
        }
        Ok(())
    }
    pub(crate) fn second_step(&self, id: u32) -> bool {
        self.second.steps.contains_key(&id)
    }
    pub(crate) fn second_collection(&self, id: u32) -> bool {
        matches!(self.second.steps.get(&id), Some((_, _, 1 | 3)))
    }
    pub(crate) fn current_second_step(
        &self,
        row: &CharacterRecord,
        id: u32,
    ) -> Result<bool, StoreError> {
        let Some(&(job, branch, index)) = self.second.steps.get(&id) else {
            return Ok(false);
        };
        let grow = crate::completion_projection::grow(row)?;
        let career = if matches!(row.job, 9 | 10) && grow & 15 == 1 {
            0
        } else {
            grow & 15
        };
        if row.job != job || career != branch || grow >> 4 != 1 || !(75..=86).contains(&row.level) {
            return Ok(false);
        }
        let state = row.state()?;
        let done = quests::ids(&state, "completed_quests")?;
        let route = raw_awakening_profile(job, branch, 2)
            .map_err(|_| INVALID)?
            .routes
            .ok_or(INVALID)?[0];
        Ok(quests::accepted_ids(&state)?.contains(&id)
            && route[..index].iter().all(|p| done.contains(p))
            && !route[index..].iter().any(|p| done.contains(p))
            && NativeQuestCatalog::pinned()?.acceptance_character_eligible(row, id)?)
    }
    pub(super) fn in_tournament(&self, id: u32, dungeon: u32) -> bool {
        self.second
            .arenas
            .get(&id)
            .is_some_and(|l| l.dungeon == dungeon)
    }
    pub(super) fn select_tournament(
        &self,
        row: &CharacterRecord,
        dungeon: u32,
        difficulty: u8,
    ) -> Result<Option<(&Ordinary3Layout, u8)>, StoreError> {
        if difficulty > 4 {
            return Ok(None);
        }
        let state = row.state()?;
        for id in quests::accepted_ids(&state)? {
            if self.in_tournament(id, dungeon)
                && self.current_second_step(row, id)?
                && state["wisdom_map_ready"][id.to_string()] != true
            {
                return Ok(Some((&self.second.arenas[&id], 2)));
            }
        }
        Ok(None)
    }
}
#[cfg(test)]
pub(super) mod tests;
