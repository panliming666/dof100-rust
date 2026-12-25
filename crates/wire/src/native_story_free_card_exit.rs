//! Ordinary story3145 solo free-card-on-exit observation and data projection.
//! C71 owner broadcast is class1, even on C42. No grant, save or return authority.
use crate::{MessageKey, NativeStoryResultScope46, NativeTutorialExit42Request, WireError};

pub const NATIVE_FREE_CARD71_REPLY_KEY: MessageKey = MessageKey {
    class: 1,
    opcode: 71,
};
pub const NATIVE_STORY_EXIT42_REPLY_KEY: MessageKey = MessageKey {
    class: 1,
    opcode: 42,
};

/// Descriptive facts for one current ordinary run and newly observed solo free
/// card outcome, not an authenticated or durable grant receipt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedSoloStoryFreeCardExit {
    pub before: NativeStoryResultScope46,
    pub after_card: NativeStoryResultScope46,
    pub same_current_ordinary_solo_run: bool,
    pub card_index: u8,
    pub member_slot: u8,
    pub settlement_published: bool,
    pub free_claimed_before: bool,
    pub free_claimed_after: bool,
    pub observed_no_paid_card_owner: bool,
}

fn validate_free_card_observation(
    observed: ObservedSoloStoryFreeCardExit,
) -> Result<(), WireError> {
    let scope = observed.before;
    if scope != observed.after_card
        || scope.owner_id == 0
        || !(1..=u64::from(u16::MAX)).contains(&scope.role_id)
        || (scope.active_quest, scope.dungeon, scope.map) != (3145, 3, 76126)
        || !observed.same_current_ordinary_solo_run
        || observed.card_index >= 4
        || observed.member_slot != 0
        || !observed.settlement_published
        || observed.free_claimed_before
        || !observed.free_claimed_after
        || !observed.observed_no_paid_card_owner
    {
        return Err(WireError::InvalidBodyValue);
    }
    Ok(())
}

/// Descriptive current ordinary run scope, including the original frozen
/// entry ticks which identify its free-card receipt. Not an actual receipt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeFreeCard71RunScope {
    pub role: NativeStoryResultScope46,
    pub entry_utc_ticks: u64,
}

/// Explicit independently observed current source facts after bag commit.
/// Missing, unknown, pending/mail and already published outcomes do not
/// support this narrowly prepared new free-owner notification.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedCommittedFreeCard71Data {
    pub run: NativeFreeCard71RunScope,
    pub exit: ObservedSoloStoryFreeCardExit,
    pub confirmed_bag_commit: bool,
    pub first_viewer_publication: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PreparedNativeFreeCard71 {
    body: [u8; 33],
}

impl PreparedNativeFreeCard71 {
    /// Prepare only the source first-visible free owner row for the same
    /// observed solo run. Does not draw, award, commit or publish a card.
    pub fn new(
        expected: NativeFreeCard71RunScope,
        observed: Option<ObservedCommittedFreeCard71Data>,
    ) -> Result<Self, WireError> {
        let observed = observed.ok_or(WireError::InvalidBodyValue)?;
        if expected != observed.run
            || expected.role != observed.exit.before
            || expected.entry_utc_ticks == 0
            || expected.entry_utc_ticks > 3_155_378_975_999_999_999
            || !observed.confirmed_bag_commit
            || !observed.first_viewer_publication
        {
            return Err(WireError::InvalidBodyValue);
        }
        validate_free_card_observation(observed.exit)?;
        let mut body = [0; 33];
        body[0] = 1;
        for (index, row) in body[1..].chunks_exact_mut(4).enumerate() {
            row[0] = if index == usize::from(observed.exit.card_index) {
                0
            } else {
                255
            };
            row[1] = 255;
        }
        Ok(Self { body })
    }

    pub fn body(&self) -> &[u8; 33] {
        &self.body
    }
}

/// Only the observed newly revealed free-owner row, no paid-card payload.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeFreeCard71ReplyShape<'a> {
    raw: &'a [u8],
    observed: ObservedSoloStoryFreeCardExit,
}

impl<'a> NativeFreeCard71ReplyShape<'a> {
    pub fn decode(
        observed: Option<ObservedSoloStoryFreeCardExit>,
        key: MessageKey,
        body: &'a [u8],
    ) -> Result<Self, WireError> {
        if key != NATIVE_FREE_CARD71_REPLY_KEY {
            return Err(WireError::UnsupportedMessage);
        }
        let observed = observed.ok_or(WireError::InvalidBodyValue)?;
        validate_free_card_observation(observed)?;
        if body.len() != 33 {
            return Err(WireError::InvalidBodyLength);
        }
        if body[0] != 1 {
            return Err(WireError::InvalidBodyValue);
        }
        for (index, row) in body[1..].chunks_exact(4).enumerate() {
            let free_owner = if index == usize::from(observed.card_index) {
                0
            } else {
                255
            };
            if row != [free_owner, 255, 0, 0] {
                return Err(WireError::InvalidBodyValue);
            }
        }
        Ok(Self {
            raw: body,
            observed,
        })
    }

    pub fn raw(self) -> &'a [u8] {
        self.raw
    }

    pub fn card_index(self) -> u8 {
        self.observed.card_index
    }
}

/// Observed source C42 return from the same role after its free-card event.
/// No town movement, inventory or publication is performed by this view.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedSoloStoryReturn42 {
    pub returned_owner_id: u64,
    pub returned_role_id: u64,
    pub same_run_exit_confirmed: bool,
    pub returned_town_phase: bool,
    pub pre_entry_position: (u32, u8, u16, u16, u8),
    pub returned_position: (u32, u8, u16, u16, u8),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeStoryExit42ReplyShape<'a> {
    raw: &'a [u8],
}

impl<'a> NativeStoryExit42ReplyShape<'a> {
    pub fn decode(
        // Existing source C42 request layout is body-opaque; do not interpret
        // the tutorial-specific prepared-result type as an ordinary return.
        request: NativeTutorialExit42Request<'_>,
        card: NativeFreeCard71ReplyShape<'_>,
        observed: Option<ObservedSoloStoryReturn42>,
        key: MessageKey,
        body: &'a [u8],
    ) -> Result<Self, WireError> {
        if key != NATIVE_STORY_EXIT42_REPLY_KEY {
            return Err(WireError::UnsupportedMessage);
        }
        let observed = observed.ok_or(WireError::InvalidBodyValue)?;
        let scope = card.observed.after_card;
        if !request.uninterpreted_body().is_empty()
            || observed.returned_owner_id != scope.owner_id
            || observed.returned_role_id != scope.role_id
            || !observed.same_run_exit_confirmed
            || !observed.returned_town_phase
            || observed.pre_entry_position != (38, 2, 1677, 222, 5)
            || observed.returned_position != observed.pre_entry_position
        {
            return Err(WireError::InvalidBodyValue);
        }
        if body.len() != 1 {
            return Err(WireError::InvalidBodyLength);
        }
        if body != [1] {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self { raw: body })
    }

    pub fn raw(self) -> &'a [u8] {
        self.raw
    }
}
