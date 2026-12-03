pub fn domain_of(url: &str) -> String {
    let trimmed = url.trim();
    let host = trimmed.split("://").last().unwrap_or(trimmed);
    let host = host.split('/').next().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host);
    host.strip_prefix("www.").unwrap_or(host).to_string()
}
