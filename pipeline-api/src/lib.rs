mod error;

use pcore::{
    merge_search_streams, merge_video_streams, ChannelId, PlatformId, Provider, VideoFetcherStream,
};
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;

pub struct PipelineApi {
    registered_providers: HashMap<std::borrow::Cow<'static, str>, Box<dyn Provider + Send + Sync>>,
}

impl Default for PipelineApi {
    fn default() -> Self {
        Self::new()
    }
}

impl PipelineApi {
    pub fn new() -> Self {
        Self {
            // registered_providers: providers.iter().map(|s| ((*s as dyn Provider).platform_id(), s)).collect(),
            registered_providers: HashMap::new(),
        }
    }

    pub fn register<P: Provider + Send + Sync + 'static>(&mut self, provider: P) {
        self.registered_providers
            .insert(P::platform_id(), Box::new(provider));
    }
}

impl Provider for PipelineApi {
    fn platform_id() -> PlatformId
    where
        Self: Sized,
    {
        std::borrow::Cow::Borrowed("")
    }

    fn videos_for_channels(&self, channel_ids: &[ChannelId]) -> Pin<Box<dyn VideoFetcherStream>> {
        log::trace!("Querying videos for channels {:?}", channel_ids);
        let mut dispatch = HashMap::with_capacity(self.registered_providers.len());
        for channel in channel_ids {
            dispatch
                .entry(channel.platform.clone())
                .and_modify(|v: &mut Vec<_>| v.push(channel.clone()))
                .or_insert(vec![channel.clone()]);
        }
        log::trace!("Dispatched channels to providers: {:?}", dispatch);

        let mut streams = Vec::with_capacity(dispatch.len());
        for (platform_id, channels) in dispatch {
            // TODO: Error when platform not found?
            let Some(provider) = self.registered_providers.get(&platform_id) else {
                log::error!(
                    "No provider was found for {}; ignoring channels {:?}",
                    platform_id,
                    channels
                );
                continue;
            };
            streams.push(provider.videos_for_channels(&channels));
        }

        Box::pin(merge_video_streams(streams))
    }

    fn search(&self, query: &str) -> Pin<Box<dyn pcore::SearchStream>> {
        let streams = self
            .registered_providers
            .values()
            .map(|p| p.search(query))
            .collect();

        Box::pin(merge_search_streams(streams))
    }

    fn video_information(
        &self,
        video_id: &pcore::VideoId,
    ) -> Pin<Box<dyn Future<Output = Result<pcore::Video, pcore::Error>> + Send>> {
        let platform = video_id.platform.clone();
        let provider = self.registered_providers.get(&platform);
        let Some(provider) = provider else {
            return Box::pin(async move {
                Err(pcore::Error::ProviderSpecific(Box::new(
                    error::Error::ProviderNotFound(platform),
                )))
            });
        };
        provider.video_information(video_id)
    }

    fn channel_information(
        &self,
        channel_id: &ChannelId,
    ) -> Pin<Box<dyn Future<Output = Result<pcore::Channel, pcore::Error>> + Send>> {
        let platform = channel_id.platform.clone();
        let provider = self.registered_providers.get(&platform);
        let Some(provider) = provider else {
            return Box::pin(async move {
                Err(pcore::Error::ProviderSpecific(Box::new(
                    error::Error::ProviderNotFound(platform),
                )))
            });
        };
        provider.channel_information(channel_id)
    }

    fn comments(
        &self,
        video_id: &pcore::VideoId,
        order: pcore::CommentOrder,
    ) -> Pin<Box<dyn Future<Output = Result<pcore::CommentPage, pcore::Error>> + Send>> {
        let Some(provider) = self.registered_providers.get(&video_id.platform) else {
            return provider_not_found(video_id.platform.clone());
        };
        provider.comments(video_id, order)
    }

    fn comments_continuation(
        &self,
        continuation: &pcore::CommentContinuation,
    ) -> Pin<Box<dyn Future<Output = Result<pcore::CommentPage, pcore::Error>> + Send>> {
        let Some(provider) = self.registered_providers.get(&continuation.platform) else {
            return provider_not_found(continuation.platform.clone());
        };
        provider.comments_continuation(continuation)
    }

    fn channel_tab_videos(
        &self,
        channel_id: &ChannelId,
        tab: pcore::ChannelTab,
    ) -> Pin<Box<dyn VideoFetcherStream>> {
        let Some(provider) = self.registered_providers.get(&channel_id.platform) else {
            return pcore::unsupported_video_stream(channel_id, "provider not found");
        };
        provider.channel_tab_videos(channel_id, tab)
    }

    fn channel_playlists(
        &self,
        channel_id: &ChannelId,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<pcore::Playlist>, pcore::Error>> + Send>> {
        let Some(provider) = self.registered_providers.get(&channel_id.platform) else {
            return provider_not_found(channel_id.platform.clone());
        };
        provider.channel_playlists(channel_id)
    }

    fn playlist_videos(
        &self,
        playlist_id: &pcore::PlaylistId,
        channel_id: &ChannelId,
    ) -> Pin<Box<dyn VideoFetcherStream>> {
        let Some(provider) = self.registered_providers.get(&playlist_id.platform) else {
            return pcore::unsupported_video_stream(channel_id, "provider not found");
        };
        provider.playlist_videos(playlist_id, channel_id)
    }

    fn channel_about(
        &self,
        channel_id: &ChannelId,
    ) -> Pin<Box<dyn Future<Output = Result<pcore::ChannelAbout, pcore::Error>> + Send>> {
        let Some(provider) = self.registered_providers.get(&channel_id.platform) else {
            return provider_not_found(channel_id.platform.clone());
        };
        provider.channel_about(channel_id)
    }

    fn channel_posts(
        &self,
        channel_id: &ChannelId,
    ) -> Pin<Box<dyn Future<Output = Result<pcore::PostPage, pcore::Error>> + Send>> {
        let Some(provider) = self.registered_providers.get(&channel_id.platform) else {
            return provider_not_found(channel_id.platform.clone());
        };
        provider.channel_posts(channel_id)
    }

    fn channel_posts_continuation(
        &self,
        continuation: &pcore::PostContinuation,
    ) -> Pin<Box<dyn Future<Output = Result<pcore::PostPage, pcore::Error>> + Send>> {
        let Some(provider) = self.registered_providers.get(&continuation.platform) else {
            return provider_not_found(continuation.platform.clone());
        };
        provider.channel_posts_continuation(continuation)
    }
}

fn provider_not_found<T: 'static>(
    platform: PlatformId,
) -> Pin<Box<dyn Future<Output = Result<T, pcore::Error>> + Send>> {
    Box::pin(async move {
        Err(pcore::Error::ProviderSpecific(Box::new(
            error::Error::ProviderNotFound(platform),
        )))
    })
}
