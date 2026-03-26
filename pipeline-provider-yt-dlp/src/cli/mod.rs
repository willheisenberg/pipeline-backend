mod types;

use crate::error::Error;
pub(crate) use types::*;
pub use types::{CompletionInformation, DownloadOutput, DownloadProgress, DownloadStatus};

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::{process::Command, sync::Semaphore};
use url::Url;

use std::ops::RangeInclusive;

use std::{ffi::OsStr, pin::Pin, process::Stdio};

use futures::Stream;

// Spawning too many yt-dlp commands at once is very inperformant.
// Ensure only a limited amout is spawned using a semaphore.
static SEMAPHORE: Semaphore = Semaphore::const_new(5);

pub(crate) async fn playlist(
    url: &Url,
    range: RangeInclusive<u64>,
) -> Result<Vec<VideoInformation>, Error> {
    let range = format!("{}:{}", range.start(), range.end());

    let _guard = SEMAPHORE.acquire().await;
    let output = Command::new("yt-dlp")
        .arg("--dump-json")
        .arg("--flat-playlist")
        .arg("--extractor-args")
        .arg("youtubetab:approximate_date")
        .arg("-I")
        .arg(range)
        .arg(url.as_str())
        .output()
        .await?;

    Ok(serde_json::Deserializer::from_slice(&output.stdout)
        .into_iter::<VideoInformation>()
        .collect::<Result<Vec<_>, _>>()?)
}

// TODO: Does not seem to support getting channels?
pub(crate) async fn search(
    prefix: &str,
    query: &str,
    range: RangeInclusive<u64>,
) -> Result<Vec<VideoInformation>, Error> {
    let query = format!("{}{}:{}", prefix, range.end(), query);
    let range = format!("{}:{}", range.start(), range.end());

    let _guard = SEMAPHORE.acquire().await;
    let output = Command::new("yt-dlp")
        .arg("--dump-json")
        .arg("--flat-playlist")
        .arg("--extractor-args")
        .arg("youtubetab:approximate_date")
        .arg("-I")
        .arg(range)
        .arg(query)
        .output()
        .await?;

    Ok(serde_json::Deserializer::from_slice(&output.stdout)
        .into_iter::<VideoInformation>()
        .collect::<Result<Vec<_>, _>>()?)
}

pub(crate) async fn video_information(url: &Url) -> Result<VideoInformation, Error> {
    let _guard = SEMAPHORE.acquire().await;
    let output = Command::new("yt-dlp")
        .arg("--dump-json")
        .arg(url.as_str())
        .output()
        .await?;
    Ok(serde_json::from_slice(&output.stdout)?)
}

pub(crate) async fn channel_information(url: &Url) -> Result<ChannelInformation, Error> {
    let _guard = SEMAPHORE.acquire().await;
    let output = Command::new("yt-dlp")
        .arg("-I")
        .arg("0")
        .arg("-O")
        .arg("playlist:%()j")
        .arg(url.as_str())
        .output()
        .await?;
    Ok(serde_json::from_slice(&output.stdout)?)
}

pub fn download<I: IntoIterator<Item = S>, S: AsRef<OsStr>>(
    url: &Url,
    args: I,
) -> Result<Pin<Box<impl Stream<Item = DownloadOutput> + use<I, S>>>, Error> {
    let mut child = Command::new("yt-dlp")
        .args(args)
        .arg("--progress")
        .arg("--progress-template")
        .arg("%(progress)j\n")
        .arg("--print")
        .arg("after_move:%()j\n")
        .arg(url.as_str())
        .stdout(Stdio::piped())
        .spawn()?;
    let stdout = child.stdout.take().unwrap();
    let mut stdout = BufReader::new(stdout);
    let mut buf = String::new();
    Ok(Box::pin(async_stream::stream! {
        loop {
            let read = stdout.read_line(&mut buf).await;
            match read {
                Ok(r) => {
                    if r == 0 {
                        return;
                    }
                }
                Err(e) => {
                    yield DownloadOutput::Error(e.into());
                }
            }

            buf = buf.trim().to_owned();

            if buf.is_empty() {
                continue;
            }

            if !buf.starts_with('{') {
                yield DownloadOutput::Log(buf.clone());
                buf.clear();
                continue;
            }

            let parsed = serde_json::from_str(&buf);
            match parsed {
                Ok(l) => {
                    yield DownloadOutput::Progress(l)
                },
                Err(_) => {
                    let completion = serde_json::from_str(&buf);
                    match completion {
                        Ok(c) => { yield DownloadOutput::Finished(c) },
                        Err(e) => {
                            yield DownloadOutput::Error(e.into());
                        }
                    }
                }
            }

            buf.clear();
        }
    }))
}
