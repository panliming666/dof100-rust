//! Original logical mailbox display projection for a complete synthetic,
//! already established display collection. No recipient/access filtering,
//! claim identifiers, attachment raw rows, packet encoding or mutations.
use std::{cmp::Reverse, collections::BTreeSet};

pub const ORIGINAL_MAIL_DISPLAY_BODY_LIMIT: usize = 50;
pub const ORIGINAL_MAIL_DISPLAY_SUMMARY_LIMIT: usize = 255;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedMailDisplayAttachment {
    pub template: i64,
    pub count: i64,
    pub claimed: bool,
}

/// Original header and ordered attachment observations. Content, sender,
/// recipient, underlying item instance and real ownership are not read here.
#[derive(Clone, Copy, Debug)]
pub struct ObservedMailDisplayLetter<'a> {
    pub display_mail_key: u64,
    pub created_at: i64,
    pub read: bool,
    pub claimed: bool,
    pub gold_claimed: bool,
    pub gold: i64,
    pub cera: i64,
    pub items: &'a [ObservedMailDisplayAttachment],
}

#[derive(Clone, Copy, Debug)]
pub struct CompleteMailDisplayObservation<'a> {
    /// Completeness and prior filtering are descriptive facts, not a
    /// permission check; this pure module performs no filtering itself.
    pub complete_already_filtered: bool,
    pub letters: Option<&'a [ObservedMailDisplayLetter<'a>]>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MailDisplayCurrency {
    Gold(u32),
    CeraInGoldDisplayField(u32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LogicalMailSummaryKind {
    Item {
        /// Original zero-based Items ordinal; no re-numbering or claim ID.
        original_item_ordinal: usize,
        template: u32,
        logical_count: u64,
    },
    CurrencyOnly,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LogicalMailSummary {
    pub display_mail_key: u64,
    pub summary: LogicalMailSummaryKind,
    pub displayed_currency: Option<MailDisplayCurrency>,
}

/// Independent reference to the body/header row in the input observation.
/// Body text and native display bytes are intentionally not manufactured.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LogicalMailBodyRow {
    pub display_mail_key: u64,
    pub original_letter_ordinal: usize,
    pub created_at: i64,
    pub read: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LogicalMailboxDisplay {
    pub summaries: Vec<LogicalMailSummary>,
    pub bodies: Vec<LogicalMailBodyRow>,
    pub outside_letters: usize,
    pub waiting_valued_letters: usize,
    pub unread_letters: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MailDisplayError {
    UnknownObservation,
    DuplicateOrInvalidMailKey,
    UnsupportedAttachment,
    UnsupportedCurrency,
}

fn currency(
    letter: &ObservedMailDisplayLetter<'_>,
) -> Result<Option<MailDisplayCurrency>, MailDisplayError> {
    use MailDisplayError as E;
    // These are logical source values. Corrupt negative/too-wide currency
    // is rejected rather than reproducing an unchecked native wire cast.
    let gold = u32::try_from(letter.gold).map_err(|_| E::UnsupportedCurrency)?;
    let cera = u32::try_from(letter.cera).map_err(|_| E::UnsupportedCurrency)?;
    if letter.claimed || letter.gold_claimed {
        return Ok(None);
    }
    Ok(if gold > 0 {
        Some(MailDisplayCurrency::Gold(gold))
    } else if cera > 0 {
        Some(MailDisplayCurrency::CeraInGoldDisplayField(cera))
    } else {
        None
    })
}

/// Original source HasValue and page limit. The complete already-filtered
/// list is stable-sorted by prized value then time. Only the first
/// remaining attachment displays outstanding currency; body rows are
/// independent even after every attachment has been claimed.
pub fn project_observed_mail_display(
    observation: CompleteMailDisplayObservation<'_>,
) -> Result<LogicalMailboxDisplay, MailDisplayError> {
    use MailDisplayError as E;
    if !observation.complete_already_filtered {
        return Err(E::UnknownObservation);
    }
    let letters = observation.letters.ok_or(E::UnknownObservation)?;
    let mut keys = BTreeSet::new();
    let mut currencies = Vec::with_capacity(letters.len());
    let mut needed = Vec::with_capacity(letters.len());
    for letter in letters {
        if letter.display_mail_key == 0 || !keys.insert(letter.display_mail_key) {
            return Err(E::DuplicateOrInvalidMailKey);
        }
        for item in letter.items {
            if item.template <= 0 || item.template > i64::from(u32::MAX) || item.count <= 0 {
                return Err(E::UnsupportedAttachment);
            }
        }
        let money = currency(letter)?;
        let remaining_items = if letter.claimed {
            0
        } else {
            letter.items.iter().filter(|a| !a.claimed).count()
        };
        let value = remaining_items != 0 || money.is_some();
        needed.push(if value { remaining_items.max(1) } else { 0 });
        currencies.push(money);
    }

    // Original LINQ OrderByDescending(MailHasValue).ThenByDescending(CreatedAt)
    // is stable for ties. Retain the actual input index for body references.
    let mut order: Vec<_> = (0..letters.len()).collect();
    order.sort_by_key(|&index| {
        (
            Reverse(needed[index] != 0),
            Reverse(letters[index].created_at),
        )
    });
    let mut visible = 0;
    let mut rows = 0usize;
    for &index in &order {
        let next = rows.saturating_add(needed[index]);
        if visible >= ORIGINAL_MAIL_DISPLAY_BODY_LIMIT
            || (rows > 0 && next > ORIGINAL_MAIL_DISPLAY_SUMMARY_LIMIT)
        {
            break;
        }
        visible += 1;
        rows = next;
    }

    let mut bodies = Vec::with_capacity(visible);
    let mut summaries = Vec::new();
    for &index in &order[..visible] {
        let letter = &letters[index];
        bodies.push(LogicalMailBodyRow {
            display_mail_key: letter.display_mail_key,
            original_letter_ordinal: index,
            created_at: letter.created_at,
            read: letter.read,
        });
        if letter.claimed || summaries.len() == ORIGINAL_MAIL_DISPLAY_SUMMARY_LIMIT {
            continue;
        }
        let mut money = currencies[index];
        let mut first = true;
        for (ordinal, item) in letter.items.iter().enumerate() {
            if item.claimed {
                continue;
            }
            if summaries.len() == ORIGINAL_MAIL_DISPLAY_SUMMARY_LIMIT {
                break;
            }
            summaries.push(LogicalMailSummary {
                display_mail_key: letter.display_mail_key,
                summary: LogicalMailSummaryKind::Item {
                    original_item_ordinal: ordinal,
                    template: item.template as u32,
                    logical_count: item.count as u64,
                },
                displayed_currency: money.take(),
            });
            first = false;
        }
        if first && money.is_some() && summaries.len() < ORIGINAL_MAIL_DISPLAY_SUMMARY_LIMIT {
            summaries.push(LogicalMailSummary {
                display_mail_key: letter.display_mail_key,
                summary: LogicalMailSummaryKind::CurrencyOnly,
                displayed_currency: money,
            });
        }
    }
    Ok(LogicalMailboxDisplay {
        summaries,
        bodies,
        outside_letters: letters.len() - visible,
        waiting_valued_letters: order[visible..]
            .iter()
            .filter(|&&index| needed[index] != 0)
            .count(),
        unread_letters: letters.iter().filter(|letter| !letter.read).count(),
    })
}
