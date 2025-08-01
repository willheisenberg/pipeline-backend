use async_stream::stream;
use chrono::{TimeDelta, TimeZone, Utc};
use futures::StreamExt;
use pcore::{
    Channel, ChannelId, PlatformId, Provider, SearchItem, SearchStream, SearchStreamResult, Video,
    VideoFetcherStream, VideoFetcherStreamResult, VideoId,
};
use piped::models::SearchFilter;
use rand::prelude::*;
use reqwest::Client;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use url::Url;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod error;
mod util;

// Currently, bulk loading video feeds seems to be broken and returns only a fraction of all videos.
// See https://github.com/TeamPiped/Piped/issues/3761.
// Disable it until the issue is fixed.
const DO_BULK_LOAD: bool = false;
const MAX_BULK_LOAD_SIZE: usize = 100;
const MAX_BULK_BUFFERS: usize = 5;

const RATE_LIMIT: usize = 5;
const RATE_LIMIT_DURATION: Duration = Duration::from_secs(5);

const PIPED_INSTANCE_DISCOVERY: &str = "https://piped-instances.kavin.rocks/";

/// In which order the APIs will be attempted for each request.
#[derive(Debug, PartialEq, Eq, Clone)]
pub enum RequestOrder {
    /// Try the APIs in the order they were given.
    InOrder,
    /// Shuffle the API list for each requests.
    Random,
}

#[derive(Clone)]
pub struct PipedProvider {
    api_urls: Vec<Url>,
    client: Client,
    request_order: RequestOrder,

    // For rate limiting
    // Has one entry for each API.
    // The entries correspond to the timestamps the request was made.
    requests: Vec<Arc<Mutex<VecDeque<Instant>>>>,
}

impl PipedProvider {
    /// Create a new [PipedProvider].
    ///
    /// One can configure which [Client] to use, as well as a list of APIs the provider should try out.
    /// The [RequestOrder] specifies in which order requests will be done.
    /// Note that due to rate limiting, it is recommended to set it to [RequestOrder::Random].
    pub fn new(client: Client, api_urls: Vec<Url>, request_order: RequestOrder) -> Self {
        let num_api_urls = api_urls.len();
        assert!(num_api_urls > 0);
        Self {
            client,
            api_urls,
            request_order,
            requests: std::iter::repeat_with(|| {
                Arc::new(Mutex::new(VecDeque::with_capacity(RATE_LIMIT)))
            })
            .take(num_api_urls)
            .collect(),
        }
    }

    pub async fn find_instances(client: &Client) -> Result<Vec<Url>, pcore::Error> {
        use serde::Deserialize;

        #[derive(Deserialize)]
        struct Instance {
            api_url: Url,
        }

        let instances: Vec<Instance> = client
            .get(PIPED_INSTANCE_DISCOVERY)
            .send()
            .await
            .map_err(|e| {
                pcore::Error::Networking(Box::new(e) as Box<dyn std::error::Error + Send + Sync>)
            })?
            .json()
            .await
            .map_err(|e| {
                pcore::Error::Networking(Box::new(e) as Box<dyn std::error::Error + Send + Sync>)
            })?;

        Ok(instances.into_iter().map(|i| i.api_url).collect())
    }

    async fn rate_limit_for_instance(&self, instance_number: usize) {
        assert!(instance_number < self.requests.len());
        let now = Instant::now();
        let sleep_duration = {
            let mut requests = self.requests[instance_number]
                .lock()
                .expect("Failed to lock requests");

            // Drop requests which are already too far in the past to matter for rate limiting.
            while let Some(request) = requests.front() {
                if now.duration_since(*request) > RATE_LIMIT_DURATION {
                    requests.pop_front();
                } else {
                    break;
                }
            }

            if requests.len() == RATE_LIMIT {
                // The next request matters.
                let first_relevant_request = requests.pop_front();

                // Rust does not support negative durations, therefore do a case distinction.
                let sleep_duration = first_relevant_request.map(|r| {
                    if now > r {
                        RATE_LIMIT_DURATION - now.duration_since(r)
                    } else {
                        RATE_LIMIT_DURATION + r.duration_since(now)
                    }
                });

                requests.push_back(now + sleep_duration.unwrap_or_default());

                sleep_duration
            } else {
                requests.push_back(now);
                None
            }
        };

        if let Some(sleep_duration) = sleep_duration {
            log::trace!(
                "Rate limit for instance number {} hit. Will wait {}ms.",
                instance_number,
                sleep_duration.as_millis()
            );
            tokio::time::sleep(sleep_duration).await;
        }
    }

    /// Call a function for each API, returning the first success or (if all failed) the first failure.
    async fn attempt<F, T, E, Fut, C>(&self, val: C, f: F) -> Result<T, piped::apis::Error<E>>
    where
        F: Fn(C, piped::apis::configuration::Configuration) -> Fut,
        Fut: Future<Output = Result<T, piped::apis::Error<E>>>,
        C: Clone,
    {
        let mut first_err = None;
        let mut api_order: Vec<_> = (0..self.api_urls.len()).collect();
        if self.request_order == RequestOrder::Random {
            api_order.shuffle(&mut rand::rng());
        }
        for api_index in api_order {
            self.rate_limit_for_instance(api_index).await;
            let api = &self.api_urls[api_index];
            log::trace!("Attempting a request with API {}", api);
            let configuration = self.configuration(api);
            match f(val.clone(), configuration).await {
                Ok(res) => {
                    log::trace!("Attempt with API {} was successfull", api);
                    return Ok(res);
                }
                Err(e) => {
                    log::warn!("Attemt with API {} did fail due to: {}", api, e);
                    if first_err.is_none() {
                        first_err = Some(e)
                    }
                }
            }
        }

        let first_err = first_err.unwrap();
        log::error!("All attempts failed. Returning first error {}", first_err);
        Err(first_err)
    }

    fn configuration(&self, url: &Url) -> piped::apis::configuration::Configuration {
        piped::apis::configuration::Configuration {
            // The Piped SDK already adds a `/` before every request. Some instances get confused by two `/`-es.
            base_path: url.to_string().strip_suffix('/').unwrap().to_owned(),
            // Some instances require a user agent to be set.
            user_agent: Some(format!(
                "{}/{}",
                env!("CARGO_PKG_NAME"),
                env!("CARGO_PKG_VERSION")
            )),
            client: self.client.clone(),
            basic_auth: None,
            oauth_access_token: None,
            bearer_access_token: None,
            api_key: None,
        }
    }
}

impl Provider for PipedProvider {
    fn platform_id() -> PlatformId {
        std::borrow::Cow::Borrowed("youtube")
    }

    fn videos_for_channels(&self, channels: &[ChannelId]) -> Pin<Box<dyn VideoFetcherStream>> {
        let channels: Vec<ChannelId> = channels.to_vec();
        let s = self.clone();
        Box::pin(stream! {
            log::trace!("Initializing Piped stream for channels {:?}", channels.iter().map(|c| &c.id).collect::<Vec<_>>());
            yield VideoFetcherStreamResult::Loading(channels.clone());

            // First, query all the feeds in bulk.
            // Do that in chunks of MAX_BULK_LOAD_SIZE channels (this API does not allow an unlimited number of channels at once), concurrently.
            let results = if DO_BULK_LOAD {
                futures::stream::iter(channels.clone()).chunks(MAX_BULK_LOAD_SIZE).map(|c| (c, s.clone())).map(|(channels, s)| async move {
                    (channels.clone(), s.attempt(&channels, |channels, configuration| async move {
                        piped::apis::feed_api::feed_unauthenticated(&configuration, channels.iter().map(|c| c.id.clone()).collect()).await
                    }).await)
                }).buffer_unordered(MAX_BULK_BUFFERS).collect::<Vec<_>>().await
            } else {
                vec![]
            };

            // Group the results by channel.
            let mut grouped_by_channel = HashMap::new();
            for (channels, result) in results {
                match result {
                    Ok(videos) => {
                        for video in videos {
                            grouped_by_channel.entry(video.uploader_url.clone()).and_modify(|videos: &mut Vec<_>| videos.push(video.clone())).or_insert(vec![video.clone()]);
                        }
                    },
                    Err(e) => yield VideoFetcherStreamResult::ErrorLoading(channels.clone(), piped_to_core_error(e)),
                }
            }

            // Create streams for each channel.
            let streams = channels.into_iter().map(|c| (c.clone(), grouped_by_channel.remove(&Some(format!("/channel/{}", c.id))).unwrap_or_default(), s.clone())).map(|(c, cached, s)| stream! {
                let mut nextpage: Option<String> = None;
                let mut last_cached_video_url = cached.last().map(|v| v.url.clone());

                if !cached.is_empty() {
                    yield VideoFetcherStreamResult::Loaded(vec![c.clone()]);
                }

                enum Either<T1, T2> {
                    Left(T1),
                    Right(T2)
                }
                // Yield all cached values.
                for video in cached.into_iter().map(|v| if let Some(video) = piped_to_core_video(v.clone()) { Either::Left(video)} else {Either::Right(v.clone())}) {
                    match video {
                        Either::Left(video) => yield VideoFetcherStreamResult::NextVideo(video),
                        Either::Right(failed_conversion) => yield VideoFetcherStreamResult::ErrorLoading(vec![c.clone()], pcore::Error::ProviderSpecific(Box::new(error::Error::ConversionFromPipedVideoFailed(failed_conversion)))),
                    }
                }

                loop {
                    yield VideoFetcherStreamResult::Loading(vec![c.clone()]);

                    let result = if let Some(nextpage) = &nextpage {
                        s.attempt((&c, nextpage), |(c, nextpage), configuration| async move {
                            log::trace!("Requesting for channel {} with nextpage {:?}", c.id, nextpage);
                            piped::apis::channel_api::channel_next_page(&configuration, &c.id, nextpage).await.map(|c| (c.nextpage.flatten().to_owned(), c.related_streams.unwrap_or_default()))
                        }).await.map_err(piped_to_core_error)
                    } else {
                        s.attempt(&c, |c, configuration| async move {
                            piped::apis::channel_api::channel_info_id(&configuration, &c.id).await.map(|c| (c.nextpage.to_owned(), c.related_streams.unwrap_or_default()))
                        }).await.map_err(piped_to_core_error)
                    };
                    if let Err(e) = result {
                        yield VideoFetcherStreamResult::ErrorLoading(vec![c.clone()], e);
                        break;
                    }

                    yield VideoFetcherStreamResult::Loaded(vec![c.clone()]);

                    let (new_nextpage, videos) = result.unwrap();
                    let lastpage = new_nextpage.is_none() && nextpage.is_some() || videos.is_empty();
                    nextpage = new_nextpage;

                    for video in videos {
                        if let Some(last_cached) = &last_cached_video_url {
                            if video.url == *last_cached {
                                last_cached_video_url = None;
                            }
                            continue;
                        }
                        if let Some(video) = piped_to_core_video(video.clone()) {
                            yield VideoFetcherStreamResult::NextVideo(video);
                        } else {
                            yield VideoFetcherStreamResult::ErrorLoading(vec![c.clone()], pcore::Error::ProviderSpecific(Box::new(error::Error::ConversionFromPipedVideoFailed(video))));
                        }
                    }

                    if lastpage {
                        break;
                    }
                }
            }).map(|s| Box::pin(s) as Pin<Box<dyn VideoFetcherStream>>).collect::<Vec<_>>();

            let merged = pcore::merge_video_streams(streams);
            for await video in merged {
                yield video;
            }

        })
    }

    fn search(&self, query: &str) -> Pin<Box<dyn SearchStream>> {
        let s = self.clone();
        let query = query.to_string();
        Box::pin(stream! {
            let mut nextpage: Option<String> = None;

            loop {
                yield SearchStreamResult::Loading(Self::platform_id());

                let result = if let Some(nextpage) = &nextpage {
                    s.attempt(
                        (&query, nextpage),
                        |(query, nextpage), configuration| async move {
                            piped::apis::search_api::search_next_page(
                                &configuration,
                                nextpage,
                                &query,
                                SearchFilter::All,
                            )
                            .await
                        },
                    )
                    .await
                    .map_err(piped_to_core_error)
                } else {
                    s.attempt(&query, |query, configuration| async move {
                        piped::apis::search_api::search(&configuration, &query, SearchFilter::All)
                            .await
                    })
                    .await
                    .map_err(piped_to_core_error)
                };

                if let Err(e) = result {
                    yield SearchStreamResult::ErrorLoading(Self::platform_id(), e);
                    break;
                }

                yield SearchStreamResult::Loaded(Self::platform_id());

                let result = result.unwrap();

                let mut new_nextpage = result.nextpage.flatten();
                // If nextpage is "null", this also indicates that no nextpage is available.
                if new_nextpage.as_deref() == Some("null") {
                    new_nextpage = None;
                }
                let lastpage = new_nextpage.is_none() && nextpage.is_some();
                nextpage = new_nextpage;

                let items = result.items.unwrap_or_default();

                for item in items {
                    match piped_to_core_search_item(item) {
                        Ok(Some(item)) => yield SearchStreamResult::NextItem(item.clone()),
                        Err(e) => {
                            yield SearchStreamResult::ErrorLoading(
                                Self::platform_id(),
                                pcore::Error::ProviderSpecific(Box::new(e)),
                            )
                        }
                        _ => {}
                    }
                    // TODO
                }

                if lastpage {
                    break;
                }
            }
        })
    }

    fn video_information(
        &self,
        video_id: &VideoId,
    ) -> Pin<Box<dyn Future<Output = Result<Video, pcore::Error>> + Send>> {
        let s = self.clone();
        let video_id = video_id.clone();
        let video = video_id.id.to_string();
        Box::pin(async move {
            let info = s
                .attempt(video, |video, configuration| async move {
                    piped::apis::video_api::stream_info(&configuration, &video).await
                })
                .await
                .map_err(piped_to_core_error)?;
            Ok(Video {
                id: video_id.clone(),
                playable_url: Url::parse(&format!("https://youtube.com/watch?v={}", video_id.id))
                    .map_err(|e| pcore::Error::ProviderSpecific(Box::new(e)))?,
                uploader: Channel {
                    id: ChannelId {
                        id: info
                            .uploader_url
                            .as_ref()
                            .and_then(|s| s.strip_prefix("/channel/"))
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| info.uploader_url.unwrap()),
                        platform: Self::platform_id(),
                    },
                    name: info.uploader.unwrap_or_default(),
                    avatar: info.uploader_avatar.and_then(|a| Url::parse(&a).ok()),
                    banner: None,
                    description: None,
                    subscribers: None,
                },
                title: info.title.unwrap_or_default(),
                uploaded: info
                    .upload_date
                    .map(|u| u.parse())
                    .transpose()
                    .map_err(|e| pcore::Error::ProviderSpecific(Box::new(e)))?
                    .unwrap_or_default(),
                duration: info.duration.map(|d| TimeDelta::seconds(d as i64)),
                thumbnail: info.thumbnail_url.and_then(|u| Url::parse(&u).ok()),
                description: info.description.map(util::unescape_description),
                views: piped_to_core_views(info.views),
                likes: info.likes.and_then(|i| i.try_into().ok()),
                dislikes: info.dislikes.and_then(|i| i.try_into().ok()),
                is_live: info.livestream,
                requires_payment: piped_views_to_requires_payment(info.views),
            })
        })
    }

    fn channel_information(
        &self,
        channel_id: &ChannelId,
    ) -> Pin<Box<dyn Future<Output = Result<Channel, pcore::Error>> + Send>> {
        let s = self.clone();
        let channel_id = channel_id.clone();
        let channel = channel_id.id.to_string();
        Box::pin(async move {
            let info = s
                .attempt(channel, |channel, configuration| async move {
                    piped::apis::channel_api::channel_info_id(&configuration, &channel).await
                })
                .await
                .map_err(piped_to_core_error)?;
            Ok(
                piped_to_core_channel(info.clone()).ok_or(pcore::Error::ProviderSpecific(
                    Box::new(error::Error::ConversionFromPipedChannelFailed(info)),
                ))?,
            )
        })
    }
}

fn piped_to_core_views(v: Option<i64>) -> Option<u64> {
    // Some videos have -1 views.
    // As far as I can see, this is for videos which require payment.
    // Set views to "None" for those cases.
    if v == Some(-1) {
        return None;
    }
    v.and_then(|v| v.try_into().ok())
}

fn piped_views_to_requires_payment(v: Option<i64>) -> Option<bool> {
    // As far as I can see, videos have -1 views if they require payment.
    v.map(|v| v == -1)
}

fn piped_to_core_search_item(
    item: piped::models::SearchItem,
) -> Result<Option<SearchItem>, error::Error> {
    match item {
        piped::models::SearchItem::Stream(v) => piped_to_core_video(*v.clone())
            .map(|v| Some(SearchItem::Video(v)))
            .ok_or(error::Error::ConversionFromPipedVideoFailed(*v)),
        piped::models::SearchItem::Channel(c) => piped_to_core_channel_item(*c.clone())
            .map(|c| Some(SearchItem::Channel(c)))
            .ok_or(error::Error::ConversionFromPipedChannelItemFailed(*c)),
        piped::models::SearchItem::Playlist(_) => Ok(None),
    }
}

fn piped_to_core_channel(info: piped::models::ChannelInfo) -> Option<Channel> {
    Some(Channel {
        id: ChannelId {
            id: info.id?,
            platform: PipedProvider::platform_id(),
        },
        name: info.name?,
        avatar: info.avatar_url.and_then(|u| Url::parse(&u).ok()),
        banner: info.banner_url.and_then(|u| Url::parse(&u).ok()),
        description: info.description.map(util::unescape_description),
        subscribers: info.subscriber_count.and_then(|s| s.try_into().ok()),
    })
}

fn piped_to_core_channel_item(item: piped::models::ChannelItem) -> Option<Channel> {
    Some(Channel {
        id: ChannelId {
            id: item
                .url
                .clone()?
                .strip_prefix("/channel/")
                .map(|s| s.to_string())
                .unwrap_or_else(|| item.url.unwrap()),
            platform: PipedProvider::platform_id(),
        },
        name: item.name?,
        avatar: item.thumbnail.and_then(|u| Url::parse(&u).ok()),
        banner: None,
        description: item.description.map(util::unescape_description),
        subscribers: item.subscribers.and_then(|s| s.try_into().ok()),
    })
}

fn piped_to_core_video(video: piped::models::StreamItem) -> Option<Video> {
    Some(Video {
        id: VideoId {
            id: video
                .url
                .strip_prefix("/watch?v=")
                .map(|s| s.to_string())
                .unwrap_or_else(|| video.url.clone()),
            platform: PipedProvider::platform_id(),
        },
        playable_url: Url::parse(&format!("https://youtube.com{}", video.url)).ok()?,
        uploader: Channel {
            id: ChannelId {
                id: video
                    .uploader_url
                    .clone()?
                    .strip_prefix("/channel/")
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| video.uploader_url.unwrap()),
                platform: PipedProvider::platform_id(),
            },
            name: video.uploader_name?,
            avatar: video
                .uploader_avatar
                .flatten()
                .and_then(|u| Url::parse(&u).ok()),
            banner: None,
            description: None,
            subscribers: None,
        },
        title: video.title,
        uploaded: video
            .uploaded
            .and_then(|u| Utc.timestamp_millis_opt(u).single())?,
        duration: Some(TimeDelta::seconds(video.duration as i64)),
        thumbnail: Url::parse(&video.thumbnail).ok(),
        description: video
            .short_description
            .flatten()
            .map(util::unescape_description),
        views: piped_to_core_views(video.views),
        likes: None,
        dislikes: None,
        is_live: None,
        requires_payment: piped_views_to_requires_payment(video.views),
    })
}

fn piped_to_core_error<T: Send + Sync + std::fmt::Debug + 'static>(
    error: piped::apis::Error<T>,
) -> pcore::Error {
    match error {
        piped::apis::Error::Reqwest(_) => pcore::Error::Networking(Box::new(error)),
        _ => pcore::Error::ProviderSpecific(Box::new(error)),
    }
}
