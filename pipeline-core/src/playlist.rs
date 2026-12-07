use chrono::NaiveDate;
use url::Url;

use crate::{Channel, PlatformId};

/// A tab of a channel page listing videos of a specific kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChannelTab {
    /// Regular videos
    Videos,
    /// Short videos
    Shorts,
    /// Livestreams, including past ones
    Live,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlaylistId {
    pub id: String,
    pub platform: PlatformId,
}

/// A playlist as listed on a channel page.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Playlist {
    pub id: PlaylistId,
    pub name: String,
    pub thumbnail: Option<Url>,
    pub video_count: Option<u64>,
    pub channel: Option<Channel>,
}

/// Additional information about a channel, as shown on its "About" page.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChannelAbout {
    pub description: Option<String>,
    pub video_count: Option<u64>,
    pub view_count: Option<u64>,
    pub created: Option<NaiveDate>,
    /// ISO 3166-1 alpha-2 country code, e.g. `DE`
    pub country: Option<String>,
    /// Links to other websites as pairs of title and URL
    pub links: Vec<(String, String)>,
}
