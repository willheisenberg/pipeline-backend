use chrono::{DateTime, Utc};
use url::Url;

use crate::{PlatformId, Video};

/// An opaque token to fetch further [Posts][Post] of a channel.
///
/// Only the provider that created the token can interpret it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PostContinuation {
    pub platform: PlatformId,
    pub token: String,
}

/// A poll attached to a [Post].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Poll {
    pub choices: Vec<String>,
    pub votes: Option<u64>,
}

/// A post of a channel, e.g. on the "Posts" tab of a YouTube channel.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Post {
    pub id: String,
    /// The text of the post as plain text.
    pub text: String,
    pub published: Option<DateTime<Utc>>,
    /// The publishing date as given by the platform, e.g. "2 days ago".
    pub published_text: String,
    pub likes: Option<u64>,
    /// Attached images, in their largest resolution.
    pub images: Vec<Url>,
    /// An attached video.
    pub video: Option<Video>,
    /// An attached poll.
    pub poll: Option<Poll>,
}

/// A page of [Posts][Post].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct PostPage {
    pub posts: Vec<Post>,
    /// A token to fetch the next page, [None] if this is the last page.
    pub next: Option<PostContinuation>,
}
