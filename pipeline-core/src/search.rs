use crate::{Channel, Video};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[allow(clippy::large_enum_variant)] // XXX: Maybe consider whether boxing is worth it.
pub enum SearchItem {
    Video(Video),
    Channel(Channel), // TODO: Playlist
}
