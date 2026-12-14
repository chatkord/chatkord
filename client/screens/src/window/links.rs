//! What a press on a message's marks opens: a web link in the browser, a Chatkord invite in Add a server's preview, a
//! channel's mark in that channel, a person's mention in their popover, a role's in who holds it.

use super::*;
use crate::roles::ListedRole;
use terms::RoleId;

/// A mark pressed in a message, or a link in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Clicked {
    /// A link, by its text, which is its target.
    Link(String),
    /// A person's mention.
    Mention(MemberId),
    /// A role's mention.
    Role(RoleId),
    /// A channel's mark.
    Channel(ChannelId),
}

impl Clicked {
    /// What a press on a mark of a person's words opens, where it is not a message's: none for a spoiler, which is
    /// shown where it is.
    pub fn of(press: chat::Press) -> Option<Clicked> {
        match press {
            chat::Press::Person(user_id) => Some(Clicked::Mention(user_id)),
            chat::Press::Role(role) => Some(Clicked::Role(role)),
            chat::Press::Channel(channel) => Some(Clicked::Channel(channel)),
            chat::Press::Link(link) => Some(Clicked::Link(link)),
            chat::Press::Spoiler(_) => None,
        }
    }
}

/// A role's members, shown from its mention.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoleShown {
    /// The server.
    pub place: PlaceId,
    /// The role.
    pub role: ListedRole,
    /// Who holds it, by id and the name others see, by name.
    pub members: Vec<(MemberId, String)>,
}

impl Window {
    /// The role's members put away.
    pub(super) fn on_close_role(&mut self) -> Vec<Ask> {
        self.desk.role_open = None;
        Vec::new()
    }

    /// A role's members, open from its mention.
    pub fn role_shown(&self) -> Option<RoleShown> {
        let (place, role) = self.desk.role_open.as_ref()?;
        let held = self.place(*place)?;
        let listed = held.role_list().role(role)?.clone();
        let mut members: Vec<(MemberId, String)> = held
            .directory()
            .people()
            .filter(|(_, person)| person.roles.contains(role))
            .map(|(id, person)| (id.clone(), person.name.clone()))
            .collect();
        members.sort_by_key(|(_, name)| name.to_lowercase());
        Some(RoleShown { place: *place, role: listed, members })
    }

    /// A press on a mark or a link in a message of `id`'s.
    pub(super) fn clicked(&mut self, id: PlaceId, clicked: Clicked, at: Moment) -> Vec<Ask> {
        self.desk.role_open = None;
        match clicked {
            Clicked::Mention(user) => self.open_person(id, user, PersonFrom::Press),
            Clicked::Role(role) => {
                self.desk.role_open = Some((id, role));
                Vec::new()
            }
            // A mark of a channel this reader cannot see is its text alone: nothing opens.
            Clicked::Channel(channel) if !self.place(id).is_some_and(|place| place.opens_channel(&channel)) => {
                Vec::new()
            }
            Clicked::Channel(channel) => {
                self.update(Message::At(id, place::Message::Discussion(place::DiscussionMessage::Open(channel))), at)
            }
            // A link of a scheme the window does not open is its text alone, as a stored 1.0 invite's is.
            Clicked::Link(link) if !chat::link_opens(&link) => Vec::new(),
            Clicked::Link(link) => self.link(id, &link, at),
        }
    }

    /// A link channel pressed, or "Open link" on it: its address opens as a link in a message does (an invite of the
    /// app's own in Add a server's preview, any other asked about first). Nothing is selected; a channel not listed
    /// as a link channel does nothing.
    pub(super) fn open_link_channel(&mut self, id: PlaceId, channel: &ChannelId, at: Moment) -> Vec<Ask> {
        let address =
            self.place(id).and_then(|place| place.link_channel(channel)).map(|link| link.url.as_str().to_owned());
        match address {
            Some(address) => self.link(id, &address, at),
            None => Vec::new(),
        }
    }

    /// A link: an invite to Add a server's preview, any other asked about, then to the browser.
    fn link(&mut self, id: PlaceId, link: &str, at: Moment) -> Vec<Ask> {
        if terms::InviteLink::parse(link).is_ok() {
            let mut todo = self.add();
            todo.extend(self.adding_door(door::Message::Where(link.to_owned()), at));
            todo.extend(self.adding_door(door::Message::Submit, at));
            return todo;
        }
        self.desk.dialog =
            Some(Open::Place(Dialog { place: id, asking: Asking::Link(OpeningLink::new(link)), call: None }));
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Clock, chatting};
    use std::time::Instant;

    const PAGE: &str = "https://example.invalid/page?a=1";

    fn pressed(window: &mut Window, clock: &Clock, id: PlaceId, link: &str) -> Vec<Ask> {
        window.update(Message::Clicked(id, Clicked::Link(link.to_owned())), clock.at())
    }

    fn opened(todo: &[Ask]) -> Vec<&str> {
        todo.iter()
            .filter_map(|ask| match ask {
                Ask::At(_, place::Ask::OpenLink(link)) => Some(link.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_link_leaving_the_app_asks_first_and_opens_only_once_visit_site_is_pressed() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        let todo = pressed(&mut window, &clock, owls, PAGE);
        assert!(todo.is_empty(), "nothing opens before the answer: {todo:?}");
        let dialog = window.dialog().expect("the warning");
        assert!(matches!(dialog.asking(), Asking::Link(opening) if opening.address() == PAGE));
        let todo = window.update(Message::Dialog(DialogMessage::Confirm), clock.at());
        assert_eq!(opened(&todo), [PAGE], "the whole address, as pressed");
        assert!(window.dialog().is_none(), "the warning closes");
    }

    #[test]
    fn cancel_and_a_press_outside_open_nothing() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        pressed(&mut window, &clock, owls, PAGE);
        let todo = window.update(Message::Dialog(DialogMessage::Cancel), clock.at());
        assert!(todo.is_empty() && window.dialog().is_none(), "Cancel opens nothing: {todo:?}");
        pressed(&mut window, &clock, owls, PAGE);
        let todo = window.update(Message::Dialog(DialogMessage::Outside), clock.at());
        assert!(todo.is_empty() && window.dialog().is_none(), "a press outside closes it too: {todo:?}");
    }

    #[test]
    fn an_invite_opens_add_a_server_without_the_warning_and_a_scheme_the_window_does_not_open_does_nothing() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        let invite = proto::envelope::join_link("books.example.invalid:8443", &"a".repeat(proto::rules::TOKEN_LEN));
        pressed(&mut window, &clock, owls, &invite);
        assert!(window.dialog().is_none(), "an invite is Chatkord's own");
        let todo = pressed(&mut window, &clock, owls, "ftp://example.invalid/file");
        assert!(todo.is_empty() && window.dialog().is_none());
    }
}
