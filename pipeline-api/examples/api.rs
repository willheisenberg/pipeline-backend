use futures::StreamExt;
use pcore::ChannelId;
use pcore::Provider;
use pcore::VideoFetcherStreamResult;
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

    let mut args: Vec<_> = std::env::args().skip(1).collect();

    if args.is_empty() {
        args = vec![
            "piped:UCld68syR8Wi-GY_n4CaoJGA".to_owned(),
            "piped:UCVls1GmFKf6WlTraIb_IaJg".to_owned(),
            "peertube:thelinuxexperiment_channel@tilvids.com".to_owned(),
            "peertube:techlore@neat.tube".to_owned(),
        ];
    }

    let result_stream = api.videos_for_channels(
        &args
            .into_iter()
            .map(|s| ChannelId {
                id: s.split(':').last().unwrap().to_owned(),
                platform: match s.split(':').next().unwrap() {
                    "piped" => PipedProvider::platform_id(),
                    "peertube" => PeertubeProvider::platform_id(),
                    _ => panic!("Unknown provider"),
                },
            })
            .collect::<Vec<_>>(),
    );
    let mut result_stream = result_stream.enumerate();

    let stdin = io::stdin();
    let mut buf = String::new();

    while let Some((i, result)) = result_stream.next().await {
        match &result {
            VideoFetcherStreamResult::NextVideo(v) => {
                println!("{:02} (VIDEO): {} -- {}", i, v.uploader.name, v.title);

                loop {
                    buf.clear();
                    stdin.read_line(&mut buf)?;

                    match buf.trim() {
                        "v" => {
                            let info = api.video_information(&v.id).await?;
                            println!("\tUrl: {}", v.playable_url);
                            println!("\tUploaded: {}", v.uploaded);
                            if let Some(thumbnail) = &v.thumbnail {
                                println!("\tThumbnail: {}", thumbnail);
                            }
                            if let Some(duration) = &v.duration {
                                println!("\tDuration: {}s", duration.num_seconds());
                            }
                            if let Some(views) = info.views {
                                println!("\tViews: {}", views);
                            }
                            if let Some(likes) = info.likes {
                                println!("\tLikes: {}", likes);
                            }
                            if let Some(dislikes) = info.dislikes {
                                println!("\tDislikes: {}", dislikes);
                            }
                            if let Some(description) = info.description {
                                println!("\tDescription:");
                                println!("\t\t{}", description.replace('\n', "\n\t\t"));
                            }
                        }
                        "c" => {
                            let info = api.channel_information(&v.uploader.id).await?;
                            if let Some(subscribers) = info.subscribers {
                                println!("\tSubscribers: {}", subscribers);
                            }
                            if let Some(avatar) = &v.uploader.avatar {
                                println!("\tAvatar: {}", avatar);
                            }
                            if let Some(banner) = info.banner {
                                println!("\tBanner: {}", banner);
                            }
                            if let Some(description) = info.description {
                                println!("\tDescription:");
                                println!("\t\t{}", description.replace('\n', "\n\t\t"));
                            }
                        }
                        _ => break,
                    }
                }
            }
            VideoFetcherStreamResult::Loading(c) => {
                println!("{:02} (LOADI): {:?}", i, c);
            }
            VideoFetcherStreamResult::Loaded(c) => {
                println!("{:02} (LOADD): {:?})", i, c);
            }
            VideoFetcherStreamResult::ErrorLoading(c, e) => {
                println!("{:02} (ERROR): {:?} -- {}", i, c, e);
            }
        }
    }

    Ok(())
}
