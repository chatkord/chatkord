//! A code block's copy button: the block whose text went on the clipboard, and how long its button says so.

use super::*;

/// A code block's copy button pressed: what holds the block (`Of`) and which of its blocks it is, and whether the
/// clipboard has its text yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CodeCopy<Of> {
    of: Of,
    block: usize,
    stage: CopyStage,
}

/// Where a code block's copy stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CopyStage {
    /// The text is on its way to the clipboard.
    Going,
    /// The clipboard took it: the button says so until then.
    Copied(Instant),
}

impl<Of: PartialEq> CodeCopy<Of> {
    /// The copy button of `of`'s `block`th code block was pressed: its text is on its way to the clipboard.
    pub(crate) fn asked(of: Of, block: usize) -> CodeCopy<Of> {
        CodeCopy { of, block, stage: CopyStage::Going }
    }

    /// The clipboard took the text at `now`, or did not, which ends the copy.
    pub(crate) fn taken(self, done: bool, now: Instant) -> Option<CodeCopy<Of>> {
        done.then(|| CodeCopy { stage: CopyStage::Copied(now + design::CODE_COPIED_FOR), ..self })
    }

    /// Which of `of`'s code blocks has a copy button that says it copied at `now`, by its place from the words' start.
    pub(crate) fn copied(&self, of: &Of, now: Instant) -> Option<usize> {
        (self.of == *of && self.due().is_some_and(|until| now < until)).then_some(self.block)
    }

    /// When the button stops saying it copied, which the window wakes for.
    pub(crate) fn due(&self) -> Option<Instant> {
        match self.stage {
            CopyStage::Going => None,
            CopyStage::Copied(until) => Some(until),
        }
    }

    /// What holds the block.
    pub(crate) fn of(&self) -> &Of {
        &self.of
    }
}

impl Discussion {
    /// The copy button of `message`'s `block`th code block, in `from`, was pressed: its text is on its way to the
    /// clipboard.
    pub(crate) fn copying_code(&mut self, message: MessageId, from: CodeIn, block: usize) {
        self.code_copy = Some(CodeCopy::asked((message, from), block));
    }

    /// The text of the `block`th code block of `message` in `from`, as its copy button puts it on the clipboard.
    pub(crate) fn code_text(&self, message: &MessageId, from: CodeIn, block: usize) -> Option<String> {
        let found = match from {
            CodeIn::Timeline => self.timeline()?.get(message),
            CodeIn::Pins => self.pins.as_ref()?.pinned.items().iter().find(|pinned| pinned.id == *message),
        };
        found?.body.as_ref()?.code_block(block)
    }

    /// The clipboard took, or did not take, the code block last asked for at `now`.
    pub(crate) fn code_copy_done(&mut self, done: bool, now: Instant) {
        self.code_copy = self.code_copy.take().and_then(|copy| copy.taken(done, now));
    }

    /// Which of `message`'s code blocks, in `from`, has a copy button that says it copied at `now`, by its place from
    /// the words' start.
    pub fn code_copied(&self, message: &MessageId, from: CodeIn, now: Instant) -> Option<usize> {
        self.code_copy.as_ref()?.copied(&(message.clone(), from), now)
    }

    /// When a code block's copy button stops saying it copied, which the window wakes for.
    pub(crate) fn code_copy_due(&self) -> Option<Instant> {
        self.code_copy.as_ref()?.due()
    }
}

#[cfg(test)]
mod tests {
    use super::CodeIn;
    use crate::harness::{Clock, chatting, discussion, message_id, said, tell, told};
    use crate::{WindowMessage, place};
    use std::time::{Duration, Instant};

    #[test]
    fn a_code_blocks_copy_button_copies_its_text_and_says_so_for_two_seconds() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        let text = "look\n```rs\nlet x;\n```\n```ansi\n\u{1b}[31mred\u{1b}[0m\n```";
        tell(&mut window, &clock, owls, told(said(2, 1, "ada", text)));
        let copy = place::DiscussionMessage::CopyCode { message: message_id(2), block: 1, from: CodeIn::Timeline };
        tell(&mut window, &clock, owls, discussion(copy));
        assert_eq!(window.copying(), Some("red"));
        let open = |window: &crate::Window| window.places()[0].in_pane(place::Pane::Content).cloned();
        let now = clock.0;
        assert_eq!(
            open(&window).and_then(|open| open.code_copied(&message_id(2), CodeIn::Timeline, now)),
            None,
            "not until it went"
        );
        window.update(WindowMessage::Copied(Ok(())), clock.at());
        let shown = open(&window).expect("the channel");
        assert_eq!(shown.code_copied(&message_id(2), CodeIn::Timeline, now), Some(1));
        assert_eq!(shown.code_copied(&message_id(1), CodeIn::Timeline, now), None);
        assert_eq!(shown.code_copy_due(), Some(now + Duration::from_secs(2)));
        assert_eq!(shown.code_copied(&message_id(2), CodeIn::Timeline, now + Duration::from_secs(2)), None);
    }

    #[test]
    fn a_pinned_messages_code_copies_and_says_so_apart_from_the_same_message_in_the_timeline() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        let text = "look\n```rs\nlet x;\n```";
        tell(&mut window, &clock, owls, told(said(2, 1, "ada", text)));
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::TogglePins));
        let mut pinned = said(2, 1, "ada", text);
        pinned.pinned_at = Some(1_763_035_200);
        let page = chat::Page { messages: vec![pinned], older: false, newer: false, revision: 3 };
        let pins = place::DiscussionMessage::Pins { timeline: crate::harness::general_timeline(), page: Ok(page) };
        tell(&mut window, &clock, owls, discussion(pins));
        let copy = |from| place::DiscussionMessage::CopyCode { message: message_id(2), block: 0, from };
        tell(&mut window, &clock, owls, discussion(copy(CodeIn::Pins)));
        assert_eq!(window.copying(), Some("let x;"));
        window.update(WindowMessage::Copied(Ok(())), clock.at());
        let shown = window.places()[0].in_pane(place::Pane::Content).cloned().expect("the channel");
        assert_eq!(shown.code_copied(&message_id(2), CodeIn::Pins, clock.0), Some(0));
        assert_eq!(shown.code_copied(&message_id(2), CodeIn::Timeline, clock.0), None, "the timeline's own is not");
        tell(&mut window, &clock, owls, discussion(copy(CodeIn::Timeline)));
        assert_eq!(window.copying(), Some("let x;"));
    }
}
