//! Original Destiny F220 profile eligibility, pure and conservative.
//! The existing profile read and original F220 context are distinct.
//! Neither models allocation, opening an event,
//! creating a book or establishing a role's eligibility.
use crate::{AccountId, CharacterId};

const TRAITS: usize = 7;
const BLESSING_CAP: [i32; TRAITS] = [5, 5, 5, 3, 5, 5, 5];
const BLESSING_COST: [i32; TRAITS] = [5000, 6000, 3000, 5000, 3000, 3000, 3000];
const SIN_CAP: [i32; TRAITS] = [5, 5, 5, 1, 1, 3, 3];
const SIN_VALUE: [i32; TRAITS] = [2000, 3000, 3000, 5000, 5000, 5000, 4000];
const MAX_BLESSING: i32 = 130_000;
const MAX_SINS: i32 = 77_000;
const STORY_COUNT: i32 = 6;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DestinyRole {
    pub account: AccountId,
    pub character: CharacterId,
    pub level: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DestinyReadContext {
    pub selected: Option<DestinyRole>,
    /// Independently established current role; not supplied by a request.
    pub current_role: Option<bool>,
    pub activity_visible: Option<bool>,
    pub supported_store: Option<bool>,
    /// Exact original ordinary Town and no special run/party or raid channel.
    pub ordinary_town: Option<bool>,
    /// Source's completed-quest authority, not an inferred level check.
    pub completed_8884: Option<bool>,
    /// Original Chapel predicate for the F220 action context.
    pub at_chapel: Option<bool>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExistingDestinyBook<'a> {
    pub owner: AccountId,
    pub angel: i32,
    pub paid: i32,
    pub bless: &'a [i32],
    pub sins: &'a [i32],
    pub final_cleared: bool,
    pub chapters: i32,
    pub story_viewed: i32,
}

/// Read-only totals from an already existing valid owner book. No point is
/// granted or spent, and this does not authorize a subsequent operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DestinyProfileObservation {
    pub blessing_total: i32,
    pub blessing_spent: i32,
    pub blessing_remaining: i32,
    pub sin_total: i32,
}

fn total(values: &[i32], caps: &[i32; TRAITS], costs: &[i32; TRAITS]) -> Option<i32> {
    if values.len() != TRAITS {
        return None;
    }
    values
        .iter()
        .zip(caps)
        .zip(costs)
        .try_fold(0, |sum, ((value, cap), cost)| {
            if !(0..=*cap).contains(value) {
                return None;
            }
            Some(sum + value * cost)
        })
}

/// Original account-profile read conditions and validity of an already
/// existing book. Unlike the F220 action context, this source read does not
/// require a chapel location or completion of quest 8884. Unknown facts
/// fail closed; no missing book is created.
pub fn observe_existing_destiny_profile(
    context: DestinyReadContext,
    book: Option<ExistingDestinyBook<'_>>,
) -> Option<DestinyProfileObservation> {
    let role = context.selected?;
    let book = book?;
    if context.current_role != Some(true)
        || context.activity_visible != Some(true)
        || context.supported_store != Some(true)
        || role.level < 100
        || role.account != book.owner
        || !(0..=MAX_BLESSING).contains(&book.angel)
        || !(0..=31).contains(&book.paid)
        || !(0..=STORY_COUNT).contains(&book.chapters)
        || !(0..=book.chapters).contains(&book.story_viewed)
    {
        return None;
    }
    let spent = total(book.bless, &BLESSING_CAP, &BLESSING_COST)?;
    let sin = total(book.sins, &SIN_CAP, &SIN_VALUE)?;
    if spent > book.angel || sin > MAX_SINS || !book.final_cleared && sin != 0 {
        return None;
    }
    Some(DestinyProfileObservation {
        blessing_total: book.angel,
        blessing_spent: spent,
        blessing_remaining: book.angel - spent,
        sin_total: sin,
    })
}

/// The additional original F220 context (not the profile read gate). This is
/// a read-only observation of an existing valid book and already established
/// source facts; there is no allocation or proposed point change.
pub fn observe_f220_context(
    context: DestinyReadContext,
    book: Option<ExistingDestinyBook<'_>>,
) -> Option<DestinyProfileObservation> {
    if context.ordinary_town != Some(true)
        || context.completed_8884 != Some(true)
        || context.at_chapel != Some(true)
    {
        return None;
    }
    observe_existing_destiny_profile(context, book)
}

/// Original native trait positions, as stored in an already valid book.
/// They are read values, never a proposal to allocate or reset points.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DestinyTraitObservation {
    pub native_id: u8,
    pub blessing_level: i32,
    pub sin_level: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DestinyTraitsObservation {
    pub totals: DestinyProfileObservation,
    pub traits: [DestinyTraitObservation; TRAITS],
    pub final_cleared: bool,
}

/// Shared profile gate and validity, followed by the original ordered seven
/// trait observations. No output encodes a message or changes the book.
pub fn observe_existing_destiny_traits(
    context: DestinyReadContext,
    book: Option<ExistingDestinyBook<'_>>,
) -> Option<DestinyTraitsObservation> {
    let book = book?;
    let totals = observe_existing_destiny_profile(context, Some(book))?;
    Some(DestinyTraitsObservation {
        totals,
        traits: std::array::from_fn(|i| DestinyTraitObservation {
            native_id: (i + 1) as u8,
            blessing_level: book.bless[i],
            sin_level: book.sins[i],
        }),
        final_cleared: book.final_cleared,
    })
}

/// A previously established role-local school observation. It is not an
/// account book; nothing creates, switches or resets a real session seat.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExistingDestinySeat {
    pub account: AccountId,
    pub character: CharacterId,
    /// Trusted identity of the original current GameSession seat, not just
    /// a matching owner and character from a different or retired session.
    pub same_current_session_seat: Option<bool>,
    pub school: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DestinySchoolObservation {
    Unselected,
    Basilica,
    Cappella,
}

/// Narrow observation of an already matching source seat, with an existing
/// valid profile and legitimate Chapel context. The actual source action 9
/// sets a seat, whereas this function only reads a supplied observation.
/// Unknown or retired seats do not grant selection and are not recreated.
pub fn observe_existing_destiny_school(
    context: DestinyReadContext,
    book: Option<ExistingDestinyBook<'_>>,
    seat: Option<ExistingDestinySeat>,
) -> Option<DestinySchoolObservation> {
    observe_f220_context(context, book)?;
    let selected = context.selected?;
    let seat = seat?;
    if seat.account != selected.account
        || seat.character != selected.character
        || seat.same_current_session_seat != Some(true)
    {
        return None;
    }
    match seat.school {
        -1 => Some(DestinySchoolObservation::Unselected),
        0 => Some(DestinySchoolObservation::Basilica),
        1 => Some(DestinySchoolObservation::Cappella),
        _ => None,
    }
}

/// Already existing source trip observations, independently established by
/// the caller from the same current owner and current session. No function
/// here creates a trip or verifies a settlement.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExistingDestinyTripObservation<'a> {
    pub account: AccountId,
    pub character: CharacterId,
    pub same_current_session_trip: Option<bool>,
    /// Original ActiveDestiny and matching live run reference, not a client
    /// claim or an inferred selection.
    pub source_active_trip: Option<bool>,
    pub alive: Option<bool>,
    pub ended: Option<bool>,
    pub sins: i32,
    pub bless: &'a [i32],
}

/// Observe only the original DestinyBoard.Additional percentage from an
/// already existing matching trip and valid current book. This is neither
/// a stage-clear/settlement predicate nor a reward computation. It does not
/// include relics, stage points, period claims, mail or any state change.
pub fn observe_existing_destiny_sin_rate(
    context: DestinyReadContext,
    book: Option<ExistingDestinyBook<'_>>,
    trip: Option<ExistingDestinyTripObservation<'_>>,
) -> Option<u8> {
    let book = book?;
    let profile = observe_existing_destiny_profile(context, Some(book))?;
    let role = context.selected?;
    let trip = trip?;
    if context.ordinary_town != Some(false)
        || trip.account != role.account
        || trip.character != role.character
        || trip.same_current_session_trip != Some(true)
        || trip.source_active_trip != Some(true)
        || trip.alive != Some(true)
        || trip.ended != Some(false)
        || trip.sins != profile.sin_total
        || trip.bless != book.bless
    {
        return None;
    }
    Some(match trip.sins {
        60_000.. => 50,
        45_000.. => 40,
        30_000.. => 30,
        15_000.. => 20,
        10_000.. => 10,
        _ => 0,
    })
}

/// Existing story metadata from the same owner book as the profile snapshot.
/// The final award claim flag is only observed, never set by chapter reading.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExistingDestinyStoryBook<'a> {
    pub book: ExistingDestinyBook<'a>,
    pub book_paid: bool,
}

/// Story fields of the original profile display, with no implied unlock or
/// new reward. An empty book displays index zero, not a usable chapter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DestinyStoryObservation {
    pub final_book_read: bool,
    pub all_available_read: bool,
    pub last_available_index: i32,
    pub unlocked_chapters: [bool; STORY_COUNT as usize],
}

pub fn observe_existing_destiny_story(
    context: DestinyReadContext,
    story: Option<ExistingDestinyStoryBook<'_>>,
) -> Option<DestinyStoryObservation> {
    let story = story?;
    let book = story.book;
    observe_existing_destiny_profile(context, Some(book))?;
    Some(DestinyStoryObservation {
        final_book_read: story.book_paid && book.story_viewed == STORY_COUNT,
        all_available_read: book.story_viewed >= book.chapters,
        last_available_index: (book.chapters - 1).clamp(0, STORY_COUNT - 1),
        unlocked_chapters: std::array::from_fn(|i| (i as i32) < book.chapters),
    })
}

/// Detached observations of the original action's required context. The
/// caller must obtain these facts independently, under the original account
/// transaction and current selection checks. No action input establishes a
/// valid session or trip.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DestinyChapterReadContext {
    pub profile: DestinyReadContext,
    /// Source compares the selected row reference again under its lock, not
    /// only the same numeric account and character identifiers.
    pub same_current_selection: Option<bool>,
    pub active_trip: Option<DestinyChapterActiveObservation>,
}

/// A genuine existing, current-session ActiveDestiny observation. Alive or
/// ended state is not an additional restriction in ReadDestinyChapterAsync.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DestinyChapterActiveObservation {
    pub account: AccountId,
    pub character: CharacterId,
    pub same_current_session_trip: Option<bool>,
    pub source_active_trip: Option<bool>,
}

/// Only the proposal for StoryViewed; no account document, ownership token,
/// unlock, award, persistence operation or success response is produced.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DestinyChapterReadPlan {
    AlreadyRead,
    MarkReadThrough(i32),
}

/// Detached equivalent of the source's chapter-read decision once its
/// transaction-scoped facts are present. No chapter index is accepted: the
/// source marks through the last available chapter, or succeeds without a
/// write if already read. A normal Town access does not require Chapel.
/// This cannot make a missing book, grant access, or commit the read.
pub fn plan_existing_destiny_chapter_read(
    context: DestinyChapterReadContext,
    story: Option<ExistingDestinyStoryBook<'_>>,
) -> Option<DestinyChapterReadPlan> {
    let story = story?;
    let profile = context.profile;
    let book = story.book;
    observe_existing_destiny_profile(profile, Some(book))?;
    if context.same_current_selection != Some(true) {
        return None;
    }
    let role = profile.selected?;
    let access = profile.ordinary_town == Some(true) && profile.completed_8884 == Some(true);
    let active = profile.ordinary_town == Some(false)
        && context.active_trip.is_some_and(|trip| {
            trip.account == role.account
                && trip.character == role.character
                && trip.same_current_session_trip == Some(true)
                && trip.source_active_trip == Some(true)
        });
    if !access && !active {
        return None;
    }
    Some(if book.story_viewed >= book.chapters {
        DestinyChapterReadPlan::AlreadyRead
    } else {
        DestinyChapterReadPlan::MarkReadThrough(book.chapters)
    })
}
