//! A channel's settings window › Overview: the name, a text channel's topic, a voice channel's participant limit and a
//! link channel's address.

use super::shared::send_page;
use super::{phrase, said};
use crate::bind::Held;
use crate::{
    AppWindow, ChannelOverviewKind, ChannelOverviewSheet, ChannelOverviewSheetView, FiguredView, NoteTone, NoteView,
    Send, StepView,
};
use screens::channel_window::overview::LIMIT_MARKS;
use screens::{ChannelOverviewMessage, ChannelWindow, OverviewKind, OverviewProblem, PageMessage, Place, Window};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use words::{Phrase, Words};

/// The slider's marks, which the slider reads from its view.
pub(super) struct Models {
    marks: Rc<VecModel<StepView>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models { marks: Rc::new(VecModel::default()) }
    }
}

/// What a field says of a problem: its sentence, and the line under it where there is one.
fn note(problem: OverviewProblem, words: &Words) -> NoteView {
    let said_line = words.say(&problem.said());
    let line = match problem.note() {
        Some(under) => format!("{said_line} {}", words.phrase(under)),
        None => said_line,
    };
    NoteView { tone: NoteTone::Refusal, said: said(line) }
}

/// A limit as the figure says it: its number, or no limit for 0.
fn figure(limit: u32, words: &Words) -> String {
    if limit == 0 { words.phrase(Phrase::NoLimitInfinite).into_owned() } else { limit.to_string() }
}

/// The tab of `open`.
pub(super) fn view(
    window: &Window,
    place: &Place,
    open: &ChannelWindow,
    models: &Models,
    _held: &Held,
) -> ChannelOverviewSheetView {
    let words = window.words();
    let overview = open.overview();
    let problem = overview.problem();
    let kind = overview.kind();
    let by = |wanted: &[OverviewProblem]| problem.filter(|found| wanted.contains(found));
    let name_problem =
        by(&[OverviewProblem::NameRequired, OverviewProblem::NameTooLong, OverviewProblem::NameCharacters]);
    let topic_problem = by(&[OverviewProblem::TopicTooLong, OverviewProblem::TopicCharacters]);
    let url_problem = by(&[OverviewProblem::UrlInvalid]);
    crate::bind::rows(
        &models.marks,
        LIMIT_MARKS.iter().map(|mark| {
            let shown = if *mark == 0 { SharedString::from("\u{221e}") } else { SharedString::from(mark.to_string()) };
            StepView { figure: shown, spoken: said(figure(*mark, words)), labelled: true, default: *mark == 0 }
        }),
    );
    let limit = overview.limit();
    ChannelOverviewSheetView {
        kind: match kind {
            OverviewKind::Text => ChannelOverviewKind::Text,
            OverviewKind::Voice => ChannelOverviewKind::Voice,
            OverviewKind::Link => ChannelOverviewKind::Link,
            OverviewKind::Category => ChannelOverviewKind::Category,
        },
        name_label: phrase(
            words,
            if kind == OverviewKind::Category { Phrase::CategoryName } else { Phrase::ChannelName },
        ),
        name: said(overview.name()),
        name_placeholder: phrase(
            words,
            if kind == OverviewKind::Category {
                Phrase::CategoryNamePlaceholder
            } else {
                Phrase::ChannelNamePlaceholder
            },
        ),
        name_invalid: name_problem.is_some(),
        name_note: match name_problem {
            Some(found) => note(found, words),
            None => overview
                .channel_kind()
                .and_then(|kind| screens::folded_name(kind, overview.name(), place.served()))
                .map(|folded| NoteView { tone: NoteTone::Help, said: said(words.say(&folded)) })
                .unwrap_or_default(),
        },
        topic_label: phrase(words, Phrase::Topic),
        topic: said(overview.topic()),
        topic_placeholder: phrase(words, Phrase::TopicPlaceholder),
        topic_invalid: topic_problem.is_some(),
        topic_note: topic_problem.map(|found| note(found, words)).unwrap_or_default(),
        url_label: phrase(words, Phrase::UrlLabel),
        url: said(overview.url()),
        url_placeholder: phrase(words, Phrase::UrlExample),
        url_invalid: url_problem.is_some(),
        url_note: url_problem.map(|found| note(found, words)).unwrap_or_default(),
        limit_label: phrase(words, Phrase::ParticipantLimit),
        limit: FiguredView {
            value: f32::from(u8::try_from(limit).unwrap_or(u8::MAX)),
            least: 0.0,
            most: f32::from(u8::try_from(LIMIT_MARKS[LIMIT_MARKS.len() - 1]).unwrap_or(u8::MAX)),
            figure: said(figure(limit, words)),
            enabled: !overview.saving(),
            marks: ModelRc::from(models.marks.clone()),
        },
    }
}

/// The tab's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<ChannelOverviewSheet<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_name_edited(move |text| {
        send_page(&kept, &sent, PageMessage::ChannelOverview(ChannelOverviewMessage::Name(text.to_string())));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_url_edited(move |text| {
        send_page(&kept, &sent, PageMessage::ChannelOverview(ChannelOverviewMessage::Url(text.to_string())));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_topic_edited(move |text| {
        send_page(&kept, &sent, PageMessage::ChannelOverview(ChannelOverviewMessage::Topic(text.to_string())));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_limit_set(move |value| {
        let limit = u32::try_from(value).unwrap_or(0);
        send_page(&kept, &sent, PageMessage::ChannelOverview(ChannelOverviewMessage::Limit(limit)));
    });
}
