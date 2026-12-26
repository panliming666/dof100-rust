//! Original historical-title remaining-count display only.
//! C# fc0bf97, TitleBook.cs a166518f L186-189, historical branch only.
//! No actual role, eligibility, completion, rewards or messages.

use crate::native_title_history_metadata::{
    TitleHistorySourceDeclaration, TitleHistorySourceMetadata, title_history_source_declaration,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedTitleHistoryDisplay<'a> {
    pub title_quest: u32,
    pub observed_level: Option<u8>,
    /// Complete synthetic observation of original prior flags. An empty
    /// slice is known empty; None is unknown, never an inferred absence.
    pub complete_observed_prior_flags: Option<&'a [u32]>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TitleHistoryDisplay {
    pub original: TitleHistorySourceMetadata,
    pub observed_level: u8,
    pub display_remaining: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TitleHistoryDisplayError {
    UnknownTitleHistory,
    RemovedSlot,
    UnknownLevel,
    InvalidLevel,
    UnknownPriorFlags,
}

/// Compare only the actual prior ID and source minimum in the original
/// historical display branch. The numeric result is not eligibility,
/// achievement, or proof of completion. Other title rules are unsupported.
pub fn observe_title_history_display(
    observation: ObservedTitleHistoryDisplay<'_>,
) -> Result<TitleHistoryDisplay, TitleHistoryDisplayError> {
    use TitleHistoryDisplayError as E;
    let original = match title_history_source_declaration(observation.title_quest) {
        Some(TitleHistorySourceDeclaration::Prior(row)) => row,
        Some(TitleHistorySourceDeclaration::RemovedSlot) => return Err(E::RemovedSlot),
        None => return Err(E::UnknownTitleHistory),
    };
    let observed_level = observation.observed_level.ok_or(E::UnknownLevel)?;
    if !(1..=100).contains(&observed_level) {
        return Err(E::InvalidLevel);
    }
    let flags = observation
        .complete_observed_prior_flags
        .ok_or(E::UnknownPriorFlags)?;
    let display_remaining = u32::from(
        !(observed_level >= original.source_minimum_level && flags.contains(&original.prior_quest)),
    );
    Ok(TitleHistoryDisplay {
        original,
        observed_level,
        display_remaining,
    })
}
