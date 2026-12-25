//! Read-only ordinary story3145 solo free-card-on-exit observations.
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
