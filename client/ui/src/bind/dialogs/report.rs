//! The debug report's dialog: what the file will hold, every section listed in full and a log by its newest lines.

use crate::bind::said::{phrase, said};
use crate::{AppWindow, ReportForm, ReportFormView, Send};
use screens::{ReportSide, Window, WindowMessage};
use slint::{ComponentHandle, SharedString};
use std::cell::RefCell;
use std::rc::Rc;
use words::{Phrase, Text};

/// What the dialog sends: Cancel, and Download, as the model says them.
#[derive(Default)]
pub(super) struct Sends {
    cancel: RefCell<Option<WindowMessage>>,
    download: RefCell<Option<WindowMessage>>,
}

/// The title of the dialog while a report is shown.
pub(super) fn open(window: &Window) -> Option<SharedString> {
    let dialog = window.report_dialog()?;
    Some(phrase(
        window.words(),
        match dialog.side {
            ReportSide::Client => Phrase::ClientDebugReport,
            ReportSide::Server => Phrase::ServerDebugReport,
        },
    ))
}

/// The dialog's view, with what its buttons send kept in `sends`.
pub(super) fn view(window: &Window, sends: &Sends) -> ReportFormView {
    let words = window.words();
    let Some(dialog) = window.report_dialog() else { return ReportFormView::default() };
    *sends.cancel.borrow_mut() = Some(dialog.cancel.clone());
    *sends.download.borrow_mut() = Some(dialog.download.clone());
    ReportFormView {
        body: said(words.text(Text::ReportBody)),
        listing: said(dialog.shown.listing().text(|sentence| words.say(sentence))),
        failed: if dialog.shown.failed() { phrase(words, Phrase::ReportNotSaved) } else { SharedString::default() },
        cancel: phrase(words, Phrase::Cancel),
        download: phrase(words, Phrase::DownloadReport),
        saving: dialog.shown.saving(),
    }
}

/// The dialog's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<crate::bind::Held>) {
    let global = ui.global::<ReportForm<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_cancel(move || {
        if let Some(message) = kept.dialogs.borrow().report.cancel.borrow().clone() {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_download(move || {
        if let Some(message) = kept.dialogs.borrow().report.download.borrow().clone() {
            sent(message);
        }
    });
}
