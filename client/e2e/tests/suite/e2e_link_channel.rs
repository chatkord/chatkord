//! A link channel over the real wire: the server offers them, its owner makes one, and the list another member reads
//! holds it with its address.

use crate::common::{Server, registered, within};
use proto::chatkord_v1::{ChannelCreate, ChannelKind, ChannelsList, Feature};

const ADDRESS: &str = "https://example.invalid/docs";

mod server {
    use super::*;

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_link_channel_made_by_the_owner_is_listed_with_its_address() {
        let (server, invites) = Server::start("e2e_link", 1).await;
        let (owner, _owner_events, _) =
            within("the owner registers", registered(&server.url(), "cy", &server.owner_code())).await;
        assert!(owner.features().contains(&Feature::LinkChannels), "the server offers link channels");
        let listed = within("the owner lists the channels", owner.ask(ChannelsList {})).await.expect("listed");
        let category = listed.categories.into_iter().next().expect("a category").category_id;
        let create = ChannelCreate {
            kind: ChannelKind::WebLink.into(),
            name: "docs".into(),
            category_id: category,
            access: None,
            role_id: None,
            url: Some(ADDRESS.into()),
        };
        within("the owner makes a link channel", owner.ask(create)).await.expect("made");

        let (bea, _bea_events, _) = within("Bea registers", registered(&server.url(), "bea", &invites[0])).await;
        let summary = within("Bea lists the channels", bea.ask(ChannelsList {})).await.expect("listed");
        let list = screens::listed(&summary);
        let docs = list.links.iter().find(|channel| channel.name == "docs").expect("the link channel is listed");
        assert_eq!(docs.url.as_str(), ADDRESS);
        assert!(list.text.iter().all(|channel| channel.id != docs.id), "it is no text channel");
        drop(server);
    }
}
