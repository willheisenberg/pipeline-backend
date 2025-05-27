use chrono::{DateTime, TimeDelta, Utc};
use url::Url;

use crate::{Channel, PlatformId};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VideoId {
    pub id: String,
    pub platform: PlatformId,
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

    pub description: Option<String>,
    pub views: Option<u64>,
    pub likes: Option<u64>,
    pub dislikes: Option<u64>,
    pub is_live: Option<bool>,
    pub requires_payment: Option<bool>,
}

impl Video {
    pub fn merge(self, other: Video) -> Self {
        Self {
            id: other.id,
            playable_url: other.playable_url,
            uploader: self.uploader.merge(other.uploader),
            title: other.title,
            uploaded: other.uploaded,
            duration: other.duration.or(self.duration),
            thumbnail: other.thumbnail.or(self.thumbnail),
            description: other.description.or(self.description),
            views: other.views.or(self.views),
            likes: other.likes.or(self.likes),
            dislikes: other.dislikes.or(self.dislikes),
            is_live: other.is_live.or(self.is_live),
            requires_payment: other.requires_payment.or(self.requires_payment),
        }
    }
}
