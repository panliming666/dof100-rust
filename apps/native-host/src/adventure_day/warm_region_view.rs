//! Warm owner region selection is a view only. No grant or storage authority.
use super::*;

fn supported_region(catalog: &AradCatalog, region: u8) -> bool {
    region == 0
        || (1..=8).contains(&region)
            && catalog
                .campaign
                .areas
                .iter()
                .any(|area| area.region == i32::from(region))
}

fn prepare(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    cache: &AdventureSession,
    now: i64,
    region: u8,
) -> Result<Option<(AradAccountState, Vec<EntryPacket>)>, StoreError> {
    if !supported_region(AradCatalog::pinned()?, region) {
        return Ok(None);
    }
    let Some(packets) = warm_owner_overview(snapshot, row, cache, now)? else {
        return Ok(None);
    };
    let data = normalized_account(account(snapshot), now)?;
    let state = AradAccountState::read_native(data["AradState"].as_str())?;
    // Only previously received original tutorial gift, with no currently
    // running or resting expedition. No additional grant is planned here.
    if !state.tutorial_gift
        || !state.campaign.runs.is_empty()
        || state.campaign.rest_until.values().any(|&end| end > 0)
    {
        return Ok(None);
    }
    Ok(Some((state, packets)))
}

fn view<'a>(
    snapshot: &'a NativeAccountSnapshot,
    state: &'a AradAccountState,
    cache: &AdventureSession,
    now: i64,
    region: u8,
) -> Result<AradOverview<'a>, StoreError> {
    Ok(AradOverview {
        state,
        characters: &snapshot.characters,
        team_level: i32::from(cache.progress.level),
        team_coins: cache.progress.coins,
        today: crate::journey::service_day(now)?,
        region,
    })
}

/// C1800 after the original gift has already been received. Only source
/// UI notifications and an acknowledgement, never account state changes.
pub(crate) fn warm_region_switch(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    cache: &AdventureSession,
    now: i64,
    region: u8,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    let Some((state, _)) = prepare(snapshot, row, cache, now, region)? else {
        return Ok(None);
    };
    let view = view(snapshot, &state, cache, now, region)?;
    Ok(Some(vec![
        packet(1880, view.members(AradCatalog::pinned()?, true, false)?),
        packet(1883, view.status()),
        EntryPacket {
            class: 1,
            opcode: 1800,
            body: vec![1],
            compressed: false,
        },
    ]))
}

/// C1395 reads the session's selected region without changing its gift,
/// roster, campaign or any owner data. Default behavior remains intact.
pub(crate) fn warm_region_overview(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    cache: &AdventureSession,
    now: i64,
    region: u8,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    if region == 0 {
        return warm_owner_overview(snapshot, row, cache, now);
    }
    let Some((state, mut packets)) = prepare(snapshot, row, cache, now, region)? else {
        return Ok(None);
    };
    let view = view(snapshot, &state, cache, now, region)?;
    let catalog = AradCatalog::pinned()?;
    for entry in &mut packets {
        if entry.class == 0 {
            match entry.opcode {
                1880 => entry.body = view.members(catalog, true, false)?,
                1969 => entry.body = view.conquest(catalog)?,
                _ => {}
            }
        }
    }
    Ok(Some(packets))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_source_display_regions() {
        let catalog = AradCatalog::pinned().unwrap();
        assert!(supported_region(catalog, 0));
        for region in 1..=8 {
            assert!(supported_region(catalog, region));
        }
        for region in 9..=u8::MAX {
            assert!(!supported_region(catalog, region));
        }
    }
}
