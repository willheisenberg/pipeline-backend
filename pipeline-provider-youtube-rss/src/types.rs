use chrono::{DateTime, Utc};
use serde::Deserialize;
use url::Url;

#[derive(Deserialize)]
pub(crate) struct Feed {
    #[serde(rename = "yt:channelId")]
    pub(crate) channel_id: String,
    pub(crate) author: Author,
    #[serde(rename = "entry")]
    pub(crate) entries: Vec<Entry>,
}

#[derive(Deserialize)]
pub(crate) struct Author {
    pub(crate) name: String,
}

#[derive(Deserialize)]
pub(crate) struct Entry {
    #[serde(rename = "yt:videoId")]
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) link: Link,
    #[serde(with = "crate::serde::rfc3339")]
    pub(crate) published: DateTime<Utc>,
    #[serde(rename = "media:group")]
    pub(crate) media_group: MediaGroup,
}

#[derive(Deserialize)]
pub(crate) struct Link {
    #[serde(rename = "@href")]
    pub(crate) href: Url,
}

#[derive(Deserialize)]
pub(crate) struct MediaGroup {
    #[serde(rename = "media:thumbnail")]
    pub(crate) thumbnail: Thumbnail,
    #[serde(rename = "media:description")]
    pub(crate) description: String,
    #[serde(rename = "media:community")]
    pub(crate) media_community: MediaCommunity,
}

#[derive(Deserialize)]
pub(crate) struct Thumbnail {
    #[serde(rename = "@url")]
    pub(crate) url: Url,
}

#[derive(Deserialize)]
pub(crate) struct MediaCommunity {
    #[serde(rename = "media:starRating")]
    pub(crate) star_rating: StarRating,
    #[serde(rename = "media:statistics")]
    pub(crate) statistics: Statistics,
}

#[derive(Deserialize)]
pub(crate) struct StarRating {
    #[serde(rename = "@count")]
    pub(crate) count: u64,
}

#[derive(Deserialize)]
pub(crate) struct Statistics {
    #[serde(rename = "@views")]
    pub(crate) views: u64,
}
