//! The order of the rail's servers on this device, and the folders that gather some of them: one list of entries, each a
//! server or a folder of servers. A folder gathers servers that are separate installs, so no one server can keep it;
//! the device does.

use proto::rules::Colour;
use terms::ServerUrl;

/// The most a folder's name may hold, in characters.
pub const FOLDER_NAME_MOST: usize = 100;

/// Why a change to a folder was not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// No folder has that id.
    NoSuchFolder,
    /// The name is longer than [`FOLDER_NAME_MOST`] characters.
    NameTooLong,
}

/// A folder, told apart from the others on this device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FolderId(u64);

impl FolderId {
    /// The folder a file called `number`.
    pub const fn new(number: u64) -> FolderId {
        FolderId(number)
    }

    /// The number a file keeps it under.
    pub const fn number(self) -> u64 {
        self.0
    }
}

/// Servers gathered under one tile of the rail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    /// Which it is.
    pub id: FolderId,
    /// What the person called it; none while it has no name of its own.
    pub name: Option<String>,
    /// The colour the person chose; none for the theme's.
    pub colour: Option<Colour>,
    /// Its servers are listed under its head.
    pub open: bool,
    /// Its servers, in order, each in no other folder and not at the top.
    servers: Vec<ServerUrl>,
}

impl Folder {
    /// The servers it gathers, in order.
    pub fn servers(&self) -> &[ServerUrl] {
        &self.servers
    }
}

/// One entry of the rail's order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// A server on its own.
    Server(ServerUrl),
    /// Servers gathered.
    Folder(Folder),
}

/// What a drop is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// A server's tile, at the top or inside a folder.
    Server(ServerUrl),
    /// A folder's tile or head.
    Folder(FolderId),
}

/// Where on its target a drop lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    /// Just above it.
    Before,
    /// Just below it.
    After,
    /// On it: a server makes a folder with it or joins the folder.
    Onto,
}

/// The rail's order: every entry, top to bottom.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Arrangement {
    entries: Vec<Entry>,
}

impl Arrangement {
    /// The order `entries` give: a server listed twice stays where it is first, a folder left with none goes, and a
    /// folder number used twice is the first's alone.
    pub fn new(entries: impl IntoIterator<Item = Entry>) -> Arrangement {
        let mut seen: Vec<ServerUrl> = Vec::new();
        let mut folders: Vec<FolderId> = Vec::new();
        let mut kept = Vec::new();
        for entry in entries {
            match entry {
                Entry::Server(url) => {
                    if !seen.contains(&url) {
                        seen.push(url.clone());
                        kept.push(Entry::Server(url));
                    }
                }
                Entry::Folder(mut folder) => {
                    if folders.contains(&folder.id) {
                        continue;
                    }
                    folder.servers.retain(|url| {
                        let new = !seen.contains(url);
                        if new {
                            seen.push(url.clone());
                        }
                        new
                    });
                    if !folder.servers.is_empty() {
                        folders.push(folder.id);
                        kept.push(Entry::Folder(folder));
                    }
                }
            }
        }
        Arrangement { entries: kept }
    }

    /// A folder of `servers` as the file says it.
    pub fn folder(
        id: FolderId,
        name: Option<String>,
        colour: Option<Colour>,
        open: bool,
        servers: Vec<ServerUrl>,
    ) -> Folder {
        Folder { id, name, colour, open, servers }
    }

    /// Every entry, top to bottom.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The folder `id`, if it is there.
    pub fn folder_of(&self, id: FolderId) -> Option<&Folder> {
        self.entries.iter().find_map(|entry| match entry {
            Entry::Folder(folder) if folder.id == id => Some(folder),
            _ => None,
        })
    }

    /// The folder `server` is in, if it is in one.
    pub fn folder_holding(&self, server: &ServerUrl) -> Option<&Folder> {
        self.entries.iter().find_map(|entry| match entry {
            Entry::Folder(folder) if folder.servers.contains(server) => Some(folder),
            _ => None,
        })
    }

    /// This order over the servers there are now: one this device no longer keeps is gone, a folder left with none
    /// with it, and a server not listed yet goes first, at the top, in the order it is known in.
    pub fn over(&self, known: &[ServerUrl]) -> Arrangement {
        let mut entries: Vec<Entry> = self
            .entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Server(url) => known.contains(url).then(|| Entry::Server(url.clone())),
                Entry::Folder(folder) => {
                    let servers: Vec<ServerUrl> =
                        folder.servers.iter().filter(|url| known.contains(*url)).cloned().collect();
                    (!servers.is_empty()).then(|| Entry::Folder(Folder { servers, ..folder.clone() }))
                }
            })
            .collect();
        let listed = |url: &ServerUrl, entries: &[Entry]| {
            entries.iter().any(|entry| match entry {
                Entry::Server(held) => held == url,
                Entry::Folder(folder) => folder.servers.contains(url),
            })
        };
        let new: Vec<Entry> =
            known.iter().filter(|url| !listed(url, &entries)).map(|url| Entry::Server(url.clone())).collect();
        entries.splice(0..0, new);
        Arrangement { entries }
    }

    /// The servers in the order the rail lists them, a folder's own after its head.
    pub fn servers(&self) -> Vec<&ServerUrl> {
        self.entries
            .iter()
            .flat_map(|entry| match entry {
                Entry::Server(url) => vec![url],
                Entry::Folder(folder) => folder.servers.iter().collect(),
            })
            .collect()
    }

    fn next_id(&self) -> FolderId {
        let most = self
            .entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Folder(folder) => Some(folder.id.0),
                Entry::Server(_) => None,
            })
            .max();
        FolderId(most.map_or(0, |most| most.saturating_add(1)))
    }

    /// This order with the folder `id` opened or closed; none where there is no such folder.
    pub fn toggled(&self, id: FolderId) -> Option<Arrangement> {
        let mut next = self.clone();
        let Some(Entry::Folder(folder)) =
            next.entries.iter_mut().find(|entry| matches!(entry, Entry::Folder(folder) if folder.id == id))
        else {
            return None;
        };
        folder.open = !folder.open;
        Some(next)
    }

    /// This order with the folder `id` named `name`; a blank name is none, so the folder is called by its servers again.
    /// A name past [`FOLDER_NAME_MOST`] characters is refused, never cut.
    pub fn renamed(&self, id: FolderId, name: &str) -> Result<Arrangement, Refused> {
        let name = name.trim();
        if name.chars().count() > FOLDER_NAME_MOST {
            return Err(Refused::NameTooLong);
        }
        let mut next = self.clone();
        let folder = next.folder_mut(id).ok_or(Refused::NoSuchFolder)?;
        folder.name = (!name.is_empty()).then(|| name.to_owned());
        Ok(next)
    }

    /// This order with the folder `id` in `colour`, or in the theme's with none.
    pub fn recoloured(&self, id: FolderId, colour: Option<Colour>) -> Result<Arrangement, Refused> {
        let mut next = self.clone();
        next.folder_mut(id).ok_or(Refused::NoSuchFolder)?.colour = colour;
        Ok(next)
    }

    /// This order without the folder `id`, its servers left in its place.
    pub fn removed(&self, id: FolderId) -> Result<Arrangement, Refused> {
        let at = self
            .entries
            .iter()
            .position(|entry| matches!(entry, Entry::Folder(folder) if folder.id == id))
            .ok_or(Refused::NoSuchFolder)?;
        let mut next = self.clone();
        let Entry::Folder(folder) = next.entries.remove(at) else {
            return Err(Refused::NoSuchFolder);
        };
        next.entries.splice(at..at, folder.servers.into_iter().map(Entry::Server));
        Ok(next)
    }

    /// This order with `server` dropped at `edge` of `target`; none where it changes nothing, as on itself or just
    /// where it already is.
    ///
    /// A server dropped onto a server at the top makes a folder of the two in the target's place; onto one inside a
    /// folder, or onto a folder, it joins that folder. Beside a server inside a folder it lands in the folder, beside
    /// one at the top at the top. A folder left with none goes.
    pub fn dropped(&self, server: &ServerUrl, target: &Target, edge: Edge) -> Option<Arrangement> {
        if *target == Target::Server(server.clone()) {
            return None;
        }
        let mut next = self.clone();
        next.take(server)?;
        let placed = match (target, edge) {
            (Target::Server(over), Edge::Onto) => match next.folder_holding_mut(over) {
                Some(folder) => {
                    let at = folder.servers.iter().position(|url| url == over)? + 1;
                    folder.servers.insert(at, server.clone());
                    true
                }
                None => {
                    let at = next.top_of(&Target::Server(over.clone()))?;
                    let id = next.next_id();
                    let folder = Folder {
                        id,
                        name: None,
                        colour: None,
                        open: false,
                        servers: vec![over.clone(), server.clone()],
                    };
                    next.entries[at] = Entry::Folder(folder);
                    true
                }
            },
            (Target::Folder(id), Edge::Onto) => match next.folder_mut(*id) {
                Some(folder) => {
                    folder.servers.push(server.clone());
                    true
                }
                None => false,
            },
            (Target::Server(beside), edge) => match next.folder_holding_mut(beside) {
                Some(folder) => {
                    let at = folder.servers.iter().position(|url| url == beside)?;
                    folder.servers.insert(at + usize::from(edge == Edge::After), server.clone());
                    true
                }
                None => {
                    let at = next.top_of(target)?;
                    next.entries.insert(at + usize::from(edge == Edge::After), Entry::Server(server.clone()));
                    true
                }
            },
            (Target::Folder(_), edge) => match next.top_of(target) {
                Some(at) => {
                    next.entries.insert(at + usize::from(edge == Edge::After), Entry::Server(server.clone()));
                    true
                }
                None => false,
            },
        };
        (placed && next != *self).then_some(next)
    }

    /// This order with the folder `id` dropped at `edge` of `target`, at the top; none where it changes nothing. A
    /// folder is not put into another.
    pub fn folder_dropped(&self, id: FolderId, target: &Target, edge: Edge) -> Option<Arrangement> {
        if edge == Edge::Onto || *target == Target::Folder(id) {
            return None;
        }
        let mut next = self.clone();
        let from = next.entries.iter().position(|entry| matches!(entry, Entry::Folder(folder) if folder.id == id))?;
        let moved = next.entries.remove(from);
        // Beside a server inside a folder is beside that folder.
        let target = match target {
            Target::Server(url) => match next.folder_holding(url) {
                Some(folder) => Target::Folder(folder.id),
                None => target.clone(),
            },
            Target::Folder(_) => target.clone(),
        };
        let at = next.top_of(&target)?;
        next.entries.insert(at + usize::from(edge == Edge::After), moved);
        (next != *self).then_some(next)
    }

    /// Takes `server` out of where it is, with its folder if it leaves it empty; none if it was nowhere.
    fn take(&mut self, server: &ServerUrl) -> Option<()> {
        let at = self.entries.iter().position(|entry| match entry {
            Entry::Server(url) => url == server,
            Entry::Folder(folder) => folder.servers.contains(server),
        })?;
        match &mut self.entries[at] {
            Entry::Server(_) => {
                self.entries.remove(at);
            }
            Entry::Folder(folder) => {
                folder.servers.retain(|url| url != server);
                if folder.servers.is_empty() {
                    self.entries.remove(at);
                }
            }
        }
        Some(())
    }

    fn top_of(&self, target: &Target) -> Option<usize> {
        self.entries.iter().position(|entry| match (entry, target) {
            (Entry::Server(url), Target::Server(over)) => url == over,
            (Entry::Folder(folder), Target::Folder(id)) => folder.id == *id,
            _ => false,
        })
    }

    fn folder_mut(&mut self, id: FolderId) -> Option<&mut Folder> {
        self.entries.iter_mut().find_map(|entry| match entry {
            Entry::Folder(folder) if folder.id == id => Some(folder),
            _ => None,
        })
    }

    fn folder_holding_mut(&mut self, server: &ServerUrl) -> Option<&mut Folder> {
        self.entries.iter_mut().find_map(|entry| match entry {
            Entry::Folder(folder) if folder.servers.contains(server) => Some(folder),
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(host: &str) -> ServerUrl {
        ServerUrl::parse(&format!("wss://{host}.example.invalid/v1")).expect("a url")
    }

    fn at_top(hosts: &[&str]) -> Arrangement {
        Arrangement::new(hosts.iter().map(|host| Entry::Server(url(host))))
    }

    fn shape(arrangement: &Arrangement) -> Vec<String> {
        arrangement
            .entries()
            .iter()
            .map(|entry| match entry {
                Entry::Server(held) => held.as_str().replace("wss://", "").replace(".example.invalid/v1", ""),
                Entry::Folder(folder) => format!(
                    "[{}]",
                    folder
                        .servers()
                        .iter()
                        .map(|held| held.as_str().replace("wss://", "").replace(".example.invalid/v1", ""))
                        .collect::<Vec<_>>()
                        .join(",")
                ),
            })
            .collect()
    }

    #[test]
    fn a_server_dropped_on_anothers_middle_makes_a_folder_of_the_two_in_the_targets_place() {
        let order = at_top(&["owls", "books", "chess"]);
        let made = order.dropped(&url("chess"), &Target::Server(url("owls")), Edge::Onto).expect("a folder");
        assert_eq!(shape(&made), ["[owls,chess]", "books"]);
        assert_eq!(made.entries().len(), 2);
    }

    #[test]
    fn a_server_dropped_on_a_folder_or_among_its_servers_joins_it_and_dragged_out_it_leaves() {
        let folder = FolderId::new(4);
        let order = Arrangement::new([
            Entry::Folder(Arrangement::folder(folder, None, None, true, vec![url("owls"), url("books")])),
            Entry::Server(url("chess")),
        ]);
        let joined = order.dropped(&url("chess"), &Target::Folder(folder), Edge::Onto).expect("joins");
        assert_eq!(shape(&joined), ["[owls,books,chess]"]);
        let among = order.dropped(&url("chess"), &Target::Server(url("owls")), Edge::After).expect("joins");
        assert_eq!(shape(&among), ["[owls,chess,books]"]);
        let out = order.dropped(&url("books"), &Target::Server(url("chess")), Edge::After).expect("leaves");
        assert_eq!(shape(&out), ["[owls]", "chess", "books"]);
    }

    #[test]
    fn the_last_server_leaving_removes_its_folder() {
        let folder = FolderId::new(0);
        let order = Arrangement::new([
            Entry::Folder(Arrangement::folder(folder, None, None, false, vec![url("owls")])),
            Entry::Server(url("chess")),
        ]);
        let out = order.dropped(&url("owls"), &Target::Server(url("chess")), Edge::After).expect("leaves");
        assert_eq!(shape(&out), ["chess", "owls"]);
        assert!(out.folder_of(folder).is_none());
    }

    #[test]
    fn a_drop_that_changes_nothing_is_none_and_a_reorder_moves_one_server() {
        let order = at_top(&["owls", "books", "chess"]);
        assert!(order.dropped(&url("owls"), &Target::Server(url("owls")), Edge::Onto).is_none());
        assert!(order.dropped(&url("books"), &Target::Server(url("owls")), Edge::After).is_none());
        assert!(order.dropped(&url("owls"), &Target::Server(url("books")), Edge::Before).is_none());
        let moved = order.dropped(&url("owls"), &Target::Server(url("chess")), Edge::After).expect("moves");
        assert_eq!(shape(&moved), ["books", "chess", "owls"]);
    }

    #[test]
    fn a_folder_is_dragged_to_reorder_and_never_into_another() {
        let (first, second) = (FolderId::new(1), FolderId::new(2));
        let order = Arrangement::new([
            Entry::Folder(Arrangement::folder(first, None, None, false, vec![url("owls"), url("books")])),
            Entry::Server(url("chess")),
            Entry::Folder(Arrangement::folder(second, None, None, false, vec![url("film")])),
        ]);
        let moved = order.folder_dropped(first, &Target::Folder(second), Edge::After).expect("moves");
        assert_eq!(shape(&moved), ["chess", "[film]", "[owls,books]"]);
        assert!(order.folder_dropped(first, &Target::Folder(second), Edge::Onto).is_none());
        let beside = order.folder_dropped(second, &Target::Server(url("owls")), Edge::Before).expect("moves");
        assert_eq!(shape(&beside), ["[film]", "[owls,books]", "chess"]);
    }

    #[test]
    fn a_new_folder_is_numbered_past_every_one_there_is_and_a_drop_below_an_open_one_lands_after_it() {
        let folder = FolderId::new(7);
        let order = Arrangement::new([
            Entry::Folder(Arrangement::folder(folder, None, None, true, vec![url("owls")])),
            Entry::Server(url("books")),
            Entry::Server(url("chess")),
        ]);
        let made = order.dropped(&url("chess"), &Target::Server(url("books")), Edge::Onto).expect("a folder");
        assert!(made.folder_of(FolderId::new(8)).is_some());
        let after = order.dropped(&url("chess"), &Target::Folder(folder), Edge::After).expect("moves");
        assert_eq!(shape(&after), ["[owls]", "chess", "books"]);
    }

    #[test]
    fn the_order_over_the_servers_known_drops_the_gone_lists_the_new_and_keeps_the_rest() {
        let folder = FolderId::new(0);
        let order = Arrangement::new([
            Entry::Folder(Arrangement::folder(folder, None, None, true, vec![url("owls"), url("gone")])),
            Entry::Server(url("books")),
            Entry::Server(url("also-gone")),
        ]);
        let known = [url("books"), url("owls"), url("chess")];
        assert_eq!(shape(&order.over(&known)), ["chess", "[owls]", "books"]);
        let alone =
            Arrangement::new([Entry::Folder(Arrangement::folder(folder, None, None, false, vec![url("gone")]))]);
        assert_eq!(shape(&alone.over(&known)), ["books", "owls", "chess"]);
    }

    #[test]
    fn a_newly_joined_server_is_listed_first_not_last() {
        let order = at_top(&["owls", "books"]);
        let known = [url("owls"), url("books"), url("chess")];
        assert_eq!(shape(&order.over(&known)), ["chess", "owls", "books"]);
        assert_eq!(shape(&Arrangement::default().over(&known)), ["owls", "books", "chess"]);
    }

    #[test]
    fn a_folder_is_renamed_recoloured_and_removed_leaving_its_servers_in_its_place() {
        let folder = FolderId::new(3);
        let order = Arrangement::new([
            Entry::Server(url("chess")),
            Entry::Folder(Arrangement::folder(folder, None, None, true, vec![url("owls"), url("books")])),
            Entry::Server(url("film")),
        ]);
        let named = order.renamed(folder, "  Birds  ").expect("renamed");
        assert_eq!(named.folder_of(folder).and_then(|f| f.name.as_deref()), Some("Birds"));
        let blank = named.renamed(folder, "   ").expect("renamed");
        assert_eq!(blank.folder_of(folder).and_then(|f| f.name.clone()), None);
        let red = Colour::parse("#ff0000").expect("a colour");
        let tinted = order.recoloured(folder, Some(red)).expect("recoloured");
        assert_eq!(tinted.folder_of(folder).and_then(|f| f.colour), Some(red));
        assert_eq!(tinted.recoloured(folder, None).expect("cleared").folder_of(folder).and_then(|f| f.colour), None);
        let gone = order.removed(folder).expect("removed");
        assert_eq!(shape(&gone), ["chess", "owls", "books", "film"]);
        assert!(gone.folder_of(folder).is_none());
        let other = FolderId::new(9);
        assert_eq!(order.renamed(other, "x"), Err(Refused::NoSuchFolder));
        assert_eq!(order.recoloured(other, None), Err(Refused::NoSuchFolder));
        assert_eq!(order.removed(other), Err(Refused::NoSuchFolder));
    }

    #[test]
    fn a_name_past_the_most_is_refused_not_cut() {
        let folder = FolderId::new(0);
        let order =
            Arrangement::new([Entry::Folder(Arrangement::folder(folder, None, None, false, vec![url("owls")]))]);
        assert!(order.renamed(folder, &"a".repeat(FOLDER_NAME_MOST)).is_ok());
        assert_eq!(order.renamed(folder, &"a".repeat(FOLDER_NAME_MOST + 1)), Err(Refused::NameTooLong));
    }

    #[test]
    fn a_server_listed_twice_stays_at_its_first_and_a_folder_with_none_is_not_kept() {
        let order = Arrangement::new([
            Entry::Server(url("owls")),
            Entry::Folder(Arrangement::folder(FolderId::new(0), None, None, false, vec![url("owls"), url("books")])),
            Entry::Folder(Arrangement::folder(FolderId::new(1), None, None, false, Vec::new())),
        ]);
        assert_eq!(shape(&order), ["owls", "[books]"]);
        assert_eq!(
            order.toggled(FolderId::new(0)).and_then(|open| open.folder_of(FolderId::new(0)).map(|f| f.open)),
            Some(true)
        );
        assert!(order.toggled(FolderId::new(9)).is_none());
    }
}
