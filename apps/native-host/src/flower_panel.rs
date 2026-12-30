//! Detached read-only Flower attendance task-panel projection.
//! Source: fd72, Activities03/GameServer.FlowerAttendance.cs and
//! DanjinAndFlower.Pvf.cs. Do not use this projection to grant anything,
//! enable activity 2370, or record a clear/claim. The live activity host
//! and durable owner reader must be independently implemented first.

const DAILY_SLOTS: i32 = 32;
const BOUQUET_THRESHOLDS: [i32; 4] = [8, 16, 24, 32];

/// Fields from the already authenticated owner's durable Festival document.
/// All numbers keep the original signed i32 representation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoredFlowerProgress {
    pub flower_day: i32,
    pub flower_count: i32,
    pub tasks_day: i32,
    pub proper: i32,
    pub paid: i32,
    pub last_start: i32,
}

impl Default for StoredFlowerProgress {
    fn default() -> Self {
        // Festival / FlowerTasks03 record defaults in the pinned source.
        Self {
            flower_day: -1,
            flower_count: 0,
            tasks_day: -1,
            proper: 0,
            paid: -1,
            last_start: 0,
        }
    }
}

/// Error in an already normalized Festival document. No repair is attempted;
/// the existing Festival admission validator remains authoritative.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidFlowerDocument;

impl StoredFlowerProgress {
    /// Read just the source-backed fields from the authenticated owner's
    /// already-normalized account. Missing/malformed typed fields are not
    /// accepted as new progress. Default merging remains with
    /// NativeFestivalCatalog::normalize_account.
    pub fn read_normalized(account: &serde_json::Value) -> Result<Self, InvalidFlowerDocument> {
        let read = |object: &serde_json::Value, field: &str| {
            object
                .get(field)
                .and_then(serde_json::Value::as_i64)
                .and_then(|n| i32::try_from(n).ok())
                .ok_or(InvalidFlowerDocument)
        };
        let tasks = account.get("Flower03").ok_or(InvalidFlowerDocument)?;
        Ok(Self {
            flower_day: read(account, "FlowerDay")?,
            flower_count: read(account, "FlowerCount")?,
            tasks_day: read(tasks, "Day")?,
            proper: read(tasks, "Proper")?,
            paid: read(tasks, "Paid")?,
            last_start: read(tasks, "LastStart")?,
        })
    }
}

/// These must be trusted, already established host observations, never
/// client input. This is not an authorization or activity-opening API.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlowerPanelContext {
    pub current_player: bool,
    pub selected_owner: u64,
    pub session_owner: u64,
    pub owner_document: u64,
    pub visible_together: bool,
    pub mysql_path: bool,
    /// Source FestivalDay, a service-day ordinal, supplied by the host.
    pub day: i32,
}

/// Source's N1198 short-panel semantic fields. Boolean values describe only
/// the display and are neither claim receipts nor authorization witnesses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlowerPanel {
    pub count: i32,
    pub available_bouquets: [bool; 4],
    pub proper: i32,
    pub daily_ready: bool,
    pub start_count: i32,
}

impl FlowerPanel {
    /// Construct the source's detached 37-byte short-panel layout.
    /// No send, state update, or use as a response is performed here.
    pub fn display_body(self) -> [u8; 37] {
        let mut data = [0; 37];
        data[0..4].copy_from_slice(&2370_i32.to_le_bytes());
        let slots = [
            self.count,
            i32::from(self.available_bouquets[0]),
            i32::from(self.available_bouquets[1]),
            i32::from(self.available_bouquets[2]),
            self.proper,
            i32::from(self.available_bouquets[3]),
            i32::from(self.daily_ready),
            self.start_count,
        ];
        for (index, number) in slots.into_iter().enumerate() {
            let offset = 5 + 4 * index;
            data[offset..offset + 4].copy_from_slice(&number.to_le_bytes());
        }
        data
    }
}

/// Return no view for an unsupported store, inactive event, wrong owner,
/// missing selected owner, or either future-dated stored attendance value.
/// The source evaluates FlowerTasks03.At in memory; it does not persist the
/// temporary day normalization or legacy Paid migration in this read path.
pub fn observe(ctx: FlowerPanelContext, saved: &StoredFlowerProgress) -> Option<FlowerPanel> {
    if !ctx.current_player
        || ctx.session_owner == 0
        || ctx.selected_owner != ctx.session_owner
        || ctx.owner_document != ctx.session_owner
        || !ctx.mysql_path
        || !ctx.visible_together
        || saved.tasks_day > ctx.day
        || saved.flower_day > ctx.day
    {
        return None;
    }

    let count = saved.flower_count;
    // Legacy negative masks mean the milestones already reached by past
    // automatic attendance were paid. Compute only a temporary read mask.
    let paid = if saved.paid < 0 {
        BOUQUET_THRESHOLDS
            .iter()
            .enumerate()
            .fold(0_i32, |mask, (i, threshold)| {
                if count >= *threshold {
                    mask | (1 << i)
                } else {
                    mask
                }
            })
    } else {
        saved.paid
    };

    let rollover = ctx.day > saved.tasks_day;
    let proper = if rollover { 0 } else { saved.proper };
    let last_start = if rollover { count } else { saved.last_start };
    let available_bouquets =
        std::array::from_fn(|i| paid & (1 << i) == 0 && count >= BOUQUET_THRESHOLDS[i]);
    Some(FlowerPanel {
        count,
        available_bouquets,
        proper,
        daily_ready: proper >= 2 && saved.flower_day < ctx.day && count < DAILY_SLOTS,
        start_count: if saved.flower_day == ctx.day {
            last_start
        } else {
            count
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: i32 = 739_979;

    fn ctx() -> FlowerPanelContext {
        FlowerPanelContext {
            current_player: true,
            selected_owner: 1,
            session_owner: 1,
            owner_document: 1,
            visible_together: true,
            mysql_path: true,
            day: TODAY,
        }
    }

    fn stored(count: i32, proper: i32, paid: i32) -> StoredFlowerProgress {
        StoredFlowerProgress {
            flower_day: TODAY - 1,
            flower_count: count,
            tasks_day: TODAY,
            proper,
            paid,
            last_start: count,
        }
    }

    fn slots(panel: FlowerPanel) -> [i32; 8] {
        let body = panel.display_body();
        assert_eq!(body.len(), 37);
        assert_eq!(&body[..5], &[66, 9, 0, 0, 0]);
        std::array::from_fn(|i| i32::from_le_bytes(body[5 + 4 * i..9 + 4 * i].try_into().unwrap()))
    }

    #[test]
    fn reads_only_typed_fields_from_the_normalized_owner_document() {
        let account = serde_json::json!({
            "FlowerDay": TODAY,
            "FlowerCount": 9,
            "Flower03": {
                "Day": TODAY, "Proper": 2, "Character": 19, "Entry": 3,
                "Paid": 0, "LastStart": 7, "DailyRecipient": 19,
                "BouquetRecipients": [1,0,0,0], "Unknown": 27
            },
            "Unrelated": "keep"
        });
        let previous = account.clone();
        let snapshot = StoredFlowerProgress::read_normalized(&account).unwrap();
        assert_eq!(
            slots(observe(ctx(), &snapshot).unwrap()),
            [9, 1, 0, 0, 2, 0, 0, 7]
        );
        assert_eq!(account, previous);
        for malformed in [
            serde_json::Value::Null,
            serde_json::json!({}),
            serde_json::json!({"FlowerDay": TODAY, "FlowerCount": "9", "Flower03": account["Flower03"]}),
            serde_json::json!({"FlowerDay": TODAY, "FlowerCount": 2147483648_i64, "Flower03": account["Flower03"]}),
            serde_json::json!({"FlowerDay": TODAY, "FlowerCount": 9, "Flower03": null}),
        ] {
            assert_eq!(
                StoredFlowerProgress::read_normalized(&malformed),
                Err(InvalidFlowerDocument)
            );
        }
    }

    #[test]
    fn absent_state_keeps_default_read_only() {
        let old = StoredFlowerProgress::default();
        assert_eq!(slots(observe(ctx(), &old).unwrap()), [0; 8]);
        assert_eq!(old, StoredFlowerProgress::default());
    }

    #[test]
    fn own_visible_supported_state_only() {
        let saved = stored(8, 2, 0);
        for blocked in [
            FlowerPanelContext {
                current_player: false,
                ..ctx()
            },
            FlowerPanelContext {
                selected_owner: 0,
                ..ctx()
            },
            FlowerPanelContext {
                selected_owner: 2,
                ..ctx()
            },
            FlowerPanelContext {
                owner_document: 2,
                ..ctx()
            },
            FlowerPanelContext {
                session_owner: 0,
                selected_owner: 0,
                owner_document: 0,
                ..ctx()
            },
            FlowerPanelContext {
                visible_together: false,
                ..ctx()
            },
            FlowerPanelContext {
                mysql_path: false,
                ..ctx()
            },
        ] {
            assert_eq!(observe(blocked, &saved), None);
        }
        assert_eq!(
            slots(observe(ctx(), &saved).unwrap()),
            [8, 1, 0, 0, 2, 0, 1, 8]
        );
    }

    #[test]
    fn future_dates_are_not_published() {
        for future in [
            StoredFlowerProgress {
                tasks_day: TODAY + 1,
                ..stored(8, 2, 0)
            },
            StoredFlowerProgress {
                flower_day: TODAY + 1,
                ..stored(8, 2, 0)
            },
        ] {
            assert_eq!(observe(ctx(), &future), None);
        }
    }

    #[test]
    fn daily_and_cumulative_slots_follow_original_order() {
        let cases = [
            (0, 0, [0, 0, 0, 0, 2, 0, 1, 0]),
            (7, 0, [7, 0, 0, 0, 2, 0, 1, 7]),
            (8, 0, [8, 1, 0, 0, 2, 0, 1, 8]),
            (15, 1, [15, 0, 0, 0, 2, 0, 1, 15]),
            (16, 1, [16, 0, 1, 0, 2, 0, 1, 16]),
            (24, 2, [24, 1, 0, 1, 2, 0, 1, 24]),
            (31, 7, [31, 0, 0, 0, 2, 0, 1, 31]),
            (32, 7, [32, 0, 0, 0, 2, 1, 0, 32]),
            (33, 0, [33, 1, 1, 1, 2, 1, 0, 33]),
            (32, 15, [32, 0, 0, 0, 2, 0, 0, 32]),
        ];
        for (count, mask, expected) in cases {
            assert_eq!(
                slots(observe(ctx(), &stored(count, 2, mask)).unwrap()),
                expected
            );
        }
        assert_eq!(
            slots(observe(ctx(), &stored(24, 1, 0)).unwrap()),
            [24, 1, 1, 1, 1, 0, 0, 24]
        );
        assert_eq!(
            slots(observe(ctx(), &stored(24, 3, 0)).unwrap()),
            [24, 1, 1, 1, 3, 0, 1, 24]
        );
    }

    #[test]
    fn old_automatic_milestone_mask_is_temporary_only() {
        for count in [7, 8, 16, 24, 32] {
            for paid in [-1, i32::MIN] {
                let old = stored(count, 2, paid);
                assert_eq!(observe(ctx(), &old).unwrap().available_bouquets, [false; 4]);
                assert_eq!(old.paid, paid);
                assert_eq!(observe(ctx(), &old), observe(ctx(), &old));
            }
        }
    }

    #[test]
    fn rollover_discards_old_proper_and_keeps_paid() {
        let old = StoredFlowerProgress {
            tasks_day: TODAY - 1,
            ..stored(24, 2, 1)
        };
        let view = observe(ctx(), &old).unwrap();
        assert_eq!(slots(view), [24, 0, 1, 1, 0, 0, 0, 24]);
        assert_eq!(old.proper, 2);
        assert_eq!(old.tasks_day, TODAY - 1);
    }

    #[test]
    fn same_day_sign_in_displays_saved_start_and_never_marks_daily_ready() {
        let signed = StoredFlowerProgress {
            flower_day: TODAY,
            last_start: 7,
            ..stored(9, 2, 0)
        };
        assert_eq!(
            slots(observe(ctx(), &signed).unwrap()),
            [9, 1, 0, 0, 2, 0, 0, 7]
        );
        let mixed_day = StoredFlowerProgress {
            tasks_day: TODAY - 1,
            ..signed
        };
        assert_eq!(
            slots(observe(ctx(), &mixed_day).unwrap()),
            [9, 1, 0, 0, 0, 0, 0, 9]
        );
    }

    #[test]
    fn exact_signed_view_does_not_invent_clamps_or_new_qualification() {
        // PublishFlower03Async uses direct signed fields, including no
        // independent level gate and no explicit negative-count clamp.
        // These tests are metadata-only, not evidence of legitimate stored
        // gameplay progression or any claim eligibility.
        let old = stored(-1, -3, 0);
        assert_eq!(
            slots(observe(ctx(), &old).unwrap()),
            [-1, 0, 0, 0, -3, 0, 0, -1]
        );
        let old = stored(i32::MAX, i32::MAX, i32::MAX);
        assert_eq!(
            slots(observe(ctx(), &old).unwrap()),
            [i32::MAX, 0, 0, 0, i32::MAX, 0, 0, i32::MAX]
        );
    }
}
