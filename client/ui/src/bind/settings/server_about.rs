//! Server settings › About: the server's release and protocol, and its debug report.

use super::shared::send_page;
use super::{phrase, said};
use crate::bind::Held;
use crate::{AppWindow, FactView, Send, ServerAboutSheet, ServerAboutSheetView};
use screens::{PageMessage, Place, ReportLine, ReportMessage, ServerAboutMessage, ServerSettings, Window};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::rc::Rc;
use words::{Phrase, Sentence};

/// The page's list of facts.
pub(super) struct Models {
    facts: Rc<VecModel<FactView>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models { facts: Rc::new(VecModel::default()) }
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
}
