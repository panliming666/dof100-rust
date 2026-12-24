//! 专用普通战令合成存档体，不是原版存档、网络格式或业务授权。
use super::{BattlePass, BattlePassError, MissionProgress, catalog, week_for};
use crate::AccountId;

pub const ORDINARY_BATTLE_PASS_BODY_BYTES: usize = 354;
pub const ORDINARY_BATTLE_PASS_CATALOG_GENERATION: u16 = 1;

fn validate_rows(rows: &[MissionProgress], ids: &[u16]) -> Result<(), BattlePassError> {
    use BattlePassError::InvalidState;
    if rows.len() != ids.len() {
        return Err(InvalidState);
    }
    for (row, &id) in rows.iter().zip(ids) {
        let mission = catalog::mission(id).ok_or(InvalidState)?;
        let supported_fact = (mission.id == 2 && mission.fact_type == 11 && mission.param == -1)
            || (mission.fact_type == 30 && mission.param == -1)
            || (mission.fact_type == 36 && matches!(mission.param, -1 | 0 | 1));
        if row.id != id
            || row.count > mission.required
            || row.ready != (row.count >= mission.required)
            || (row.claimed && !row.ready)
            || (!supported_fact && row.count != 0)
        {
            return Err(InvalidState);
        }
    }
    Ok(())
}

impl BattlePass {
    fn validate_ordinary(&self) -> Result<(), BattlePassError> {
        use BattlePassError::InvalidState;
        if self.premium || !(1..=100).contains(&self.level) || self.experience > i32::MAX as u32 {
            return Err(InvalidState);
        }
        if self.level < 100 && self.experience >= catalog::XP_FOR_LEVEL[usize::from(self.level)] {
            return Err(InvalidState);
        }
        if self == &Self::new(self.owner) {
            return Ok(());
        }
        let (Some(anchor), Some(weekly_anchor), Some(day), Some(week), Some(login)) = (
            self.anchor_day,
            self.weekly_anchor,
            self.day,
            self.week,
            self.last_login_day,
        ) else {
            return Err(InvalidState);
        };
        // 该格式只支持由普通新记录和当前已证操作演进的状态，不推断旧周历或高级资格。
        if anchor < 0
            || anchor != weekly_anchor
            || anchor > day
            || anchor != week_for(anchor)
            || day > i64::MAX / 86400
            || week != week_for(day)
            || login != day
        {
            return Err(InvalidState);
        }
        let daily = (day - anchor).rem_euclid(catalog::DAILY.len() as i64) as usize;
        let weekly = ((week - weekly_anchor) / 7).rem_euclid(catalog::WEEKLY.len() as i64) as usize;
        validate_rows(&self.daily, &catalog::DAILY[daily])?;
        validate_rows(&self.weekly, &catalog::WEEKLY[weekly])?;
        validate_rows(&self.seasonal, &catalog::SEASONAL)?;
        if self.weekly.iter().filter(|r| r.claimed).count() > catalog::WEEKLY_CLAIM_LIMIT {
            return Err(InvalidState);
        }
        Ok(())
    }

    /// 仅可信合成仓储编解码使用。不包含账号、版本、目录代数或外层CRC。
    pub fn encode_ordinary_body(&self) -> Result<Vec<u8>, BattlePassError> {
        self.validate_ordinary()?;
        if self == &Self::new(self.owner) {
            return Ok(vec![0]);
        }
        let mut out = Vec::with_capacity(ORDINARY_BATTLE_PASS_BODY_BYTES);
        out.extend_from_slice(&[1, self.level]);
        out.extend_from_slice(&self.experience.to_le_bytes());
        for day in [
            self.anchor_day,
            self.weekly_anchor,
            self.day,
            self.week,
            self.last_login_day,
        ] {
            out.extend_from_slice(&day.ok_or(BattlePassError::InvalidState)?.to_le_bytes());
        }
        for row in self.daily.iter().chain(&self.weekly).chain(&self.seasonal) {
            out.extend_from_slice(&row.id.to_le_bytes());
            out.extend_from_slice(&row.count.to_le_bytes());
            out.push(u8::from(row.ready) | (u8::from(row.claimed) << 1));
        }
        Ok(out)
    }

    /// 仅解码同一固定目录的严格普通合成记录。不是C#导入或账号创建入口。
    pub fn decode_ordinary_body(owner: AccountId, body: &[u8]) -> Result<Self, BattlePassError> {
        use BattlePassError::InvalidState;
        if body == [0] {
            return Ok(Self::new(owner));
        }
        if body.len() != ORDINARY_BATTLE_PASS_BODY_BYTES || body[0] != 1 {
            return Err(InvalidState);
        }
        let date = |offset: usize| -> Result<i64, BattlePassError> {
            Ok(i64::from_le_bytes(
                body[offset..offset + 8]
                    .try_into()
                    .map_err(|_| InvalidState)?,
            ))
        };
        let mut result = Self::new(owner);
        result.level = body[1];
        result.experience = u32::from_le_bytes(body[2..6].try_into().map_err(|_| InvalidState)?);
        result.anchor_day = Some(date(6)?);
        result.weekly_anchor = Some(date(14)?);
        result.day = Some(date(22)?);
        result.week = Some(date(30)?);
        result.last_login_day = Some(date(38)?);
        for (index, raw) in body[46..].chunks_exact(7).enumerate() {
            if raw[6] & !3 != 0 {
                return Err(InvalidState);
            }
            let row = MissionProgress {
                id: u16::from_le_bytes(raw[..2].try_into().map_err(|_| InvalidState)?),
                count: u32::from_le_bytes(raw[2..6].try_into().map_err(|_| InvalidState)?),
                ready: raw[6] & 1 != 0,
                claimed: raw[6] & 2 != 0,
            };
            match index {
                0..=5 => result.daily.push(row),
                6..=11 => result.weekly.push(row),
                _ => result.seasonal.push(row),
            }
        }
        result.validate_ordinary()?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle_pass::{BattlePassContext, MissionCategory};

    fn owner() -> AccountId {
        AccountId::new(17).unwrap()
    }
    fn at(day: i64) -> BattlePassContext {
        BattlePassContext {
            owner: owner(),
            unix_seconds: day * 86400 - 7200,
            activity_open: true,
        }
    }

    #[test]
    fn ordinary_body_roundtrip_empty_claim_rollover_and_later_login() {
        let mut pass = BattlePass::new(owner());
        assert_eq!(pass.encode_ordinary_body().unwrap(), [0]);
        assert_eq!(
            BattlePass::decode_ordinary_body(owner(), &[0]).unwrap(),
            pass
        );
        for day in [7000, 7001, 7021, 7022, 7023, 7127] {
            pass.refresh(at(day)).unwrap();
            pass.record_shop_visit(at(day), 2, 1, 0).unwrap();
            pass.claim_mission(at(day), MissionCategory::Daily, 2, 1)
                .unwrap();
            if day == 7023 {
                pass.claim_mission(at(day), MissionCategory::Weekly, 23, 1)
                    .unwrap();
            }
            let body = pass.encode_ordinary_body().unwrap();
            assert_eq!(body.len(), ORDINARY_BATTLE_PASS_BODY_BYTES);
            assert_eq!(
                BattlePass::decode_ordinary_body(owner(), &body).unwrap(),
                pass
            );
        }
    }

    #[test]
    fn malformed_body_or_impossible_plain_state_is_rejected() {
        let mut pass = BattlePass::new(owner());
        pass.refresh(at(7000)).unwrap();
        let body = pass.encode_ordinary_body().unwrap();
        for (offset, value) in [
            (0, 2),
            (1, 0),
            (1, 101),
            (6, 0),
            (14, 0),
            (38, 0),
            (46, 2),
            (52, 4),
            (52, 2),
            (48, 1),
        ] {
            let mut invalid = body.clone();
            invalid[offset] = value;
            assert!(
                BattlePass::decode_ordinary_body(owner(), &invalid).is_err(),
                "offset {offset}"
            );
        }
        assert!(BattlePass::decode_ordinary_body(owner(), &body[..body.len() - 1]).is_err());
        let mut extra = body;
        extra.push(0);
        assert!(BattlePass::decode_ordinary_body(owner(), &extra).is_err());
        pass.premium = true;
        assert_eq!(
            pass.encode_ordinary_body(),
            Err(BattlePassError::InvalidState)
        );
        pass.premium = false;
        pass.experience = catalog::XP_FOR_LEVEL[1];
        assert_eq!(
            pass.encode_ordinary_body(),
            Err(BattlePassError::InvalidState)
        );
    }
}
