use chrono::{DateTime, Utc};
use serde::Deserialize;
use std::path::PathBuf;
use url::Url;

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Thumbnail {
    pub(crate) id: Option<String>,
    pub(crate) url: Url,
    // pub(crate) width: Option<u64>,
    // pub(crate) height: Option<u64>,
    // pub(crate) preference: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct VideoInformation {
    pub(crate) id: String,
    pub(crate) url: Option<Url>,
    pub(crate) original_url: Option<Url>,
    pub(crate) title: String,
    pub(crate) description: Option<String>,
    #[serde(with = "chrono::serde::ts_seconds_option", default)]
    pub(crate) timestamp: Option<DateTime<Utc>>,
    pub(crate) duration: Option<f64>,
    pub(crate) thumbnails: Vec<Thumbnail>,
    pub(crate) view_count: Option<u64>,
    pub(crate) like_count: Option<u64>,
    pub(crate) dislike_count: Option<u64>,
    pub(crate) channel_id: Option<String>,
    pub(crate) playlist_channel_id: Option<String>,
    pub(crate) channel: Option<String>,
    pub(crate) playlist_uploader: Option<String>,
    pub(crate) channel_follower_count: Option<u64>,
    pub(crate) live_status: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct ChannelInformation {
    pub(crate) id: String,
    pub(crate) channel: String,
    pub(crate) channel_follower_count: Option<u64>,
    pub(crate) description: Option<String>,
    pub(crate) thumbnails: Vec<Thumbnail>,
}

#[derive(Debug)]
pub enum DownloadOutput {
    Log(String),
    Progress(DownloadProgress),
    Finished(CompletionInformation),
    Error(crate::error::Error),
}

#[derive(Debug, Deserialize)]
pub struct DownloadProgress {
    pub status: DownloadStatus,
    #[serde(rename = "_percent")]
    pub percent: f64,
    pub eta: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct CompletionInformation {
    pub filename: PathBuf,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
pub enum DownloadStatus {
    #[serde(rename = "downloading")]
    Downloading,
    #[serde(rename = "finished")]
    Finished,
}
