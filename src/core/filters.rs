const BAD_TAGS: &[&str] = &["4k", "8k", "uhd", "hevc", "fhd"];

pub fn channel_name_ok(name: &str) -> bool {
    let low = name.to_lowercase();
    if BAD_TAGS.iter().any(|tag| low.contains(*tag)) {
        return false;
    }
    low.contains("hd") || low.contains("sd")
}

pub fn channel_name_clean(name: &str) -> bool {
    let low = name.to_lowercase();
    if BAD_TAGS.iter().any(|tag| low.contains(*tag)) {
        return false;
    }
    !channel_name_ok(name)
}

pub fn movie_title_ok(title: &str) -> bool {
    (2010..=2026).any(|year| title.contains(year.to_string().as_str()))
}
