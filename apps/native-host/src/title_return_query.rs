//! Original C409 read-only query for the return-title quest 6539.
//! Does not award a title, advance the return counter, or touch any assets.
use crate::{
    quest_progress::NativeQuestProgressCatalog,
    store::{CharacterRecord, StoreError},
};
use std::io;

pub(crate) fn response(
    row: Option<&CharacterRecord>,
    owner: bool,
    phase: &str,
    body: &[u8],
) -> Result<Vec<u8>, StoreError> {
    let title_id = body
        .get(..4)
        .map_or(0, |v| u32::from_le_bytes(v.try_into().unwrap()));
    let accepted = row.filter(|row| {
        owner
            && phase == "Town"
            && row.level >= 10
            && title_id == 6539
            && body.len() == 10
            && u16::from_le_bytes(body[4..6].try_into().unwrap()) == 1
            && u32::from_le_bytes(body[6..10].try_into().unwrap()) == 0
    });
    let mut result = match accepted {
        Some(_) => vec![1],
        None => vec![0, 20, 0],
    };
    result.extend(title_id.to_le_bytes());
    if let Some(row) = accepted {
        let remaining = NativeQuestProgressCatalog::pinned()?.return_title_remaining(row)?;
        result.extend(remaining.to_le_bytes());
        result.extend([0; 4]);
    }
    Ok(result)
}

pub(crate) fn publish(body: &[u8], send: impl FnOnce(&[u8]) -> io::Result<()>) -> io::Result<()> {
    send(body)
}
