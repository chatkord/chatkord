//! Settings › Licenses: this build's facts and the projects it is built with.

use super::{phrase, said};
use crate::{FactView, LicencesView, NoticeView, Send, Settings};
use screens::{Carried, Origin, Window, WindowMessage};
use slint::{ModelRc, SharedString, VecModel};
use std::rc::Rc;
use words::{Phrase, Sentence, Text};

/// The page's lists, whose rows change one by one.
pub(super) struct Models {
    client: Rc<VecModel<FactView>>,
    notices: Rc<VecModel<NoticeView>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models { client: Rc::new(VecModel::default()), notices: Rc::new(VecModel::default()) }
    }
}

/// What the page's parts show for `window`.
pub(super) fn view(window: &Window, models: &Models) -> LicencesView {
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
    LicencesView {
        client: ModelRc::from(models.client.clone()),
        free: said(words.text(Text::FreeSoftware)),
        notices: ModelRc::from(models.notices.clone()),
        notices_absent: absent,
    }
}

/// The page's callback.
pub(super) fn wire(global: &Settings<'_>, send: &Send) {
    let sent = send.clone();
    global.on_notice_toggled(move |index| {
        if let Ok(at) = usize::try_from(index) {
            sent(WindowMessage::ToggleNotice(at));
        }
    });
}
