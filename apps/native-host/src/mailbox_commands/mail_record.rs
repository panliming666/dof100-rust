//! Source typed defaults are a runtime read, not a document save. Specialized
//! transfer/gear/proof objects retain their existing dedicated reader path.
use super::{Engine, STANDARD, StoreError, Value, invalid};
use std::sync::OnceLock;

fn model() -> Result<&'static Value, StoreError> {
    static MODEL: OnceLock<Result<Value, StoreError>> = OnceLock::new();
    MODEL
        .get_or_init(|| {
            let value: Value = serde_json::from_slice(include_bytes!(
                "../../resources/native-entry/mail-record-model.json"
            ))
            .map_err(|_| invalid())?;
            if value["Schema"] != 1
                || value["SourceCommit"] != "fd72e69992bcdf9cf46257469944832420df8a28"
            {
                return Err(invalid());
            }
            Ok(value)
        })
        .as_ref()
        .map_err(|e| *e)
}
fn integer(value: &Value, unsigned: bool, narrow: bool) -> Result<(), StoreError> {
    if unsigned {
        value.as_u64().ok_or_else(invalid)?;
    } else {
        let n = value.as_i64().ok_or_else(invalid)?;
        if narrow && i32::try_from(n).is_err() {
            return Err(invalid());
        }
    }
    Ok(())
}
fn object_or_null(value: &Value) -> Result<(), StoreError> {
    if !value.is_null() && !value.is_object() {
        return Err(invalid());
    }
    Ok(())
}
fn item(value: &Value) -> Result<Value, StoreError> {
    if value.is_null() {
        return Ok(Value::Null);
    }
    let fields = value.as_object().ok_or_else(invalid)?;
    let mut output = model()?["Item"].clone();
    for (key, value) in fields {
        match key.as_str() {
            "RawItem" => {
                if !value.is_null() {
                    let text = value.as_str().ok_or_else(invalid)?;
                    let compact = text
                        .bytes()
                        .filter(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
                        .collect::<Vec<_>>();
                    let bytes = STANDARD.decode(compact).map_err(|_| invalid())?;
                    output[key] = Value::String(STANDARD.encode(bytes));
                    continue;
                }
            }
            "Transfer" => object_or_null(value)?,
            "GmGear" => {
                object_or_null(value)?;
                if value.is_null() {
                    continue;
                }
            }
            "ItemId" | "Count" => integer(value, false, false)?,
            "Claimed" => {
                value.as_bool().ok_or_else(invalid)?;
            }
            _ => continue,
        }
        output[key] = value.clone();
    }
    Ok(output)
}
/// Materialize ordinary AuctionMail/AuctionMailItem defaults and discard only
/// properties ignored by the original serializer. Explicit nullable values
/// remain null; empty/unclaimable records acquire no new eligibility.
pub fn read(value: &Value) -> Result<Value, StoreError> {
    if value.is_null() {
        return Ok(Value::Null);
    }
    let fields = value.as_object().ok_or_else(invalid)?;
    let mut output = model()?["Mail"].clone();
    for (key, value) in fields {
        match key.as_str() {
            "Id" => integer(value, true, false)?,
            "ToCharId" | "FruitBox" => {
                integer(value, false, true)?;
                if key == "FruitBox" && value.as_i64() == Some(0) {
                    continue;
                }
            }
            "Gold" | "Cera" | "CreatedAt" | "ExpiresAt" => integer(value, false, false)?,
            "ToAccount" | "Sender" | "Title" | "Body" => {
                if !value.is_null() {
                    value.as_str().ok_or_else(invalid)?;
                }
            }
            "Read" | "Claimed" | "GoldClaimed" | "Saved" => {
                value.as_bool().ok_or_else(invalid)?;
            }
            "Items" => {
                output[key] = if value.is_null() {
                    Value::Null
                } else {
                    Value::Array(
                        value
                            .as_array()
                            .ok_or_else(invalid)?
                            .iter()
                            .map(item)
                            .collect::<Result<Vec<_>, _>>()?,
                    )
                };
                continue;
            }
            "OnlineProof" => {
                object_or_null(value)?;
                if value.is_null() {
                    continue;
                }
            }
            _ => continue,
        }
        output[key] = value.clone();
    }
    Ok(output)
}
pub(crate) fn decode(document: &mut Value) -> Result<(), StoreError> {
    let rows = document
        .get_mut("Mails")
        .and_then(Value::as_array_mut)
        .ok_or_else(invalid)?;
    for row in rows {
        *row = read(row)?;
    }
    Ok(())
}
