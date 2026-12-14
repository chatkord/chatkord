//! Server settings › About, an admin's: the server's release and protocol, which the place holds from its greeting,
//! the facts of how it is hosted, and the server's debug report, asked for here.

use crate::client_report::{Download, ReportMessage};
use crate::hosting::{self, HostingForm};
use crate::server_report::{self, ServerReport};
use proto::chatkord_v1::ServerHosting;
use terms::LinkError;

/// The page, open.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ServerAbout {
    pub(crate) report: ServerReport,
    /// The hosting facts.
    pub(crate) hosting: HostingForm,
}

/// What a person does on the page.
#[derive(Clone, Debug)]
pub enum Message {
    /// Something done with the server's debug report: its Download, and the dialog that lists it.
    Report(ReportMessage),
    /// Something done in the hosting form.
    Hosting(hosting::Message),
}

/// What the page asks: of the server its debug report, and of the system where to save one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Ask {
    ServerReport,
    SaveReport(Download),
    Hosting(hosting::Ask),
}

impl ServerAbout {
    /// The server's debug report: the card's line and button, and the dialog that lists it.
    pub fn report(&self) -> &ServerReport {
        &self.report
    }

    /// The hosting form.
    pub fn hosting(&self) -> &HostingForm {
        &self.hosting
    }

    /// The server's answer to asking how it is hosted.
    pub(crate) fn hosting_listed(&mut self, answer: &Result<ServerHosting, LinkError>) {
        self.hosting.loaded(answer);
    }

    /// What leaving the page saves: every hosting field typed and not yet sent, together.
    pub(crate) fn left(&mut self) -> Option<Ask> {
        self.hosting.left().map(Ask::Hosting)
    }

    pub(crate) fn update(&mut self, message: Message) -> Option<Ask> {
        match message {
            Message::Hosting(message) => self.hosting.update(message).map(Ask::Hosting),
            Message::Report(message) => self.report.update(message).map(|asked| match asked {
                server_report::Ask::Report => Ask::ServerReport,
                server_report::Ask::Save(download) => Ask::SaveReport(download),
            }),
        }
    }
}
