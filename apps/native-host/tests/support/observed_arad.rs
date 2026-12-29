//! Replay only original campaign random primitives through the trusted host
//! dependency. The engine still derives every deterministic persisted field.
use dof100_native_host::{
    arad_progress::ObservedAradCampaignEntropy,
    arad_state::AradAccountState,
    game::NativeAradCampaignEntropy,
    store::{NativeAccountSnapshot, StoreError},
};
use serde_json::Value;
use std::collections::BTreeMap;

pub struct ObservedArad {
    owner: String,
    limit_region: i32,
    daily_attributes: BTreeMap<i32, Vec<i32>>,
    formation: BTreeMap<i32, i32>,
}
impl ObservedArad {
    pub fn new(owner: &str, primitives: &Value) -> Result<Self, StoreError> {
        let limit_region = primitives
            .get("LimitRegion")
            .and_then(Value::as_i64)
            .and_then(|value| i32::try_from(value).ok())
            .ok_or(StoreError::InvalidRecord)?;
        let daily_attributes = serde_json::from_value(
            primitives
                .get("DailyAttributes")
                .ok_or(StoreError::InvalidRecord)?
                .clone(),
        )
        .map_err(|_| StoreError::InvalidRecord)?;
        let formation = serde_json::from_value(
            primitives
                .get("Formation")
                .ok_or(StoreError::InvalidRecord)?
                .clone(),
        )
        .map_err(|_| StoreError::InvalidRecord)?;
        Ok(Self {
            owner: owner.to_owned(),
            limit_region,
            daily_attributes,
            formation,
        })
    }
}
impl NativeAradCampaignEntropy for ObservedArad {
    fn observe(
        &self,
        snapshot: &NativeAccountSnapshot,
        now: i64,
    ) -> Result<Option<ObservedAradCampaignEntropy>, StoreError> {
        if snapshot.account.id != self.owner {
            return Ok(None);
        }
        let raw = snapshot
            .globals
            .get("AdventureAccounts")
            .and_then(|accounts| accounts.get(&snapshot.account.id))
            .and_then(|account| account.get("AradState"));
        let text = match raw {
            None | Some(Value::Null) => None,
            Some(Value::String(text)) => Some(text.as_str()),
            _ => return Err(StoreError::InvalidRecord),
        };
        // Only the live native snapshot decides whether these choices are
        // needed. Source NewDay/NewWeek flags and complete output states are
        // never read or applied by this provider.
        let saved = AradAccountState::read_native(text)?;
        let day = now.checked_add(7200).ok_or(StoreError::InvalidRecord)? / 86400;
        let day = i32::try_from(day).map_err(|_| StoreError::InvalidRecord)?;
        let new_day = day > saved.campaign.day;
        let new_week = day / 7 > saved.campaign.week;
        if !new_day && !new_week {
            return Ok(None);
        }
        Ok(Some(ObservedAradCampaignEntropy {
            limit_region: new_day.then_some(self.limit_region),
            daily_attributes: if new_day {
                self.daily_attributes.clone()
            } else {
                BTreeMap::new()
            },
            formation: if new_week {
                self.formation.clone()
            } else {
                BTreeMap::new()
            },
        }))
    }
}
