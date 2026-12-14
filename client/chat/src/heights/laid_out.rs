//! A channel of messages of every shape, as a list lays them out, from a seeded draw: its rows' keys, their shapes, and
//! the heights a layout gives them by rules of its own apart from the guess's: words wrapped whole at 70 characters,
//! a link card's picture as tall as it is drawn.

use crate::message::{
    Attachment, Author, Card, CardPicture, Message, Picture, Reaction, ReactionEmoji, Reply, ThreadSummary,
};
use crate::rows::{Row, RowKey, rows};
use crate::shape::{Shape, shapes};
use crate::timeline::{Page, Timeline, tests::message};
use proto::files::{AttachmentName, FileId, MediaType};

const BO: &str = "bo";
const WRAP: usize = 70;
const LINE: f32 = 20.0;

/// A channel laid out.
pub(super) struct Laid {
    pub(super) keys: Vec<RowKey>,
    pub(super) shapes: Vec<(RowKey, Shape)>,
    pub(super) heights: Vec<f32>,
}

/// A linear congruential draw: the same channel every run.
struct Draw(u64);

impl Draw {
    fn below(&mut self, most: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % most
    }

    fn one_in(&mut self, odds: u64) -> bool {
        self.below(odds) == 0
    }

    fn index(&mut self, most: usize) -> usize {
        usize::try_from(self.below(most as u64)).unwrap_or(0)
    }
}

/// Mostly a few words, now and then a paragraph or a few.
fn words(draw: &mut Draw) -> String {
    let count = match draw.below(10) {
        0..=6 => 1 + draw.index(10),
        7 | 8 => 10 + draw.index(30),
        _ => 40 + draw.index(80),
    };
    let mut text = String::new();
    for at in 0..count {
        if at > 0 {
            text.push(if draw.one_in(25) { '\n' } else { ' ' });
        }
        text.extend(std::iter::repeat_n('w', 2 + draw.index(9)));
    }
    text
}

fn file(n: u8, picture: bool) -> Attachment {
    Attachment {
        file: FileId::from_bytes([n; FileId::LEN]),
        name: AttachmentName::parse("photo.png").expect("a name"),
        size: 1_000,
        media: MediaType::Bytes,
        picture: picture.then_some(Picture {
            width: 640,
            height: 480,
            thumbnail: Some(FileId::from_bytes([n; FileId::LEN])),
        }),
        alt: None,
        cover: proto::rules::Cover::Plain,
    }
}

fn drawn(draw: &mut Draw, place: u64, at: i64, before: Option<&Message>) -> Message {
    let mut said = Message { created_at: at, ..message(place, place, &words(draw)) };
    if draw.one_in(3) {
        said.author = Author::Member(terms::MemberId::parse(BO).expect("a member id"));
    }
    if let Some(before) = before.filter(|_| draw.one_in(12)) {
        said.reply = Some(Reply { id: before.id.clone(), place: before.place });
    }
    if draw.one_in(14) {
        let many = [1, 1, 1, 2, 3, 4, 5, 7][draw.index(8)];
        said.attachments = (0..many).map(|n| file(n, true)).collect();
    }
    if draw.one_in(20) {
        said.attachments.push(file(9, false));
    }
    if draw.one_in(10) {
        let height = 100 + u32::try_from(draw.below(900)).unwrap_or(0);
        said.preview = Some(Card {
            url: "https://example.invalid/a".into(),
            host: "example.invalid".into(),
            title: "A page".into(),
            description: if draw.one_in(2) { "What it says".into() } else { String::new() },
            picture: draw.one_in(2).then_some(CardPicture {
                file: FileId::from_bytes([1; FileId::LEN]),
                width: 600,
                height,
                thumbnail: FileId::from_bytes([2; FileId::LEN]),
            }),
        });
    }
    if draw.one_in(6) {
        said.reactions = vec![Reaction { emoji: ReactionEmoji::Unicode("👍".into()), count: 2 }];
    }
    if draw.one_in(40) {
        let timeline = terms::TimelineId::parse("t-1").expect("a timeline");
        said.thread = Some(ThreadSummary { timeline, replies: 3, last_reply_at: None });
    }
    if draw.one_in(50) {
        said.body = None;
    }
    said
}

/// The lines `text` takes with whole words wrapped at [`WRAP`] characters.
fn wrapped(text: &str) -> f32 {
    let mut lines = 0.0;
    for paragraph in text.split('\n') {
        let (mut on_line, mut count) = (0, 1.0);
        for word in paragraph.split(' ') {
            let length = word.chars().count();
            if on_line > 0 && on_line + 1 + length > WRAP {
                (on_line, count) = (length, count + 1.0);
            } else {
                on_line += usize::from(on_line > 0) + length;
            }
        }
        lines += count;
    }
    lines
}

fn layout(row: &Row<'_>, before: Option<&Row<'_>>) -> f32 {
    let Row::Message { message, starts_run } = row else { return 32.0 };
    let base = match (starts_run, before) {
        (false, _) => 8.0,
        (true, Some(Row::Day(_))) => 34.0,
        (true, _) => 50.0,
    };
    let Some(body) = &message.body else { return base + LINE };
    let lines = if body.text().is_empty() { 0.0 } else { wrapped(body.text()) };
    let pictures = message.attachments.iter().filter(|file| file.picture.is_some()).count();
    let grid = match pictures {
        0 => 0.0,
        1 => 139.0,
        2 | 3 => 154.0,
        many => 154.0 + 77.0 * (many.div_ceil(if many == 4 { 2 } else { 3 }) - 2) as f32,
    };
    let files = 68.0 * (message.attachments.len() - pictures) as f32;
    let card = message.preview.as_ref().map_or(0.0, |card| {
        let description = if card.description.is_empty() { 0.0 } else { 36.0 };
        let picture = card
            .picture
            .map_or(0.0, |picture| 12.0 + (300.0 * picture.height as f32 / picture.width as f32).min(160.0).round());
        86.0 + description + picture
    });
    let chip = |shown: bool| if shown { 34.0 } else { 0.0 };
    base + LINE * lines
        + if message.reply.is_some() { 24.0 } else { 0.0 }
        + grid
        + files
        + card
        + chip(!message.reactions.is_empty())
        + chip(message.thread.is_some())
}

/// A channel of `count` messages drawn from `seed`, laid out.
pub(super) fn channel(count: u64, seed: u64) -> Laid {
    let mut draw = Draw(seed);
    let mut messages: Vec<Message> = Vec::new();
    let mut at = 1_700_000_000;
    for place in 1..=count {
        at += if draw.one_in(5) { 900 } else { 60 };
        if place % 120 == 0 {
            at += 86_400;
        }
        let said = drawn(&mut draw, place, at, messages.last());
        messages.push(said);
    }
    laid(messages)
}

/// A channel of `count` messages of one author a minute apart: one line each, and one in eight 29 lines.
pub(super) fn lines(count: u64) -> Laid {
    let said = |place: u64| {
        let text = if place.is_multiple_of(8) {
            format!(
                "line {place:04}{}",
                "
more"
                    .repeat(28)
            )
        } else {
            format!("line {place:04}")
        };
        message(place, place, &text)
    };
    laid((1..=count).map(said).collect())
}

fn laid(messages: Vec<Message>) -> Laid {
    let count = messages.len() as u64;
    let timeline = Timeline::from_page(Page { messages, older: false, newer: false, revision: count });
    let rows = rows(&timeline, &jiff::tz::TimeZone::UTC);
    let heights =
        rows.iter().enumerate().map(|(at, row)| layout(row, at.checked_sub(1).and_then(|b| rows.get(b)))).collect();
    Laid { keys: rows.iter().map(Row::key).collect(), shapes: shapes(&rows), heights }
}
