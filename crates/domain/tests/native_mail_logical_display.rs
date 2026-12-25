use dof100_domain::native_mail_logical_display::*;

fn item(template: i64, count: i64, claimed: bool) -> ObservedMailDisplayAttachment {
    ObservedMailDisplayAttachment {
        template,
        count,
        claimed,
    }
}
fn letter(
    key: u64,
    created: i64,
    items: &[ObservedMailDisplayAttachment],
) -> ObservedMailDisplayLetter<'_> {
    ObservedMailDisplayLetter {
        display_mail_key: key,
        created_at: created,
        read: false,
        claimed: false,
        gold_claimed: false,
        gold: 0,
        cera: 0,
        items,
    }
}
fn project(letters: &[ObservedMailDisplayLetter<'_>]) -> LogicalMailboxDisplay {
    project_observed_mail_display(CompleteMailDisplayObservation {
        complete_already_filtered: true,
        letters: Some(letters),
    })
    .unwrap()
}
fn summary(
    key: u64,
    ordinal: usize,
    template: u32,
    count: u64,
    money: Option<MailDisplayCurrency>,
) -> LogicalMailSummary {
    LogicalMailSummary {
        display_mail_key: key,
        summary: LogicalMailSummaryKind::Item {
            original_item_ordinal: ordinal,
            template,
            logical_count: count,
        },
        displayed_currency: money,
    }
}

#[test]
fn every_remaining_attachment_keeps_original_ordinal_and_currency_only_first() {
    let attachments = [
        item(3300, 12, true), // already observed claimed; keep ordinal gap
        item(24, 3, false),   // source logical pet food count only, not raw type
        item(3300, 9, false),
        item(3300, 5, true),
        item(3221, 1, false),
    ];
    let rows = [ObservedMailDisplayLetter {
        gold: 101,
        cera: 20,
        ..letter(7, 100, &attachments)
    }];
    let display = project(&rows);
    assert_eq!(
        display.summaries,
        vec![
            summary(7, 1, 24, 3, Some(MailDisplayCurrency::Gold(101))),
            summary(7, 2, 3300, 9, None),
            summary(7, 4, 3221, 1, None),
        ]
    );
    assert_eq!(display.bodies.len(), 1);
    assert_eq!(display.bodies[0].display_mail_key, 7);
    assert_eq!(display.bodies[0].original_letter_ordinal, 0);
    assert_eq!(display.unread_letters, 1);
    assert_eq!(attachments[1], item(24, 3, false));
    assert!(!rows[0].gold_claimed);
}

#[test]
fn currency_only_and_empty_claimed_bodies_remain_independent() {
    let items = [item(3221, 1, true)];
    let hidden = [item(3300, 2, false)];
    let rows = [
        ObservedMailDisplayLetter {
            gold: 7,
            gold_claimed: true,
            read: true,
            ..letter(1, 90, &items)
        },
        ObservedMailDisplayLetter {
            gold: 5,
            cera: 99,
            ..letter(2, 70, &items)
        },
        ObservedMailDisplayLetter {
            claimed: true,
            gold: 5,
            ..letter(3, 100, &hidden)
        },
        ObservedMailDisplayLetter {
            cera: 30,
            ..letter(4, 95, &[])
        },
        ObservedMailDisplayLetter {
            gold: 70,
            gold_claimed: true,
            ..letter(5, 75, &hidden)
        },
    ];
    let result = project(&rows);
    assert_eq!(
        result.summaries,
        vec![
            LogicalMailSummary {
                display_mail_key: 4,
                summary: LogicalMailSummaryKind::CurrencyOnly,
                displayed_currency: Some(MailDisplayCurrency::CeraInGoldDisplayField(30))
            },
            summary(5, 0, 3300, 2, None),
            LogicalMailSummary {
                display_mail_key: 2,
                summary: LogicalMailSummaryKind::CurrencyOnly,
                displayed_currency: Some(MailDisplayCurrency::Gold(5))
            },
        ]
    );
    // Valued letters first, newest within groups; claimed body is retained.
    assert_eq!(
        result
            .bodies
            .iter()
            .map(|r| r.display_mail_key)
            .collect::<Vec<_>>(),
        vec![4, 5, 2, 3, 1]
    );
    assert_eq!(
        result
            .bodies
            .iter()
            .map(|r| r.original_letter_ordinal)
            .collect::<Vec<_>>(),
        vec![3, 4, 1, 2, 0]
    );
    assert_eq!(result.unread_letters, 4);
}

#[test]
fn body_cap_and_sort_ties_are_stable() {
    let attachments = [item(3300, 1, false)];
    let rows: Vec<_> = (1..=52).map(|key| letter(key, 80, &attachments)).collect();
    let result = project(&rows);
    assert_eq!(result.bodies.len(), 50);
    assert_eq!(result.summaries.len(), 50);
    assert_eq!(
        result
            .bodies
            .iter()
            .map(|r| r.display_mail_key)
            .collect::<Vec<_>>(),
        (1..=50).collect::<Vec<_>>()
    );
    assert_eq!(
        (
            result.outside_letters,
            result.waiting_valued_letters,
            result.unread_letters
        ),
        (2, 2, 52)
    );
}

#[test]
fn source_page_preserves_whole_letter_before_255_summary_boundary() {
    let a = vec![item(3300, 1, false); 250];
    let b = vec![item(3221, 1, false); 6];
    let rows = [
        letter(12, 100, &a),
        letter(13, 99, &b),
        letter(14, 101, &[]),
    ];
    let result = project(&rows);
    assert_eq!(result.summaries.len(), 250);
    assert_eq!(result.bodies.len(), 1);
    assert_eq!(result.bodies[0].display_mail_key, 12);
    assert_eq!(
        (result.outside_letters, result.waiting_valued_letters),
        (2, 1)
    );
}

#[test]
fn oversized_first_source_letter_truncates_only_its_summaries_not_body() {
    let attachments = vec![item(3221, 1, false); 256];
    let rows = [
        ObservedMailDisplayLetter {
            gold: 77,
            ..letter(1, 100, &attachments)
        },
        letter(2, 20, &[]),
    ];
    let result = project(&rows);
    assert_eq!(result.summaries.len(), 255);
    assert_eq!(
        result.summaries[0],
        summary(1, 0, 3221, 1, Some(MailDisplayCurrency::Gold(77)))
    );
    assert_eq!(result.summaries[254], summary(1, 254, 3221, 1, None));
    assert_eq!(result.bodies.len(), 1);
    assert_eq!(result.bodies[0].display_mail_key, 1);
    assert_eq!(result.outside_letters, 1);
    assert_eq!(attachments.len(), 256);
    assert!(!attachments[255].claimed);
}

#[test]
fn exactly_255_rows_can_keep_following_empty_body_but_not_another_value() {
    let attachments = vec![item(3221, 1, false); 255];
    let row = [letter(1, 100, &attachments), letter(2, 200, &[])];
    let result = project(&row);
    assert_eq!(
        (
            result.summaries.len(),
            result.bodies.len(),
            result.outside_letters
        ),
        (255, 2, 0)
    );
    let valued = ObservedMailDisplayLetter {
        cera: 1,
        ..letter(3, 99, &[])
    };
    let rows = [row[0], row[1], valued];
    let result = project(&rows);
    assert_eq!(
        (
            result.summaries.len(),
            result.bodies.len(),
            result.outside_letters,
            result.waiting_valued_letters
        ),
        (255, 1, 2, 1)
    );
}

#[test]
fn unknown_observation_or_invalid_source_fields_fail_closed() {
    use MailDisplayError as E;
    let a = [item(3221, 1, false)];
    let row = letter(1, 100, &a);
    fn check(
        letters: &[ObservedMailDisplayLetter<'_>],
    ) -> Result<LogicalMailboxDisplay, MailDisplayError> {
        project_observed_mail_display(CompleteMailDisplayObservation {
            complete_already_filtered: true,
            letters: Some(letters),
        })
    }
    assert_eq!(
        project_observed_mail_display(CompleteMailDisplayObservation {
            complete_already_filtered: false,
            letters: Some(&[row])
        }),
        Err(E::UnknownObservation)
    );
    assert_eq!(
        project_observed_mail_display(CompleteMailDisplayObservation {
            complete_already_filtered: true,
            letters: None
        }),
        Err(E::UnknownObservation)
    );
    assert_eq!(check(&[row, row]), Err(E::DuplicateOrInvalidMailKey));
    assert_eq!(
        check(&[letter(0, 100, &a)]),
        Err(E::DuplicateOrInvalidMailKey)
    );
    assert_eq!(
        check(&[ObservedMailDisplayLetter { gold: -1, ..row }]),
        Err(E::UnsupportedCurrency)
    );
    assert_eq!(
        check(&[ObservedMailDisplayLetter {
            cera: i64::from(u32::MAX) + 1,
            ..row
        }]),
        Err(E::UnsupportedCurrency)
    );
    for malformed in [
        item(0, 1, false),
        item(3221, 0, false),
        item(3221, -1, false),
        item(i64::from(u32::MAX) + 1, 1, false),
    ] {
        assert_eq!(
            check(&[letter(1, 100, &[malformed])]),
            Err(E::UnsupportedAttachment)
        );
    }
    let empty = project(&[]);
    assert_eq!(empty.summaries, vec![]);
    assert_eq!(empty.bodies, vec![]);
}
