use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

use serde_json::Value;

const USER_AGENT: &str = "Mozilla/5.0 (QtEmbedded; U; Linux; C) AppleWebKit/533.3 (KHTML, like Gecko) MAG200 stbapp ver: 4 rev: 1812 Safari/533.3";
const X_USER_AGENT: &str = "Model: MAG250; Link: Ethernet";
const TIMEOUT_SECS: u64 = 15;
const HANDSHAKE_ATTEMPTS: usize = 3;
const MAX_REDIRECTS: usize = 5;

pub struct MacPortal {
    base: String,
    mac: String,
    agent: ureq::Agent,
    token: String,
    cookies: RefCell<HashMap<String, String>>,
}

impl MacPortal {
    pub fn new(portal: &str, mac: &str) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(TIMEOUT_SECS))
            .redirects(0)
            .build();

        Self {
            base: portal.trim().trim_end_matches('/').to_string(),
            mac: mac.trim().to_uppercase(),
            agent,
            token: String::new(),
            cookies: RefCell::new(HashMap::new()),
        }
    }

    pub fn handshake(&mut self) -> Result<(), String> {
        for attempt in 0..HANDSHAKE_ATTEMPTS {
            if attempt > 0 {
                std::thread::sleep(Duration::from_millis(500 * attempt as u64));
            }

            let data = self.fetch_json("type=stb&action=handshake&JsHttpRequest=1-xml")?;
            if let Some(token) = token_of(&data) {
                self.token = token;
                return Ok(());
            }
        }

        Err("no token".to_string())
    }

    pub fn fetch_json(&self, query: &str) -> Result<Value, String> {
        let url = format!("{}/portal.php?{}", self.base, query);
        self.fetch_json_at(&url, &[])
    }

    pub fn fetch_json_pairs(&self, params: &[(&str, &str)]) -> Result<Value, String> {
        let url = format!("{}/portal.php", self.base);
        self.fetch_json_at(&url, params)
    }

    fn fetch_json_at(&self, url: &str, params: &[(&str, &str)]) -> Result<Value, String> {
        let body = self.get(url, params)?;
        parse_json(&body).ok_or_else(|| "bad body".to_string())
    }

    fn get(&self, url: &str, params: &[(&str, &str)]) -> Result<String, String> {
        let mut current = url.to_string();
        let mut query: Vec<(&str, &str)> = params.to_vec();

        for _ in 0..=MAX_REDIRECTS {
            let response = {
                let mut request = self
                    .agent
                    .get(&current)
                    .set("User-Agent", USER_AGENT)
                    .set("X-User-Agent", X_USER_AGENT)
                    .set("Referer", &format!("{}/c/", self.base))
                    .set("Cookie", &self.cookie_header())
                    .set("Accept", "*/*")
                    .set("Accept-Language", "en-US,en;q=0.9");

                if !query.is_empty() {
                    request = request.query_pairs(query.iter().copied());
                }

                if !self.token.is_empty() && same_host(&current, &self.base) {
                    let auth = format!("Bearer {}", self.token);
                    request = request.set("Authorization", &auth);
                }

                request.call()
            };

            let response = match response {
                Ok(response) => response,
                Err(ureq::Error::Status(code, response)) => {
                    self.store_cookies(&response);
                    return Err(format!("HTTP {code}"));
                }
                Err(ureq::Error::Transport(err)) => return Err(transport_reason(&err)),
            };

            self.store_cookies(&response);

            if is_redirect(response.status()) {
                if let Some(location) = response.header("location") {
                    current = resolve_location(&current, location);
                    query.clear();
                    continue;
                }
            }

            return response.into_string().map_err(|_| "bad body".to_string());
        }

        Err("too many redirects".to_string())
    }

    fn cookie_header(&self) -> String {
        let mut pairs = vec![
            ("mac".to_string(), self.mac.clone()),
            ("stb_lang".to_string(), "en".to_string()),
            ("timezone".to_string(), "Europe%2FLondon".to_string()),
        ];

        for (name, value) in self.cookies.borrow().iter() {
            match pairs.iter_mut().find(|(key, _)| key == name) {
                Some(pair) => pair.1 = value.clone(),
                None => pairs.push((name.clone(), value.clone())),
            }
        }

        pairs
            .into_iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join("; ")
    }

    fn store_cookies(&self, response: &ureq::Response) {
        let mut jar = self.cookies.borrow_mut();

        for header in response.all("set-cookie") {
            let pair = header.split(';').next().unwrap_or("").trim();
            let Some((name, value)) = pair.split_once('=') else {
                continue;
            };

            let name = name.trim();
            if name.is_empty() {
                continue;
            }

            let value = value.trim();
            if value.is_empty() {
                jar.remove(name);
            } else {
                jar.insert(name.to_string(), value.to_string());
            }
        }
    }
}

fn token_of(data: &Value) -> Option<String> {
    let token = data.get("js")?.get("token")?;

    match token {
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        Value::Number(number) if number.as_f64() == Some(0.0) => None,
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn is_redirect(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

fn resolve_location(current: &str, location: &str) -> String {
    let location = location.trim();
    if location.starts_with("http://") || location.starts_with("https://") {
        return location.to_string();
    }

    let Some((scheme, rest)) = current.split_once("://") else {
        return location.to_string();
    };

    if location.starts_with("//") {
        return format!("{scheme}:{location}");
    }

    let authority_end = rest.find('/').unwrap_or(rest.len());
    let authority = &rest[..authority_end];

    if location.starts_with('/') {
        return format!("{scheme}://{authority}{location}");
    }

    let path = &rest[authority_end..];
    let dir_end = path.rfind('/').map(|index| index + 1).unwrap_or(0);
    format!("{scheme}://{authority}{}{}", &path[..dir_end], location)
}

fn same_host(left: &str, right: &str) -> bool {
    host_of(left).eq_ignore_ascii_case(host_of(right))
}

fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map(|(_, rest)| rest).unwrap_or(url);
    let end = rest
        .find(|ch| ch == '/' || ch == '?' || ch == '#')
        .unwrap_or(rest.len());
    let authority = &rest[..end];
    let authority = authority
        .rsplit_once('@')
        .map(|(_, host)| host)
        .unwrap_or(authority);

    match authority.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() && port.chars().all(|ch| ch.is_ascii_digit()) => host,
        _ => authority,
    }
}

fn parse_json(body: &str) -> Option<Value> {
    if let Ok(value) = serde_json::from_str::<Value>(body) {
        return Some(value);
    }

    let start = body.find('{')?;
    let end = body.rfind('}')?;
    if end <= start {
        return None;
    }
    serde_json::from_str::<Value>(&body[start..=end]).ok()
}

fn transport_reason(err: &ureq::Transport) -> String {
    let text = err.to_string().to_lowercase();
    if text.contains("timed out") || text.contains("timeout") {
        "timeout".to_string()
    } else {
        "connection".to_string()
    }
}
