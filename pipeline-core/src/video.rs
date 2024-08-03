use chrono::{DateTime, TimeDelta, Utc};
use url::Url;

use crate::Channel;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VideoId {
    pub id: String,
    pub platform: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Video {
    pub id: VideoId,
    pub playable_url: Url,

    pub uploader: Channel,

    pub title: String,
    pub uploaded: DateTime<Utc>,
    pub duration: Option<TimeDelta>,
    pub thumbnail: Option<Url>,
}

pub struct AdditionalVideoData {
    pub description: Option<String>,
    pub views: Option<u64>,
    pub likes: Option<u64>,
    pub dislikes: Option<u64>,
    pub is_live: Option<bool>,
}
