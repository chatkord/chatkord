//! Settings › About: this build, the servers' builds, updates, the debug report and the projects it is built with.

use super::{phrase, said};
use crate::{AboutDid, AboutView, FactView, NoticeView, Send, Settings, UpdatesView};
use choices::AutoUpdate;
use screens::{Carried, Origin, ReportMessage, UpdateButton, UpdateMessage, Window, WindowMessage};
use slint::{ModelRc, SharedString, VecModel};
use std::rc::Rc;
use words::{Phrase, Sentence, Text};

/// The page's lists, whose rows change one by one.
pub(super) struct Models {
    client: Rc<VecModel<FactView>>,
    servers: Rc<VecModel<FactView>>,
    notices: Rc<VecModel<NoticeView>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models {
            client: Rc::new(VecModel::default()),
            servers: Rc::new(VecModel::default()),
            notices: Rc::new(VecModel::default()),
        }
    }
}

/// The page for `window`.
pub(super) fn view(window: &Window, models: &Models) -> AboutView {
    let words = window.words();
    let stated = window.stated();
    let source = match stated.source {
        Some(Origin::Tag(tag)) => words.say(&Sentence::SourceTag(tag)),
        Some(Origin::Commit(commit)) => words.say(&Sentence::SourceCommit(commit)),
        None => words.phrase(Phrase::SourceLocal).into_owned(),
    };
    let fact = |name: Phrase, value: String| FactView { name: phrase(words, name), value: said(value) };
    crate::bind::rows(
        &models.client,
        [
            fact(Phrase::AboutVersion, stated.version),
            fact(Phrase::AboutProtocol, stated.protocol),
            fact(Phrase::AboutLicence, stated.licence.to_string()),
            fact(Phrase::AboutSource, source),
        ],
    );
    crate::bind::rows(
        &models.servers,
        window
            .server_builds()
            .into_iter()
            .map(|(name, build)| FactView { name: said(name), value: said(build.to_string()) }),
    );
    let card = window.update_card();
    let (notices, absent) = match window.carried() {
        Carried::Read { notices, open } => (
            notices
                .groups()
                .iter()
                .enumerate()
                .map(|(at, group)| {
                    let shown = *open == Some(at);
                    NoticeView {
                        name: said(group.name()),
                        what: said(group.what()),
                        licence: said(group.licence()),
                        open: shown,
                        source: if shown {
                            group.source().map(said).unwrap_or_default()
                        } else {
                            SharedString::default()
                        },
                        text: if shown { said(group.text()) } else { SharedString::default() },
                    }
                })
                .collect::<Vec<_>>(),
            SharedString::default(),
        ),
        Carried::Absent => (Vec::new(), phrase(words, Phrase::NoticesInPackage)),
        Carried::Unasked | Carried::Reading => (Vec::new(), SharedString::default()),
    };
    crate::bind::rows(&models.notices, notices);
    let line = match (window.report_refused(), window.downloaded()) {
        (true, _) => words.phrase(Phrase::ReportNotMade).into_owned(),
        (false, Some(file)) => words.say(&Sentence::ReportDownloaded(file.to_string())),
        (false, None) => words.phrase(Phrase::ClientDebugReportLine).into_owned(),
    };
    AboutView {
        client_heading: phrase(words, Phrase::AboutClient),
        client: ModelRc::from(models.client.clone()),
        free: said(words.text(Text::FreeSoftware)),
        servers_heading: phrase(words, Phrase::AboutServers),
        servers: ModelRc::from(models.servers.clone()),
        updates_heading: phrase(words, Phrase::Updates),
        updates: UpdatesView {
            line: said(words.say(&card.line)),
            button: card
                .button
                .map(|button| match button {
                    UpdateButton::Check => phrase(words, Phrase::CheckForUpdates),
                    UpdateButton::Restart => phrase(words, Phrase::UpdateRestart),
                })
                .unwrap_or_default(),
            restart: card.button == Some(UpdateButton::Restart),
            automatic_label: phrase(words, Phrase::AutoUpdate),
            automatic_note: phrase(words, Phrase::AutoUpdateHint),
            automatic: card.automatic == Some(AutoUpdate::On),
            offered: card.automatic.is_some(),
        },
        report_heading: phrase(words, Phrase::DebugReport),
        report_title: phrase(words, Phrase::ClientDebugReport),
        report_line: said(line),
        report_refused: window.report_refused(),
        report_button: phrase(words, Phrase::DownloadReport),
        built_heading: phrase(words, Phrase::BuiltWith),
        built_body: phrase(words, Phrase::BuiltWithBody),
        notices: ModelRc::from(models.notices.clone()),
        notices_absent: absent,
    }
}

/// The page's callbacks.
pub(super) fn wire(global: &Settings<'_>, send: &Send) {
    let sent = send.clone();
    global.on_about_did(move |did| {
        sent(match did {
            AboutDid::CheckUpdates => WindowMessage::Update(UpdateMessage::Check),
            AboutDid::Restart => WindowMessage::Update(UpdateMessage::Restart),
            AboutDid::AutomaticUpdates => WindowMessage::Update(UpdateMessage::ToggleAutomatic),
            AboutDid::DownloadReport => WindowMessage::Report(ReportMessage::Open),
        });
    });
    let sent = send.clone();
    global.on_notice_toggled(move |index| {
        if let Ok(at) = usize::try_from(index) {
            sent(WindowMessage::ToggleNotice(at));
        }
    });
}
