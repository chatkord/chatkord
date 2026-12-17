//! A timeline as the client holds it: its messages read at the edge and kept newest-copy-wins, the rows a list shows
//! and where it was left, a body's marks and markdown read into styled runs, and the draft being written. Values in,
//! values out: no toolkit, no OS, no clock and no time zone of its own.
#![forbid(unsafe_code)]

mod ansi;
mod block;
mod body;
mod draft;
pub mod emoji;
mod fit;
mod flow;
#[cfg(any(test, fuzzing))]
pub mod fuzz;
mod heights;
mod highlight;
mod link;
mod mark;
mod markdown;
mod message;
mod rows;
mod search;
mod shape;
mod suggest;
mod table;
mod timeline;
mod typed;

pub use ansi::Ansi;
pub use block::{Alert, Item, Line, MOST_LEVELS};
pub use body::{Body, FlatRun, FlatStyle, MOST_JUMBO, Run, RunKind};
pub use draft::{COUNT_SHOWN_WITHIN, Completion, Draft, EMOJI_QUERY_FROM, Markup, Query, Trigger};
pub use flow::{Around, Emoji, Flow, Ground, Look, Press, Span, Stamp, Tabled, TimeSaid, Veil};
pub use heights::{Heights, Scroll, Window};
pub use jiff::civil::{Date, DateTime};
pub use jiff::tz::{TimeZone, offset};
pub use mark::{CustomEmoji, EmojiId, Mark, MarkKind, MarksRefused, link_opens};
pub use markdown::{Code, Elapsed, FenceId, MaskedId, MomentStyle, SpoilerId, Style, Time, TimeStyle, Unit};
pub use message::{
    Attachment, Author, Card, CardPicture, Message, MessageId, Picture, Reaction, ReactionEmoji, Reply, ThreadSummary,
    Unread, Withdrawn, spans_of,
};
pub use rows::{RUN_SECONDS, Row, RowKey, local, rows, tomorrow_at};
pub use search::{Found, Home, Results};
pub use shape::{Shape, shapes};
pub use suggest::{Day, Entry, Pool, Section, Suggestions, Taken};
pub use table::{Align, Cell, MOST_COLUMNS, MOST_ROWS, Table, TableId};
pub use timeline::{End, MAX_KEPT, Page, Timeline};
pub use typed::{Chosen, Fields, Fill, Filter, HAS_WORDS, Key, Names, Part, Typed, date_words};
