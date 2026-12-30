//! Solo Wisdom uses the original C40/C41 coin writer. The coin save precedes
//! ACK41; PublishPlayerLife catches its own N32 write error. Later N14 errors
//! still escape, with the paid coin and revived runtime already adopted.
use super::{DUNGEON, session::State};
use crate::{
    store::{NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
};

pub struct Publication {
    pub state: State,
    pub saved: bool,
    pub packet: EntryPacket,
}
pub struct Outcome {
    pub state: State,
    pub saved: bool,
    pub caught_save: bool,
    pub transport_failed: bool,
    pub error: Option<StoreError>,
}
fn reject() -> EntryPacket {
    EntryPacket {
        class: 1,
        opcode: 41,
        body: vec![0, 0, 0],
        compressed: false,
    }
}
pub fn execute(
    store: &NativeMysqlStore,
    state: State,
    opcode: u16,
    body: &[u8],
    current_owner: bool,
    now: i64,
    mut publish: impl FnMut(Publication) -> Result<(), StoreError>,
) -> Outcome {
    let mut out = Outcome {
        state,
        saved: false,
        caught_save: false,
        transport_failed: false,
        error: None,
    };
    let result = (|| {
        if out.state.runtime.dungeon_id != DUNGEON || out.state.runtime.wisdom.is_none() {
            return Err(StoreError::InvalidRecord);
        }
        let plan = match opcode {
            40 => crate::tutorial_life::plan40(
                &out.state.selected,
                &out.state.runtime,
                current_owner,
                body,
            )?,
            41 => crate::tutorial_life::plan41(
                &out.state.selected,
                &out.state.runtime,
                current_owner,
                body,
                now,
            )?,
            _ => return Err(StoreError::InvalidRecord),
        };
        let attempted = opcode == 41
            && plan
                .packets
                .first()
                .is_some_and(|p| p.class == 1 && p.opcode == 41 && p.body.first() == Some(&1));
        let mut packets = plan.packets;
        let mut accepted = !attempted;
        if attempted {
            // A successful SpendRevivalCoin attempts CommitCharacterState even
            // when the tolerant WithInventory reader returned the old bytes.
            // Keep Source's exact logical string CAS, never a JSON-value fence.
            let fresh = match store.account_snapshot(&out.state.selected.account_id) {
                Ok(snapshot) => snapshot,
                Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
                    out.caught_save = true;
                    let result = publish(Publication {
                        state: out.state.clone(),
                        saved: false,
                        packet: reject(),
                    });
                    out.transport_failed = result.is_err();
                    return result;
                }
                Err(error) => return Err(error),
            };
            let current = crate::selection_session::fixed_view_revision(
                &fresh,
                &out.state.selected.account_id,
            )? == crate::selection_session::fixed_view_revision(
                &out.state.snapshot,
                &out.state.selected.account_id,
            )? && crate::ordinary3_card_session::selected_matches_current(
                &fresh,
                &out.state.selected,
            )?;
            if current {
                let physical = crate::selection_switch::source_selected_physical(
                    &out.state.snapshot,
                    &out.state.selected,
                )?;
                let mut next = crate::ordinary3_pickup::commit_candidate(
                    &fresh,
                    &physical,
                    plan.character.state()?,
                    now,
                )?;
                next.state_json = crate::source_state_json::state(&next.state()?)?;
                match store.save_native_world_stage(&fresh, &next, &fresh.globals, true) {
                    Ok(saved) => {
                        out.state.selected = crate::selection_switch::source_selected_runtime(
                            &saved.snapshot,
                            &saved.character,
                        )?;
                        out.state.snapshot = saved.snapshot;
                        out.saved = true;
                        accepted = true;
                    }
                    Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
                        out.caught_save = true
                    }
                    Err(error) => return Err(error),
                }
            }
            if !accepted {
                packets = vec![reject()];
            }
        }
        if accepted {
            out.state.runtime = plan.runtime;
        }
        for packet in packets {
            let caught_life = packet.class == 0 && packet.opcode == 32;
            if let Err(error) = publish(Publication {
                state: out.state.clone(),
                saved: out.saved,
                packet,
            }) {
                out.transport_failed = true;
                if !caught_life {
                    return Err(error);
                }
            }
        }
        Ok(())
    })();
    out.error = result.err();
    out
}
