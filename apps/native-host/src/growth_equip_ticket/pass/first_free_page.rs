//! Fixed-source A012 free first/fresh C4 page image planning only.
//! This does not establish a current owner, activity profile, selection,
//! persistence permission, packet publication or a claim.
use super::*;
use crate::town_entry::EntryPacket;

pub(crate) struct FirstFreePagePlan {
    prior: Option<Value>,
    image: Value,
    view: ViewPlan,
}
impl FirstFreePagePlan {
    pub(crate) fn prior(&self) -> Option<&Value> {
        self.prior.as_ref()
    }
    pub(crate) fn image(&self) -> &Value {
        &self.image
    }
    pub(crate) fn marker(&self) -> &ViewMarker {
        &self.view.marker
    }
    pub(crate) fn packet(&self, index: usize) -> Result<EntryPacket, StoreError> {
        self.view.packet(index)
    }
    pub(crate) fn isolated_source_hints(&self) -> Result<Vec<EntryPacket>, StoreError> {
        // The independently verified activity profile isolates 2520; no
        // Neo Dimension hint can confer an activity or claim entitlement.
        self.view.hint_packets(false)
    }
}

/// Source #728 only: missing current owned pass or exact canonical free
/// same-day Rev1. The caller must prove the actual current owner and fresh
/// C4/profile independently, and the store must recheck the indexed prior.
/// No whole-world payload or generic SaveBattlePass operation is exposed.
pub(crate) fn first_free_page(
    owner: &str,
    character: u16,
    seconds: i64,
    prior: Option<&Value>,
) -> Result<Option<FirstFreePagePlan>, StoreError> {
    if owner.is_empty() || character == 0 || seconds <= 0 || seconds > i64::MAX - 7200 {
        return Ok(None);
    }
    let today = day(seconds);
    if today <= 0 {
        return Ok(None);
    }
    let mut state = State {
        account_id: Some(owner.to_owned()),
        ..State::default()
    };
    if !refresh(&mut state, today)? {
        return Err(StoreError::InvalidRecord);
    }
    let daily = row_refs(&state.daily)?;
    let weekly = row_refs(&state.weekly)?;
    let seasonal = row_refs(&state.seasonal)?;
    if (daily.len(), weekly.len(), seasonal.len()) != (6, 6, 32)
        || daily
            .iter()
            .chain(&weekly)
            .chain(&seasonal)
            .any(|row| row.id == 23 || row.count != 0 || row.ready || row.claimed)
    {
        return Err(StoreError::InvalidRecord);
    }
    state.revision = 1;
    let first = serde_json::to_value(&state).map_err(|_| StoreError::InvalidRecord)?;
    if let Some(observed) = prior {
        if observed != &first {
            return Ok(None);
        }
        state.revision = 2;
    }
    let image = serde_json::to_value(&state).map_err(|_| StoreError::InvalidRecord)?;
    let marker = ViewMarker {
        character,
        day: today,
        revision: state.revision,
    };
    Ok(Some(FirstFreePagePlan {
        prior: prior.cloned(),
        image,
        // Packet encoders use only state. Never supply a generic world
        // candidate from this private owned-page image.
        view: ViewPlan {
            globals: Value::Null,
            needs_save: true,
            marker,
            first: true,
            state,
        },
    }))
}

/// Original #731 first ordinary Arad fact image only. The actual game
/// must independently prove a current real first run, and commit its
/// full business state and this exact page together. No enrollment or
/// generic fact authority is provided by this comparison.
pub(crate) fn first_arad_fact(
    owner: &str,
    character: u16,
    seconds: i64,
    prior: &Value,
) -> Result<Option<FirstFreePagePlan>, StoreError> {
    let Some(first) = first_free_page(owner, character, seconds, None)? else {
        return Ok(None);
    };
    if prior != first.image() {
        return Ok(None);
    }
    let mut state: State =
        serde_json::from_value(prior.clone()).map_err(|_| StoreError::InvalidRecord)?;
    if !apply(&mut state, 60, 1)? {
        return Ok(None);
    }
    state.revision = state
        .revision
        .checked_add(1)
        .ok_or(StoreError::InvalidRecord)?;
    let image = serde_json::to_value(&state).map_err(|_| StoreError::InvalidRecord)?;
    Ok(Some(FirstFreePagePlan {
        prior: Some(prior.clone()),
        image,
        view: ViewPlan {
            globals: Value::Null,
            needs_save: true,
            marker: ViewMarker {
                character,
                day: day(seconds),
                revision: state.revision,
            },
            first: false,
            state,
        },
    }))
}

#[cfg(test)]
mod first_arad_fact_tests {
    use super::*;
    #[test]
    fn current_exact_first_arad_fact_source_week() -> Result<(), StoreError> {
        for offset in 0..7 {
            let now = (20_000 + offset) * 86_400;
            let prior =
                first_free_page("pure_fixture", 1, now, None)?.ok_or(StoreError::InvalidRecord)?;
            let mut expected = prior.image().clone();
            expected["Revision"] = serde_json::json!(2);
            let daily = expected["Daily"]
                .as_array_mut()
                .ok_or(StoreError::InvalidRecord)?;
            let row = daily
                .iter_mut()
                .find(|r| r["Id"] == 3)
                .ok_or(StoreError::InvalidRecord)?;
            assert_eq!(row["Count"], 0);
            row["Count"] = serde_json::json!(1);
            row["Ready"] = serde_json::json!(true);
            let plan = first_arad_fact("pure_fixture", 1, now, prior.image())?
                .ok_or(StoreError::InvalidRecord)?;
            assert_eq!(plan.image(), &expected);
            assert_eq!(plan.prior(), Some(prior.image()));
            assert!(first_arad_fact("pure_fixture", 1, now, plan.image())?.is_none());
            assert!(first_arad_fact("pure_other", 1, now, prior.image())?.is_none());
            assert!(first_arad_fact("pure_fixture", 1, now + 86400, prior.image())?.is_none());
            assert_eq!(plan.packet(0)?.body.len(), 21);
            assert_eq!(plan.packet(1)?.body.len(), 529);
            assert_eq!(plan.packet(2)?.body.len(), 28);
        }
        Ok(())
    }
}
