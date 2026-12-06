use async_stream::stream;
use chrono::TimeDelta;
use pcore::{
    Channel, ChannelId, CommentContinuation, CommentOrder, CommentPage, PlatformId, Provider,
    SearchItem, SearchStream, SearchStreamResult, Video, VideoFetcherStream,
    VideoFetcherStreamResult, VideoId,
};
use rustypipe::client::RustyPipe;
use rustypipe::model::YouTubeItem;
use rustypipe::model::paginator::Paginator;
use rustypipe::model::richtext::ToPlaintext;
use rustypipe::param::Language;
use std::future::Future;
use std::pin::Pin;
use url::Url;

use std::path::PathBuf;

#[derive(Clone)]
pub struct RustyPipeProvider {
    rusty_pipe: RustyPipe,
}

impl RustyPipeProvider {
    /// Create a new [RustyPipeProvider].
    // TODO: Configurable Client
    // TODO: Error
    pub fn new<P: Into<PathBuf>>(storage_dir: P) -> Result<Self, Box<dyn std::error::Error>> {
        Self::new_with_language(storage_dir, None)
    }

    /// Create a new [RustyPipeProvider] which requests content in the given language.
    ///
    /// YouTube translates titles and descriptions into the requested language if a
    /// translation is available. Content which is already in this language keeps its
    /// original title. The language is given as a code like `de` or `en-GB`. Unknown
    /// codes fall back to the default language (English).
    pub fn new_with_language<P: Into<PathBuf>>(
        storage_dir: P,
        language: Option<&str>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut builder = RustyPipe::builder().storage_dir(storage_dir).no_reporter();
        if let Some(lang) = language.and_then(|l| l.parse::<Language>().ok()) {
            builder = builder.lang(lang);
        }
        Ok(Self {
            rusty_pipe: builder.build()?,
        })
    }

    /// Check whether the given code is a language known to YouTube, e.g. `de` or `en-GB`.
    pub fn is_supported_language(language: &str) -> bool {
        language.parse::<Language>().is_ok()
    }

    fn channel_information_sync(
        &self,
        channel_id: &ChannelId,
    ) -> Pin<Box<dyn Future<Output = Result<Channel, pcore::Error>> + Send + Sync>> {
        let s = self.clone();
        let channel_id = channel_id.clone();
        Box::pin(async move {
            let result = s.rusty_pipe.query().channel_videos(channel_id.id).await;

            if let Err(e) = result {
                return Err(pcore::Error::ProviderSpecific(Box::new(e)));
            }

            let channel = result.unwrap();
            Ok(rustypipe_channel_info_to_core_channel(channel))
        })
    }
}

impl Provider for RustyPipeProvider {
    fn platform_id() -> PlatformId {
        std::borrow::Cow::Borrowed("youtube")
    }

    fn videos_for_channels(&self, channels: &[ChannelId]) -> Pin<Box<dyn VideoFetcherStream>> {
        let channels: Vec<ChannelId> = channels.to_vec();
        let s = self.clone();
        Box::pin(stream! {
            yield VideoFetcherStreamResult::Loading(channels.clone());
            let streams = channels.into_iter().map(|c| (c, s.clone())).map(|(c, s)| stream! {
                // The `channel_videos_order` does not return any channel name or similar things, need to query that first.
                let channel = s.channel_information_sync(&c).await;

                if let Err(e) = channel {
                    yield VideoFetcherStreamResult::ErrorLoading(vec![c.clone()], pcore::Error::ProviderSpecific(Box::new(e)));
                    return;
                }

                let channel = channel.unwrap();

                let q = s.rusty_pipe.query();
                let result = q.channel_videos(&c.id).await;

                if let Err(e) = result {
                    yield VideoFetcherStreamResult::ErrorLoading(vec![c.clone()], pcore::Error::ProviderSpecific(Box::new(e)));
                    return;
                }
                yield VideoFetcherStreamResult::Loaded(vec![c.clone()]);

                let mut paginator = Some(result.unwrap().content);

                while let Some(mut page) = paginator {
                    let mut had_video = false;
                    for item in page.items.drain(..) {
                        let Some(video) = rustypipe_to_core_video_for_channel(&item, channel.clone()) else {
                            log::warn!("Failed to convert rustypipe video for channel: {:#?}", item);
                            continue;
                        };
                        had_video = true;
                        yield VideoFetcherStreamResult::NextVideo(video);
                    }

                    if !had_video {
                        log::warn!("Failed to convert any rustypipe video (or this page was empty); assuming the stream finished");
                        break;
                    }

                    yield VideoFetcherStreamResult::Loading(vec![c.clone()]);
                    let result = page.next(&q).await;
                    if let Err(e) = result {
                        yield VideoFetcherStreamResult::ErrorLoading(vec![c.clone()], pcore::Error::ProviderSpecific(Box::new(e)));
                        return;
                    }

                    yield VideoFetcherStreamResult::Loaded(vec![c.clone()]);
                    paginator = result.unwrap();

                }

            }).map(|s| Box::pin(s) as Pin<Box<dyn VideoFetcherStream>>).collect::<Vec<_>>();

            let merged = pcore::merge_video_streams(streams);
            for await video in merged {
                yield video;
            }
        })
    }

    fn search(&self, query: &str) -> Pin<Box<dyn SearchStream>> {
        let q = self.rusty_pipe.query();
        let query = query.to_owned();
        Box::pin(stream! {
            yield SearchStreamResult::Loading(Self::platform_id());
            let result = q.search::<YouTubeItem, &str>(&query).await;

            if let Err(e) = result {
                yield SearchStreamResult::ErrorLoading(Self::platform_id(), pcore::Error::ProviderSpecific(Box::new(e)));
                return;
            }

            let result = result.unwrap();

            yield SearchStreamResult::Loaded(Self::platform_id());

            let mut paginator = Some(result.items);

            while let Some(mut page) = paginator {
                for item in page.items.drain(..) {
                    match item {
                        YouTubeItem::Video(video) => {
                            let Some(video) = rustypipe_to_core_video(&video) else {
                                log::warn!("Failed to convert rustypipe video to channel: {:#?}", video);
                              continue;
                            };
                            yield SearchStreamResult::NextItem(SearchItem::Video(video));
                        }
                        YouTubeItem::Playlist(_playlist) => {}
                        YouTubeItem::Channel(channel) => {
                            yield SearchStreamResult::NextItem(SearchItem::Channel(rustypipe_channel_item_to_core_channel(channel)));
                        }
                    }
                }

                yield SearchStreamResult::Loading(Self::platform_id());
                let result = page.next(&q).await;
                if let Err(e) = result {
                    yield SearchStreamResult::ErrorLoading(Self::platform_id(), pcore::Error::ProviderSpecific(Box::new(e)));
                    return;
                }

                yield SearchStreamResult::Loaded(Self::platform_id());
                paginator = result.unwrap();
            }

        })
    }

    fn video_information(
        &self,
        video_id: &VideoId,
    ) -> Pin<Box<dyn Future<Output = Result<Video, pcore::Error>> + Send>> {
        let s = self.clone();
        let video_id = video_id.clone();
        Box::pin(async move {
            let result = s.rusty_pipe.query().video_details(video_id.id).await;

            if let Err(e) = result {
                return Err(pcore::Error::ProviderSpecific(Box::new(e)));
            }

            let video = result.unwrap();
            Ok(rustypipe_video_details_to_core_video(video))
        })
    }

    fn channel_information(
        &self,
        channel_id: &ChannelId,
    ) -> Pin<Box<dyn Future<Output = Result<Channel, pcore::Error>> + Send>> {
        self.channel_information_sync(channel_id)
    }

    fn comments(
        &self,
        video_id: &VideoId,
        order: CommentOrder,
    ) -> Pin<Box<dyn Future<Output = Result<CommentPage, pcore::Error>> + Send>> {
        let s = self.clone();
        let video_id = video_id.clone();
        Box::pin(async move {
            // The first page of comments is part of the video details.
            let details = s
                .rusty_pipe
                .query()
                .video_details(video_id.id)
                .await
                .map_err(|e| pcore::Error::ProviderSpecific(Box::new(e)))?;
            let paginator = match order {
                CommentOrder::Top => details.top_comments,
                CommentOrder::Newest => details.latest_comments,
            };
            // The video details only contain the token for the first page, but not its comments.
            let paginator = if paginator.items.is_empty() {
                match paginator.next(s.rusty_pipe.query()).await {
                    Ok(Some(p)) => p,
                    Ok(None) => paginator,
                    Err(e) => return Err(pcore::Error::ProviderSpecific(Box::new(e))),
                }
            } else {
                paginator
            };
            Ok(rustypipe_comments_to_core_page(paginator))
        })
    }

    fn comments_continuation(
        &self,
        continuation: &CommentContinuation,
    ) -> Pin<Box<dyn Future<Output = Result<CommentPage, pcore::Error>> + Send>> {
        let s = self.clone();
        let continuation = continuation.clone();
        Box::pin(async move {
            if continuation.platform != Self::platform_id() {
                return Err(pcore::Error::UnsupportedOperation(
                    "comment continuation of a different platform",
                ));
            }
            let paginator = s
                .rusty_pipe
                .query()
                .video_comments(&continuation.token, None)
                .await
                .map_err(|e| pcore::Error::ProviderSpecific(Box::new(e)))?;
            Ok(rustypipe_comments_to_core_page(paginator))
        })
    }
}

fn rustypipe_comment_continuation(ctoken: Option<String>) -> Option<CommentContinuation> {
    ctoken.map(|token| CommentContinuation {
        platform: RustyPipeProvider::platform_id(),
        token,
    })
}

fn rustypipe_comments_to_core_page(p: Paginator<rustypipe::model::Comment>) -> CommentPage {
    CommentPage {
        comments: p
            .items
            .into_iter()
            .map(rustypipe_comment_to_core_comment)
            .collect(),
        count: p.count,
        next: rustypipe_comment_continuation(p.ctoken),
    }
}

fn rustypipe_comment_to_core_comment(c: rustypipe::model::Comment) -> pcore::Comment {
    pcore::Comment {
        id: c.id,
        author: c.author.map(rustypipe_channel_tag_to_core_channel),
        text: c.text.to_plaintext(),
        uploaded: c
            .publish_date
            .and_then(|d| chrono::DateTime::from_timestamp(d.unix_timestamp(), 0)),
        likes: c.like_count.map(u64::from),
        reply_count: c.reply_count.into(),
        replies: if c.reply_count > 0 {
            rustypipe_comment_continuation(c.replies.ctoken)
        } else {
            None
        },
        by_uploader: c.by_owner,
        pinned: c.pinned,
        hearted: c.hearted,
    }
}

fn rustypipe_to_core_video(v: &rustypipe::model::VideoItem) -> Option<pcore::Video> {
    let c = v.channel.clone()?;
    rustypipe_to_core_video_for_channel(v, rustypipe_channel_tag_to_core_channel(c))
}

fn rustypipe_to_core_video_for_channel(
    v: &rustypipe::model::VideoItem,
    c: pcore::Channel,
) -> Option<pcore::Video> {
    Some(Video {
        playable_url: Url::parse_with_params("https://youtube.com/watch", &[("v", &v.id)])
            .expect("YouTube URL parseable with video ID"),
        id: VideoId {
            id: v.id.to_owned(),
            platform: RustyPipeProvider::platform_id(),
        },
        uploader: c,
        title: v.name.to_owned(),
        uploaded: chrono::DateTime::from_timestamp(v.publish_date?.unix_timestamp(), 0)
            .expect("Time to be convertible into chrono DateTime"),
        duration: v.duration.map(|s| TimeDelta::seconds(s as i64)),
        thumbnail: v
            .thumbnail
            .iter()
            .rev()
            .flat_map(|t| Url::parse(&t.url))
            .next(),
        description: v.short_description.to_owned(),
        views: v.view_count,
        likes: None,
        dislikes: None,
        is_live: Some(v.is_live),
        // TODO: I'm not sure this is always the correct measure.
        requires_payment: Some(v.view_count.is_none()),
    })
}

fn rustypipe_channel_tag_to_core_channel(c: rustypipe::model::ChannelTag) -> pcore::Channel {
    pcore::Channel {
        id: ChannelId {
            id: c.id,
            platform: RustyPipeProvider::platform_id(),
        },
        name: c.name,
        avatar: c
            .avatar
            .into_iter()
            .rev()
            .flat_map(|t| Url::parse(&t.url))
            .next(),
        banner: None,
        description: None,
        subscribers: c.subscriber_count,
    }
}

fn rustypipe_channel_item_to_core_channel(c: rustypipe::model::ChannelItem) -> pcore::Channel {
    pcore::Channel {
        id: ChannelId {
            id: c.id,
            platform: RustyPipeProvider::platform_id(),
        },
        name: c.name,
        avatar: c
            .avatar
            .into_iter()
            .rev()
            .flat_map(|t| Url::parse(&t.url))
            .next(),
        banner: None,
        description: Some(c.short_description),
        subscribers: c.subscriber_count,
    }
}

fn rustypipe_channel_info_to_core_channel<T>(c: rustypipe::model::Channel<T>) -> pcore::Channel {
    pcore::Channel {
        id: ChannelId {
            id: c.id,
            platform: RustyPipeProvider::platform_id(),
        },
        name: c.name,
        avatar: c
            .avatar
            .into_iter()
            .rev()
            .flat_map(|t| Url::parse(&t.url))
            .next(),
        banner: c
            .banner
            .into_iter()
            .rev()
            .flat_map(|t| Url::parse(&t.url))
            .next(),
        description: Some(c.description),
        subscribers: c.subscriber_count,
    }
}

fn rustypipe_video_details_to_core_video(v: rustypipe::model::VideoDetails) -> pcore::Video {
    Video {
        playable_url: Url::parse_with_params("https://youtube.com/watch", &[("v", &v.id)])
            .expect("YouTube URL parseable with video ID"),
        id: VideoId {
            id: v.id,
            platform: RustyPipeProvider::platform_id(),
        },
        uploader: rustypipe_channel_tag_to_core_channel(v.channel),
        title: v.name,
        uploaded: chrono::DateTime::from_timestamp(
            v.publish_date
                .expect("Video to have a published time")
                .unix_timestamp(),
            0,
        )
        .expect("Time to be convertible into chrono DateTime"),
        duration: None,
        thumbnail: None,
        description: Some(v.description.to_plaintext()),
        views: Some(v.view_count),
        likes: v.like_count.map(|l| l as u64),
        dislikes: None,
        is_live: Some(v.is_live),
        // TODO
        requires_payment: None,
    }
}
