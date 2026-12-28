//! Native guild creation only: the same current role and exact confirmed intent
//! must authorize the single durable creation and fee transaction.
use super::{Services, Session, current_town_owner, db, send};
use crate::{
    guild::{
        self,
        create::{self, Action, ChatCommand},
    },
    online_delivery::SharedWriter,
    town_entry::EntryPacket,
};
use dof100_wire::MessageKey;
use std::{collections::BTreeSet, io};

fn publish(writer: &mut SharedWriter, packets: Vec<EntryPacket>) -> io::Result<()> {
    for packet in packets {
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )?;
    }
    Ok(())
}
fn feedback(writer: &mut SharedWriter, message: &str, short: bool) -> io::Result<()> {
    publish(writer, create::feedback(message, short).map_err(db)?)
}
fn fail(writer: &mut SharedWriter, opcode: u16) -> io::Result<()> {
    send(writer, 1, opcode, &[0, 106, 0])
}
fn confirm(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    name: &str,
    now: u64,
) -> io::Result<()> {
    let owner = session.selected.as_ref().expect("current guild owner");
    let (snapshot, roster) = services
        .store
        .account_snapshot_with_all_characters(&owner.account_id)
        .map_err(db)?;
    let online = services
        .online
        .lock()
        .map_err(|_| io::Error::other("online session lock"))?
        .keys()
        .copied()
        .collect::<BTreeSet<_>>();
    let runtime = guild::GuildRuntime {
        online,
        circles: session.guild_circles.clone(),
    };
    match create::create(
        &services.store,
        &snapshot,
        owner,
        &roster,
        name,
        (now / 1000) as i64,
        &runtime,
    )
    .map_err(db)?
    {
        Ok(created) => {
            session.selected = Some(created.saved.character);
            session.owner_snapshot = Some(created.saved.snapshot.clone());
            session.adopt_roster_snapshot(&created.saved.snapshot);
            session.scene_guild = created.guild_id;
            session.scene_circle = 0;
            session.guild_circles = created.circles;
            if opcode != 17 {
                send(writer, 1, opcode, &[1])?;
            }
            publish(writer, created.packets)
        }
        Err(message) => {
            if opcode != 17 {
                fail(writer, opcode)?;
            }
            feedback(writer, message, true)
        }
    }
}
pub(super) fn native(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    if !current_town_owner(session, services)? {
        session.guild_creation.clear();
        return fail(writer, opcode);
    }
    let Some(binding) = session.endpoint.binding().map_err(db)? else {
        session.guild_creation.clear();
        return fail(writer, opcode);
    };
    let tick = services.clock.monotonic_millis()?;
    match opcode {
        158 | 735 => {
            session.guild_creation.clear();
            if body.is_empty() {
                send(writer, 1, opcode, &[1])
            } else {
                fail(writer, opcode)
            }
        }
        156 => {
            session.guild_creation.clear();
            let parsed = create::native_name(opcode, body).map_err(db)?;
            let result = if let Some(name) = parsed.as_ref() {
                let row = session.selected.as_ref().expect("current guild owner");
                let snapshot = services
                    .store
                    .account_snapshot(&row.account_id)
                    .map_err(db)?;
                create::check(&snapshot, row, name, (now / 1000) as i64).map_err(db)?
            } else {
                Err(create::BAD_FORM)
            };
            match result {
                Ok(()) => {
                    session.guild_creation.prepare(
                        binding,
                        parsed.expect("checked name"),
                        Action::Native,
                        tick,
                    );
                    send(writer, 1, opcode, &[1])?;
                    send(writer, 0, 673, &[1])
                }
                Err(message) => {
                    fail(writer, opcode)?;
                    send(writer, 0, 673, &[0])?;
                    feedback(writer, message, true)
                }
            }
        }
        733 => {
            let name = create::native_name(opcode, body).map_err(db)?;
            if name.is_some_and(|name| {
                session
                    .guild_creation
                    .matches(&binding, Action::Native, tick, &name)
            }) {
                send(writer, 1, opcode, &[1])
            } else {
                session.guild_creation.clear();
                fail(writer, opcode)
            }
        }
        68 => {
            let Some(name) = session.guild_creation.take(&binding, Action::Native, tick) else {
                return fail(writer, opcode);
            };
            if body != 1i32.to_le_bytes() {
                return fail(writer, opcode);
            }
            confirm(writer, session, services, opcode, &name, now)
        }
        _ => Ok(()),
    }
}
pub(super) fn chat(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    command: ChatCommand,
    now: u64,
) -> io::Result<()> {
    if !current_town_owner(session, services)? {
        return Ok(());
    }
    let Some(binding) = session.endpoint.binding().map_err(db)? else {
        return Ok(());
    };
    let tick = services.clock.monotonic_millis()?;
    match command {
        ChatCommand::Check(name) => {
            session.guild_creation.clear();
            let row = session.selected.as_ref().expect("current guild owner");
            let snapshot = services
                .store
                .account_snapshot(&row.account_id)
                .map_err(db)?;
            match create::check(&snapshot, row, &name, (now / 1000) as i64).map_err(db)? {
                Ok(()) => {
                    session
                        .guild_creation
                        .prepare(binding, name.clone(), Action::Chat, tick);
                    feedback(
                        writer,
                        &format!(
                            "创建“{name}”需 30 万金币。60 秒内输入“确认建会 {name}”或“取消建会”。"
                        ),
                        false,
                    )
                }
                Err(message) => feedback(writer, message, false),
            }
        }
        ChatCommand::Cancel => {
            session.guild_creation.clear();
            feedback(writer, "已取消。", false)
        }
        ChatCommand::Confirm(name) => {
            if session
                .guild_creation
                .take(&binding, Action::Chat, tick)
                .as_deref()
                != Some(name.as_str())
            {
                return feedback(writer, "请重新输入“创建公会 会名”，核对名称和费用。", false);
            }
            confirm(writer, session, services, 17, &name, now)
        }
    }
}
