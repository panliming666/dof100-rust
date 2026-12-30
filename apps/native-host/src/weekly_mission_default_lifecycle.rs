//! A139 connection-local default display lifecycle. No activity visibility,
//! admission, task8 login fact, persistence, or packet publication occurs here.
//! Event marker derives solely from a completed actual C4 and real ready
//! current-owner C1715 observed by the eventual native caller.
//! Source fd72 GameServer.WeeklyWindow.cs::RefreshWeeklyPeriodAsync keys
//! the source display by current character, service week, and operator revision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WeeklyDefaultProfile {
    /// Exact supported isolated closed profile, as verified by caller.
    Closed,
    /// Exact supported isolated enabled profile and its actual revision.
    Active { revision: i64 },
    /// Missing, mixed, or otherwise unsupported operator state.
    Unsupported,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Selection {
    #[default]
    None,
    ClosedCandidate(u16),
    ClosedReady(u16),
    Unverified(u16),
    ActiveVerified(u16),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct WeeklyDefaultLifecycle {
    selection: Selection,
    shown: Option<(u16, i32, i64)>,
}
impl WeeklyDefaultLifecycle {
    /// Call only after a genuinely successful C4, passing both the observed
    /// pre-dispatch profile and proof its validated schedule is unchanged
    /// at completion. Initial active C4 can create the original task8 fact;
    /// never manufacture default read-only state for that selection.
    pub(crate) fn selected(
        &mut self,
        role: u16,
        profile_at_dispatch: WeeklyDefaultProfile,
        schedule_unchanged: bool,
    ) {
        self.clear();
        self.selection = if role == 0 {
            Selection::None
        } else if profile_at_dispatch == WeeklyDefaultProfile::Closed && schedule_unchanged {
            Selection::ClosedCandidate(role)
        } else {
            Selection::Unverified(role)
        };
    }
    /// Only an actual source-authorized owned C4 with verified persisted
    /// book (successful commit, real no-op or confirmed unchanged rollback).
    /// The marker records the actual source C4 publication, never task8.
    pub(crate) fn selected_active_verified(
        &mut self,
        role: u16,
        week: i32,
        profile: WeeklyDefaultProfile,
    ) {
        self.clear();
        if let WeeklyDefaultProfile::Active { revision } = profile {
            if role > 0 && week > 0 && revision >= 0 {
                self.selection = Selection::ActiveVerified(role);
                self.shown = Some((role, week, revision));
            }
        }
    }
    /// A confirmed real C4 book that could not yet publish due to an
    /// operator revision change. No displayed packet is fabricated.
    pub(crate) fn selected_active_verified_unpublished(&mut self, role: u16) {
        self.clear();
        if role > 0 {
            self.selection = Selection::ActiveVerified(role);
        }
    }
    /// Call after real current owner, ready and Town checks. A first active
    /// readiness without prior closed-ready proof is outside this slice.
    /// Even if the operator closes before ready, initial active C4 remains
    /// unverified until a new genuinely completed closed selection.
    pub(crate) fn ready(&mut self, role: u16, profile: WeeklyDefaultProfile) {
        match (self.selection, profile) {
            (Selection::ClosedCandidate(id), WeeklyDefaultProfile::Closed) if id == role => {
                self.selection = Selection::ClosedReady(role);
                self.shown = None;
            }
            (
                Selection::ClosedReady(id) | Selection::ActiveVerified(id),
                WeeklyDefaultProfile::Closed,
            ) if id == role => {
                self.shown = None;
            }
            (
                Selection::ClosedReady(id) | Selection::ActiveVerified(id),
                WeeklyDefaultProfile::Active { revision },
            ) if id == role && revision >= 0 => {}
            (Selection::None, _) => {
                self.shown = None;
            }
            (Selection::Unverified(id), _) if id == role => {
                self.shown = None;
            }
            _ => {
                self.selection = Selection::Unverified(role);
                self.shown = None;
            }
        }
    }
    /// A closed or unsupported refresh invalidates the last published
    /// view, never establishes a missing C4/ready fact. Use actual validated
    /// operator state, not a client-supplied flag.
    pub(crate) fn observe_config(&mut self, profile: WeeklyDefaultProfile) {
        if !matches!(profile,WeeklyDefaultProfile::Active{revision} if revision>=0) {
            self.shown = None;
        }
        // A mixed/unsupported interval cannot prove a safe default view on
        // either side. Preserve fail-closed status until actual reselection.
        if profile == WeeklyDefaultProfile::Unsupported {
            match self.selection {
                Selection::ClosedCandidate(role)
                | Selection::ClosedReady(role)
                | Selection::ActiveVerified(role) => {
                    self.selection = Selection::Unverified(role);
                }
                _ => {}
            }
        }
    }
    pub(crate) fn pending(&self, role: u16, week: i32, profile: WeeklyDefaultProfile) -> bool {
        let WeeklyDefaultProfile::Active { revision } = profile else {
            return false;
        };
        role > 0
            && week > 0
            && revision >= 0
            && matches!(self.selection,Selection::ClosedReady(id)|Selection::ActiveVerified(id) if id==role)
            && self.shown != Some((role, week, revision))
    }
    /// Call only after the actual current owner/body has been published.
    /// This marker neither allows the source C4 login nor changes any book.
    pub(crate) fn published(
        &mut self,
        role: u16,
        week: i32,
        profile: WeeklyDefaultProfile,
    ) -> bool {
        if !self.pending(role, week, profile) {
            return false;
        }
        let WeeklyDefaultProfile::Active { revision } = profile else {
            return false;
        };
        self.shown = Some((role, week, revision));
        true
    }
    /// Clear on genuinely successful new selection, actual C7/C3 or retired endpoint. Failed C4 must not call this.
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn active(revision: i64) -> WeeklyDefaultProfile {
        WeeklyDefaultProfile::Active { revision }
    }

    #[test]
    fn only_actual_closed_ready_then_current_week_revision_can_publish() {
        let mut life = WeeklyDefaultLifecycle::default();
        life.ready(7, WeeklyDefaultProfile::Closed);
        assert!(!life.pending(7, 123, active(1)));
        life.selected(7, WeeklyDefaultProfile::Closed, true);
        assert!(!life.pending(7, 123, active(1)));
        life.ready(7, WeeklyDefaultProfile::Closed);
        life.observe_config(active(2));
        life.ready(7, active(2));
        assert!(life.pending(7, 123, active(2)));
        assert!(life.published(7, 123, active(2)));
        assert!(!life.pending(7, 123, active(2)));
        assert!(life.pending(7, 124, active(2)));
        assert!(life.pending(7, 123, active(3))); // same enabled profile revision
        assert!(!life.pending(8, 123, active(2)));
        life.observe_config(WeeklyDefaultProfile::Closed);
        assert!(life.pending(7, 123, active(4)));
        life.clear();
        assert!(!life.pending(7, 123, active(4)));
    }

    #[test]
    fn initial_active_or_unstable_c4_and_close_before_ready_never_prove_default() {
        for (profile, stable) in [
            (active(1), true),
            (WeeklyDefaultProfile::Closed, false),
            (WeeklyDefaultProfile::Unsupported, true),
        ] {
            let mut life = WeeklyDefaultLifecycle::default();
            life.selected(7, profile, stable);
            life.observe_config(WeeklyDefaultProfile::Closed);
            life.ready(7, WeeklyDefaultProfile::Closed);
            life.observe_config(active(2));
            life.ready(7, active(2));
            assert!(!life.pending(7, 123, active(2)));
            assert!(!life.published(7, 123, active(2)));
            life.selected(7, WeeklyDefaultProfile::Closed, true);
            life.ready(7, WeeklyDefaultProfile::Closed);
            assert!(life.pending(7, 123, active(3)));
        }
    }

    #[test]
    fn active_actual_c4_then_close_before_ready_retains_verified_book() {
        let mut life = WeeklyDefaultLifecycle::default();
        life.selected_active_verified(7, 123, active(1));
        assert!(!life.pending(7, 123, active(1)));
        life.observe_config(WeeklyDefaultProfile::Closed);
        life.ready(7, WeeklyDefaultProfile::Closed);
        life.ready(7, active(2));
        assert!(life.pending(7, 123, active(2)));
        assert!(life.published(7, 123, active(2)));
        assert!(!life.pending(7, 123, active(2)));
        assert!(!life.pending(8, 123, active(3)));
        life.clear();
        assert!(!life.pending(7, 123, active(3)));
    }
    #[test]
    fn first_active_ready_or_mixed_profile_can_only_reset_by_new_closed_c4() {
        let mut life = WeeklyDefaultLifecycle::default();
        life.selected(7, WeeklyDefaultProfile::Closed, true);
        life.ready(7, active(1));
        assert!(!life.pending(7, 123, active(1)));
        life.ready(7, WeeklyDefaultProfile::Closed);
        assert!(!life.pending(7, 123, active(2)));
        life.selected(7, WeeklyDefaultProfile::Closed, true);
        life.ready(7, WeeklyDefaultProfile::Closed);
        assert!(life.pending(7, 123, active(2)));
        life.observe_config(WeeklyDefaultProfile::Unsupported);
        assert!(!life.pending(7, 123, active(3)));
    }
}
