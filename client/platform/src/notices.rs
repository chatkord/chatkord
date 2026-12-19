//! Which operator's notice each server last had put away on this device, kept under the server's address: a closed
//! notice stays closed there until the server changes it, and a notice at one server says nothing about another.
//! Only a server whose notice was put away is written.

use crate::state::{change_kept, read_kept};
use crate::{Platform, Unavailable};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use terms::ServerUrl;

const FILE: &str = "notices_closed";

/// The section: each server's address, then the id of the notice put away there.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(transparent)]
struct Held(BTreeMap<String, String>);

impl crate::kept::Section for Held {
    const NAME: &'static str = FILE;
    const FORMAT: u32 = 1;
}

/// Every notice put away, by the address of the server that set it; none where nothing was kept or the file cannot
/// be read.
pub async fn kept(platform: &Platform) -> BTreeMap<String, String> {
    read_kept::<Held>(platform).await.0
}

/// Keeps `id` as the notice put away at `server`, in place of the one kept before.
pub async fn keep(platform: &Platform, server: ServerUrl, id: String) -> Result<(), Unavailable> {
    change_kept::<Held, _>(platform, move |held| {
        held.0.insert(server.as_str().to_owned(), id.clone());
    })
    .await
}

/// Forgets the notice put away at `server`, a server this device no longer keeps.
pub async fn forget(platform: &Platform, server: ServerUrl) -> Result<(), Unavailable> {
    change_kept::<Held, _>(platform, move |held| {
        held.0.remove(server.as_str());
    })
    .await
}
