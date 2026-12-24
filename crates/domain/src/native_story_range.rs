//! Exact original ExileRange rectangles; other NPC and story destinations
//! require separate native evidence and are not inferred by this module.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StoryRectangle {
    pub quest: u16,
    pub town: u16,
    pub area: u16,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

const fn rectangle(
    quest: u16,
    town: u16,
    area: u16,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> StoryRectangle {
    StoryRectangle {
        quest,
        town,
        area,
        x,
        y,
        width,
        height,
    }
}

const RECTANGLES: &[StoryRectangle] = &[
    rectangle(12112, 9, 0, 0, 0, 1300, 500),
    rectangle(12121, 6, 3, 0, 0, 1000, 500),
    rectangle(12142, 80, 0, 0, 0, 1300, 500),
    rectangle(12151, 38, 2, 11, 152, 1000, 200),
    rectangle(12177, 78, 0, 1073, 263, 100, 100),
    rectangle(12217, 77, 0, 0, 0, 2000, 2000),
    rectangle(12350, 39, 1, 192, 194, 520, 155),
    rectangle(12354, 92, 0, 11, 176, 2000, 230),
    rectangle(12363, 39, 0, 725, 155, 1000, 300),
    rectangle(12364, 92, 0, 7, 137, 2000, 400),
    rectangle(12383, 92, 0, 11, 176, 2000, 230),
    rectangle(12385, 80, 0, 1000, 180, 400, 200),
    rectangle(12388, 80, 3, 160, 110, 400, 230),
    rectangle(12392, 80, 0, 11, 176, 2000, 230),
    rectangle(12395, 80, 0, 11, 176, 2000, 230),
    rectangle(12399, 80, 0, 11, 176, 2000, 230),
];

pub fn rectangles() -> &'static [StoryRectangle] {
    RECTANGLES
}

pub fn destination(quest: u16) -> Option<StoryRectangle> {
    RECTANGLES.iter().find(|r| r.quest == quest).copied()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StoryPosition {
    pub town: u16,
    pub area: u16,
    pub x: i32,
    pub y: i32,
}

impl StoryRectangle {
    pub fn contains(self, location: StoryPosition) -> bool {
        location.town == self.town
            && location.area == self.area
            && location.x >= self.x
            && i64::from(location.x) < i64::from(self.x) + i64::from(self.width)
            && location.y >= self.y
            && i64::from(location.y) < i64::from(self.y) + i64::from(self.height)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RangeRequest {
    pub quest: u16,
}

impl RangeRequest {
    pub fn decode(body: &[u8]) -> Result<Self, RangeError> {
        match body {
            [33, 0, low, high, 0, 0] => Ok(Self {
                quest: u16::from_le_bytes([*low, *high]),
            }),
            _ => Err(RangeError::InvalidBody),
        }
    }
}

/// Supplied only by an original trusted subsystem. The eligibility and
/// parent-order evidence applies to this specific quest, not arbitrary C33s.
/// Session position must be observed server-side, never taken from C33.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RangeQuestState<'a> {
    pub quest: u16,
    pub level: u8,
    pub in_town: bool,
    pub position: StoryPosition,
    pub session_accepted: &'a [u16],
    pub saved_accepted: &'a [u16],
    pub completed: &'a [u16],
    pub ready: bool,
    pub character_eligible: bool,
    pub parent_order_valid: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RangeProposal {
    RecordReady { quest: u16 },
    AlreadyReady,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RangeError {
    InvalidBody,
    UnsupportedQuest,
    Ineligible,
    WrongLocation,
}

pub fn plan_range(
    state: RangeQuestState<'_>,
    request: RangeRequest,
) -> Result<RangeProposal, RangeError> {
    use crate::native_quest_steps::{ChildEligibility, child_eligibility};
    let rectangle = destination(request.quest).ok_or(RangeError::UnsupportedQuest)?;
    if state.quest != request.quest
        || !state.in_town
        || !state.character_eligible
        || !state.parent_order_valid
        || !state.session_accepted.contains(&request.quest)
        || !state.saved_accepted.contains(&request.quest)
        || state.completed.contains(&request.quest)
        || !matches!(
            child_eligibility(request.quest, state.saved_accepted, state.completed),
            ChildEligibility::Unmanaged | ChildEligibility::Eligible
        )
    {
        return Err(RangeError::Ineligible);
    }
    if !rectangle.contains(state.position) {
        return Err(RangeError::WrongLocation);
    }
    Ok(if state.ready {
        RangeProposal::AlreadyReady
    } else {
        RangeProposal::RecordReady {
            quest: request.quest,
        }
    })
}
