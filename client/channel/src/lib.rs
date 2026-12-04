//! Which channel this build is, and every name it goes by. Chosen once at build time (`CHATKORD_CHANNEL`: `stable`,
//! the default, or `dev`) from `channels/<channel>.env`, which the packaging scripts source too: a dev build is an
//! app of its own beside the stable one, its data, sign-ins, install and update feed apart.

#![forbid(unsafe_code)]

mod repository;

pub use repository::Repository;

/// A build's channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Channel {
    /// The releases from `main`.
    Stable,
    /// The dev releases from `develop`, installed beside the stable app.
    Dev,
}

/// The names a build goes by, all from its channel's file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    /// Its channel.
    pub channel: Channel,
    /// The id of the app: its app id, desktop entry and icon name, its folders, its keyring service. Lowercase
    /// ASCII letters, digits and `-`.
    pub id: &'static str,
    /// The name a person sees: the window's title, the installed app's name. Letters, digits and spaces.
    pub product: &'static str,
    /// The stem of its package files and of its Windows executable: letters, digits and `-`, no space.
    pub file: &'static str,
    /// Windows' application user model id, which groups its windows, shortcut and notifications.
    pub app_user_model_id: &'static str,
    /// The file beside `client/update/Cargo.toml` holding the public key its updates are signed by.
    pub update_key: &'static str,
    /// Where its releases' update files are under the repository: `CHANNEL_FEED`.
    pub feed: &'static str,
}

/// This build's names.
pub const THIS: Identity = include!(concat!(env!("OUT_DIR"), "/identity.rs"));

/// The public repository this build was made from, stamped at build (`CHATKORD_REPOSITORY`): every address of the
/// project is derived from it. A local build has none.
pub const REPOSITORY: Option<Repository> = include!(concat!(env!("OUT_DIR"), "/repository.rs"));

impl Repository {
    /// The update feed of this build's channel: `{address}/{feed}`.
    pub fn feed(self) -> String {
        format!("{}/{}", self.address(), THIS.feed)
    }
}

#[cfg(test)]
mod names;

#[cfg(test)]
mod tests {
    use super::names::{NAMES, read};
    use super::{Repository, THIS};

    fn channel(file: &str) -> std::collections::BTreeMap<&'static str, String> {
        read(&std::fs::read_to_string(format!("{}/channels/{file}", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap()
    }

    #[test]
    fn the_two_channels_share_no_name_so_their_installs_never_meet() {
        let (stable, dev) = (channel("stable.env"), channel("dev.env"));
        for name in NAMES {
            assert_ne!(stable[name], dev[name], "{name} is the same in both channels");
        }
    }

    #[test]
    fn a_file_missing_repeating_or_inventing_a_name_is_refused() {
        let whole = std::fs::read_to_string(format!("{}/channels/dev.env", env!("CARGO_MANIFEST_DIR"))).unwrap();
        assert!(read(&whole).is_ok());
        let missing: String =
            whole.lines().filter(|line| !line.starts_with("CHANNEL_FEED=")).map(|l| format!("{l}\n")).collect();
        assert!(read(&missing).unwrap_err().contains("CHANNEL_FEED"));
        assert!(read(&format!("{whole}CHANNEL_ID=again\n")).unwrap_err().contains("twice"));
        assert!(read(&format!("{whole}CHANNEL_COLOUR=amber\n")).unwrap_err().contains("unknown"));
        assert!(read(&whole.replace("'Chatkord Dev'", "'Chatkord $HOME'")).is_err());
        assert!(
            read(&whole.replace("CHANNEL_ID=chatkord-dev", "CHANNEL_ID=Chatkord Dev"))
                .unwrap_err()
                .contains("character")
        );
    }

    #[test]
    fn this_build_is_the_channel_it_was_given() {
        let expected = match std::env::var("CHATKORD_CHANNEL").as_deref() {
            Ok("dev") => super::Channel::Dev,
            _ => super::Channel::Stable,
        };
        assert_eq!(super::THIS.channel, expected);
    }

    #[test]
    fn every_project_address_is_derived_from_the_repository() {
        let repository = Repository::parse("https://example.invalid/o/r").unwrap();
        assert_eq!(repository.address(), "https://example.invalid/o/r");
        assert_eq!(repository.release_notes("1.2.3"), "https://example.invalid/o/r/releases/tag/v1.2.3");
        assert_eq!(repository.issues(), "https://example.invalid/o/r/issues");
        assert_eq!(repository.feed(), format!("https://example.invalid/o/r/{}", THIS.feed));
    }

    #[test]
    fn an_address_out_of_shape_is_no_repository() {
        for at in [
            "https://example.invalid/o/r/",
            "http://example.invalid/o/r",
            "https://example.invalid/o /r",
            "https://example.invalid/o/r?x=1",
            "https://example.invalid/o/r#top",
            "https://",
            "https:///o/r",
        ] {
            assert_eq!(Repository::parse(at), None, "{at}");
        }
    }
}
