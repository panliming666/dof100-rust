//! Detached A-103 fleet display from already committed observed account state.
//! Fixed C# fd72e699, Activities03/GameServer.SkyView03.cs (SkyPacket03),
//! GameServer.FestivalAirship.cs (Fleet), GameServer.SkyRoutes03.cs (AirDate03),
//! GameServer.SideMissions.cs (SideLog.Value), FestivalPlay.Pvf.cs, SideMissions.Pvf.cs.
//! No login facts, daily reset, fleet creation, docking, activity enablement,
//! storage access, transport, authority grant, or reward operation.

use crate::{AccountId, CharacterId};
use std::collections::{BTreeMap, BTreeSet};

#[path = "native_airship_panel_data.rs"]
mod data;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShipObservation {
    pub number: i32,
    pub model: i32,
    pub level: i32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FleetObservation {
    pub day: i32,
    pub port: i32,
    pub silver: i32,
    pub endurance: i32,
    pub home: i32,
    pub destination: i32,
    pub arrive_at: i64,
    pub formations: i32,
    pub ships: Vec<ShipObservation>,
    pub using: Vec<i32>,
    pub cargo: BTreeMap<i32, i32>,
    pub treasures: Vec<i32>,
    pub map: i32,
    pub cell: i32,
    pub collected: Vec<i32>,
    pub visited: Vec<i32>,
    pub daily_boxes: Vec<i32>,
    pub box_sites: Vec<i32>,
    pub treasure_sites: Vec<i32>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SideLogObservation {
    pub day: i32,
    pub last_connect: i32,
    pub today: BTreeMap<i32, i32>,
    pub total: BTreeMap<i32, i32>,
    pub daily_claims: u64,
    pub once_claims: u64,
    pub cities: Vec<i32>,
    pub found_sights: Vec<i32>,
}

/// Only the host's already verified observation of the current selection and
/// retrieved stored account document. This is not an authentication decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PanelObservation {
    pub current_account: AccountId,
    pub current_role: CharacterId,
    pub selected_account: AccountId,
    pub selected_role: CharacterId,
    pub document_account: AccountId,
    pub day: i32,
    pub source_start_day: i32,
    pub now_unix_seconds: i64,
    /// Observed from the source-equivalent trusted activity configuration.
    pub visible_together: bool,
    pub postgres_up: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PanelUnavailable {
    OwnerMismatch,
    ActivityUnavailable,
    RefreshNeeded,
    FutureObservation,
    InvalidObservation,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MapPoint {
    pub column: i32,
    pub row: i32,
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShipDisplay {
    pub model: i32,
    pub level_index: i32,
    pub active: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MissionDisplay {
    pub id: i32,
    pub count: i32,
    pub completed: bool,
    pub claimed_or_city_unlocked: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PortDisplay {
    pub id: i32,
    pub visited: bool,
    pub unlocked: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObjectDisplay {
    pub point: MapPoint,
    pub object: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SiteDisplay {
    pub point: MapPoint,
    pub claimed: bool,
    pub object: i32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FleetPanel {
    pub market: i32,
    /// Source display status: 2 automatic flight, 1 in port, 0 outside port.
    pub status: i32,
    pub home: i32,
    pub displayed_destination: i32,
    pub point: MapPoint,
    pub arrive_at: i64,
    pub formations: i32,
    pub silver: i32,
    pub capacity: i32,
    pub endurance: i32,
    pub power: i32,
    pub hold: i32,
    /// Indices into the observed ship order, not permanent ship numbers.
    pub active_slots: [i32; 5],
    pub dock: [Option<ShipDisplay>; 10],
    pub hold_items: Vec<i32>,
    pub missions: Vec<MissionDisplay>,
    pub ports: [PortDisplay; 8],
    pub collected: Vec<ObjectDisplay>,
    pub found_sights: Vec<i32>,
    pub boxes: Vec<SiteDisplay>,
    pub treasure_sites: Vec<SiteDisplay>,
}

// Endurance, Power, Hold by source boat model 201 through 207 and levels 1–3.
// The source's purchase/upgrade/sell price columns intentionally are not copied.
const BOATS: [([i32; 3], [i32; 3], [i32; 3]); 7] = [
    ([5, 6, 7], [15, 20, 25], [1, 1, 1]),
    ([3, 3, 3], [10, 15, 20], [3, 4, 5]),
    ([3, 3, 3], [100, 115, 130], [1, 1, 1]),
    ([5, 5, 5], [40, 45, 55], [5, 6, 7]),
    ([13, 14, 15], [50, 55, 60], [3, 3, 3]),
    ([9, 9, 9], [150, 160, 180], [1, 1, 1]),
    ([15, 15, 15], [200, 220, 230], [5, 6, 7]),
];

// Source SideQuests for event 2557 in array order (IDs 1..45).
// Only display goals are needed; not reward contents or progression rules.
const GOALS: [i32; 45] = [
    1, 5, 20, 30, 5, 7, 6, 1, 1, 1, 1, 1, 5, 9, 15, 22, 45_000, 90_000, 180_000, 300_000, 500_000,
    1, 45, 95, 3, 7, 12, 1, 3, 6, 2, 3, 6, 1, 1, 1, 50, 1, 3, 7, 1, 1, 1, 1, 1,
];

fn point(map: i32, cell: i32) -> Option<MapPoint> {
    if !(1..=30).contains(&map) || !(0..875).contains(&cell) {
        return None;
    }
    let (row, column) = data::REGIONS[(map - 1) as usize];
    Some(MapPoint {
        column,
        row,
        x: cell % 35,
        y: cell / 35,
    })
}

fn map_object(key: i32) -> Option<ObjectDisplay> {
    let map = key / 1000;
    let cell = key % 1000;
    let point = point(map, cell)?;
    let objects = data::OBJECTS[(map - 1) as usize];
    let object = objects
        .binary_search_by_key(&cell, |&(cell, _)| cell)
        .map_or(0, |index| objects[index].1);
    Some(ObjectDisplay { point, object })
}

fn ship_stats(ship: &ShipObservation) -> Option<(i32, i32, i32)> {
    if !(201..=207).contains(&ship.model) || !(1..=3).contains(&ship.level) || ship.number <= 0 {
        return None;
    }
    let (endurance, power, hold) = BOATS[(ship.model - 201) as usize];
    let level = (ship.level - 1) as usize;
    Some((endurance[level], power[level], hold[level]))
}

fn legal_port(id: i32) -> bool {
    (301..=308).contains(&id)
}

/// Project only an existing same-day, post-login, post-dock committed state.
/// The original network publisher first records login/daily state and may dock
/// and commit. Such a refresh must happen elsewhere before this helper is used.
/// Malformed observations are conservatively rejected, not repaired.
/// Neither argument is mutated and the result carries no operation authority.
pub fn observe_fleet_panel(
    context: PanelObservation,
    fleet: &FleetObservation,
    log: &SideLogObservation,
) -> Result<FleetPanel, PanelUnavailable> {
    use PanelUnavailable::*;
    if context.current_account != context.selected_account
        || context.current_account != context.document_account
        || context.current_role != context.selected_role
    {
        return Err(OwnerMismatch);
    }
    if !context.visible_together || context.postgres_up {
        return Err(ActivityUnavailable);
    }
    if fleet.day > context.day || log.day > context.day || log.last_connect > context.day {
        return Err(FutureObservation);
    }
    if fleet.day != context.day
        || log.day != context.day
        || log.last_connect != context.day
        || (fleet.destination > 0
            && fleet.arrive_at > 0
            && fleet.arrive_at <= context.now_unix_seconds)
    {
        return Err(RefreshNeeded);
    }
    if fleet.ships.len() > 10
        || fleet.ships.is_empty()
        || fleet.using.len() > 5
        || !legal_port(fleet.home)
        || (fleet.port != 0 && !legal_port(fleet.port))
        || (fleet.destination != 0 && !legal_port(fleet.destination))
        || fleet.silver < 0
        || fleet.endurance < 0
        || fleet.formations < 0
        || fleet.arrive_at < 0
        || (fleet.destination > 0 && fleet.arrive_at == 0)
        || fleet
            .ships
            .iter()
            .map(|s| s.number)
            .collect::<BTreeSet<_>>()
            .len()
            != fleet.ships.len()
        || fleet.using.iter().collect::<BTreeSet<_>>().len() != fleet.using.len()
    {
        return Err(InvalidObservation);
    }
    let mut dock = [None; 10];
    let mut active_slots = [-1; 5];
    let (mut capacity, mut power, mut hold) = (0, 0, 0);
    for (index, ship) in fleet.ships.iter().enumerate() {
        let (e, p, h) = ship_stats(ship).ok_or(InvalidObservation)?;
        let active = fleet.using.contains(&ship.number);
        if active {
            capacity += e;
            power += p;
            hold += h;
        }
        dock[index] = Some(ShipDisplay {
            model: ship.model,
            level_index: ship.level - 1,
            active,
        });
    }
    for (index, number) in fleet.using.iter().enumerate() {
        let ship_slot = fleet
            .ships
            .iter()
            .position(|ship| ship.number == *number)
            .ok_or(InvalidObservation)?;
        active_slots[index] = ship_slot as i32;
    }
    if fleet.treasures.contains(&701) {
        capacity += 5;
    }
    let mut cargo_count = 0_i32;
    for (&item, &count) in &fleet.cargo {
        if !(1..=24).contains(&item) || count <= 0 {
            return Err(InvalidObservation);
        }
        cargo_count = cargo_count.checked_add(count).ok_or(InvalidObservation)?;
        if cargo_count > hold {
            return Err(InvalidObservation);
        }
    }
    let hold_items = fleet
        .cargo
        .iter()
        .flat_map(|(&item, &count)| std::iter::repeat_n(item, count as usize))
        .collect();
    let missions = GOALS
        .iter()
        .enumerate()
        .map(|(index, &goal)| {
            let id = index as i32 + 1;
            let daily = id <= 7;
            let count = if daily { &log.today } else { &log.total }
                .get(&id)
                .copied()
                .unwrap_or(0);
            let claimed = if id >= 38 {
                log.cities.contains(&(301 + id - 38))
            } else {
                let flags = if daily {
                    log.daily_claims
                } else {
                    log.once_claims
                };
                (flags & (1_u64 << id)) != 0
            };
            MissionDisplay {
                id,
                count,
                completed: count >= goal,
                claimed_or_city_unlocked: claimed,
            }
        })
        .collect();
    let ports = std::array::from_fn(|index| {
        let id = 301 + index as i32;
        PortDisplay {
            id,
            visited: fleet.visited.contains(&id),
            unlocked: log.cities.contains(&id),
        }
    });
    let collected = fleet
        .collected
        .iter()
        .take(300)
        .map(|&key| map_object(key).ok_or(InvalidObservation))
        .collect::<Result<_, _>>()?;
    let boxes = fleet
        .box_sites
        .iter()
        .take(10)
        .map(|&key| {
            let object = map_object(key).ok_or(InvalidObservation)?;
            if object.object != 601 {
                return Err(InvalidObservation);
            }
            Ok(SiteDisplay {
                point: object.point,
                object: object.object,
                claimed: fleet.daily_boxes.contains(&key),
            })
        })
        .collect::<Result<_, _>>()?;
    let treasure_sites = fleet
        .treasure_sites
        .iter()
        .take(3)
        .map(|&key| {
            let object = map_object(key).ok_or(InvalidObservation)?;
            if !(701..=703).contains(&object.object) {
                return Err(InvalidObservation);
            }
            Ok(SiteDisplay {
                point: object.point,
                object: object.object,
                claimed: fleet.treasures.contains(&object.object),
            })
        })
        .collect::<Result<_, _>>()?;
    Ok(FleetPanel {
        market: (i64::from(context.day) - i64::from(context.source_start_day)).rem_euclid(49)
            as i32,
        status: if fleet.destination > 0 {
            2
        } else if fleet.port > 0 {
            1
        } else {
            0
        },
        home: fleet.home,
        displayed_destination: if fleet.destination > 0 {
            fleet.destination
        } else {
            fleet.home
        },
        point: point(fleet.map, fleet.cell).ok_or(InvalidObservation)?,
        arrive_at: fleet.arrive_at,
        formations: fleet.formations,
        silver: fleet.silver,
        capacity,
        endurance: fleet.endurance,
        power,
        hold,
        active_slots,
        dock,
        hold_items,
        missions,
        ports,
        collected,
        found_sights: log.found_sights.iter().copied().take(8).collect(),
        boxes,
        treasure_sites,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> PanelObservation {
        let account = AccountId::new(1).unwrap();
        let role = CharacterId::new(11).unwrap();
        PanelObservation {
            current_account: account,
            current_role: role,
            selected_account: account,
            selected_role: role,
            document_account: account,
            day: 100,
            source_start_day: 103,
            now_unix_seconds: 5000,
            visible_together: true,
            postgres_up: false,
        }
    }

    fn fleet() -> FleetObservation {
        FleetObservation {
            day: 100,
            port: 301,
            silver: 1234,
            endurance: 7,
            home: 301,
            destination: 0,
            arrive_at: 0,
            formations: 2,
            ships: vec![
                ShipObservation {
                    number: 20,
                    model: 201,
                    level: 3,
                },
                ShipObservation {
                    number: 8,
                    model: 202,
                    level: 2,
                },
                ShipObservation {
                    number: 19,
                    model: 207,
                    level: 3,
                },
            ],
            using: vec![19, 8],
            cargo: BTreeMap::from([(7, 2), (2, 3)]),
            treasures: vec![701],
            map: 19,
            cell: 328,
            collected: vec![1066, 1113, 1000],
            visited: vec![301, 308],
            daily_boxes: vec![1113],
            box_sites: vec![1113, 1837, 2233, 2292, 2501, 2543, 3267, 3742, 3772, 3801],
            treasure_sites: vec![24036, 6054, 25045],
        }
    }

    fn log() -> SideLogObservation {
        SideLogObservation {
            day: 100,
            last_connect: 100,
            today: BTreeMap::from([(1, 1), (2, 4), (8, 999)]),
            total: BTreeMap::from([(1, 999), (8, 1), (39, 3)]),
            daily_claims: 1 << 1,
            once_claims: (1 << 8) | (1 << 38),
            cities: vec![302],
            found_sights: vec![802, 801],
        }
    }

    #[test]
    fn ordered_current_fleet_display_is_repeatable_and_detached() {
        let f = fleet();
        let l = log();
        let raw = (f.clone(), l.clone());
        let view = observe_fleet_panel(context(), &f, &l).unwrap();
        assert_eq!(view, observe_fleet_panel(context(), &f, &l).unwrap());
        assert_eq!((f, l), raw);
        assert_eq!(
            (
                view.market,
                view.status,
                view.home,
                view.displayed_destination
            ),
            (46, 1, 301, 301)
        );
        assert_eq!(
            (view.capacity, view.power, view.hold, view.endurance),
            (23, 245, 11, 7)
        );
        assert_eq!(view.active_slots, [2, 1, -1, -1, -1]);
        assert_eq!(
            view.dock[0],
            Some(ShipDisplay {
                model: 201,
                level_index: 2,
                active: false
            })
        );
        assert_eq!(
            view.dock[1],
            Some(ShipDisplay {
                model: 202,
                level_index: 1,
                active: true
            })
        );
        assert_eq!(
            view.dock[2],
            Some(ShipDisplay {
                model: 207,
                level_index: 2,
                active: true
            })
        );
        assert!(view.dock[3..].iter().all(Option::is_none));
        assert_eq!(view.hold_items, [2, 2, 2, 7, 7]);
        assert_eq!(
            view.point,
            MapPoint {
                column: 4,
                row: 3,
                x: 13,
                y: 9
            }
        );
        assert_eq!(
            view.collected.iter().map(|p| p.object).collect::<Vec<_>>(),
            [401, 601, 0]
        );
        assert_eq!(
            view.boxes.iter().map(|b| b.claimed).collect::<Vec<_>>(),
            [
                true, false, false, false, false, false, false, false, false, false
            ]
        );
        assert_eq!(
            view.treasure_sites
                .iter()
                .map(|s| (s.object, s.claimed))
                .collect::<Vec<_>>(),
            [(701, true), (702, false), (703, false)]
        );
        assert_eq!(view.found_sights, [802, 801]);
    }

    #[test]
    fn original_daily_once_and_hidden_city_display_use_distinct_values() {
        let view = observe_fleet_panel(context(), &fleet(), &log()).unwrap();
        assert_eq!(view.missions.len(), 45);
        assert_eq!(
            view.missions[0],
            MissionDisplay {
                id: 1,
                count: 1,
                completed: true,
                claimed_or_city_unlocked: true
            }
        );
        assert_eq!(
            view.missions[1],
            MissionDisplay {
                id: 2,
                count: 4,
                completed: false,
                claimed_or_city_unlocked: false
            }
        );
        assert_eq!(
            view.missions[7],
            MissionDisplay {
                id: 8,
                count: 1,
                completed: true,
                claimed_or_city_unlocked: true
            }
        );
        // Hidden city rows use city membership, not the OnceClaims bitset.
        assert_eq!(
            view.missions[37],
            MissionDisplay {
                id: 38,
                count: 0,
                completed: false,
                claimed_or_city_unlocked: false
            }
        );
        assert_eq!(
            view.missions[38],
            MissionDisplay {
                id: 39,
                count: 3,
                completed: true,
                claimed_or_city_unlocked: true
            }
        );
        assert_eq!(
            view.ports[0],
            PortDisplay {
                id: 301,
                visited: true,
                unlocked: false
            }
        );
        assert_eq!(
            view.ports[1],
            PortDisplay {
                id: 302,
                visited: false,
                unlocked: true
            }
        );
        assert_eq!(
            view.ports[7],
            PortDisplay {
                id: 308,
                visited: true,
                unlocked: false
            }
        );
    }

    #[test]
    fn all_models_levels_and_maps_use_fixed_display_facts() {
        let expected = [
            ([5, 6, 7], [15, 20, 25], [1, 1, 1]),
            ([3, 3, 3], [10, 15, 20], [3, 4, 5]),
            ([3, 3, 3], [100, 115, 130], [1, 1, 1]),
            ([5, 5, 5], [40, 45, 55], [5, 6, 7]),
            ([13, 14, 15], [50, 55, 60], [3, 3, 3]),
            ([9, 9, 9], [150, 160, 180], [1, 1, 1]),
            ([15, 15, 15], [200, 220, 230], [5, 6, 7]),
        ];
        for (i, (e, p, h)) in expected.into_iter().enumerate() {
            for j in 0..3 {
                let s = ShipObservation {
                    number: 1,
                    model: 201 + i as i32,
                    level: 1 + j as i32,
                };
                assert_eq!(ship_stats(&s), Some((e[j], p[j], h[j])));
            }
        }
        assert_eq!(data::OBJECTS.iter().map(|m| m.len()).sum::<usize>(), 1300);
        for (index, coordinates) in data::REGIONS.iter().enumerate() {
            let map = index as i32 + 1;
            assert_eq!(
                point(map, 874),
                Some(MapPoint {
                    row: coordinates.0,
                    column: coordinates.1,
                    x: 34,
                    y: 24
                })
            );
            for &(cell, object) in data::OBJECTS[index] {
                assert_eq!(map_object(map * 1000 + cell).unwrap().object, object);
            }
        }
    }

    #[test]
    fn flight_and_port_status_use_source_priority_without_advancing_time() {
        let mut f = fleet();
        f.port = 0;
        assert_eq!(
            observe_fleet_panel(context(), &f, &log()).unwrap().status,
            0
        );
        f.destination = 308;
        f.arrive_at = 5001;
        let view = observe_fleet_panel(context(), &f, &log()).unwrap();
        assert_eq!(
            (view.status, view.displayed_destination, view.arrive_at),
            (2, 308, 5001)
        );
        f.arrive_at = 5000;
        assert_eq!(
            observe_fleet_panel(context(), &f, &log()),
            Err(PanelUnavailable::RefreshNeeded)
        );
        f.arrive_at = 4999;
        assert_eq!(
            observe_fleet_panel(context(), &f, &log()),
            Err(PanelUnavailable::RefreshNeeded)
        );
    }

    #[test]
    fn no_fleet_is_created_or_progress_fabricated_when_refresh_or_owner_missing() {
        let (c, f, l) = (context(), fleet(), log());
        assert_eq!(
            observe_fleet_panel(
                PanelObservation {
                    document_account: AccountId::new(2).unwrap(),
                    ..c
                },
                &f,
                &l
            ),
            Err(PanelUnavailable::OwnerMismatch)
        );
        assert_eq!(
            observe_fleet_panel(
                PanelObservation {
                    selected_account: AccountId::new(2).unwrap(),
                    ..c
                },
                &f,
                &l
            ),
            Err(PanelUnavailable::OwnerMismatch)
        );
        assert_eq!(
            observe_fleet_panel(
                PanelObservation {
                    selected_role: CharacterId::new(12).unwrap(),
                    ..c
                },
                &f,
                &l
            ),
            Err(PanelUnavailable::OwnerMismatch)
        );
        assert_eq!(
            observe_fleet_panel(
                PanelObservation {
                    visible_together: false,
                    ..c
                },
                &f,
                &l
            ),
            Err(PanelUnavailable::ActivityUnavailable)
        );
        assert_eq!(
            observe_fleet_panel(
                PanelObservation {
                    postgres_up: true,
                    ..c
                },
                &f,
                &l
            ),
            Err(PanelUnavailable::ActivityUnavailable)
        );
        assert_eq!(
            observe_fleet_panel(PanelObservation { day: 99, ..c }, &f, &l),
            Err(PanelUnavailable::FutureObservation)
        );
        assert_eq!(
            observe_fleet_panel(PanelObservation { day: 101, ..c }, &f, &l),
            Err(PanelUnavailable::RefreshNeeded)
        );
        let mut missing = l.clone();
        missing.last_connect = 99;
        assert_eq!(
            observe_fleet_panel(c, &f, &missing),
            Err(PanelUnavailable::RefreshNeeded)
        );
    }

    #[test]
    fn malformed_or_impossible_dock_cargo_and_map_views_reject() {
        let mut f = fleet();
        f.using.push(999);
        assert_eq!(
            observe_fleet_panel(context(), &f, &log()),
            Err(PanelUnavailable::InvalidObservation)
        );
        let mut f = fleet();
        f.ships.push(f.ships[0]);
        assert_eq!(
            observe_fleet_panel(context(), &f, &log()),
            Err(PanelUnavailable::InvalidObservation)
        );
        let mut f = fleet();
        f.ships[0].level = 4;
        assert_eq!(
            observe_fleet_panel(context(), &f, &log()),
            Err(PanelUnavailable::InvalidObservation)
        );
        let mut f = fleet();
        f.cargo.insert(2, i32::MAX);
        assert_eq!(
            observe_fleet_panel(context(), &f, &log()),
            Err(PanelUnavailable::InvalidObservation)
        );
        let mut f = fleet();
        f.map = 31;
        assert_eq!(
            observe_fleet_panel(context(), &f, &log()),
            Err(PanelUnavailable::InvalidObservation)
        );
        let mut f = fleet();
        f.box_sites[0] = 1066;
        assert_eq!(
            observe_fleet_panel(context(), &f, &log()),
            Err(PanelUnavailable::InvalidObservation)
        );
        let mut f = fleet();
        f.treasure_sites[0] = 1113;
        assert_eq!(
            observe_fleet_panel(context(), &f, &log()),
            Err(PanelUnavailable::InvalidObservation)
        );
    }

    #[test]
    fn panel_caps_map_arrays_at_original_display_limits() {
        let mut f = fleet();
        let mut l = log();
        f.collected = vec![1066; 301];
        f.box_sites = vec![1113; 11];
        f.treasure_sites = vec![24036; 4];
        l.found_sights = vec![801; 9];
        let view = observe_fleet_panel(context(), &f, &l).unwrap();
        assert_eq!(
            (
                view.collected.len(),
                view.boxes.len(),
                view.treasure_sites.len(),
                view.found_sights.len()
            ),
            (300, 10, 3, 8)
        );
    }

    #[test]
    fn original_mission_signed_counts_goals_and_independent_flags() {
        // Fixed source SideMissions goals (Event 2557, IDs 1..45), used
        // only as the independent oracle for synthetic display observations.
        let goals = [
            1, 5, 20, 30, 5, 7, 6, 1, 1, 1, 1, 1, 5, 9, 15, 22, 45_000, 90_000, 180_000, 300_000,
            500_000, 1, 45, 95, 3, 7, 12, 1, 3, 6, 2, 3, 6, 1, 1, 1, 50, 1, 3, 7, 1, 1, 1, 1, 1,
        ];
        let f = fleet();
        for (index, goal) in goals.into_iter().enumerate() {
            let id = index as i32 + 1;
            let daily = id <= 7;
            for count in [i32::MIN, goal - 1, goal, i32::MAX] {
                for flagged in [false, true] {
                    let mut l = log();
                    l.today.clear();
                    l.total.clear();
                    l.cities.clear();
                    l.daily_claims = 0;
                    l.once_claims = 0;
                    // Wrong dictionary and wrong flag must never win.
                    if daily {
                        l.total
                            .insert(id, if count == i32::MAX { 0 } else { i32::MAX });
                        l.today.insert(id, count);
                        l.once_claims = 1u64 << id;
                        if flagged {
                            l.daily_claims = 1u64 << id;
                        }
                    } else {
                        l.today
                            .insert(id, if count == i32::MAX { 0 } else { i32::MAX });
                        l.total.insert(id, count);
                        l.daily_claims = 1u64 << id;
                        if id >= 38 {
                            // Source city goals ignore both claim masks.
                            l.once_claims = 1u64 << id;
                            if flagged {
                                l.cities.push(301 + id - 38);
                            }
                        } else if flagged {
                            l.once_claims = 1u64 << id;
                        }
                    }
                    let before = l.clone();
                    let rendered = observe_fleet_panel(context(), &f, &l).unwrap();
                    assert_eq!(rendered.missions.len(), 45);
                    assert_eq!(
                        rendered.missions[index],
                        MissionDisplay {
                            id,
                            count,
                            completed: count >= goal,
                            claimed_or_city_unlocked: flagged,
                        }
                    );
                    assert_eq!(l, before);
                }
            }
        }
    }
}
