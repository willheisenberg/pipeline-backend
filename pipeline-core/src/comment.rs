use chrono::{DateTime, Utc};

use crate::{Channel, PlatformId};

/// The order in which [Comments][Comment] of a video are returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CommentOrder {
    /// Most popular comments first.
    #[default]
    Top,
    /// Most recent comments first.
    Newest,
}

/// An opaque token to fetch further [Comments][Comment], either the next page of a video's
/// comments or the replies to a comment.
///
/// Only the provider that created the token can interpret it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CommentContinuation {
    pub platform: PlatformId,
    pub token: String,
}

/// A comment to a video.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Comment {
    pub id: String,
    /// The author of the comment, [None] if unknown (e.g. deleted accounts).
    pub author: Option<Channel>,
    /// The text of the comment as plain text.
    pub text: String,
    pub uploaded: Option<DateTime<Utc>>,
    pub likes: Option<u64>,
    pub reply_count: u64,
    /// A token to fetch the replies to this comment, [None] if there are none.
    pub replies: Option<CommentContinuation>,
    /// Whether the comment was written by the uploader of the video.
    pub by_uploader: bool,
    /// Whether the uploader pinned the comment.
    pub pinned: bool,
    /// Whether the uploader marked the comment with a heart.
    pub hearted: bool,
}

/// A page of [Comments][Comment].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct CommentPage {
    pub comments: Vec<Comment>,
    /// The total number of comments, if known.
    pub count: Option<u64>,
    /// A token to fetch the next page, [None] if this is the last page.
    pub next: Option<CommentContinuation>,
}
