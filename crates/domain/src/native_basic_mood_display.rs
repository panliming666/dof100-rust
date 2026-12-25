//! Original basic mood display, not mood selection or entitlement.
//! C# CharStore.Mood.cs 3ee7ab79, GameServer.Mood.cs 669f9701.

/// The source basic mood read accepts 0..9; 0 is an explicit clear value.
pub const MAX_BASIC_MOOD: i32 = 9;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BasicMoodDisplay {
    pub observed_raw: u16,
    pub display_id: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BasicMoodDisplayError {
    UnknownRaw,
    UnsupportedRaw,
}

/// Only project a known raw value. The original C# reader has a fallback
/// zero for a missing or unsupported field; this closed observation API
/// instead refuses unknown values so that zero is never invented.
/// This does not select, grant, unlock or persist any emotion.
pub fn observe_basic_mood_display(
    observed: Option<i32>,
) -> Result<BasicMoodDisplay, BasicMoodDisplayError> {
    let raw = observed.ok_or(BasicMoodDisplayError::UnknownRaw)?;
    if !(0..=MAX_BASIC_MOOD).contains(&raw) {
        return Err(BasicMoodDisplayError::UnsupportedRaw);
    }
    let observed_raw = raw as u16;
    Ok(BasicMoodDisplay {
        observed_raw,
        display_id: observed_raw,
    })
}
