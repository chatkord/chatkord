//! The order of the rail's servers and the folders that gather some of them, kept for the next run: servers are
//! separate installs, so no one of them can keep it. A file of its own; an entry this build cannot read is passed over
//! alone, and a server it names that this device no longer keeps is dropped by the window.

use crate::state::{change_kept, read_kept};
use crate::{Platform, Unavailable};
use choices::{Arrangement, Entry, FOLDER_NAME_MOST, FolderId};
use proto::rules::Colour;
use serde::{Deserialize, Serialize};
use terms::ServerUrl;

const FILE: &str = "rail";

/// The file: the entries top to bottom, absent for none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
struct Held {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    entries: Vec<serde_json::Value>,
}

impl crate::kept::Section for Held {
    const NAME: &'static str = FILE;
    const FORMAT: u32 = 1;
}

/// One entry as the file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Written {
    Server(String),
    Folder(WrittenFolder),
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
struct WrittenFolder {
    id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    /// `#RRGGBB`; one of another shape is no colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    colour: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    open: bool,
    servers: Vec<String>,
}

impl Written {
    fn of(entry: &Entry) -> Written {
        match entry {
            Entry::Server(url) => Written::Server(url.as_str().to_owned()),
            Entry::Folder(folder) => Written::Folder(WrittenFolder {
                id: folder.id.number(),
                name: folder.name.clone(),
                colour: folder.colour.map(|colour| colour.to_string()),
                open: folder.open,
                servers: folder.servers().iter().map(|url| url.as_str().to_owned()).collect(),
            }),
        }
    }

    /// The entry it names; a server whose address does not parse is passed over, and a name past the most is none.
    fn read(self) -> Option<Entry> {
        match self {
            Written::Server(url) => ServerUrl::parse(&url).ok().map(Entry::Server),
            Written::Folder(folder) => {
                let servers: Vec<ServerUrl> =
                    folder.servers.iter().filter_map(|url| ServerUrl::parse(url).ok()).collect();
                let name =
                    folder.name.filter(|name| !name.trim().is_empty() && name.chars().count() <= FOLDER_NAME_MOST);
                let colour = folder.colour.and_then(|colour| Colour::parse(&colour).ok());
                Some(Entry::Folder(Arrangement::folder(FolderId::new(folder.id), name, colour, folder.open, servers)))
            }
        }
    }
}

impl Held {
    fn arrangement(self) -> Arrangement {
        Arrangement::new(
            self.entries
                .into_iter()
                .filter_map(|written| serde_json::from_value::<Written>(written).ok())
                .filter_map(Written::read),
        )
    }

    fn of(arrangement: &Arrangement) -> Held {
        Held {
            entries: arrangement
                .entries()
                .iter()
                .filter_map(|entry| serde_json::to_value(Written::of(entry)).ok())
                .collect(),
        }
    }
}

/// The rail's order as the last run left it; none where nothing was kept.
pub async fn kept(platform: &Platform) -> Arrangement {
    read_kept::<Held>(platform).await.arrangement()
}

/// Keeps `arrangement` for the next run.
pub async fn keep(platform: &Platform, arrangement: Arrangement) -> Result<(), Unavailable> {
    change_kept::<Held, _>(platform, move |held| *held = Held::of(&arrangement)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{kept_text_in, raw_kept_in, read_kept_in, write_kept_in};
    use tier::Scratch;

    fn url(host: &str) -> ServerUrl {
        ServerUrl::parse(&format!("wss://{host}.example.invalid/v1")).expect("a url")
    }

    fn gathered() -> Arrangement {
        Arrangement::new([
            Entry::Server(url("owls")),
            Entry::Folder(Arrangement::folder(
                FolderId::new(3),
                Some("Clubs".to_owned()),
                Some(Colour::new(0x41, 0x3C, 0xDD)),
                true,
                vec![url("books"), url("chess")],
            )),
            Entry::Folder(Arrangement::folder(FolderId::new(4), None, None, false, vec![url("film")])),
        ])
    }

    #[test]
    fn the_order_folders_and_which_are_open_read_back_as_written() {
        let folder = Scratch::new("rail-round");
        write_kept_in(&folder, &Held::of(&gathered())).unwrap();
        assert_eq!(read_kept_in::<Held>(&folder).arrangement(), gathered());
        write_kept_in(&folder, &Held::of(&Arrangement::default())).unwrap();
        assert_eq!(kept_text_in::<Held>(&folder), "{}");
    }

    #[test]
    fn an_entry_this_build_cannot_read_is_passed_over_and_leaves_the_rest() {
        let folder = Scratch::new("rail-odd");
        let odd = r#"{"entries":[{"server":"not a url"},7,{"server":"wss://owls.example.invalid/v1"},
            {"folder":{"id":2,"name":"","colour":"blue","servers":["wss://books.example.invalid/v1","x"]}},
            {"folder":{"id":5,"servers":[]}}]}"#;
        raw_kept_in::<Held>(&folder, odd).unwrap();
        let read = read_kept_in::<Held>(&folder).arrangement();
        let expected = Arrangement::new([
            Entry::Server(url("owls")),
            Entry::Folder(Arrangement::folder(FolderId::new(2), None, None, false, vec![url("books")])),
        ]);
        assert_eq!(read, expected);
    }
}
