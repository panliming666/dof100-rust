//! Native overview notifications from committed account state and original catalogs.
//! Rendering never rolls attributes, changes expedition state or credits a wallet.
use crate::{
    arad_catalog::{AradCatalog, AradRaid},
    arad_state::{AradAccountState, AradCampaignState, AradRun, AradSeat},
    store::{CharacterRecord, StoreError},
};
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use std::collections::BTreeSet;

pub struct AradOverview<'a> {
    pub state: &'a AradAccountState,
    pub characters: &'a [CharacterRecord],
    pub team_level: i32,
    pub team_coins: i32,
    /// DateOnly ordinal at China 06:00, as used by AdventureServiceDay.
    pub today: i32,
    pub region: u8,
}
pub struct AradNotification {
    pub opcode: u16,
    pub body: Vec<u8>,
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn put(out: &mut [u8], offset: usize, value: i32) {
    out[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}
fn word(out: &mut Vec<u8>, value: i32) {
    out.extend(value.to_le_bytes());
}
fn name(out: &mut [u8], value: &str) -> Result<(), StoreError> {
    let codec = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| invalid())?;
    let mut offset = 0;
    for c in value.chars() {
        let bytes = codec
            .encode_text(c.encode_utf8(&mut [0; 4]))
            .map_err(|_| invalid())?;
        if offset + bytes.len() >= out.len() {
            break;
        }
        out[offset..offset + bytes.len()].copy_from_slice(&bytes);
        offset += bytes.len();
    }
    Ok(())
}
fn active(value: u32) -> bool {
    value != 0 && value != u32::MAX
}
fn member_key(seat: &AradSeat) -> i32 {
    if active(seat.character) {
        seat.character as i32
    } else if active(seat.mercenary) {
        (seat.mercenary as i32).wrapping_neg()
    } else {
        0
    }
}
fn seat(out: &mut [u8], seat: &AradSeat) {
    let (character, mercenary, region) = if member_key(seat) == 0 {
        (0, 0, 0)
    } else if active(seat.mercenary) {
        (0, seat.mercenary, 0)
    } else {
        (seat.character, 0, seat.region)
    };
    out[..4].copy_from_slice(&mercenary.to_le_bytes());
    out[4..8].copy_from_slice(&region.to_le_bytes());
    out[8..12].copy_from_slice(&character.to_le_bytes());
}
fn attributes(state: &AradCampaignState, key: i32) -> Result<&[i32], StoreError> {
    state
        .daily_attributes
        .get(&key)
        .map(Vec::as_slice)
        .ok_or_else(invalid)
}
fn hidden(raid: &AradRaid, run: &AradRun) -> bool {
    raid.area == 1
        && raid.scene == 1
        && (30001..=30006).contains(&raid.id)
        && run.monster == 50007
        && run.dungeon == raid.id
        && run.power >= raid.power
        && run.seats.len() == raid.party_size
        && run.seats.iter().all(|s| member_key(s) != 0)
        && run
            .seats
            .iter()
            .map(member_key)
            .collect::<BTreeSet<_>>()
            .len()
            == raid.party_size
}
impl AradOverview<'_> {
    pub fn initial_notifications(
        &self,
        catalog: &AradCatalog,
    ) -> Result<Vec<AradNotification>, StoreError> {
        let mut result = Vec::with_capacity(9);
        for (opcode, body) in [
            (1878, self.skills()?),
            (1879, self.presets()?),
            (1880, self.members(catalog, true, false)?),
            (1882, self.members(catalog, false, false)?),
            (1881, self.progress(catalog)?),
            (1883, self.status()),
            (1884, self.gabriel()),
            (1970, self.conquest_counts(catalog)?),
            (1969, self.conquest(catalog)?),
        ] {
            result.push(AradNotification { opcode, body });
        }
        Ok(result)
    }
    pub fn skills(&self) -> Result<Vec<u8>, StoreError> {
        let sum = self
            .state
            .skills
            .iter()
            .try_fold(0i32, |sum, &v| sum.checked_add(v))
            .ok_or_else(invalid)?;
        let mut out = Vec::with_capacity(12);
        word(
            &mut out,
            self.team_level.checked_sub(sum).ok_or_else(invalid)?.max(0),
        );
        for points in self.state.skills {
            out.extend(u16::try_from(points).map_err(|_| invalid())?.to_le_bytes());
        }
        Ok(out)
    }
    pub fn presets(&self) -> Result<Vec<u8>, StoreError> {
        let mut out = vec![0; 4 + 11 * 73];
        put(&mut out, 0, 11);
        for i in 0..=10 {
            let row = &mut out[4 + i * 73..4 + (i + 1) * 73];
            put(row, 0, i as i32);
            let group = if i == 0 {
                self.state.current.as_ref()
            } else {
                self.state
                    .roster
                    .presets
                    .iter()
                    .find(|p| p.index == i as u32)
            };
            let Some(group) = group else { continue };
            if group.seats.len() < 4 {
                return Err(invalid());
            }
            name(&mut row[4..25], &group.name)?;
            for (j, entry) in group.seats.iter().take(4).enumerate() {
                seat(&mut row[25 + j * 12..37 + j * 12], entry);
            }
        }
        Ok(out)
    }
    pub fn members(
        &self,
        catalog: &AradCatalog,
        heroes: bool,
        update: bool,
    ) -> Result<Vec<u8>, StoreError> {
        let units = if heroes {
            &self.state.roster.heroes
        } else {
            &self.state.roster.mercenaries
        };
        if units.len() > 65535 {
            return Err(invalid());
        }
        let mut out = vec![0; 8 + units.len() * 69];
        put(&mut out, 0, i32::from(update));
        put(&mut out, 4, units.len() as i32);
        for (i, unit) in units.iter().enumerate() {
            let row = &mut out[8 + i * 69..8 + (i + 1) * 69];
            let key = if unit.grade == 5 {
                row[0] = if heroes { self.region } else { 0 };
                put(row, 1, unit.id);
                let character = self
                    .characters
                    .iter()
                    .find(|c| i32::from(c.id) == unit.id)
                    .ok_or_else(invalid)?;
                name(&mut row[9..39], &character.name)?;
                unit.id
            } else {
                put(row, 5, unit.id);
                unit.id.wrapping_neg()
            };
            put(row, 39, unit.grade.checked_sub(1).ok_or_else(invalid)?);
            row[43] = u8::try_from(unit.job).map_err(|_| invalid())?;
            row[44] = u8::try_from(unit.grow).map_err(|_| invalid())?;
            put(row, 45, catalog.unit_level(unit));
            put(row, 49, unit.exp);
            put(row, 53, catalog.unit_power(unit));
            put(row, 61, unit.reward_level);
            put(
                row,
                65,
                self.state
                    .campaign
                    .rest_until
                    .get(&key)
                    .copied()
                    .unwrap_or(0)
                    .clamp(0, i64::from(i32::MAX)) as i32,
            );
        }
        Ok(out)
    }
    pub fn status(&self) -> Vec<u8> {
        let roster = &self.state.roster;
        let gold = self.today >= 0
            && (roster.last_gold_day < 0
                || roster.last_gold_day < self.today - ((self.today + 4) % 7));
        let due = if self.state.connect_day >= self.today || roster.login_partial_day > self.today {
            0
        } else if roster.login_partial_day == self.today {
            100 - roster.login_paid.clamp(0, 100)
        } else {
            100
        };
        let mut out = Vec::with_capacity(11);
        word(&mut out, roster.capsules);
        word(&mut out, i32::from(!gold));
        out.extend([
            u8::from(self.state.first_adventure > 0),
            u8::from(self.state.recruited),
            u8::from(!(due > 0 && self.team_coins < 10000)),
        ]);
        out
    }
    pub fn gabriel(&self) -> Vec<u8> {
        // Original AradGabriel.Pool, fixed CN100 offer IDs and coin prices.
        const OFFERS: [(u32, i32); 13] = [
            (10316619, 70),
            (10316620, 130),
            (10316621, 180),
            (10316622, 220),
            (10316623, 250),
            (10316624, 270),
            (10316625, 280),
            (10316626, 320),
            (10316627, 360),
            (10316628, 400),
            (10319284, 50),
            (10319285, 100),
            (10319286, 200),
        ];
        let offer = OFFERS
            .iter()
            .find(|&&(id, _)| id == self.state.gabriel.item);
        let mut out = Vec::with_capacity(24);
        word(&mut out, i32::from(offer.is_some()));
        word(
            &mut out,
            if self.state.gabriel.day == self.today {
                self.state.gabriel.opens
            } else {
                0
            },
        );
        word(&mut out, i32::from(offer.is_some()));
        if let Some(&(id, price)) = offer {
            out.extend(id.to_le_bytes());
            word(&mut out, i32::from(self.state.gabriel.sold));
            word(&mut out, price);
        }
        out
    }
    pub fn progress(&self, catalog: &AradCatalog) -> Result<Vec<u8>, StoreError> {
        let state = &self.state.campaign;
        if !catalog
            .campaign
            .areas
            .iter()
            .any(|a| a.mode == 2 && a.region == state.limit_region)
        {
            return Err(invalid());
        }
        let mut areas = catalog
            .campaign
            .areas
            .iter()
            .filter(|a| a.mode == 0)
            .collect::<Vec<_>>();
        areas.sort_by_key(|a| a.region);
        let best = |region, hard| {
            state
                .best
                .get(&(region + if hard { 10000 } else { 0 }))
                .copied()
                .unwrap_or(0)
        };
        let mut out = Vec::new();
        word(&mut out, state.limit_region);
        word(&mut out, state.limit_clears);
        for hard in [false, true] {
            let mut open = 0;
            for area in &areas {
                if area.previous_region > 0
                    && best(area.previous_region, hard) < area.powers.len() as i32
                {
                    break;
                }
                open = area.region;
            }
            word(&mut out, open);
        }
        word(&mut out, areas.len() as i32);
        for area in areas {
            word(&mut out, area.region);
            word(&mut out, best(area.region, false));
            word(&mut out, best(area.region, true));
            let traits = attributes(state, area.region)?;
            if traits.len() < 3 {
                return Err(invalid());
            }
            out.extend(traits.iter().take(3).map(|&v| v as u8));
        }
        Ok(out)
    }
    pub fn conquest_counts(&self, catalog: &AradCatalog) -> Result<Vec<u8>, StoreError> {
        let mut out = vec![0; 256 * 8];
        let mut seen = BTreeSet::new();
        for raid in &catalog.campaign.raids {
            if !seen.insert(raid.reward_group) {
                continue;
            }
            if seen.len() > 256 {
                return Err(invalid());
            }
            let offset = (seen.len() - 1) * 8;
            put(&mut out, offset, raid.reward_group);
            put(
                &mut out,
                offset + 4,
                self.state
                    .campaign
                    .claims
                    .get(&raid.reward_group)
                    .copied()
                    .unwrap_or(0),
            );
        }
        Ok(out)
    }
    pub fn conquest(&self, catalog: &AradCatalog) -> Result<Vec<u8>, StoreError> {
        let state = &self.state.campaign;
        let mut out = vec![0; 4 + 2 * 4008];
        put(&mut out, 0, state.conquer_area);
        for raid in &catalog.campaign.raids {
            if !(1..=2).contains(&raid.area) || raid.position >= 10 {
                return Err(invalid());
            }
            let offset = 4 + (raid.area as usize - 1) * 4008;
            put(&mut out, offset, raid.area);
            let row =
                &mut out[offset + 8 + raid.position * 200..offset + 8 + (raid.position + 1) * 200];
            let run = state.runs.iter().find(|r| r.dungeon == raid.id);
            put(row, 8, raid.id);
            let is_hidden = run.is_some_and(|r| hidden(raid, r));
            put(row, 28, if is_hidden { 2 } else { 1 });
            put(row, 40, i32::from(state.cleared.contains(&raid.id)));
            let traits = match run {
                Some(r) => r.attributes.as_slice(),
                None => attributes(state, raid.id)?,
            };
            for (j, &value) in traits.iter().take(5).enumerate() {
                put(row, 48 + j * 4, value);
            }
            let Some(run) = run else { continue };
            if run.seats.len() > 8 {
                return Err(invalid());
            }
            put(row, 0, i32::from(self.region));
            put(row, 12, run.started_at as i32);
            put(
                row,
                16,
                run.started_at.wrapping_add(i64::from(raid.duration)) as i32,
            );
            put(row, 20, run.online_seconds as i32);
            put(row, 24, run.last_at as i32);
            put(row, 32, run.score);
            put(row, 68, if run.ready { 2 } else { 1 });
            for (j, entry) in run.seats.iter().enumerate() {
                seat(&mut row[72 + j * 12..84 + j * 12], entry);
            }
            if !run.ready {
                continue;
            }
            if is_hidden {
                put(row, 168, 10319246);
                put(row, 172, 1);
            }
            for (offset, value) in [
                (176, raid.reward),
                (180, raid.ruby),
                (184, raid.reward_box),
                (188, raid.quantity),
                (192, raid.rubies),
                (196, 1),
            ] {
                put(row, offset, value);
            }
        }
        Ok(out)
    }
}
