//! A code block's copy button: the block whose text went on the clipboard, and how long its button says so.

use super::*;

/// A code block's copy button pressed: the message and which of its blocks, and until when the button says it copied,
/// once the clipboard took the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CodeCopy {
    message: MessageId,
    block: usize,
    until: Option<Instant>,
}

impl Discussion {
    /// The copy button of `message`'s `block`th code block was pressed: its text is on its way to the clipboard.
    pub(crate) fn copying_code(&mut self, message: MessageId, block: usize) {
        self.code_copy = Some(CodeCopy { message, block, until: None });
    }

    /// The clipboard took, or did not take, the code block last asked for at `now`.
    pub(crate) fn code_copy_done(&mut self, done: bool, now: Instant) {
        self.code_copy = self
            .code_copy
            .take()
            .filter(|_| done)
            .map(|copy| CodeCopy { until: Some(now + design::CODE_COPIED_FOR), ..copy });
    }

    /// Which of `message`'s code blocks has a copy button that says it copied at `now`, by its place from the words'
    /// start.
    pub fn code_copied(&self, message: &MessageId, now: Instant) -> Option<usize> {
        let copy = self.code_copy.as_ref().filter(|copy| copy.message == *message)?;
        copy.until.is_some_and(|until| now < until).then_some(copy.block)
    }

    /// When a code block's copy button stops saying it copied, which the window wakes for.
    pub(crate) fn code_copy_due(&self) -> Option<Instant> {
        self.code_copy.as_ref()?.until
    }
}

#[cfg(test)]
mod tests {
    use crate::harness::{Clock, chatting, discussion, message_id, said, tell, told};
    use crate::{WindowMessage, place};
    use std::time::{Duration, Instant};

    #[test]
    fn a_code_blocks_copy_button_copies_its_text_and_says_so_for_two_seconds() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        let text = "look\n```rs\nlet x;\n```\n```ansi\n\u{1b}[31mred\u{1b}[0m\n```";
        tell(&mut window, &clock, owls, told(said(2, 1, "ada", text)));
        let copy = place::DiscussionMessage::CopyCode { message: message_id(2), block: 1 };
        tell(&mut window, &clock, owls, discussion(copy));
        assert_eq!(window.copying(), Some("red"));
        let open = |window: &crate::Window| window.places()[0].in_pane(place::Pane::Content).cloned();
        let now = clock.0;
        assert_eq!(open(&window).and_then(|open| open.code_copied(&message_id(2), now)), None, "not until it went");
        window.update(WindowMessage::Copied(Ok(())), clock.at());
        let shown = open(&window).expect("the channel");
        assert_eq!(shown.code_copied(&message_id(2), now), Some(1));
        assert_eq!(shown.code_copied(&message_id(1), now), None);
        assert_eq!(shown.code_copy_due(), Some(now + Duration::from_secs(2)));
        assert_eq!(shown.code_copied(&message_id(2), now + Duration::from_secs(2)), None);
    }
}
