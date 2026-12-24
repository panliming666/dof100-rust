//! Original automatic quest candidates after a trusted legal dungeon-entry
//! decision. No accept, fee, fatigue, RNG, quest state change or response.

use crate::{
    AccountId, CharacterId,
    native_clear_quests::definitions,
    native_quest_steps::{ChildEligibility, child_eligibility},
};
use std::{collections::BTreeSet, num::NonZeroU64};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AutoDistrict {
    pub quest: u16,
    pub dungeons: &'static [u32],
}

const DISTRICTS: &[AutoDistrict] = &[
    AutoDistrict {
        quest: 13031,
        dungeons: &[40, 41, 42, 43, 141, 45, 46],
    },
    AutoDistrict {
        quest: 13033,
        dungeons: &[61, 50, 51, 52, 53, 242, 7123, 7146],
    },
    AutoDistrict {
        quest: 13036,
        dungeons: &[144, 145, 146, 148, 7156, 7157, 7147, 9616],
    },
    AutoDistrict {
        quest: 13037,
        dungeons: &[156, 157, 158, 159, 160, 7158, 7148],
    },
    AutoDistrict {
        quest: 13040,
        dungeons: &[161, 162, 163, 164, 165, 7149],
    },
    AutoDistrict {
        quest: 13041,
        dungeons: &[
            80, 81, 82, 88, 89, 83, 84, 85, 90, 2005, 5107, 7150, 9615, 9614, 291100420, 291100424,
        ],
    },
    AutoDistrict {
        quest: 13044,
        dungeons: &[86, 87, 92, 93, 91, 96, 94, 7151, 7542, 291100422],
    },
    AutoDistrict {
        quest: 13047,
        dungeons: &[
            70, 71, 72, 74, 75, 76, 77, 515, 516, 78, 517, 520, 8003, 7527, 7152, 5100, 100000195,
        ],
    },
    AutoDistrict {
        quest: 13050,
        dungeons: &[
            101, 102, 103, 104, 522, 8010, 8011, 8004, 7530, 7153, 291100435,
        ],
    },
    AutoDistrict {
        quest: 13053,
        dungeons: &[190, 191, 192, 193, 194, 195, 7533, 8012, 7154],
    },
    AutoDistrict {
        quest: 13056,
        dungeons: &[
            310, 311, 312, 313, 314, 315, 316, 317, 7539, 7155, 291100331, 291100318, 291100332,
            9613, 9611, 9612, 5406, 5407, 5335, 5336, 5337, 5338, 5339,
        ],
    },
    AutoDistrict {
        quest: 6115,
        dungeons: &[
            291100268, 291100293, 291100308, 291100309, 291100317, 291100319, 7322, 5340, 5341,
            5342, 5343, 5344, 5345, 7300, 7301, 7302, 7303, 7328, 7329, 7304, 7305, 7306, 7307,
            7330, 7331, 7308, 7309, 7310, 7311, 7332, 7333, 7312, 7313, 7314, 7315, 7334, 7335,
            7316, 7317, 7318, 7319, 7336, 7337, 7327, 7320, 7321, 7323, 7324, 7325, 7326, 530,
            7191, 291100371,
        ],
    },
    AutoDistrict {
        quest: 10019,
        dungeons: &[9599, 9600, 9601, 9602],
    },
    AutoDistrict {
        quest: 2683,
        dungeons: &[
            9595, 9596, 9597, 9599, 9600, 9601, 9602, 9603, 9604, 9605, 9606,
        ],
    },
    AutoDistrict {
        quest: 13200,
        dungeons: &[9595],
    },
    AutoDistrict {
        quest: 2902,
        dungeons: &[5061, 5062],
    },
    AutoDistrict {
        quest: 6117,
        dungeons: &[7322],
    },
    AutoDistrict {
        quest: 8926,
        dungeons: &[400000046],
    },
    AutoDistrict {
        quest: 8746,
        dungeons: &[
            100000231, 100000232, 100000233, 100000234, 100000235, 100000236, 100000237, 100000238,
            100000241, 100000242, 100000239, 100000240, 100000243, 100000244, 100000245, 100000246,
            100000261, 100000262, 100000263, 100000264, 100000265, 100000266, 100000267, 100000268,
            100000269, 100000270, 100000271, 100000272, 100000273, 100000274, 100000387, 100000388,
            100000389, 100000390, 100000391, 100000392, 100000393, 100000394, 100000395, 100000396,
            100000397, 100000398, 100000399, 100000400, 100000401, 100000402, 100000403, 100000404,
            100000405, 100000406, 100000407, 100000408, 100000409, 100000410, 100000411, 100000412,
            100000413, 100000414, 100000415, 100000416, 100000447, 100000448, 100000449, 100000450,
            100000451, 100000452, 100000453, 100000454, 100000455, 100000456, 100000457, 100000458,
            100000459, 100000460, 100000461, 100000462, 100000463, 100000464, 100000465, 100000466,
            100000467, 100000468, 100000469, 100000470, 100000471, 100000472, 100000473, 100000474,
            100000475, 100000476, 100000343, 100000344, 100000345, 100000346, 100000347, 100000348,
            100000349, 100000350, 100000351, 100000352, 100000353, 100000354, 100000355, 100000356,
            100000357, 100000358, 100000359, 100000360, 100000361, 100000362, 100000363, 100000364,
            100000365, 100000366, 100000367, 100000368, 100000369, 100000370, 100000371, 100000372,
            100000374, 100000549, 100000550,
        ],
    },
];

pub const DAILY_DUNGEON: u32 = 7322;
pub const DAILY_GROUP: &[u16] = &[6051, 6052, 6053, 6054, 6055, 6056, 6057, 6058, 6059, 6060];

pub fn districts() -> &'static [AutoDistrict] {
    DISTRICTS
}

/// Intersection of the original clear objectives with quest-catalog
/// grade [automission], not inferred from probability or ID alone.
pub fn is_auto_mission(quest: u16) -> bool {
    matches!(quest, 9000..=9144 | 5612..=5617)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EntryEvidence {
    pub owner: AccountId,
    pub character: CharacterId,
    pub event: NonZeroU64,
    pub dungeon: u32,
    pub difficulty: i32,
    /// External original entry evaluator has validated admission and the
    /// corresponding payment/fatigue transaction (including legal zero cost).
    pub admitted: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AcceptEvidence {
    pub quest: u16,
    /// Actual original CanAccept(row, quest, ..., dungeonEntry:true).
    pub can_accept: bool,
    /// Actual BladeSongRestrictions.CanAcceptQuest(row, quest).
    pub blade_allowed: bool,
}

/// Must come from the trusted original same-character entry snapshot.
/// The effective completions must include native prerequisites/closures.
/// No synthetic QuestJournal, client asserted eligibility or unknown state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AutoQuestSnapshot<'a> {
    pub owner: AccountId,
    pub character: CharacterId,
    pub event: NonZeroU64,
    pub active: &'a [u16],
    pub effective_completed: &'a [u16],
    pub eligibility: &'a [AcceptEvidence],
    /// Complete known processed entry records for this native subsystem.
    pub processed_entries: &'a [NonZeroU64],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutoQuestPlan {
    pub event: NonZeroU64,
    /// Ordered deterministic original candidates; not accepted tasks.
    pub candidates: Vec<u16>,
    /// At most one should be selected by a future native RNG/service. This
    /// function never chooses a task from the eligible daily group.
    pub daily_options: Vec<u16>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutoQuestError {
    WrongCharacter,
    WrongEntry,
    UnverifiedAdmission,
    RepeatedEntry,
    UnsupportedDungeon,
    MissingEligibility(u16),
    AmbiguousEligibility(u16),
}

fn allowed(snapshot: AutoQuestSnapshot<'_>, quest: u16) -> Result<bool, AutoQuestError> {
    if snapshot.active.contains(&quest) || snapshot.effective_completed.contains(&quest) {
        return Ok(false);
    }
    if !matches!(
        child_eligibility(quest, snapshot.active, snapshot.effective_completed),
        ChildEligibility::Eligible | ChildEligibility::Unmanaged
    ) {
        return Ok(false);
    }
    let mut proofs = snapshot
        .eligibility
        .iter()
        .filter(|proof| proof.quest == quest);
    let proof = proofs
        .next()
        .ok_or(AutoQuestError::MissingEligibility(quest))?;
    if proofs.next().is_some() {
        return Err(AutoQuestError::AmbiguousEligibility(quest));
    }
    Ok(proof.can_accept && proof.blade_allowed)
}

pub fn plan_entry(
    snapshot: AutoQuestSnapshot<'_>,
    entry: EntryEvidence,
) -> Result<AutoQuestPlan, AutoQuestError> {
    if snapshot.owner != entry.owner || snapshot.character != entry.character {
        return Err(AutoQuestError::WrongCharacter);
    }
    if snapshot.event != entry.event {
        return Err(AutoQuestError::WrongEntry);
    }
    if !entry.admitted || entry.dungeon == 0 || entry.difficulty < 0 {
        return Err(AutoQuestError::UnverifiedAdmission);
    }
    if snapshot.processed_entries.contains(&entry.event) {
        return Err(AutoQuestError::RepeatedEntry);
    }
    // Ekern selects 2942 via its special native paid-run workflow.
    // It and any dungeon outside the proven static selector remain unknown.
    if matches!(entry.dungeon, 5097 | 5098) {
        return Err(AutoQuestError::UnsupportedDungeon);
    }
    let clears = definitions()
        .iter()
        .filter(|def| is_auto_mission(def.quest));
    if entry.dungeon != DAILY_DUNGEON
        && !districts()
            .iter()
            .any(|def| def.dungeons.contains(&entry.dungeon))
        && !clears.clone().any(|def| {
            def.dungeons
                .iter()
                .any(|&(dungeon, _)| dungeon == entry.dungeon)
        })
    {
        return Err(AutoQuestError::UnsupportedDungeon);
    }

    let mut seen = BTreeSet::new();
    let mut candidates = Vec::new();
    // Original order: clear auto missions, then district auto tasks.
    let matched = clears
        .filter(|def| def.applies_to(entry.dungeon, entry.difficulty))
        .map(|def| def.quest)
        .chain(
            districts()
                .iter()
                .filter(|def| def.dungeons.contains(&entry.dungeon))
                .map(|def| def.quest),
        );
    for quest in matched {
        if seen.insert(quest) && allowed(snapshot, quest)? {
            candidates.push(quest);
        }
    }

    let mut daily_options = Vec::new();
    if entry.dungeon == DAILY_DUNGEON
        && !DAILY_GROUP
            .iter()
            .any(|id| snapshot.active.contains(id) || snapshot.effective_completed.contains(id))
    {
        for &id in DAILY_GROUP {
            if !seen.contains(&id) && allowed(snapshot, id)? {
                daily_options.push(id);
            }
        }
    }
    Ok(AutoQuestPlan {
        event: entry.event,
        candidates,
        daily_options,
    })
}
