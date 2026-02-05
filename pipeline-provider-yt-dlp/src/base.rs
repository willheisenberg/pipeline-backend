use async_stream::stream;
use chrono::TimeDelta;
use pcore::{
    ChannelId, PlatformId, SearchItem, SearchStreamResult, VideoFetcherStream,
    VideoFetcherStreamResult, VideoId,
};
use url::Url;

use std::pin::Pin;

use crate::cli::{ChannelInformation, VideoInformation};

const PAGE_SIZE: u64 = 30;

pub(crate) trait YtdlpProvider {
    fn channel_id_to_url(id: &ChannelId) -> Url;
    fn video_id_to_url(id: &VideoId) -> Url;
    fn video_information_to_video_id(v: &VideoInformation) -> Option<VideoId>;
    fn video_information_to_channel_id(v: &VideoInformation) -> Option<ChannelId>;
    fn channel_information_to_channel_id(c: &ChannelInformation) -> Option<ChannelId>;

    fn video_information_to_core(v: VideoInformation) -> Option<pcore::Video> {
        Some(pcore::Video {
            id: Self::video_information_to_video_id(&v)?,
            uploader: pcore::Channel {
                id: Self::video_information_to_channel_id(&v)?,
                name: v.channel.or(v.playlist_uploader)?,
                avatar: None,
                banner: None,
                description: None,
                subscribers: v.channel_follower_count,
            },
            playable_url: v.url.or(v.original_url)?,
            title: v.title,
            uploaded: v.timestamp?,
            duration: v.duration.map(|s| TimeDelta::seconds(s as i64)),
            thumbnail: v.thumbnails.into_iter().rev().map(|t| t.url).next(),
            description: v.description,
            views: v.view_count,
            likes: v.like_count,
            dislikes: v.dislike_count,
            is_live: v.live_status.map(|l| l != "not_live"),
            requires_payment: None,
        })
    }

    fn channel_information_to_core(c: ChannelInformation) -> Option<pcore::Channel> {
        Some(pcore::Channel {
            id: Self::channel_information_to_channel_id(&c)?,
            name: c.channel,
            avatar: c
                .thumbnails
                .iter()
                .filter(|t| t.id.as_deref() == Some("avatar_uncropped"))
                .map(|t| t.url.clone())
                .next(),
            banner: c
                .thumbnails
                .iter()
                .filter(|t| t.id.as_deref() == Some("banner_uncropped"))
                .map(|t| t.url.clone())
                .next(),
            description: c.description,
            subscribers: c.channel_follower_count,
        })
    }

    fn videos_for_channels(
        &self,
        channel_ids: &[pcore::ChannelId],
    ) -> Pin<Box<dyn pcore::VideoFetcherStream>> {
        let channel_ids: Vec<ChannelId> = channel_ids.to_vec();
        Box::pin(stream! {
            let streams = channel_ids.into_iter().map(|c| stream! {
                let url = Self::channel_id_to_url(&c);
                let mut page = 0;

                loop {
                    yield VideoFetcherStreamResult::Loading(vec![c.clone()]);

                    let results = crate::cli::playlist(&url, (page * PAGE_SIZE + 1)..=((page + 1) * PAGE_SIZE)).await;

                    if let Err(e) = results {
                        yield VideoFetcherStreamResult::ErrorLoading(vec![c.clone()], pcore::Error::ProviderSpecific(Box::new(e)));
                        return;
                    }
                    yield VideoFetcherStreamResult::Loaded(vec![c.clone()]);

                    let results = results.unwrap().into_iter().flat_map(Self::video_information_to_core);
                    let mut had_result = false;
                    for v in results {
                        had_result = true;
                        yield VideoFetcherStreamResult::NextVideo(v);
                    }

                    if had_result {
                        page += 1;
                    } else {
                        return;
                    }
                }
            }).map(|s| Box::pin(s) as Pin<Box<dyn VideoFetcherStream>>).collect::<Vec<_>>();

            let merged = pcore::merge_video_streams(streams);
            for await video in merged {
                yield video;
            }
        })
    }

    fn search(
        &self,
        query: &str,
        prefix: &'static str,
        platform_id: PlatformId,
    ) -> Pin<Box<dyn pcore::SearchStream>> {
        let query = query.to_owned();
        Box::pin(stream! {
            let mut page = 0;

            loop {
                yield SearchStreamResult::Loading(platform_id.clone());

                let results = crate::cli::search(prefix, &query, (page * PAGE_SIZE + 1)..=((page + 1) * PAGE_SIZE)).await;

                if let Err(e) = results {
                    yield SearchStreamResult::ErrorLoading(platform_id.clone(), pcore::Error::ProviderSpecific(Box::new(e)));
                    return;
                }
                yield SearchStreamResult::Loaded(platform_id.clone());

                let results = results.unwrap().into_iter().flat_map(Self::video_information_to_core);
                let mut had_result = false;
                for v in results {
                    had_result = true;
                    yield SearchStreamResult::NextItem(SearchItem::Video(v));
                }

                if had_result {
                    page += 1;
                } else {
                    return;
                }
            }
        })
    }

    fn video_information(
        &self,
        video_id: &pcore::VideoId,
    ) -> Pin<Box<dyn Future<Output = Result<pcore::Video, pcore::Error>> + Send>> {
        let url = Self::video_id_to_url(video_id);
        Box::pin(async move {
            let result = crate::cli::video_information(&url)
                .await
                .map_err(|e| pcore::Error::ProviderSpecific(Box::new(e)))?;
            Self::video_information_to_core(result).ok_or_else(|| {
                pcore::Error::ProviderSpecific(Box::new(crate::error::Error::ConvertVideo))
            })
        })
    }

    fn channel_information(
        &self,
        channel_id: &pcore::ChannelId,
    ) -> Pin<Box<dyn Future<Output = Result<pcore::Channel, pcore::Error>> + Send>> {
        let url = Self::channel_id_to_url(channel_id);
        Box::pin(async move {
            let result = crate::cli::channel_information(&url)
                .await
                .map_err(|e| pcore::Error::ProviderSpecific(Box::new(e)))?;
            Self::channel_information_to_core(result).ok_or_else(|| {
                pcore::Error::ProviderSpecific(Box::new(crate::error::Error::ConvertChannel))
            })
        })
    }
}
