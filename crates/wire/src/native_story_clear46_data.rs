//! Original ordinary solo story C46 observed data preparation. These three
//! bodies are not a complete C46 response, ACK, settlement or reward receipt.
use std::num::NonZeroU64;

use crate::{
    MessageKey, NativeStoryResult46Request, NativeStoryResultScope46, ObservedNativeStoryResult46,
    PreparedNativeStoryPlayResult34, ServerBody, WireError,
};

pub const NATIVE_STORY_CLEAR_REWARD35_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 35,
};
pub const NATIVE_STORY_CLEAR_FATIGUE36_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 36,
};

/// Independently observed current pre-clear frozen ordinary solo round.
/// These facts are descriptions, not an inventory grant or trusted receipt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedOrdinaryStoryCardRound46 {
    pub scope: NativeStoryResultScope46,
    pub run: NonZeroU64,
    pub pre_clear_level: u8,
    pub frozen_current_round_confirmed: bool,
    pub ordinary_free_and_paid_allowed: bool,
    pub ordinary_item_eligibility_confirmed: bool,
    pub free_item: u32,
    pub paid_item: u32,
    pub free_gold: u32,
    pub paid_cost: u32,
}

/// Complete explicit source observations for the narrow source-verified
/// 3145 ordinary solo C46 sample family. No missing field is defaulted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedOrdinaryStoryClear46Data {
    pub result: ObservedNativeStoryResult46,
    pub run: NonZeroU64,
    pub receipt_run: NonZeroU64,
    pub receipt_clear_experience: u32,
    pub round: ObservedOrdinaryStoryCardRound46,
    pub fatigue_limit: u16,
    pub before_remaining_fatigue: u16,
    pub after_remaining_fatigue: u16,
}

/// Prepared N34/N35/N36 bodies only. In the original response N37, N561,
/// N1337 and possibly other state are interleaved; this type is not sendable.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedOrdinaryStoryClear46Data {
    play34: PreparedNativeStoryPlayResult34,
    reward35: [u8; 293],
    fatigue36: Vec<u8>,
}

impl PreparedOrdinaryStoryClear46Data {
    pub fn new(
        request: NativeStoryResult46Request<'_>,
        observed: Option<ObservedOrdinaryStoryClear46Data>,
    ) -> Result<Self, WireError> {
        let observed = observed.ok_or(WireError::InvalidBodyValue)?;
        let scope = observed.result.before;
        let round = observed.round;
        if (scope.active_quest, scope.dungeon, scope.map) != (3145, 3, 76126)
            || observed.run != observed.receipt_run
            || round.scope != scope
            || round.run != observed.run
            || round.pre_clear_level != 5
            || !round.frozen_current_round_confirmed
            || !round.ordinary_free_and_paid_allowed
            || !round.ordinary_item_eligibility_confirmed
            || round.free_item == 0
            || round.paid_item == 0
            || !(850..=1150).contains(&round.free_gold)
            || round.paid_cost != 4000
            || observed.fatigue_limit == 0
            || observed.before_remaining_fatigue != observed.after_remaining_fatigue
            || observed.after_remaining_fatigue > observed.fatigue_limit
        {
            return Err(WireError::InvalidBodyValue);
        }
        let play34 = PreparedNativeStoryPlayResult34::new(request, Some(observed.result))?;
        // Source Packets.ClearReward + PutRewardList for the known ordinary
        // solo groups: group0 two rows (gold then item1), group4 two rows
        // (gold placeholder then paid item1). All other groups empty.
        // Offsets are fixed only for this exact branch and group counts.
        let mut reward35 = [0; 293];
        reward35[..4].copy_from_slice(&observed.receipt_clear_experience.to_le_bytes());
        reward35[4] = 1;
        reward35[139] = 1;
        reward35[159] = 2;
        reward35[164..168].copy_from_slice(&round.free_gold.to_le_bytes());
        reward35[168..172].copy_from_slice(&round.free_item.to_le_bytes());
        reward35[172] = 1;
        reward35[179] = 2;
        reward35[188..192].copy_from_slice(&round.paid_item.to_le_bytes());
        reward35[192] = 1;
        reward35[199..203].copy_from_slice(&round.paid_cost.to_le_bytes());
        reward35[227] = 1;
        let fatigue36 = ServerBody::Fatigue {
            used: observed.fatigue_limit - observed.after_remaining_fatigue,
            limit: observed.fatigue_limit,
        }
        .encode();
        Ok(Self {
            play34,
            reward35,
            fatigue36,
        })
    }

    pub fn play34(&self) -> &[u8; 16] {
        self.play34.body()
    }

    pub fn reward35(&self) -> &[u8; 293] {
        &self.reward35
    }

    pub fn fatigue36(&self) -> &[u8] {
        &self.fatigue36
    }
}
