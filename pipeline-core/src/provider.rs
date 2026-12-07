use crate::stream::SearchStream;
use crate::{
    Channel, ChannelAbout, ChannelId, ChannelTab, CommentContinuation, CommentOrder, CommentPage,
    Error, Playlist, PlaylistId, PostContinuation, PostPage, Video, VideoFetcherStream,
    VideoFetcherStreamResult, VideoId,
};
use std::future::Future;
use std::pin::Pin;

pub type PlatformId = std::borrow::Cow<'static, str>;

pub trait Provider {
    fn platform_id() -> PlatformId
    where
        Self: Sized;

    // Note: Using `impl ...` instead of `Box<dyn ...>` would be better, but not object safe anymore.`
    // Note: Using `S: AsRef<str>` instead of `&str` would be better, but not object safe anymore.

    /// Return a stream of all [Videos][crate::Video] for a [Channel][crate::Channel].
    fn videos_for_channels(&self, channel_ids: &[ChannelId]) -> Pin<Box<dyn VideoFetcherStream>>;

    fn search(&self, query: &str) -> Pin<Box<dyn SearchStream>>;

    /// Try to fill or update remaining information about a [Video][crate::Video].
    fn video_information(
        &self,
        video_id: &VideoId,
    ) -> Pin<Box<dyn Future<Output = Result<Video, Error>> + Send>>;
    /// Get more information about a [Channel][crate::Channel].
    fn channel_information(
        &self,
        channel_id: &ChannelId,
    ) -> Pin<Box<dyn Future<Output = Result<Channel, Error>> + Send>>;

    /// Get the first page of [Comments][crate::Comment] to a [Video][crate::Video].
    ///
    /// Not every provider supports comments; the default implementation returns
    /// [Error::UnsupportedOperation].
    fn comments(
        &self,
        _video_id: &VideoId,
        _order: CommentOrder,
    ) -> Pin<Box<dyn Future<Output = Result<CommentPage, Error>> + Send>> {
        Box::pin(async { Err(Error::UnsupportedOperation("comments")) })
    }

    /// Get further [Comments][crate::Comment] using a [CommentContinuation], i.e. the next page
    /// of comments or the replies to a comment.
    fn comments_continuation(
        &self,
        _continuation: &CommentContinuation,
    ) -> Pin<Box<dyn Future<Output = Result<CommentPage, Error>> + Send>> {
        Box::pin(async { Err(Error::UnsupportedOperation("comments")) })
    }

    /// Return a stream of the [Videos][crate::Video] in a tab of a channel page, newest first.
    ///
    /// The default implementation returns [Provider::videos_for_channels] for
    /// [ChannelTab::Videos] and [Error::UnsupportedOperation] for the other tabs.
    fn channel_tab_videos(
        &self,
        channel_id: &ChannelId,
        tab: ChannelTab,
    ) -> Pin<Box<dyn VideoFetcherStream>> {
        if tab == ChannelTab::Videos {
            return self.videos_for_channels(std::slice::from_ref(channel_id));
        }
        unsupported_video_stream(channel_id, "channel tabs")
    }

    /// Get the [Playlists][crate::Playlist] of a channel.
    ///
    /// Not every provider supports playlists; the default implementation returns
    /// [Error::UnsupportedOperation].
    fn channel_playlists(
        &self,
        _channel_id: &ChannelId,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<Playlist>, Error>> + Send>> {
        Box::pin(async { Err(Error::UnsupportedOperation("playlists")) })
    }

    /// Return a stream of the [Videos][crate::Video] of a playlist in the order of the playlist.
    ///
    /// The stream reports the progress of loading for the channel the playlist was requested for.
    /// Not every provider supports playlists; the default implementation returns
    /// [Error::UnsupportedOperation].
    fn playlist_videos(
        &self,
        _playlist_id: &PlaylistId,
        channel_id: &ChannelId,
    ) -> Pin<Box<dyn VideoFetcherStream>> {
        unsupported_video_stream(channel_id, "playlists")
    }

    /// Get additional information about a channel for its "About" page.
    ///
    /// Not every provider supports this; the default implementation returns
    /// [Error::UnsupportedOperation].
    fn channel_about(
        &self,
        _channel_id: &ChannelId,
    ) -> Pin<Box<dyn Future<Output = Result<ChannelAbout, Error>> + Send>> {
        Box::pin(async { Err(Error::UnsupportedOperation("channel about")) })
    }

    /// Get the first page of [Posts][crate::Post] of a channel, newest first.
    ///
    /// Not every provider supports posts; the default implementation returns
    /// [Error::UnsupportedOperation].
    fn channel_posts(
        &self,
        _channel_id: &ChannelId,
    ) -> Pin<Box<dyn Future<Output = Result<PostPage, Error>> + Send>> {
        Box::pin(async { Err(Error::UnsupportedOperation("posts")) })
    }

    /// Get the next page of [Posts][crate::Post] using a [PostContinuation].
    fn channel_posts_continuation(
        &self,
        _continuation: &PostContinuation,
    ) -> Pin<Box<dyn Future<Output = Result<PostPage, Error>> + Send>> {
        Box::pin(async { Err(Error::UnsupportedOperation("posts")) })
    }
}

/// A [VideoFetcherStream] which only reports that loading the channel failed because the
/// operation is not supported.
pub fn unsupported_video_stream(
    channel_id: &ChannelId,
    operation: &'static str,
) -> Pin<Box<dyn VideoFetcherStream>> {
    let channel_id = channel_id.clone();
    Box::pin(futures::stream::iter([
        VideoFetcherStreamResult::Loading(vec![channel_id.clone()]),
        VideoFetcherStreamResult::ErrorLoading(
            vec![channel_id],
            Error::UnsupportedOperation(operation),
        ),
    ]))
}

#[cfg(test)]
mod test {
    use chrono::{TimeZone, Utc};
    use std::borrow::Cow;
    use url::Url;

    use crate::Channel;

    use super::*;
    fn dummy_channel(name: &str) -> Channel {
        Channel {
            name: name.to_owned(),
            id: ChannelId {
                id: name.to_owned(),
                platform: Cow::Borrowed("test"),
            },
            avatar: None,
            banner: None,
            description: None,
            subscribers: None,
        }
    }

    fn dummy_video(timestamp: i64, title: &str, channel: &Channel) -> Video {
        Video {
            id: VideoId {
                id: format!("{}-{}", timestamp, title),
                platform: Cow::Borrowed("test"),
            },
            uploaded: Utc.timestamp_opt(timestamp, 0).unwrap(),
            title: title.to_owned(),
            playable_url: Url::parse(&format!("https://test.com/{}", timestamp)).unwrap(),
            uploader: channel.clone(),
            duration: None,
            thumbnail: None,
            description: None,
            views: None,
            likes: None,
            dislikes: None,
            is_live: None,
            requires_payment: None,
        }
    }

    #[test]
    fn is_object_save() {
        struct ProviderImpl;
        impl Provider for ProviderImpl {
            fn platform_id() -> PlatformId {
                std::borrow::Cow::Borrowed("test")
            }

            fn videos_for_channels(
                &self,
                _channels: &[ChannelId],
            ) -> Pin<Box<dyn VideoFetcherStream>> {
                Box::pin(futures::stream::empty())
            }

            fn search(&self, _query: &str) -> Pin<Box<dyn SearchStream>> {
                Box::pin(futures::stream::empty())
            }

            fn video_information(
                &self,
                _video: &VideoId,
            ) -> Pin<Box<dyn Future<Output = Result<Video, Error>> + Send>> {
                Box::pin(async {
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    futures::future::ready(Ok(dummy_video(123, "Video", &dummy_channel("Channel"))))
                        .await
                })
            }

            fn channel_information(
                &self,
                _channel_id: &ChannelId,
            ) -> Pin<Box<dyn Future<Output = Result<Channel, Error>> + Send>> {
                Box::pin(async {
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    futures::future::ready(Ok(dummy_channel("Channel"))).await
                })
            }
        }

        let _boxed_provider: Box<dyn Provider> = Box::new(ProviderImpl);
    }
}
