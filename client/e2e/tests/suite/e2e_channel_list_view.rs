//! The channel list's view over the real wire: a fold one device makes is kept for the account, told to its other
//! device, read on the next sign-in, and never undone by a device that did not change it.

use crate::common::{PASSWORD, Server, registered, told, within};
use link::{Link, Trust};
use proto::chatkord_v1::{
    ChannelListView, ChannelsList, ErrorCode, Feature, GetChannelListView, SetChannelListView, event,
};
use terms::{Secret, ServerUrl};

mod server {
    use super::*;

    fn fold(categories: &[&str]) -> SetChannelListView {
        SetChannelListView { fold: categories.iter().map(|id| (*id).to_owned()).collect(), ..Default::default() }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_fold_is_kept_for_the_account_and_told_to_its_other_device() {
        let (server, invites) = Server::start("e2e_list_view", 1).await;
        let (ada, _events, _) = within("Ada registers", registered(&server.url(), "ada", &invites[0])).await;
        assert!(ada.features().contains(&Feature::ChannelListView), "the server offers the view");
        let listed = within("Ada lists the channels", ada.ask(ChannelsList {})).await.expect("listed");
        let category = listed.categories.first().expect("a category").category_id.clone();

        let url = ServerUrl::parse(&server.url()).expect("a loopback address");
        let (other, mut other_events) = Link::connect(&url, &Trust::system(), "e2e", "test").await.expect("connected");
        other.sign_in_with_password("ada", &Secret::new(PASSWORD.into())).await.expect("signed in again");
        let held = within("the other device reads", other.ask(GetChannelListView {})).await.expect("read");
        assert_eq!(held, ChannelListView::default(), "nothing is folded until it is");

        let kept = within("Ada folds", ada.ask(fold(&[&category]))).await.expect("folded");
        assert_eq!(kept.folded, std::slice::from_ref(&category));
        let told = told(&mut other_events, |kind| matches!(kind, event::Kind::ChannelListViewChanged(_))).await;
        let event::Kind::ChannelListViewChanged(changed) = told else { panic!("asked for this kind") };
        assert_eq!(
            changed.view.expect("the view").folded,
            std::slice::from_ref(&category),
            "told whole to the other device"
        );

        let again = SetChannelListView { hide_muted: Some(true), ..Default::default() };
        let kept = within("the other device hides muted", other.ask(again)).await.expect("kept");
        assert_eq!((kept.folded, kept.hide_muted), (vec![category], true), "a change names only what it changes");
        drop(server);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_category_that_is_not_there_is_refused_and_changes_nothing() {
        let (server, invites) = Server::start("e2e_list_view_refused", 1).await;
        let (ada, _events, _) = within("Ada registers", registered(&server.url(), "ada", &invites[0])).await;
        let refused = within("Ada folds nothing real", ada.ask(fold(&["nowhere"]))).await.expect_err("refused");
        assert!(matches!(refused, terms::LinkError::Refused(ErrorCode::InvalidRequest)), "{refused:?}");
        let held = within("Ada reads", ada.ask(GetChannelListView {})).await.expect("read");
        assert_eq!(held, ChannelListView::default());
        drop(server);
    }
}
