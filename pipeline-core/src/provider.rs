use crate::{
    AdditionalChannelData, AdditionalVideoData, ChannelId, Error, VideoFetcherStream, VideoId,
};
use std::future::Future;
use std::pin::Pin;

pub trait Provider {
    fn platform_id() -> &'static str
    where
        Self: Sized;

    // Note: Using `impl ...` instead of `Box<dyn ...>` would be better, but not object safe anymore.`
    // Note: Using `S: AsRef<str>` instead of `&str` would be better, but not object safe anymore.

    /// Return a stream of all [Videos][crate::Video] for a [Channel][crate::Channel].
    fn videos_for_channels(&self, channel_ids: &[ChannelId]) -> Pin<Box<dyn VideoFetcherStream>>;

    /// Get more information about a [Video][crate::Video].
    fn video_information(
        &self,
        video_id: &VideoId,
    ) -> Pin<Box<dyn Future<Output = Result<AdditionalVideoData, Error>> + Send>>;
    /// Get more information about a [Channel][crate::Channel].
    fn channel_information(
        &self,
        channel_id: &ChannelId,
    ) -> Pin<Box<dyn Future<Output = Result<AdditionalChannelData, Error>> + Send>>;
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn is_object_save() {
        struct ProviderImpl;
        impl Provider for ProviderImpl {
            fn platform_id() -> &'static str {
                "test"
            }

            fn videos_for_channels(
                &self,
                _channels: &[ChannelId],
            ) -> Pin<Box<dyn VideoFetcherStream>> {
                Box::pin(futures::stream::empty())
            }

            fn video_information(
                &self,
                _video: &VideoId,
            ) -> Pin<Box<dyn Future<Output = Result<AdditionalVideoData, Error>> + Send>>
            {
                Box::pin(async {
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    futures::future::ready(Ok(AdditionalVideoData {
                        description: Default::default(),
                        views: Default::default(),
                        likes: Default::default(),
                        dislikes: Default::default(),
                        is_live: Default::default(),
                    }))
                    .await
                })
            }

            fn channel_information(
                &self,
                _channel_id: &ChannelId,
            ) -> Pin<Box<dyn Future<Output = Result<AdditionalChannelData, Error>> + Send>>
            {
                Box::pin(async {
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    futures::future::ready(Ok(AdditionalChannelData {
                        banner: Default::default(),
                        description: Default::default(),
                        subscribers: Default::default(),
                    }))
                    .await
                })
            }
        }

        let _boxed_provider: Box<dyn Provider> = Box::new(ProviderImpl);
    }
}
