use async_stream::stream;
use pcore::{
    merge_video_streams, AdditionalChannelData, AdditionalVideoData, ChannelId, Provider,
    VideoFetcherStream, VideoFetcherStreamResult, VideoId,
};
use reqwest::Client;
use std::future::Future;
use std::pin::Pin;
use types::{ChannelResult, VideoData, VideosResults};
use url::Url;

mod error;
mod types;

#[derive(Debug, Clone)]
pub struct PeertubeProvider {
    client: Client,
}

impl PeertubeProvider {
    pub fn new(client: Client) -> Self {
        Self { client }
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
}

impl Provider for PeertubeProvider {
    fn platform_id() -> &'static str
    where
        Self: Sized,
    {
        "peertube"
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

    fn video_information(
        &self,
        video_id: &VideoId,
    ) -> Pin<Box<dyn Future<Output = Result<AdditionalVideoData, pcore::Error>> + Send>> {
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

            Ok(AdditionalVideoData {
                description: Some(response.description),
                views: Some(response.views),
                likes: Some(response.likes),
                dislikes: Some(response.dislikes),
                is_live: Some(response.is_live),
            })
        })
    }

    fn channel_information(
        &self,
        channel_id: &ChannelId,
    ) -> Pin<Box<dyn Future<Output = Result<pcore::AdditionalChannelData, pcore::Error>> + Send>>
    {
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

            Ok(AdditionalChannelData {
                description: Some(response.description),
                subscribers: Some(response.followers_count),
                banner: response
                    .banners
                    .last()
                    .and_then(|u| Url::parse(&format!("https:/{}{}", response.host, u.path)).ok()),
            })
        })
    }
}
