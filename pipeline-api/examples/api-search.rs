use futures::StreamExt;
use pcore::Provider;
use pcore::SearchStreamResult;
use pipeline_api::PipelineApi;
use ppeertube::PeertubeProvider;
use ppiped::{PipedProvider, RequestOrder};
use std::io;
use url::Url;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();
    let client = reqwest::Client::new();
    let piped_provider = PipedProvider::new(
        client.clone(),
        vec![
            Url::parse("https://pipedapi.kavin.rocks").unwrap(),
            Url::parse("https://pipedapi-libre.kavin.rocks").unwrap(),
            Url::parse("https://pipedapi.syncpundit.io").unwrap(),
        ],
        RequestOrder::Random,
    );
    let peertube_provider = PeertubeProvider::new(
        client.clone(),
        Url::parse("https://sepiasearch.org/").unwrap(),
    );

    let mut api = PipelineApi::new();
    api.register(piped_provider);
    api.register(peertube_provider);

    let args: String = std::env::args().skip(1).collect();

    let result_stream = api.search(&args);
    let mut result_stream = result_stream.enumerate();

    let stdin = io::stdin();
    let mut buf = String::new();

    while let Some((i, result)) = result_stream.next().await {
        match &result {
            SearchStreamResult::NextItem(v) => match v {
                pcore::SearchItem::Video(v) => {
                    println!("{:02} (VIDEO): {} -- {}", i, v.uploader.name, v.title);

                    loop {
                        buf.clear();
                        stdin.read_line(&mut buf)?;

                        match buf.trim() {
                            "v" => {
                                println!("\tUrl: {}", v.playable_url);
                                println!("\tUploaded: {}", v.uploaded);
                                if let Some(thumbnail) = &v.thumbnail {
                                    println!("\tThumbnail: {}", thumbnail);
                                }
                                if let Some(duration) = &v.duration {
                                    println!("\tDuration: {}s", duration.num_seconds());
                                }
                                if let Some(views) = v.views {
                                    println!("\tViews: {}", views);
                                }
                                if let Some(likes) = v.likes {
                                    println!("\tLikes: {}", likes);
                                }
                                if let Some(dislikes) = v.dislikes {
                                    println!("\tDislikes: {}", dislikes);
                                }
                                if let Some(description) = &v.description {
                                    println!("\tDescription:");
                                    println!("\t\t{}", description.replace('\n', "\n\t\t"));
                                }
                            }
                            _ => break,
                        }
                    }
                }
                pcore::SearchItem::Channel(c) => {
                    println!("{:02} (CHANN): {}", i, c.name);

                    loop {
                        buf.clear();
                        stdin.read_line(&mut buf)?;

                        match buf.trim() {
                            "c" => {
                                if let Some(subscribers) = c.subscribers {
                                    println!("\tSubscribers: {}", subscribers);
                                }
                                if let Some(banner) = &c.banner {
                                    println!("\tBanner: {}", banner);
                                }
                                if let Some(avatar) = &c.avatar {
                                    println!("\tAvatar: {}", avatar);
                                }
                                if let Some(description) = &c.description {
                                    println!("\tDescription:");
                                    println!("\t\t{}", description.replace('\n', "\n\t\t"));
                                }
                            }
                            _ => break,
                        }
                    }
                }
            },
            SearchStreamResult::Loading(c) => {
                println!("{:02} (LOADI): {:?}", i, c);
            }
            SearchStreamResult::Loaded(c) => {
                println!("{:02} (LOADD): {:?})", i, c);
            }
            SearchStreamResult::ErrorLoading(c, e) => {
                println!("{:02} (ERROR): {:?} -- {}", i, c, e);
            }
        }
    }

    Ok(())
}
