use futures::{Stream, StreamExt};
use std::pin::Pin;

use crate::Error;
use crate::PlatformId;
use crate::SearchItem;

pub trait SearchStream: Stream<Item = SearchStreamResult> + Send + Sync {}
impl<T> SearchStream for T where T: Stream<Item = SearchStreamResult> + Send + Sync {}

#[derive(Debug)]
#[allow(clippy::large_enum_variant)] // The most likely is `NextVideo`; as mentioned in the documentation, if the largest instance occures the most, this lint is counterproductive in that cae.
pub enum SearchStreamResult {
    /// A platform is loading.
    Loading(PlatformId),
    /// The platform finished loading and has items ready.
    Loaded(PlatformId),
    /// The platform failed to load.
    ErrorLoading(PlatformId, Error),
    /// The next search result is ready.
    NextItem(SearchItem),
}

pub fn merge_search_streams(
    mut streams: Vec<Pin<Box<dyn SearchStream>>>,
) -> impl Stream<Item = SearchStreamResult> {
    async_stream::stream! {
        let mut idx = 0;

        loop {
            if streams.is_empty() {
                break;
            }

            idx = (idx + 1) % streams.len();

            match streams.get_mut(idx).unwrap().next().await {
                Some(r) => {
                    yield r;
                },
                None => {
                    streams.remove(idx);
                }
            }
        }
    }
}
