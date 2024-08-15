use url::Url;

use crate::PlatformId;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChannelId {
    pub id: String,
    pub platform: PlatformId,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Channel {
    pub id: ChannelId,
    pub name: String,

    pub avatar: Option<Url>,
    pub banner: Option<Url>,
    pub description: Option<String>,
    pub subscribers: Option<u64>,
}

impl Channel {
    pub fn merge(self, other: Channel) -> Self {
        Self {
            id: other.id,
            name: other.name,
            avatar: other.avatar.or(self.avatar),
            banner: other.banner.or(self.banner),
            description: other.description.or(self.description),
            subscribers: other.subscribers.or(self.subscribers),
        }
    }
}
