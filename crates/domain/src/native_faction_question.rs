//! Original faction question proposal and legacy branch projection.
//! No task completion, persistent answer write, reward or network ACK.

pub const QUESTION_IDS: [u16; 2] = [3868, 3869];
pub const BRANCH_IDS: [u16; 5] = [3870, 3871, 3872, 3873, 3874];

pub fn branch(question: u16, answer: u8) -> Option<u16> {
    match (question, answer) {
        (3868, 0) => Some(3870),
        (3868, 1) => Some(3871),
        (3868, 2) => Some(3873),
        (3869, 0) => Some(3872),
        (3869, 1) => Some(3874),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AnswerState {
    pub answer: Option<u8>,
    pub ready: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FactionQuestionState<'a> {
    /// Real original job from trusted character state, not a guessed Rust job.
    pub job: u8,
    pub level: u8,
    pub current_player: bool,
    pub in_town: bool,
    pub town: u32,
    pub area: u32,
    pub active: &'a [u16],
    pub completed: &'a [u16],
    /// Native valid saved faction branch, if one already exists.
    pub prior_choice: Option<u16>,
    pub question_3868: AnswerState,
    pub question_3869: AnswerState,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QuestionRequest {
    pub question: u16,
    pub answer: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FactionQuestionError {
    InvalidBody,
    InvalidChoice,
    InvalidSavedState,
    WrongLocation,
    WrongJob,
    Ineligible,
    ConflictingChoice,
}

impl QuestionRequest {
    /// Native C33 six-byte body, without any actual network dispatch.
    pub fn decode(body: &[u8]) -> Result<Self, FactionQuestionError> {
        let [33, 0, low, high, 0, answer] = body else {
            return Err(FactionQuestionError::InvalidBody);
        };
        let question = u16::from_le_bytes([*low, *high]);
        branch(question, *answer).ok_or(FactionQuestionError::InvalidChoice)?;
        Ok(Self {
            question,
            answer: *answer,
        })
    }
}

fn answer_state(
    state: FactionQuestionState<'_>,
    question: u16,
) -> Result<AnswerState, FactionQuestionError> {
    let answer = match question {
        3868 => state.question_3868,
        3869 => state.question_3869,
        _ => return Err(FactionQuestionError::InvalidChoice),
    };
    if answer.answer.is_some_and(|a| branch(question, a).is_none()) {
        return Err(FactionQuestionError::InvalidSavedState);
    }
    Ok(answer)
}

fn valid_job(state: FactionQuestionState<'_>, question: u16) -> bool {
    state.job <= 15
        && match question {
            3868 => state.job != 11,
            3869 => state.job == 11,
            _ => false,
        }
}

fn can_answer(state: FactionQuestionState<'_>, question: u16) -> bool {
    state.level >= 85
        && valid_job(state, question)
        && state.completed.contains(&3867)
        && state.active.contains(&question)
        && !state.completed.contains(&question)
        && !state.prior_choice.is_some_and(|q| BRANCH_IDS.contains(&q))
        && !state
            .active
            .iter()
            .chain(state.completed)
            .any(|q| BRANCH_IDS.contains(q) || (QUESTION_IDS.contains(q) && *q != question))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AnswerProposal {
    /// Future trusted store must atomically save the answer AND ready flag.
    Record { question: u16, answer: u8 },
    /// Same original answer; no new write, reward or completion.
    Replay,
}

pub fn plan_answer(
    state: FactionQuestionState<'_>,
    request: QuestionRequest,
) -> Result<AnswerProposal, FactionQuestionError> {
    branch(request.question, request.answer).ok_or(FactionQuestionError::InvalidChoice)?;
    if !state.current_player || !state.in_town || (state.town, state.area) != (22, 3) {
        return Err(FactionQuestionError::WrongLocation);
    }
    let saved = answer_state(state, request.question)?;
    if !valid_job(state, request.question) {
        return Err(FactionQuestionError::WrongJob);
    }
    // The original completed same-answer replay only checks actual job and
    // the saved answer. A legacy completion without answer is never filled.
    if state.completed.contains(&request.question) {
        return if saved.answer == Some(request.answer) {
            Ok(AnswerProposal::Replay)
        } else {
            Err(FactionQuestionError::ConflictingChoice)
        };
    }
    if !can_answer(state, request.question) {
        return Err(FactionQuestionError::Ineligible);
    }
    if let Some(previous) = saved.answer {
        return if previous == request.answer && saved.ready {
            Ok(AnswerProposal::Replay)
        } else {
            Err(FactionQuestionError::ConflictingChoice)
        };
    }
    Ok(AnswerProposal::Record {
        question: request.question,
        answer: request.answer,
    })
}

pub fn question_ready(state: FactionQuestionState<'_>, question: u16) -> bool {
    can_answer(state, question)
        && answer_state(state, question).is_ok_and(|saved| saved.answer.is_some() && saved.ready)
}

/// Native N342 per-quest flag, not a complete packet: unfinished = 0,
/// legacy completed/no-answer = 1, completed known answer = answer + 1.
pub fn completed_flag(
    state: FactionQuestionState<'_>,
    question: u16,
) -> Result<u8, FactionQuestionError> {
    let saved = answer_state(state, question)?;
    if !state.completed.contains(&question) {
        return Ok(0);
    }
    Ok(saved.answer.map_or(1, |answer| answer + 1))
}

/// C# original visibility precedence: completed branch, explicit saved
/// branch, active branch, then actual completed question answer. Unrestricted
/// is a legacy/no-choice projection only; it cannot authorize a new quest.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BranchVisibility {
    Chosen(u16),
    Unrestricted,
}

pub fn branch_visibility(
    state: FactionQuestionState<'_>,
) -> Result<BranchVisibility, FactionQuestionError> {
    if let Some(&prior) = state.completed.iter().find(|q| BRANCH_IDS.contains(q)) {
        return Ok(BranchVisibility::Chosen(prior));
    }
    if let Some(prior) = state.prior_choice.filter(|q| BRANCH_IDS.contains(q)) {
        return Ok(BranchVisibility::Chosen(prior));
    }
    if let Some(&prior) = state.active.iter().find(|q| BRANCH_IDS.contains(q)) {
        return Ok(BranchVisibility::Chosen(prior));
    }
    for question in QUESTION_IDS {
        if !state.completed.contains(&question) {
            continue;
        }
        let Some(answer) = answer_state(state, question)?.answer else {
            continue;
        };
        let chosen = branch(question, answer).ok_or(FactionQuestionError::InvalidSavedState)?;
        return Ok(BranchVisibility::Chosen(chosen));
    }
    Ok(BranchVisibility::Unrestricted)
}
