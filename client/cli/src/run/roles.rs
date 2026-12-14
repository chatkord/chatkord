//! A server's roles as a member holding `MANAGE_ROLES` changes them, and what a role or a member may do in one channel.
//! A role is named by its name at the terminal and by its id on the wire; a member by their id at both.

use super::admin::{role_called, role_names};
use super::{Servers, Terminal, sign_in};
use crate::command::Whom;
use link::Link;
use proto::chatkord_v1 as wire;
use proto::chatkord_v1::{channel_overwrite, overwrite_edit};
use proto::rules::{Colour, Grant, Overwrite, Place};
use terms::Address;

pub(super) async fn create(
    address: Address,
    identity: String,
    name: String,
    colour: Option<Colour>,
    terminal: &mut dyn Terminal,
    servers: &Servers<'_>,
) -> Result<(), String> {
    let (link, _events, _, _, _) = sign_in(&address, &identity, terminal, servers).await?;
    let create = wire::CreateRole { name, colour: colour.map(|colour| colour.to_string()) };
    link.ask(create).await.map_err(|e| crate::said(&e))?;
    terminal.say("Role created, just above the default role, holding no word.");
    Ok(())
}

pub(super) async fn rename(
    address: Address,
    identity: String,
    role: String,
    name: String,
    terminal: &mut dyn Terminal,
    servers: &Servers<'_>,
) -> Result<(), String> {
    let (link, _events, _, _, _) = sign_in(&address, &identity, terminal, servers).await?;
    let role = role_called(&link, &role).await?;
    edit(&link, wire::RoleEdit { role_id: role, name: Some(name), ..Default::default() }).await?;
    terminal.say("Role renamed.");
    Ok(())
}

pub(super) async fn colour(
    address: Address,
    identity: String,
    role: String,
    colour: Option<Colour>,
    terminal: &mut dyn Terminal,
    servers: &Servers<'_>,
) -> Result<(), String> {
    let (link, _events, _, _, _) = sign_in(&address, &identity, terminal, servers).await?;
    let role = role_called(&link, &role).await?;
    let change = wire::ColourChange { colour: colour.map(|colour| colour.to_string()) };
    edit(&link, wire::RoleEdit { role_id: role, colour: Some(change), ..Default::default() }).await?;
    terminal.say(if colour.is_some() { "The role's colour is set." } else { "The role has no colour now." });
    Ok(())
}

pub(super) async fn move_to(
    address: Address,
    identity: String,
    role: String,
    before: Option<String>,
    terminal: &mut dyn Terminal,
    servers: &Servers<'_>,
) -> Result<(), String> {
    let (link, _events, ack, _, _) = sign_in(&address, &identity, terminal, servers).await?;
    let role = role_called(&link, &role).await?;
    let before = match before {
        Some(name) => Some(role_called(&link, &name).await?),
        None => None,
    };
    let place = Place::of_wire(ack.place);
    let roles = link.ask(wire::ListRoles {}).await.map_err(|e| crate::said(&e))?.entries;
    let mut order: Vec<String> = roles
        .into_iter()
        .filter(|entry| !entry.is_default && !entry.is_owner && place.outranks(Place::at(entry.position)))
        .map(|entry| entry.role_id)
        .collect();
    let Some(from) = order.iter().position(|id| *id == role) else {
        return Err("You can move only a role below your own.".to_string());
    };
    order.remove(from);
    let to = before.and_then(|before| order.iter().position(|id| *id == before)).unwrap_or(order.len());
    order.insert(to, role);
    let edit = wire::EditRoles { edits: Vec::new(), order: Some(wire::RoleOrder { role_ids: order }) };
    link.ask(edit).await.map_err(|e| crate::said(&e))?;
    terminal.say("Role moved.");
    Ok(())
}

pub(super) async fn delete(
    address: Address,
    identity: String,
    role: String,
    terminal: &mut dyn Terminal,
    servers: &Servers<'_>,
) -> Result<(), String> {
    let (link, _events, _, _, _) = sign_in(&address, &identity, terminal, servers).await?;
    let role = role_called(&link, &role).await?;
    link.ask(wire::DeleteRole { role_id: role }).await.map_err(|e| crate::said(&e))?;
    terminal.say("Role deleted; its holders no longer hold it.");
    Ok(())
}

pub(super) async fn word(
    address: Address,
    identity: String,
    role: String,
    word: Grant,
    held: bool,
    terminal: &mut dyn Terminal,
    servers: &Servers<'_>,
) -> Result<(), String> {
    let (link, _events, _, _, _) = sign_in(&address, &identity, terminal, servers).await?;
    let role = role_called(&link, &role).await?;
    let roles = link.ask(wire::ListRoles {}).await.map_err(|e| crate::said(&e))?.entries;
    let Some(entry) = roles.into_iter().find(|entry| entry.role_id == role) else {
        return Err("No role is called that.".to_string());
    };
    let mut words: Vec<String> = entry.grants.into_iter().filter(|held| held.as_str() != word.word()).collect();
    if held {
        words.push(word.word().to_string());
    }
    let grants = Some(wire::GrantSet { words });
    edit(&link, wire::RoleEdit { role_id: role, grants, ..Default::default() }).await?;
    terminal.say(if held { "Word given." } else { "Word taken." });
    Ok(())
}

pub(super) async fn overwrites(
    address: Address,
    identity: String,
    channel_id: String,
    terminal: &mut dyn Terminal,
    servers: &Servers<'_>,
) -> Result<(), String> {
    let (link, _events, _, _, _) = sign_in(&address, &identity, terminal, servers).await?;
    let entries = link.ask(wire::ListChannelOverwrites { channel_id }).await.map_err(|e| crate::said(&e))?.entries;
    let names = role_names(&link).await?;
    // An entry the server should never list (no state or whom, or a state this build does not know) is passed over.
    let said: Vec<String> = entries
        .into_iter()
        .filter_map(|entry| {
            let overwrite = Overwrite::asked(entry.state).ok().flatten()?;
            let whom = match entry.whom? {
                channel_overwrite::Whom::RoleId(id) => format!("role\t{}", names.get(&id).cloned().unwrap_or(id)),
                channel_overwrite::Whom::UserId(id) => format!("member\t{id}"),
            };
            Some(format!("{whom}\t{}\t{}", entry.word, overwrite.word()))
        })
        .collect();
    if said.is_empty() {
        terminal.say("Every role's own words decide here.");
    }
    for line in said {
        terminal.say(&line);
    }
    Ok(())
}

/// What one role or member may do with one word in one channel, as typed.
pub(super) struct Overwritten {
    /// The channel's id.
    pub(super) channel_id: String,
    /// The role, by its name, or the member, by their id.
    pub(super) whom: Whom,
    /// The word, one a channel takes.
    pub(super) word: Grant,
    /// Allowed or denied there; none leaves it to the role's own words.
    pub(super) overwrite: Option<Overwrite>,
}

pub(super) async fn overwrite(
    address: Address,
    identity: String,
    set: Overwritten,
    terminal: &mut dyn Terminal,
    servers: &Servers<'_>,
) -> Result<(), String> {
    let (link, _events, _, _, _) = sign_in(&address, &identity, terminal, servers).await?;
    let (whom, inherited) = match set.whom {
        Whom::Role(name) => (
            overwrite_edit::Whom::RoleId(role_called(&link, &name).await?),
            "The role's own words decide in this channel now.",
        ),
        Whom::Member(id) => (overwrite_edit::Whom::UserId(id), "The member's roles decide in this channel now."),
    };
    let listed = link.ask(wire::ListChannelOverwrites { channel_id: set.channel_id.clone() });
    let entries = listed.await.map_err(|e| crate::said(&e))?.entries;
    let named = |entry: &wire::ChannelOverwrite| match (&entry.whom, &whom) {
        (Some(channel_overwrite::Whom::RoleId(held)), overwrite_edit::Whom::RoleId(asked)) => held == asked,
        (Some(channel_overwrite::Whom::UserId(held)), overwrite_edit::Whom::UserId(asked)) => held == asked,
        _ => false,
    };
    let word = set.word.word();
    let mut words: Vec<wire::WordState> = entries
        .into_iter()
        .filter(|entry| named(entry) && entry.word != word)
        .map(|entry| wire::WordState { word: entry.word, state: entry.state })
        .collect();
    if let Some(overwrite) = set.overwrite {
        words.push(wire::WordState { word: word.to_string(), state: overwrite.wire().into() });
    }
    let target = wire::OverwriteEdit { whom: Some(whom), words };
    let edit = wire::EditChannelAccess { channel_id: set.channel_id, edits: vec![target] };
    link.ask(edit).await.map_err(|e| crate::said(&e))?;
    terminal.say(match set.overwrite {
        Some(Overwrite::Allow) => "Allowed in this channel.",
        Some(Overwrite::Deny) => "Denied in this channel.",
        None => inherited,
    });
    Ok(())
}

/// Asks for one role's change, the rest of every role as it is.
async fn edit(link: &Link, change: wire::RoleEdit) -> Result<(), String> {
    let edit = wire::EditRoles { edits: vec![change], order: None };
    link.ask(edit).await.map(drop).map_err(|e| crate::said(&e))
}
