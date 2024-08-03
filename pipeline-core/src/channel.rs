use url::Url;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChannelId {
    pub id: String,
    pub platform: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Channel {
    pub id: ChannelId,
    pub name: String,

    pub avatar: Option<Url>,
}

pub struct AdditionalChannelData {
    pub banner: Option<Url>,
    pub description: Option<String>,
    pub subscribers: Option<u64>,
}
