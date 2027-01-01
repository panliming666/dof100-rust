use super::*;
#[derive(Deserialize)]
struct Sources<T> {
    sources: BTreeMap<String, T>,
}
#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct PoolFile {
    equipment_by_id: BTreeMap<u32, Equipment>,
    pools: BTreeMap<String, Pool>,
}
#[derive(Deserialize, Debug, PartialEq, Eq)]
struct Pool {
    ids: Vec<u32>,
}
#[derive(Deserialize, Debug, PartialEq, Eq)]
struct Equipment {
    lv: u8,
    rate: u32,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rules {
    rooms: Vec<HellRoom>,
    groups: BTreeMap<u32, BTreeMap<String, Vec<Entity>>>,
    tiers: Vec<Tier>,
    ordinary_pass_items: Vec<Pass>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pass {
    id: u32,
    count: u32,
    except_scopes: Vec<u32>,
}
#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct Tier {
    mode: u8,
    group_key: String,
    manual_weight: u32,
    attempts: u8,
    hit_numerator: Option<u32>,
    epic_numerator: Option<u32>,
}
#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HellRoom {
    pub dungeon_id: u32,
    pub worldmap_id100: u32,
    pub mode: Mode,
    pub seal_map_id: Option<u32>,
    pub seal_door_pos: Vec<u32>,
    pub hit_count: Vec<u32>,
    pub seal_door_appear_rate: Vec<u32>,
    pub ticket_count: u32,
    pub ticket_item_ids: Vec<u32>,
    pool: String,
    waves: Vec<Wave>,
}
#[derive(Deserialize, Debug, PartialEq, Eq)]
struct Wave {
    order: u32,
    group: u32,
    weight: u32,
}
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Entity {
    pub id: u32,
    pub flag: u8,
}
pub struct HellCatalog {
    rooms: Rules,
    tiers: Vec<Tier>,
    pools: PoolFile,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Encounter<'a> {
    pub room: &'a HellRoom,
    pub ticket: (u32, u32),
    pub waves: Vec<Vec<Entity>>,
    pub tier: u8,
    odds: &'a Tier,
    items: &'a PoolFile,
    resolved: Option<Vec<u32>>,
}
impl HellCatalog {
    pub(super) fn load(root: &Path) -> io::Result<Self> {
        let mut h: Sources<Rules> = read(
            root,
            "hell-routes.json",
            "a75619bafc0e7ca3323505a4fe9cc785c5b42cedcf7cdba811bcfcb3fc2960b6",
        )?;
        let mut gear: Sources<PoolFile> = read(
            root,
            "legacy-epic-pools.json",
            "bbd0a20f4ee7f51df73c3e108908bead67ac69279d72c2f2b06393e06662b3df",
        )?;
        let rooms = h.sources.remove("100").ok_or(io::ErrorKind::InvalidData)?;
        let tiers = h
            .sources
            .remove("95")
            .ok_or(io::ErrorKind::InvalidData)?
            .tiers;
        let pools = gear
            .sources
            .remove("95")
            .ok_or(io::ErrorKind::InvalidData)?;
        Ok(Self {
            rooms,
            tiers,
            pools,
        })
    }
    pub fn rooms(&self) -> &[HellRoom] {
        &self.rooms.rooms
    }
    pub fn epic_count(&self, level: u8) -> usize {
        self.pools
            .equipment_by_id
            .values()
            .filter(|e| e.lv == level)
            .count()
    }
    pub(crate) fn legacy_equipment(&self) -> impl Iterator<Item = u32> + '_ {
        self.pools
            .equipment_by_id
            .iter()
            .filter(|(_, e)| e.lv <= 85)
            .map(|(&id, _)| id)
    }
    /// The caller supplies only unlocked, unexpired, usable totals in bag order.
    /// Cost and original entry must commit atomically. No implicit free admission.
    fn payment(&self, room: &HellRoom, bag: &[(u32, u32)]) -> Option<(u32, u32)> {
        if room.mode == Mode::HellParty {
            for &(id, available) in bag {
                if let Some(p) = self.rooms.ordinary_pass_items.iter().find(|p| {
                    p.id == id
                        && (p.except_scopes.is_empty()
                            || (id == 10161613
                                && p.except_scopes == [49]
                                && matches!(room.worldmap_id100, 19 | 32 | 39)))
                }) && available >= p.count
                {
                    return Some((id, p.count));
                }
            }
        }
        room.ticket_item_ids
            .iter()
            .find(|&&id| bag.iter().any(|&(i, n)| i == id && n >= room.ticket_count))
            .map(|&id| (id, room.ticket_count))
    }
}
impl StageResources {
    /// Only use server entropy. The selector is zero for automatic tier selection.
    pub fn encounter(
        &self,
        c: &EntryContext<'_>,
        selector: u8,
        bag: &[(u32, u32)],
        rng: &mut impl FnMut(u32) -> u32,
    ) -> Option<Encounter<'_>> {
        let r = self.resolve(c)?;
        let h = &self.hell;
        let room = h.rooms.rooms.iter().find(|x| {
            x.dungeon_id == r.dungeon_id && x.worldmap_id100 == r.worldmap_id && x.mode == r.mode
        })?;
        let ticket = h.payment(room, bag)?;
        let odds = if selector == 0 {
            draw(&h.tiers, |t| t.manual_weight, rng)?
        } else {
            h.tiers.iter().find(|t| t.mode == selector)?
        };
        let mut by_order = BTreeMap::<u32, Vec<&Wave>>::new();
        for w in &room.waves {
            if w.weight > 0
                && h.rooms
                    .groups
                    .get(&w.group)?
                    .get(&odds.group_key)
                    .is_some_and(|g| !g.is_empty())
            {
                by_order.entry(w.order).or_default().push(w);
            }
        }
        let mut waves = Vec::new();
        for group in by_order.values() {
            let w = draw(group, |w| w.weight, rng)?;
            waves.push(h.rooms.groups.get(&w.group)?.get(&odds.group_key)?.clone());
        }
        if waves.is_empty() != (room.mode == Mode::TimeRift) {
            return None;
        }
        Some(Encounter {
            room,
            ticket,
            waves,
            tier: odds.mode,
            odds,
            items: &h.pools,
            resolved: None,
        })
    }
}
#[derive(PartialEq, Eq)]
pub enum Kill {
    Pillar {
        wave_index: usize,
        remaining_after: usize,
    },
    RiftBoss,
    Other,
}
impl Encounter<'_> {
    /// 95 DungeonHellRewardPolicy.EpicFragmentRolls. Shard creation weights
    /// in the 100 client agree with the pinned legacy equipment weights for
    /// all 599 entries in the 75-85 pool. Use the native piece IDs.
    pub(crate) fn fragments(
        &self,
        difficulty: u8,
        rng: &mut impl FnMut(u32) -> u32,
    ) -> Option<Vec<u32>> {
        self.resolved.as_ref()?;
        let attempts =
            *[5usize, 6, 8, 9, 10].get(usize::from(difficulty))? + usize::from(self.tier == 1);
        let ids = &self.items.pools.get(&self.room.pool)?.ids;
        let gear = &self.items.equipment_by_id;
        (0..attempts)
            .map(|_| {
                let id = *draw(ids, |id| gear[id].rate, rng)?;
                Some(
                    dof100_domain::native_epic_piece_metadata::original_epic_piece_by_equipment(
                        id,
                    )?
                    .piece,
                )
            })
            .collect()
    }

    /// Called only on a committed hostile death. An empty vector is still a
    /// completed roll. Replay must not create a second grant, even after a miss.
    pub fn death(&mut self, kill: Kill, rng: &mut impl FnMut(u32) -> u32) -> Option<&[u32]> {
        let last = match kill {
            Kill::Pillar {
                wave_index,
                remaining_after: 0,
            } => {
                self.room.mode == Mode::HellParty
                    && wave_index.checked_add(1) == Some(self.waves.len())
            }
            Kill::RiftBoss => self.room.mode == Mode::TimeRift,
            _ => false,
        };
        if !last || self.resolved.is_some() {
            return None;
        }
        let mut result = Vec::new();
        let ids = &self.items.pools.get(&self.room.pool)?.ids;
        let gear = &self.items.equipment_by_id;
        for _ in 0..self.odds.attempts {
            if rng(1001) < self.odds.hit_numerator? && rng(1_000_000) < self.odds.epic_numerator? {
                let id = *draw(ids, |id| gear[id].rate, rng)?;
                result.push(id)
            }
        }
        self.resolved = Some(result);
        self.resolved.as_deref()
    }
}
