#[derive(Clone, Copy)]
pub enum MediaKind {
    Live,
    Vod,
    Series,
}

impl MediaKind {
    pub fn title(&self) -> &'static str {
        match self {
            MediaKind::Live => "Live Channels",
            MediaKind::Vod => "VOD Movies",
            MediaKind::Series => "Series",
        }
    }
}
