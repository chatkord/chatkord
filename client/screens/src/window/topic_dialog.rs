//! A channel's topic opened whole in a dialog: its title is the channel's, its body the topic's markdown. It is about the
//! channel it was opened on and goes with the first navigation away from it, or when the topic does.

use super::*;
use crate::Owner;

/// The channel whose topic a dialog shows. The text is the lobby's, read each time and never kept here.
#[derive(Debug)]
pub struct OpenTopic {
    channel: ChannelId,
}

impl OpenTopic {
    /// The channel it is of.
    pub fn channel(&self) -> &ChannelId {
        &self.channel
    }
}

/// A topic dialog as drawn.
#[derive(Debug)]
pub struct TopicView<'a> {
    /// The server it is open at.
    pub place: PlaceId,
    /// The channel it is of.
    pub channel: &'a ChannelId,
    /// Its title: the channel's name behind a `#`.
    pub title: String,
    /// The topic as its author wrote it, markdown and all.
    pub topic: &'a str,
}

impl Window {
    /// The topic of the channel open at server `id` opens whole. Nothing where no channel with a topic is open there.
    pub(super) fn open_topic(&mut self, id: PlaceId) -> Vec<Ask> {
        let channel = self.place(id).and_then(|place| {
            let Owner::Channel(channel) = &place.discussion()?.owner else { return None };
            place.topic_of(channel).map(|_| channel.clone())
        });
        if let Some(channel) = channel {
            self.desk.dialog =
                Some(Open::Place(Dialog { place: id, asking: Asking::Topic(OpenTopic { channel }), call: None }));
        }
        Vec::new()
    }

    /// The topic dialog open, as drawn; none where none is.
    pub fn topic_dialog(&self) -> Option<TopicView<'_>> {
        let dialog = self.desk.place_dialog()?;
        let Asking::Topic(open) = &dialog.asking else { return None };
        let place = self.place(dialog.place)?;
        let topic = place.topic_of(&open.channel)?;
        let title = format!("#{}", place.channel_name(&open.channel)?);
        Some(TopicView { place: dialog.place, channel: &open.channel, title, topic })
    }

    /// The topic dialog goes where its server is no longer shown, its channel is no longer the one open, or the channel
    /// has no topic left to show.
    pub(super) fn topic_checked(&mut self) {
        let Some(Dialog { place: id, asking: Asking::Topic(open), .. }) = self.desk.place_dialog() else { return };
        let standing = self.desk.showing == Some(Showing::Server(*id))
            && self
                .place(*id)
                .and_then(|place| place.discussion())
                .is_some_and(|shown| matches!(&shown.owner, Owner::Channel(channel) if *channel == open.channel));
        if !standing || self.topic_dialog().is_none() {
            self.desk.dialog = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Clock, chatting, general_topic as told};
    use std::time::Instant;

    fn line(window: &Window) -> Option<String> {
        let place = window.open()?;
        place.topic_line(place.discussion()?)
    }

    #[test]
    fn the_headers_topic_is_the_flattened_topic_and_follows_the_channel_told() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        assert_eq!(line(&window), None, "no topic, no line and no bullet");
        told(&mut window, &clock, owls, Some("Plans, **games**\nand a ||secret||"), 1);
        assert_eq!(line(&window).as_deref(), Some("Plans, games and a"));
        told(&mut window, &clock, owls, Some("Rules"), 2);
        assert_eq!(line(&window).as_deref(), Some("Rules"));
        told(&mut window, &clock, owls, None, 3);
        assert_eq!(line(&window), None, "a cleared topic removes the line");
    }

    #[test]
    fn a_press_opens_the_topic_whole_and_navigation_or_a_cleared_topic_closes_it() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        window.update(Message::OpenTopic(owls), clock.at());
        assert!(window.topic_dialog().is_none(), "nothing opens where there is no topic");
        told(&mut window, &clock, owls, Some("Plans, **games**"), 1);
        window.update(Message::OpenTopic(owls), clock.at());
        let shown = window.topic_dialog().expect("open");
        assert_eq!((shown.title.as_str(), shown.topic), ("#general", "Plans, **games**"));
        told(&mut window, &clock, owls, Some("Plans"), 2);
        assert_eq!(window.topic_dialog().map(|shown| shown.topic), Some("Plans"), "read live, never copied");
        window.update(Message::Home, clock.at());
        assert!(window.topic_dialog().is_none(), "any navigation closes it");
        window.update(Message::Rail(owls), clock.at());
        window.update(Message::OpenTopic(owls), clock.at());
        assert!(window.topic_dialog().is_some());
        told(&mut window, &clock, owls, None, 3);
        assert!(window.topic_dialog().is_none() && window.dialog().is_none(), "a cleared topic closes it");
    }

    #[test]
    fn cancel_or_a_press_outside_closes_the_topic() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        told(&mut window, &clock, owls, Some("Plans"), 1);
        window.update(Message::OpenTopic(owls), clock.at());
        window.update(Message::Dialog(DialogMessage::Cancel), clock.at());
        assert!(window.dialog().is_none());
    }
}
