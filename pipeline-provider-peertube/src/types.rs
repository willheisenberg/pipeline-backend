use crate::PeertubeProvider;
use chrono::{DateTime, TimeDelta, Utc};
use pcore::{Channel, ChannelId, Provider, Video, VideoId};
use serde::Deserialize;
use url::Url;

#[derive(Deserialize)]
pub struct VideosResults {
    pub data: Vec<VideoData>,
}

#[derive(Deserialize)]
pub struct ChannelsResults {
    pub data: Vec<ChannelResult>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelResult {
    pub name: String,
    pub host: String,
    pub description: Option<String>,
    pub avatars: Vec<ImageData>,
    pub banners: Vec<ImageData>,
    pub followers_count: u64,
    pub display_name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoData {
    pub uuid: String,
    pub url: Url,
    pub published_at: DateTime<Utc>,
    pub name: String,
    pub thumbnail_path: String,
    pub views: u64,
    pub likes: u64,
    pub dislikes: u64,
    pub is_live: bool,
    pub channel: ChannelData,
    pub duration: u64,
    pub description: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelData {
    pub name: String,
    pub host: String,
    pub display_name: String,
    pub avatars: Vec<ImageData>,
}

#[derive(Deserialize)]
pub struct ImageData {
    pub width: Option<u64>,
    pub path: String,
}

impl From<VideoData> for Video {
    fn from(data: VideoData) -> Self {
        Self {
            id: VideoId {
                id: format!("{}@{}", data.uuid, data.channel.host),
                platform: PeertubeProvider::platform_id(),
            },
            playable_url: data.url,
            uploader: Channel {
                id: ChannelId {
                    id: format!("{}@{}", data.channel.name, data.channel.host),
                    platform: PeertubeProvider::platform_id(),
                },
                name: data.channel.display_name,
                avatar: data.channel.avatars.last().and_then(|a| {
                    Url::parse(&format!("https://{}{}", data.channel.host, a.path)).ok()
                }),
                banner: None,
                description: None,
                subscribers: None,
            },
            title: data.name,
            uploaded: data.published_at,
            duration: Some(TimeDelta::seconds(data.duration as i64)),
            thumbnail: Url::parse(&format!(
                "https://{}{}",
                data.channel.host, data.thumbnail_path
            ))
            .ok(),
            description: data.description,
            views: Some(data.views),
            likes: Some(data.likes),
            dislikes: Some(data.dislikes),
            is_live: Some(data.is_live),
            // As far as I can see, Peertube currently does not have paying for videos built-in.
            requires_payment: Some(false),
        }
    }
}

impl From<ChannelResult> for Channel {
    fn from(data: ChannelResult) -> Self {
        Self {
            id: ChannelId {
                id: format!("{}@{}", data.name, data.host),
                platform: PeertubeProvider::platform_id(),
            },
            name: data.display_name,
            avatar: data
                .avatars
                .last()
                .and_then(|a| Url::parse(&format!("https://{}{}", data.host, a.path)).ok()),
            banner: data
                .banners
                .last()
                .and_then(|a| Url::parse(&format!("https://{}{}", data.host, a.path)).ok()),
            description: data.description,
            subscribers: Some(data.followers_count),
        }
    }
}
