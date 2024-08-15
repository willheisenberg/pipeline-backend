mod channel;
mod error;
mod provider;
mod search;
mod stream;
mod video;

pub use channel::{Channel, ChannelId};
pub use error::Error;
pub use provider::{PlatformId, Provider};
pub use search::SearchItem;
pub use stream::{
    merge_search_streams, merge_video_streams, SearchStream, SearchStreamResult,
    VideoFetcherStream, VideoFetcherStreamResult,
};
pub use video::{Video, VideoId};
