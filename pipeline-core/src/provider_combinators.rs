use std::future::Future;
use std::marker::{Send, Sync};
use std::pin::Pin;

use async_stream::stream;
use futures::StreamExt;

use crate::{
    merge_video_streams, ChannelId, Provider, SearchStreamResult, VideoFetcherStreamResult,
};

#[derive(Clone)]
pub struct FallbackProvider<
    P1: 'static + Provider + Send + Sync + Clone,
    P2: 'static + 'static + Provider + Send + Sync + Clone,
> {
    primary: P1,
    fallback: P2,
}

impl<
        P1: 'static + Provider + Send + Sync + Clone,
        P2: 'static + Provider + Send + Sync + Clone,
    > FallbackProvider<P1, P2>
{
    pub fn new(primary: P1, fallback: P2) -> Self {
        assert!(P1::platform_id() == P2::platform_id(), "A fallback provider requires that both supplied providers are for the same provider ID.");

        Self { primary, fallback }
    }
}

impl<
        P1: 'static + Provider + Send + Sync + Clone,
        P2: 'static + Provider + Send + Sync + Clone,
    > Provider for FallbackProvider<P1, P2>
{
    fn platform_id() -> crate::PlatformId
    where
        Self: Sized,
    {
        P1::platform_id()
    }

    fn videos_for_channels(
        &self,
        channel_ids: &[crate::ChannelId],
    ) -> Pin<Box<dyn crate::VideoFetcherStream>> {
        let channel_ids: Vec<ChannelId> = channel_ids.to_vec();
        let s = self.clone();
        Box::pin(stream! {
            let mut primary_result = Box::pin(s.primary.videos_for_channels(&channel_ids).peekable());

            let mut error_channels = Vec::new();
            while let Some(result) = primary_result.as_mut().next_if(|r| !matches!(r, VideoFetcherStreamResult::NextVideo(_))).await {
                if let VideoFetcherStreamResult::ErrorLoading(ref channels, ref reason) = result {
                    log::warn!("Got error loading {} channels for primary provider; will try the secondary provider later. Reason: {}", channels.len(), reason);
                    error_channels.extend(channels.clone());
                    continue;
                }
                yield result;
            }

            if error_channels.is_empty() {
                for await result in primary_result {
                    yield result;
                }
            } else {
                log::warn!("Got {} errors loading from primary provider; using secondary provider instead.", error_channels.len());
                yield VideoFetcherStreamResult::Loaded(error_channels.clone());
                let fallback_result = s.fallback.videos_for_channels(&error_channels);

                let merged = merge_video_streams(vec![primary_result, fallback_result]);
                for await result in merged {
                    yield result;
                }
            }
        })
    }

    fn search(&self, query: &str) -> Pin<Box<dyn crate::SearchStream>> {
        let query = query.to_owned();
        let s = self.clone();
        Box::pin(stream! {
            let mut primary_result = Box::pin(s.primary.search(&query).peekable());

            let mut error = false;
            while let Some(result) = primary_result.as_mut().next_if(|r| !matches!(r, SearchStreamResult::NextItem(_))).await {
                if let SearchStreamResult::ErrorLoading(ref _platform, ref _reason) = result {
                    error = true;
                    continue;
                }
                yield result;
            }

            if !error {
                for await result in primary_result {
                    yield result;
                }
            } else {
                log::warn!("Got error searching in primary provider; using secondary provider instead.");
                for await result in s.fallback.search(&query) {
                    yield result;
                }
            }
        })
    }

    fn video_information(
        &self,
        video_id: &crate::VideoId,
    ) -> Pin<Box<dyn Future<Output = Result<crate::Video, crate::Error>> + Send>> {
        let s = self.clone();
        let video_id = video_id.clone();
        Box::pin(async move {
            if let Ok(video) = s.primary.video_information(&video_id).await {
                Ok(video)
            } else {
                s.fallback.video_information(&video_id).await
            }
        })
    }

    fn channel_information(
        &self,
        channel_id: &crate::ChannelId,
    ) -> Pin<Box<dyn Future<Output = Result<crate::Channel, crate::Error>> + Send>> {
        let s = self.clone();
        let channel_id = channel_id.clone();
        Box::pin(async move {
            if let Ok(video) = s.primary.channel_information(&channel_id).await {
                Ok(video)
            } else {
                s.fallback.channel_information(&channel_id).await
            }
        })
    }

    fn comments(
        &self,
        video_id: &crate::VideoId,
        order: crate::CommentOrder,
    ) -> Pin<Box<dyn Future<Output = Result<crate::CommentPage, crate::Error>> + Send>> {
        let s = self.clone();
        let video_id = video_id.clone();
        Box::pin(async move {
            match s.primary.comments(&video_id, order).await {
                Ok(page) => Ok(page),
                Err(e) => {
                    log::debug!("Failed to get comments from primary provider: {e}; trying the secondary provider.");
                    s.fallback.comments(&video_id, order).await
                }
            }
        })
    }

    fn comments_continuation(
        &self,
        continuation: &crate::CommentContinuation,
    ) -> Pin<Box<dyn Future<Output = Result<crate::CommentPage, crate::Error>> + Send>> {
        // The continuation token was created by one of the providers, but it is not known which.
        // Only the provider that created it can interpret it; the other one fails.
        let s = self.clone();
        let continuation = continuation.clone();
        Box::pin(async move {
            match s.primary.comments_continuation(&continuation).await {
                Ok(page) => Ok(page),
                Err(_) => s.fallback.comments_continuation(&continuation).await,
            }
        })
    }
}

pub trait ProviderExt: 'static + Provider + Send + Sync + Clone {
    fn retry_once(self) -> FallbackProvider<Self, Self> {
        FallbackProvider::new(self.clone(), self)
    }

    fn fallback_to<P2: 'static + 'static + Provider + Send + Sync + Clone>(
        self,
        fallback: P2,
    ) -> FallbackProvider<Self, P2> {
        FallbackProvider::new(self, fallback)
    }
}

impl<P: 'static + Provider + Send + Sync + Clone> ProviderExt for P {}
