use std::time::Duration;

use serde_json::Value;

const USER_AGENT: &str = "Mozilla/5.0 (QtEmbedded; U; Linux; C) AppleWebKit/533.3 (KHTML, like Gecko) MAG200 stbapp ver: 4 rev: 1812 Safari/533.3";
const X_USER_AGENT: &str = "Model: MAG250; Link: Ethernet";
const TIMEOUT_SECS: u64 = 15;

pub struct Portal {
    base: String,
    mac: String,
    agent: ureq::Agent,
    token: String,
}

impl Portal {
    pub fn new(portal: &str, mac: &str) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(TIMEOUT_SECS))
            .build();

        Self {
            base: portal.trim().trim_end_matches('/').to_string(),
            mac: mac.trim().to_uppercase(),
            agent,
            token: String::new(),
        }
    }

    pub fn handshake(&mut self) -> Result<(), String> {
        let data = self.fetch_json("type=stb&action=handshake&JsHttpRequest=1-xml")?;
        let token = data
            .get("js")
            .and_then(|js| js.get("token"))
            .and_then(|token| token.as_str())
            .ok_or_else(|| "no token".to_string())?;
        self.token = token.to_string();
        Ok(())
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
        let referer = format!("{}/c/", self.base);
        let cookie = format!(
            "mac={}; stb_lang=en; timezone=Europe%2FLondon",
            self.mac
        );

        let response = {
            let mut request = self
                .agent
                .get(url)
                .set("User-Agent", USER_AGENT)
                .set("X-User-Agent", X_USER_AGENT)
                .set("Referer", &referer)
                .set("Cookie", &cookie)
                .set("Accept", "*/*")
                .set("Accept-Language", "en-US,en;q=0.9");

            if !params.is_empty() {
                request = request.query_pairs(params.iter().copied());
            }

            if !self.token.is_empty() {
                let auth = format!("Bearer {}", self.token);
                request = request.set("Authorization", &auth);
            }

            request.call()
        };

        match response {
            Ok(resp) => resp.into_string().map_err(|_| "bad body".to_string()),
            Err(ureq::Error::Status(code, _)) => Err(format!("HTTP {code}")),
            Err(ureq::Error::Transport(err)) => Err(transport_reason(&err)),
        }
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
