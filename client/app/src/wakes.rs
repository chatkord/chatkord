//! What other threads tell the loop: one channel, which a task on Slint's executor awaits, so a send wakes the loop as
//! Slint wakes it for any future, and nothing polls.

use std::sync::Arc;

use design::Appearance;
use platform::activation::Activation;
use platform::instance::Reply;

/// One thing another thread told the loop.
pub(crate) enum Woke {
    /// The errands answered: their inbox has messages.
    Told,
    /// A picture arrived in a slot a tile shows.
    Pictured,
    /// A later launch or a click on a popup asked the window to come forward, with the desktop's token to take the
    /// focus where it gave one; a later launch is answered, through the reply, once the loop has handled it.
    Forward(Option<Activation>, Option<Reply>),
    /// The system's appearance changed.
    Appearance(Appearance),
    /// The GPU device the window paints with was lost.
    Lost,
    /// The loop's own thread queued what the window or its host said.
    Queued,
}

/// What wakes the loop from any thread.
#[derive(Clone)]
pub struct Waker(async_channel::Sender<Woke>);

impl Waker {
    pub(crate) fn send(&self, woke: Woke) {
        // Closed only once the loop's task is gone with the run: there is nobody left to tell.
        let _ = self.0.try_send(woke);
    }

    /// Asks the window to come forward, with the desktop's token where it gave one; `reply` is told once the loop
    /// handled it, so a later launch that knocked learns it was heard.
    pub fn forward(&self, activation: Option<Activation>, reply: Option<Reply>) {
        self.send(Woke::Forward(activation, reply));
    }

    /// A wake the errands' mailbox calls when it holds messages.
    pub(crate) fn told(&self) -> errands::mailbox::Wake {
        let waker = self.clone();
        Arc::new(move || waker.send(Woke::Told))
    }

    /// A wake a picture slot calls when a picture arrives.
    pub(crate) fn pictured(&self) -> errands::mailbox::Wake {
        let waker = self.clone();
        Arc::new(move || waker.send(Woke::Pictured))
    }
}

/// The receiving end, which [`run`](crate::run) awaits on the loop.
pub struct Wakes {
    pub(crate) waker: Waker,
    pub(crate) received: async_channel::Receiver<Woke>,
}

/// The loop's channel, made before the run so a host can wire what knocks on it (a later launch) first.
pub fn wakes() -> (Waker, Wakes) {
    let (sender, received) = async_channel::unbounded();
    let waker = Waker(sender);
    (waker.clone(), Wakes { waker, received })
}
