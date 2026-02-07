use pcore::{ChannelId, Provider, VideoFetcherStream, VideoFetcherStreamResult};

use crate::types::Feed;

use std::borrow::Cow;
use std::pin::Pin;

use async_stream::stream;
use bytes::Buf;
use reqwest::Client;
use std::future::Future;

mod serde;
mod types;

#[derive(Clone)]
pub struct YoutubeRssProvider {
    client: Client,
}

impl YoutubeRssProvider {
    pub fn new(client: Client) -> Self {
        Self { client }
    }

    fn stream_for_channel(&self, channel: &ChannelId) -> impl VideoFetcherStream {
        let c = channel.clone();
        let client = self.client.clone();

        stream! {
            yield VideoFetcherStreamResult::Loading(vec![c.clone()]);

            let response = client
                .get(format!(
                    "https://www.youtube.com/feeds/videos.xml?channel_id={}",
                    c.id
                ))
                .send()
                .await
                .map_err(|e| pcore::Error::Networking(Box::new(e)));

            if let Err(e) = response {
                yield VideoFetcherStreamResult::ErrorLoading(vec![c.clone()], e);
                return;
            }

            let bytes = response.unwrap()
                .bytes()
                .await
                .map_err(|e| pcore::Error::Networking(Box::new(e)));

            if let Err(e) = bytes {
                yield VideoFetcherStreamResult::ErrorLoading(vec![c.clone()], e);
                return;
            }

            let feed: Result<Feed, _> = serde_xml_rs::from_reader(bytes.unwrap().reader()).map_err(|e| pcore::Error::ProviderSpecific(Box::new(e)));

            if let Err(e) = feed {
                yield VideoFetcherStreamResult::ErrorLoading(vec![c.clone()], e);
                return;
            }

            let feed = feed.unwrap();

            yield VideoFetcherStreamResult::Loaded(vec![c.clone()]);

            for entry in feed.entries {
                let video = pcore::Video {
                    id: pcore::VideoId {
                        id: entry.id,
                        platform: Self::platform_id(),
                    },
                    playable_url: entry.link.href,
                    uploader: pcore::Channel {
                        id: pcore::ChannelId {
                            id: feed.channel_id.clone(),
                            platform: Self::platform_id(),
                        },
                        name: feed.author.name.clone(),
                        avatar: None,
                        banner: None,
                        description: None,
                        subscribers: None,
                    },
                    title: entry.title,
                    uploaded: entry.published,
                    duration: None,
                    thumbnail: Some(entry.media_group.thumbnail.url),
                    description: Some(entry.media_group.description),
                    views: Some(entry.media_group.media_community.statistics.views),
                    likes: Some(entry.media_group.media_community.star_rating.count),
                    dislikes: None,
                    is_live: None,
                    requires_payment: None,
                };

                yield VideoFetcherStreamResult::NextVideo(video);
            }

        }
    }
}

impl Provider for YoutubeRssProvider {
    fn platform_id() -> pcore::PlatformId
    where
        Self: Sized,
    {
        Cow::Borrowed("youtube")
    }

    fn videos_for_channels(&self, channel_ids: &[ChannelId]) -> Pin<Box<dyn VideoFetcherStream>> {
        let s = self.clone();
        let channel_ids = channel_ids.to_vec();
        Box::pin(stream! {
            let streams = channel_ids.iter().map(|c| Box::pin(s.stream_for_channel(c)) as Pin<Box<dyn VideoFetcherStream>>).collect::<Vec<_>>();
            let merged = pcore::merge_video_streams(streams);

            for await result in merged {
                yield result;
            }
        })
    }

    fn search(&self, _query: &str) -> Pin<Box<dyn pcore::SearchStream>> {
        // Cannot search via RSS feed, to my knowledge.
        Box::pin(futures::stream::once(async {
            pcore::SearchStreamResult::ErrorLoading(
                Self::platform_id(),
                pcore::Error::UnsupportedOperation(
                    "youtube-rss provider does not support searching",
                ),
            )
        }))
    }

    fn video_information(
        &self,
        _video_id: &pcore::VideoId,
    ) -> Pin<Box<dyn Future<Output = Result<pcore::Video, pcore::Error>> + Send>> {
        Box::pin(async {
            Err(pcore::Error::UnsupportedOperation(
                "youtube-rss provider does not support getting video information",
            ))
        })
    }

    fn channel_information(
        &self,
        _channel_id: &ChannelId,
    ) -> Pin<Box<dyn Future<Output = Result<pcore::Channel, pcore::Error>> + Send>> {
        Box::pin(async {
            Err(pcore::Error::UnsupportedOperation(
                "youtube-rss provider does not support getting channel information",
            ))
        })
    }
}
