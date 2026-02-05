use pcore::{ChannelId, Provider, VideoId};
use url::Url;

use std::borrow::Cow;
use std::pin::Pin;

use crate::{
    base::YtdlpProvider,
    cli::{ChannelInformation, VideoInformation},
};

#[derive(Clone, Default)]
pub struct YtdlpYouTubeProvider {}

impl YtdlpYouTubeProvider {
    pub fn new() -> Self {
        Self::default()
    }
}

impl YtdlpProvider for YtdlpYouTubeProvider {
    fn channel_id_to_url(id: &ChannelId) -> Url {
        Url::parse(&format!("https://youtube.com/channel/{}", id.id))
            .expect("Constructing a valid YouTube URL")
    }

    fn video_id_to_url(id: &VideoId) -> Url {
        Url::parse(&format!("https://youtube.com/watch?v={}", id.id))
            .expect("Constructing a valid YouTube URL")
    }

    fn video_information_to_video_id(v: &VideoInformation) -> Option<VideoId> {
        Some(pcore::VideoId {
            id: v.id.clone(),
            platform: Self::platform_id(),
        })
    }

    fn video_information_to_channel_id(v: &VideoInformation) -> Option<ChannelId> {
        Some(pcore::ChannelId {
            id: v
                .channel_id
                .as_ref()
                .or(v.playlist_channel_id.as_ref())?
                .clone(),
            platform: Self::platform_id(),
        })
    }

    fn channel_information_to_channel_id(c: &ChannelInformation) -> Option<ChannelId> {
        Some(pcore::ChannelId {
            id: c.id.clone(),
            platform: Self::platform_id(),
        })
    }
}

impl Provider for YtdlpYouTubeProvider {
    fn platform_id() -> pcore::PlatformId
    where
        Self: Sized,
    {
        Cow::Borrowed("youtube")
    }

    fn videos_for_channels(
        &self,
        channel_ids: &[pcore::ChannelId],
    ) -> Pin<Box<dyn pcore::VideoFetcherStream>> {
        <Self as YtdlpProvider>::videos_for_channels(self, channel_ids)
    }

    fn search(&self, query: &str) -> Pin<Box<dyn pcore::SearchStream>> {
        <Self as YtdlpProvider>::search(self, query, "ytsearch", Self::platform_id())
    }

    fn video_information(
        &self,
        video_id: &pcore::VideoId,
    ) -> Pin<Box<dyn Future<Output = Result<pcore::Video, pcore::Error>> + Send>> {
        <Self as YtdlpProvider>::video_information(self, video_id)
    }

    fn channel_information(
        &self,
        channel_id: &pcore::ChannelId,
    ) -> Pin<Box<dyn Future<Output = Result<pcore::Channel, pcore::Error>> + Send>> {
        <Self as YtdlpProvider>::channel_information(self, channel_id)
    }
}
