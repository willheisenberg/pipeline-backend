use futures::future::select_all;
use futures::{Stream, StreamExt};
use std::collections::BinaryHeap;
use std::pin::Pin;

use crate::{ChannelId, Error, Video};

pub trait VideoFetcherStream: Stream<Item = VideoFetcherStreamResult> + Send + Sync {}
impl<T> VideoFetcherStream for T where T: Stream<Item = VideoFetcherStreamResult> + Send + Sync {}

#[derive(Debug)]
#[allow(clippy::large_enum_variant)] // The most likely is `NextVideo`; as mentioned in the documentation, if the largest instance occures the most, this lint is counterproductive in that cae.
pub enum VideoFetcherStreamResult {
    /// Some channels requires more loading.
    Loading(Vec<ChannelId>),
    /// Progress by finishing some channels, but there are still unfinished channels which need to process first.
    Loaded(Vec<ChannelId>),
    ///jA channel failed to load.
    ErrorLoading(Vec<ChannelId>, Error),
    /// All channels are loaded, and the next video is available.
    NextVideo(Video),
}

struct ReadyElement(Video, Pin<Box<dyn VideoFetcherStream>>);
impl PartialOrd for ReadyElement {
    fn partial_cmp(&self, other: &ReadyElement) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl PartialEq for ReadyElement {
    fn eq(&self, other: &ReadyElement) -> bool {
        self.0.eq(&other.0)
    }
}
impl Ord for ReadyElement {
    fn cmp(&self, other: &ReadyElement) -> std::cmp::Ordering {
        //First order by uploaded time, then by title, and finally (which should never really happen) by id.
        self.0
            .uploaded
            .cmp(&other.0.uploaded)
            .then_with(|| self.0.title.cmp(&other.0.title))
            .then_with(|| self.0.id.id.cmp(&other.0.id.id))
    }
}
impl Eq for ReadyElement {}

pub fn merge_video_streams(
    streams: Vec<Pin<Box<dyn VideoFetcherStream>>>,
) -> impl Stream<Item = VideoFetcherStreamResult> {
    async_stream::stream! {
        let mut pending = streams;
        let mut ready = BinaryHeap::with_capacity(pending.len());

        loop {
            while !pending.is_empty() {
                let (first_ready_output, first_ready_index, _) = select_all(pending.iter_mut().map(|s| s.next())).await;
                match first_ready_output {
                    Some(VideoFetcherStreamResult::Loading(c)) => yield VideoFetcherStreamResult::Loading(c),
                    Some(VideoFetcherStreamResult::Loaded(c)) => yield VideoFetcherStreamResult::Loaded(c),
                    Some(VideoFetcherStreamResult::NextVideo(v)) => {
                        let stream = pending.remove(first_ready_index);
                        ready.push(ReadyElement(v, stream));
                    }
                    Some(VideoFetcherStreamResult::ErrorLoading(c, e)) => {
                        yield VideoFetcherStreamResult::ErrorLoading(c, e);
                    }
                    None => {
                        pending.remove(first_ready_index);
                    }
                }
            }

            let Some(ReadyElement(video, stream)) = ready.pop() else {
                return;
            };
            pending.push(stream);
            yield VideoFetcherStreamResult::NextVideo(video);
        }
    }
}

#[cfg(test)]
mod test {
    use crate::{Channel, VideoId};
    use chrono::{TimeZone, Utc};
    use futures::channel::mpsc;
    use futures::pin_mut;
    use futures::{SinkExt, StreamExt};
    use std::borrow::Cow;
    use std::collections::HashSet;
    use std::hash::{Hash, Hasher};
    use std::pin::Pin;
    use url::Url;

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

    impl PartialEq for VideoFetcherStreamResult {
        fn eq(&self, other: &VideoFetcherStreamResult) -> bool {
            match (self, other) {
                (VideoFetcherStreamResult::Loading(c1), VideoFetcherStreamResult::Loading(c2))
                    if c1 == c2 =>
                {
                    true
                }
                (VideoFetcherStreamResult::Loaded(c1), VideoFetcherStreamResult::Loaded(c2))
                    if c1 == c2 =>
                {
                    true
                }
                (
                    VideoFetcherStreamResult::NextVideo(v1),
                    VideoFetcherStreamResult::NextVideo(v2),
                ) if v1 == v2 => true,
                (
                    VideoFetcherStreamResult::ErrorLoading(c1, _e1),
                    VideoFetcherStreamResult::ErrorLoading(c2, _e2),
                ) if c1 == c2 => true,
                (_, _) => false,
            }
        }
    }
    impl Eq for VideoFetcherStreamResult {}
    impl Hash for VideoFetcherStreamResult {
        fn hash<H>(&self, state: &mut H)
        where
            H: Hasher,
        {
            match self {
                VideoFetcherStreamResult::Loading(c) => {
                    0.hash(state);
                    c.hash(state);
                }
                VideoFetcherStreamResult::Loaded(c) => {
                    1.hash(state);
                    c.hash(state);
                }
                VideoFetcherStreamResult::ErrorLoading(c, _) => {
                    2.hash(state);
                    c.hash(state);
                }
                VideoFetcherStreamResult::NextVideo(v) => {
                    3.hash(state);
                    v.hash(state);
                }
            }
        }
    }

    #[tokio::test]
    async fn channel_as_stream() -> Result<(), Box<dyn std::error::Error>> {
        let (mut sender, mut receiver) = mpsc::unbounded();
        let mut stream: Pin<Box<dyn VideoFetcherStream + Unpin>> = Box::pin(&mut receiver);

        let channel = dummy_channel("Channel");
        let video1 = dummy_video(123, "Video1", &channel);
        let video2 = dummy_video(122, "Video2", &channel);

        sender
            .send(VideoFetcherStreamResult::Loading(vec![channel.id.clone()]))
            .await?;
        sender
            .send(VideoFetcherStreamResult::Loaded(vec![channel.id.clone()]))
            .await?;
        sender
            .send(VideoFetcherStreamResult::NextVideo(video1.clone()))
            .await?;
        sender
            .send(VideoFetcherStreamResult::NextVideo(video2.clone()))
            .await?;

        assert_eq!(
            Some(VideoFetcherStreamResult::Loading(vec![channel.id.clone()])),
            stream.next().await
        );
        assert_eq!(
            Some(VideoFetcherStreamResult::Loaded(vec![channel.id])),
            stream.next().await
        );
        assert_eq!(
            Some(VideoFetcherStreamResult::NextVideo(video1)),
            stream.next().await
        );
        assert_eq!(
            Some(VideoFetcherStreamResult::NextVideo(video2)),
            stream.next().await
        );

        Ok(())
    }

    #[tokio::test]
    async fn merge_streams() -> Result<(), Box<dyn std::error::Error>> {
        let (mut sender1, receiver1) = mpsc::unbounded();
        let stream1: Pin<Box<dyn VideoFetcherStream>> = Box::pin(receiver1);
        let (mut sender2, receiver2) = mpsc::unbounded();
        let stream2: Pin<Box<dyn VideoFetcherStream>> = Box::pin(receiver2);

        let merged = merge_video_streams(vec![stream1, stream2]);
        pin_mut!(merged);

        let channel1 = dummy_channel("Channel1");
        let video11 = dummy_video(123, "Video11", &channel1);
        let video12 = dummy_video(121, "Video12", &channel1);

        let channel2 = dummy_channel("Channel2");
        let video21 = dummy_video(122, "Video21", &channel2);
        let video22 = dummy_video(120, "Video22", &channel2);

        sender1
            .send(VideoFetcherStreamResult::Loading(vec![channel1.id.clone()]))
            .await?;
        sender2
            .send(VideoFetcherStreamResult::Loading(vec![channel2.id.clone()]))
            .await?;
        sender1
            .send(VideoFetcherStreamResult::Loaded(vec![channel1.id.clone()]))
            .await?;
        sender1
            .send(VideoFetcherStreamResult::NextVideo(video11.clone()))
            .await?;
        sender1
            .send(VideoFetcherStreamResult::NextVideo(video12.clone()))
            .await?;
        sender2
            .send(VideoFetcherStreamResult::Loaded(vec![channel2.id.clone()]))
            .await?;
        sender2
            .send(VideoFetcherStreamResult::NextVideo(video21.clone()))
            .await?;
        sender2
            .send(VideoFetcherStreamResult::NextVideo(video22.clone()))
            .await?;

        drop(sender1);
        drop(sender2);

        // First 4 can happen in any order.
        assert_eq!(
            vec![
                VideoFetcherStreamResult::Loading(vec![channel1.id.clone()]),
                VideoFetcherStreamResult::Loading(vec![channel2.id.clone()]),
                VideoFetcherStreamResult::Loaded(vec![channel1.id.clone()]),
                VideoFetcherStreamResult::Loaded(vec![channel2.id.clone()])
            ]
            .into_iter()
            .collect::<HashSet<_>>(),
            vec![
                merged.next().await,
                merged.next().await,
                merged.next().await,
                merged.next().await
            ]
            .into_iter()
            .map(|r| r.unwrap())
            .collect()
        );

        assert_eq!(
            Some(VideoFetcherStreamResult::NextVideo(video11.clone())),
            merged.next().await
        );
        assert_eq!(
            Some(VideoFetcherStreamResult::NextVideo(video21.clone())),
            merged.next().await
        );
        assert_eq!(
            Some(VideoFetcherStreamResult::NextVideo(video12.clone())),
            merged.next().await
        );
        assert_eq!(
            Some(VideoFetcherStreamResult::NextVideo(video22.clone())),
            merged.next().await
        );
        assert_eq!(None, merged.next().await);

        Ok(())
    }
}
