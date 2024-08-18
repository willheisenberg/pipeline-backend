use async_stream::stream;
use pcore::{
    merge_search_streams, merge_video_streams, ChannelId, PlatformId, Provider, SearchItem,
    SearchStream, SearchStreamResult, Video, VideoFetcherStream, VideoFetcherStreamResult, VideoId,
};
use reqwest::Client;
use std::future::Future;
use std::pin::Pin;
use types::{ChannelResult, ChannelsResults, VideoData, VideosResults};
use url::Url;

mod error;
mod types;

#[derive(Debug, Clone)]
pub struct PeertubeProvider {
    search_api: Url,
    client: Client,
}

impl PeertubeProvider {
    pub fn new(client: Client, search_api: Url) -> Self {
        Self { client, search_api }
    }

    fn stream_for_channel(&self, channel: &ChannelId) -> impl VideoFetcherStream {
        // let s = self.clone();
        let channel = channel.clone();
        let client = self.client.clone();

        stream! {
            let Some((id, host)) = channel.id.split_once('@') else {
                yield VideoFetcherStreamResult::Loading(vec![channel.clone()]);
                yield VideoFetcherStreamResult::ErrorLoading(vec![channel.clone()], pcore::Error::ProviderSpecific(Box::new(error::Error::ChannelIdNotInCorrectFormat)));
                return;
            };

            let mut start = 0;
            loop {
                yield VideoFetcherStreamResult::Loading(vec![channel.clone()]);

                let response = client.get(format!("https://{}/api/v1/video-channels/{}@{}/videos?start={}", host, id, host, start)).send().await;
                if let Err(e) = response {
                    yield VideoFetcherStreamResult::ErrorLoading(vec![channel.clone()], pcore::Error::Networking(Box::new(e)));
                    break;
                }

                let response: Result<VideosResults, _> = response.unwrap().json().await;

                if let Err(e) = response {
                    yield VideoFetcherStreamResult::ErrorLoading(vec![channel.clone()], pcore::Error::ProviderSpecific(Box::new(e)));
                    break;
                }

                let videos = response.unwrap().data;
                yield VideoFetcherStreamResult::Loaded(vec![channel.clone()]);

                if videos.is_empty() {
                    break;
                }
                start += videos.len();

                for video in videos {
                    yield VideoFetcherStreamResult::NextVideo(video.into());
                }
            }
        }
    }

    fn search_channels(&self, query: &str) -> impl SearchStream {
        let query = query.to_owned();
        let client = self.client.clone();

        // TODO: Error?
        let search_url = self
            .search_api
            .join("/api/v1/search/video-channels")
            .unwrap();

        stream! {
            let mut start = 0;
            loop {
                let mut search_url = search_url.clone();
                search_url.query_pairs_mut().clear().append_pair("start", &start.to_string()).append_pair("search", &query);

                let response = client.get(search_url).send().await;
                if let Err(e) = response {
                    yield SearchStreamResult::ErrorLoading(Self::platform_id(), pcore::Error::Networking(Box::new(e)));
                    break;
                }

                let response: Result<ChannelsResults, _> = response.unwrap().json().await;

                if let Err(e) = response {
                    yield SearchStreamResult::ErrorLoading(Self::platform_id(), pcore::Error::ProviderSpecific(Box::new(e)));
                    break;
                }

                let channels = response.unwrap().data;
                yield SearchStreamResult::Loaded(Self::platform_id());

                if channels.is_empty() {
                    break;
                }
                start += channels.len();

                for channel in channels {
                    yield SearchStreamResult::NextItem(SearchItem::Channel(channel.into()));
                }
            }
        }
    }

    fn search_videos(&self, query: &str) -> impl SearchStream {
        let query = query.to_owned();
        let client = self.client.clone();

        // TODO: Error?
        let search_url = self.search_api.join("/api/v1/search/videos").unwrap();

        stream! {
            let mut start = 0;
            loop {
                let mut search_url = search_url.clone();
                search_url.query_pairs_mut().clear().append_pair("start", &start.to_string()).append_pair("search", &query);

                let response = client.get(search_url).send().await;
                if let Err(e) = response {
                    yield SearchStreamResult::ErrorLoading(Self::platform_id(), pcore::Error::Networking(Box::new(e)));
                    break;
                }

                let response: Result<VideosResults, _> = response.unwrap().json().await;

                if let Err(e) = response {
                    yield SearchStreamResult::ErrorLoading(Self::platform_id(), pcore::Error::ProviderSpecific(Box::new(e)));
                    break;
                }

                let videos = response.unwrap().data;
                yield SearchStreamResult::Loaded(Self::platform_id());

                if videos.is_empty() {
                    break;
                }
                start += videos.len();

                for video in videos {
                    yield SearchStreamResult::NextItem(SearchItem::Video(video.into()));
                }
            }
        }
    }
}

impl Provider for PeertubeProvider {
    fn platform_id() -> PlatformId
    where
        Self: Sized,
    {
        std::borrow::Cow::Borrowed("peertube")
    }

    fn videos_for_channels(&self, channel_ids: &[ChannelId]) -> Pin<Box<dyn VideoFetcherStream>> {
        let s = self.clone();
        let channel_ids = channel_ids.to_vec();
        Box::pin(stream! {
            let streams = channel_ids.iter().map(|c| Box::pin(s.stream_for_channel(c)) as Pin<Box<dyn VideoFetcherStream>>).collect::<Vec<_>>();
            let merged = merge_video_streams(streams);

            for await result in merged {
                yield result;
            }
        })
    }

    fn search(&self, query: &str) -> Pin<Box<dyn SearchStream>> {
        let s = self.clone();
        let query = query.to_owned();
        Box::pin(stream! {
            yield SearchStreamResult::Loading(Self::platform_id());

            let videos_stream = Box::pin(s.search_videos(&query)) as Pin<Box<dyn SearchStream>>;
            let channels_stream = Box::pin(s.search_channels(&query)) as Pin<Box<dyn SearchStream>>;

            let merged = merge_search_streams(vec![videos_stream, channels_stream]);

            for await result in merged {
                yield result;
            }
        })
    }

    fn video_information(
        &self,
        video_id: &VideoId,
    ) -> Pin<Box<dyn Future<Output = Result<Video, pcore::Error>> + Send>> {
        let client = self.client.clone();
        let video_id = video_id.clone();
        Box::pin(async move {
            let Some((id, host)) = video_id.id.split_once('@') else {
                return Err(pcore::Error::ProviderSpecific(Box::new(
                    error::Error::VideoIdNotInCorrectFormat,
                )));
            };

            let response: VideoData = client
                .get(format!("https://{}/api/v1/videos/{}", host, id))
                .send()
                .await
                .map_err(|e| pcore::Error::Networking(Box::new(e)))?
                .json()
                .await
                .map_err(|e| pcore::Error::ProviderSpecific(Box::new(e)))?;

            Ok(response.into())
        })
    }

    fn channel_information(
        &self,
        channel_id: &ChannelId,
    ) -> Pin<Box<dyn Future<Output = Result<pcore::Channel, pcore::Error>> + Send>> {
        let client = self.client.clone();
        let channel_id = channel_id.clone();
        Box::pin(async move {
            let Some((id, host)) = channel_id.id.split_once('@') else {
                return Err(pcore::Error::ProviderSpecific(Box::new(
                    error::Error::ChannelIdNotInCorrectFormat,
                )));
            };

            let response: ChannelResult = client
                .get(format!(
                    "https://{}/api/v1/video-channels/{}@{}",
                    host, id, host
                ))
                .send()
                .await
                .map_err(|e| pcore::Error::Networking(Box::new(e)))?
                .json()
                .await
                .map_err(|e| pcore::Error::ProviderSpecific(Box::new(e)))?;

            Ok(response.into())
        })
    }
}
