//! Server settings › About: the server's release and protocol, and its debug report.

use super::shared::send_page;
use super::{phrase, said};
use crate::bind::Held;
use crate::{
    AppWindow, FactView, HostingFieldView, HostingShows, NoteTone, NoteView, NoticeFieldKind, Send, ServerAboutSheet,
    ServerAboutSheetView,
};
use screens::hosting::{AddressLine, Field, Fields, Message as HostingMessage};
use screens::{
    FieldSaid, Loaded, NoticeField, NoticeFormMessage, PageMessage, Place, ReportLine, ReportMessage,
    ServerAboutMessage, ServerSettings, Window,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use words::{Phrase, Sentence, Words};

/// The page's list of facts.
pub(super) struct Models {
    facts: Rc<VecModel<FactView>>,
    numbers: Rc<VecModel<HostingFieldView>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models { facts: Rc::new(VecModel::default()), numbers: Rc::new(VecModel::default()) }
    }
}

/// A hosting field as the form shows it.
fn field(fields: &Fields, field: Field, words: &Words) -> HostingFieldView {
    let note = fields.said(field);
    let unlimited = fields.unlimited(field);
    let (name, unit) = match field {
        Field::Address => (Phrase::PublicAddress, None),
        Field::Number(number) => (Phrase::hosting_label(number), (!unlimited).then_some(Phrase::UnitMb)),
    };
    HostingFieldView {
        name: phrase(words, name),
        aside: if matches!(field, Field::Number(_)) && field.optional() {
            phrase(words, Phrase::Optional)
        } else {
            SharedString::default()
        },
        text: said(fields.typed(field)),
        placeholder: if unlimited { phrase(words, Phrase::NoLimit) } else { SharedString::default() },
        unit: unit.map(|unit| phrase(words, unit)).unwrap_or_default(),
        invalid: note.as_ref().is_some_and(FieldSaid::refuses),
        note: crate::bind::said::note(note.as_ref(), words),
        mono: field == Field::Address,
    }
}

/// The page of `place`, open on `settings`.
pub(super) fn view(window: &Window, place: &Place, settings: &ServerSettings, models: &Models) -> ServerAboutSheetView {
    let words = window.words();
    let fact = |name: Phrase, value: String| FactView { name: phrase(words, name), value: said(value) };
    let facts = place
        .build()
        .map(|build| fact(Phrase::AboutVersion, build.to_string()))
        .into_iter()
        .chain(place.protocol().map(|version| fact(Phrase::AboutProtocol, screens::protocol_said(version))));
    crate::bind::rows(&models.facts, facts);
    let mut view = ServerAboutSheetView {
        facts_heading: phrase(words, Phrase::AboutServer),
        facts: ModelRc::from(models.facts.clone()),
        ..ServerAboutSheetView::default()
    };
    if let Some(about) = settings.about() {
        if let Some(notice) = about.notice(place) {
            view.has_notice = true;
            view.notice_heading = phrase(words, Phrase::NoticeSection);
            view.notice_line = said(words.say(&Sentence::Text(words::Text::NoticeLine)));
            view.notice_message_label = phrase(words, Phrase::NoticeMessage);
            view.notice_message = said(notice.message());
            view.notice_placeholder = said(words.say(&Sentence::Text(words::Text::NoticePlaceholder)));
            view.notice_left = said(notice.message_left().to_string());
            view.notice_message_note = crate::bind::said::note(notice.message_note().as_ref(), words);
            view.notice_link_label = phrase(words, Phrase::NoticeLink);
            view.notice_link = said(notice.link());
            view.notice_link_note = crate::bind::said::note(notice.link_note().as_ref(), words);
            view.notice_save = phrase(words, Phrase::NoticeSave);
            view.notice_can_save = notice.can_save();
            view.notice_remove =
                if notice.posted() { phrase(words, Phrase::NoticeRemove) } else { SharedString::default() };
        }
        let report = about.report();
        let (line, refused) = match report.line() {
            ReportLine::Contains => (words.phrase(Phrase::ServerDebugReportLine).into_owned(), false),
            ReportLine::Downloaded(file) => (words.say(&Sentence::ReportDownloaded(file.clone())), false),
            ReportLine::Refused(why) => (words.say(why), true),
        };
        view.has_report = true;
        view.report_heading = phrase(words, Phrase::DebugReport);
        view.report_title = phrase(words, Phrase::ServerDebugReport);
        view.preparing = report.preparing();
        // While it is prepared the line says so; the button keeps its words, which its loading ends in an ellipsis.
        view.report_line = if view.preparing { phrase(words, Phrase::ReportPreparing) } else { said(line) };
        view.report_refused = refused;
        view.report_button = phrase(words, Phrase::DownloadReport);
        view.has_hosting = true;
        view.hosting_heading = phrase(words, Phrase::Hosting);
        view.try_again = phrase(words, Phrase::TryAgain);
        view.files_line = phrase(words, Phrase::HostingFilesLine);
        view.numbers = ModelRc::from(models.numbers.clone());
        match about.hosting().facts() {
            Loaded::Loading => view.hosting = HostingShows::Loading,
            Loaded::Failed(_) => {
                view.hosting = HostingShows::Failed;
                view.hosting_failed = said(words.say(&Sentence::NoAnswer(place.server().shown().to_string())));
            }
            Loaded::Ready(fields) => {
                view.hosting = HostingShows::Ready;
                view.address = field(fields, Field::Address, words);
                let line = fields.address_line();
                view.address_note = NoteView {
                    tone: if line == AddressLine::Empty { NoteTone::Warning } else { NoteTone::Help },
                    said: said(words.say(&line.said())),
                };
                crate::bind::rows(&models.numbers, Field::NUMBERS.map(|number| field(fields, number, words)));
            }
        }
    }
    view
}

/// The page's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<ServerAboutSheet<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_download(move || {
        let asked = ServerAboutMessage::Report(ReportMessage::Open);
        send_page(&kept, &sent, PageMessage::About(asked));
    });
    wire_hosting(ui, send, held);
    let global = ui.global::<ServerAboutSheet<'_>>();
    let about = |message: NoticeFormMessage| PageMessage::About(ServerAboutMessage::Notice(message));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_notice_edited(move |field, text| {
        let field = match field {
            NoticeFieldKind::Message => NoticeField::Message,
            NoticeFieldKind::Link => NoticeField::Link,
        };
        send_page(&kept, &sent, about(NoticeFormMessage::Typed(field, text.to_string())));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_notice_saved(move || send_page(&kept, &sent, about(NoticeFormMessage::Save)));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_notice_removed(move || send_page(&kept, &sent, about(NoticeFormMessage::Remove)));
}

/// The field at `index` of the form: the address first, then the numbers.
fn hosting_field(index: i32) -> Option<Field> {
    usize::try_from(index).ok().and_then(|at| Field::ALL.get(at).copied())
}

/// The hosting form's callbacks.
pub(super) fn wire_hosting(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<ServerAboutSheet<'_>>();
    let about = |message: HostingMessage| PageMessage::About(ServerAboutMessage::Hosting(message));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_hosting_reload(move || send_page(&kept, &sent, about(HostingMessage::Reload)));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_hosting_edited(move |index, text| {
        if let Some(field) = hosting_field(index) {
            send_page(&kept, &sent, about(HostingMessage::Typed(field, text.to_string())));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_hosting_saved(move |index| {
        if let Some(field) = hosting_field(index) {
            send_page(&kept, &sent, about(HostingMessage::Save(field)));
        }
    });
}
