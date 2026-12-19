//! The operator's notice: the one message everyone on the server sees, told with the greeting and kept current by
//! every `NoticeChanged`, and which notice this device put away. A notice shows from its start to its end by the
//! device's own clock, and a closed one stays closed until the server changes it.

use super::Place;
use proto::chatkord_v1::Notice as Wire;

/// The server's notice, as it was told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerNotice {
    /// Names this notice: new whenever it changes, the same when a save changed nothing.
    pub id: String,
    /// What it says.
    pub message: String,
    /// The link everyone may open; none for none.
    pub link: Option<String>,
    /// When clients start showing it; none for once it is set.
    pub starts_at: Option<i64>,
    /// When clients stop showing it; none for not until it is removed.
    pub ends_at: Option<i64>,
}

impl ServerNotice {
    /// Reads the wire `notice`; one without its id or its text is a server not keeping the protocol.
    pub fn read(notice: &Wire) -> Option<ServerNotice> {
        let text = notice.text.as_ref()?;
        (!notice.notice_id.is_empty()).then(|| ServerNotice {
            id: notice.notice_id.clone(),
            message: text.message.clone(),
            link: text.link.clone().filter(|link| !link.is_empty()),
            starts_at: text.starts_at,
            ends_at: text.ends_at,
        })
    }

    /// Whether it shows at `wall` (seconds since the epoch): from its start until its end.
    fn shows(&self, wall: i64) -> bool {
        proto::rules::notice_shows(self.starts_at, self.ends_at, wall)
    }
}

/// What a person does to the notice bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeMessage {
    /// Its cross or "Dismiss" pressed: this device keeps this notice closed until the server changes it.
    Close,
}

/// The notice bar across the top of the server's area.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperatorNotice {
    /// The notice's words.
    pub message: String,
    /// The address its "Learn more" opens; none for no link.
    pub link: Option<String>,
    /// The notice's own id, which this device keeps once it has put the notice away.
    pub id: String,
}

impl OperatorNotice {
    /// What the place shows across its top now: the server's notice, when it shows at `wall` (seconds since the
    /// epoch) and this device has not put it away. A clock that cannot be read (`wall` none) shows it as kept.
    pub fn of(place: &Place, wall: Option<i64>) -> Option<OperatorNotice> {
        let notice = place.notice.as_ref()?;
        if place.closed_notice.as_deref() == Some(notice.id.as_str()) || !wall.is_none_or(|wall| notice.shows(wall)) {
            return None;
        }
        Some(OperatorNotice { message: notice.message.clone(), link: notice.link.clone(), id: notice.id.clone() })
    }
}

/// The next moment after `wall` (seconds since the epoch) at which what the bar shows changes: when a notice not
/// yet begun begins, or one showing ends. A closed notice changes only when the server tells a new one.
pub(crate) fn boundary(place: &Place, wall: i64) -> Option<i64> {
    let notice = place.notice.as_ref()?;
    if place.closed_notice.as_deref() == Some(notice.id.as_str()) {
        return None;
    }
    [notice.starts_at, notice.ends_at].into_iter().flatten().filter(|at| *at > wall).min()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Window;
    use crate::harness::{Clock, chatting};
    use crate::place::{Ask as PlaceAsk, Message as PlaceMessage, ServerMessage};
    use crate::window::{Ask, Message};
    use proto::chatkord_v1::NoticeText;

    fn told(id: &str, message: &str, link: Option<&str>) -> ServerMessage {
        let wire = Wire {
            notice_id: id.to_string(),
            text: Some(NoticeText {
                message: message.to_string(),
                link: link.map(str::to_string),
                ..NoticeText::default()
            }),
        };
        ServerMessage::Notice(ServerNotice::read(&wire))
    }

    fn say(window: &mut Window, owls: crate::PlaceId, clock: &Clock, notice: ServerMessage) {
        window.update(Message::At(owls, PlaceMessage::Server(notice)), clock.at());
    }

    fn kept(todo: &[Ask], owls: crate::PlaceId, id: &str) -> bool {
        todo.iter().any(|ask| {
            matches!(ask, Ask::At(place, PlaceAsk::KeepClosedNotice { id: closed, .. })
                if *place == owls && closed == id)
        })
    }

    #[test]
    fn closing_a_notice_keeps_it_closed_until_it_changes() {
        let clock = &Clock(std::time::Instant::now());
        let (mut window, owls) = chatting(clock);
        let at = 1_700_000_000;
        say(&mut window, owls, clock, told(&"1".repeat(32), "Back by 10:15.", Some("https://example.invalid")));
        let place = window.place(owls).expect("the place");
        let shown = OperatorNotice::of(place, Some(at)).expect("a notice told shows");
        assert_eq!(
            OperatorNotice::of(place, None).as_ref(),
            Some(&shown),
            "a clock that cannot be read shows it as kept"
        );
        assert_eq!(
            (shown.message.as_str(), shown.link.as_deref()),
            ("Back by 10:15.", Some("https://example.invalid"))
        );
        let todo = window.update(Message::At(owls, PlaceMessage::Notice(NoticeMessage::Close)), clock.at());
        assert!(kept(&todo, owls, &"1".repeat(32)), "the close is kept with the server's address: {todo:?}");
        let place = window.place(owls).expect("the place");
        assert!(OperatorNotice::of(place, Some(at)).is_none(), "put away on this device");
        assert_eq!(place.closed_notice.as_deref(), Some("1".repeat(32).as_str()), "kept by its id");
        say(&mut window, owls, clock, told(&"1".repeat(32), "Back by 10:15.", Some("https://example.invalid")));
        assert!(
            OperatorNotice::of(window.place(owls).expect("the place"), Some(at)).is_none(),
            "the same notice, told again, stays closed"
        );
        say(&mut window, owls, clock, told(&"2".repeat(32), "Back by 10:45.", None));
        let shown = OperatorNotice::of(window.place(owls).expect("the place"), Some(at)).expect("a new notice shows");
        assert_eq!(shown.message, "Back by 10:45.", "a changed notice shows again");
    }
}
