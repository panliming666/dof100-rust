//! Source fd72 GameServer.WeddingTrial.cs 9cfb1dda06fc8558e031b0a15cadbbf75a931a82
//! and GameServer.cs de4cea8fa043b27da61222537c6a95024a78d05a.
//! Result text only for an independently observed original clear attempt.
//! No character, marriage, eligibility, route, quest progress or reward.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedWeddingClearSave {
    Failed,
    Saved { raw_after_wins: i32 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedWeddingClear {
    pub raw_prior_wins: i32,
    pub save: ObservedWeddingClearSave,
}

/// Only an already observed source save outcome can supply this description.
/// None is unknown or no new source notice, not a success or failure receipt.
/// No new count, state, entitlement or actual notice is produced.
pub fn observe_wedding_result(observed: Option<ObservedWeddingClear>) -> Option<String> {
    let observed = observed?;
    match observed.save {
        ObservedWeddingClearSave::Failed => {
            Some("大司祭 · 本次考验未能保存，次数未增加。".to_owned())
        }
        ObservedWeddingClearSave::Saved { raw_after_wins } => {
            let prior = observed.raw_prior_wins.clamp(0, 5);
            let after = raw_after_wins.clamp(0, 5);
            if after <= prior {
                return None;
            }
            let suffix = if after == 5 {
                "请回赫顿玛尔广场找我交付。"
            } else {
                ""
            };
            Some(format!("大司祭 · 单人挑战 {after}/5 已保存。{suffix}"))
        }
    }
}
