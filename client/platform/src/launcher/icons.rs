//! Plasma's icon loader keeps every icon it has read, in memory and in its own cache, until it is told on the session
//! bus that icons changed, as its icon settings tell it; a desktop without that loader hears a signal nobody reads.

use crate::Unavailable;
use zbus::Connection;

/// Where the loader listens.
const PATH: &str = "/KIconLoader";
/// The loader's interface.
const INTERFACE: &str = "org.kde.KIconLoader";
/// The signal that has it read every icon again.
const CHANGED: &str = "iconChanged";
/// The icon group named, the desktop's; whichever is named, the loader reads every icon again.
const GROUP: i32 = 0;

/// Tells the desktop's icon loader on the session bus that the icons it read changed. Blocking.
pub(super) fn changed() -> Result<(), Unavailable> {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_| Unavailable)?;
    runtime.block_on(async {
        let bus = Connection::session().await.map_err(|_| Unavailable)?;
        tell(&bus).await.map_err(|_| Unavailable)
    })
}

async fn tell(bus: &Connection) -> zbus::Result<()> {
    bus.emit_signal(None::<&str>, PATH, INTERFACE, CHANGED, &(GROUP,)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::StreamExt;
    use zbus::connection::Builder;

    #[tokio::test]
    async fn the_loader_is_told_as_its_own_settings_tell_it() {
        let (ours, theirs) = std::os::unix::net::UnixStream::pair().unwrap();
        let (ours, theirs) = futures_util::try_join!(
            Builder::async_io_unix_stream(ours).server(zbus::Guid::generate()).unwrap().p2p().build(),
            Builder::async_io_unix_stream(theirs).p2p().build(),
        )
        .unwrap();
        let mut heard = zbus::MessageStream::from(&theirs);
        tell(&ours).await.unwrap();
        let signal = heard.next().await.unwrap().unwrap();
        let header = signal.header();
        assert_eq!(header.message_type(), zbus::message::Type::Signal);
        assert_eq!(header.path().map(|path| path.as_str()), Some("/KIconLoader"));
        assert_eq!(header.interface().map(|name| name.as_str()), Some("org.kde.KIconLoader"));
        assert_eq!(header.member().map(|name| name.as_str()), Some("iconChanged"));
        assert_eq!(signal.body().deserialize::<i32>().unwrap(), 0);
    }
}
