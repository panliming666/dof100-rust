//! Original magic-seal display attribute shapes, read-only.
//! C# CharStore.cs 471481ee GetUnsealed/ReadByteArray and
//! Packets.cs 95d9ca89 ApplyUnsealed153/156/Worn.
//! No lookup of item keys, attribute effects, state changes or messages.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedSealRecord<'a> {
    /// Complete observation confirms no display record.
    KnownAbsent,
    Recorded {
        count: i32,
        ids: &'a [i32],
        first_weights: &'a [i32],
        second_weights: &'a [i32],
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SealDisplayAttribute {
    pub id: u8,
    pub first_weight: u8,
    pub second_weight: u8,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SealDisplay {
    attributes: Vec<SealDisplayAttribute>,
}

impl SealDisplay {
    pub fn attributes(&self) -> &[SealDisplayAttribute] {
        &self.attributes
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SealDisplayError {
    UnknownRecord,
    InvalidCount,
    InvalidShape,
    OutsideByteRange,
}

/// Pure description from a complete, explicitly observed source record.
/// KnownAbsent produces no display override, not a claim about item state.
/// The source arrays must contain exactly count=1..3 raw values each.
/// Invalid widths are rejected rather than reproducing unchecked casts.
/// No original inventory key lookup or attribute interpretation is done.
pub fn observe_seal_display(
    record: Option<ObservedSealRecord<'_>>,
) -> Result<Option<SealDisplay>, SealDisplayError> {
    use SealDisplayError as E;
    let record = record.ok_or(E::UnknownRecord)?;
    let ObservedSealRecord::Recorded {
        count,
        ids,
        first_weights,
        second_weights,
    } = record
    else {
        return Ok(None);
    };
    if !(1..=3).contains(&count) {
        return Err(E::InvalidCount);
    }
    let count = count as usize;
    if ids.len() != count || first_weights.len() != count || second_weights.len() != count {
        return Err(E::InvalidShape);
    }
    let mut attributes = Vec::with_capacity(count);
    for ((&id, &first), &second) in ids.iter().zip(first_weights).zip(second_weights) {
        attributes.push(SealDisplayAttribute {
            id: u8::try_from(id).map_err(|_| E::OutsideByteRange)?,
            first_weight: u8::try_from(first).map_err(|_| E::OutsideByteRange)?,
            second_weight: u8::try_from(second).map_err(|_| E::OutsideByteRange)?,
        });
    }
    Ok(Some(SealDisplay { attributes }))
}
