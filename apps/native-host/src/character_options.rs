//! The two character profiles are separate from account N173.
use crate::store::{CharacterRecord, NativeAccountSnapshot, StoreError};
use base64::{Engine, engine::general_purpose::STANDARD};

pub fn character_options(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
) -> Result<(Vec<u8>, Vec<u8>), StoreError> {
    if row.account_id != snapshot.account.id {
        return Err(StoreError::InvalidRecord);
    }
    let saved = snapshot
        .globals
        .get("NativeOptions")
        .and_then(|v| v.get(&row.account_id))
        .and_then(|v| v.get("Characters"))
        .and_then(|v| v.get(row.id.to_string()));
    let bytes = |key: &str| -> Result<Option<Vec<u8>>, StoreError> {
        saved
            .and_then(|v| v.get(key))
            .filter(|v| !v.is_null())
            .map(|v| {
                STANDARD
                    .decode(v.as_str().ok_or(StoreError::InvalidRecord)?)
                    .map_err(|_| StoreError::InvalidRecord)
            })
            .transpose()
    };
    let values = bytes("Values")?;
    let options = if let Some(v) = values.filter(|v| v.len() == 512) {
        let mut out = 512u32.to_le_bytes().to_vec();
        out.extend(v);
        out
    } else {
        include_bytes!("../resources/native-entry/Select376.bin").to_vec()
    };
    let bindings = bytes("Bindings")?;
    let mut keys =
        if let Some(v) = bindings.filter(|v| !v.is_empty() && v.len() < 1400 && !v.contains(&0)) {
            let mut out = vec![0];
            out.extend((v.len() as u32).to_le_bytes());
            out.extend(v);
            out
        } else {
            include_bytes!("../resources/native-entry/Select440.bin").to_vec()
        };
    keys[0] = u8::from(row.job == 10);
    Ok((options, keys))
}
