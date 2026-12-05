use std::time::Duration;

use serde_json::{Value, json};

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64)";
const TIMEOUT_SECS: u64 = 15;
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

pub struct XtreamPortal {
    base: String,
    username: String,
    password: String,
    agent: ureq::Agent,
    server: String,
}

impl XtreamPortal {
    pub fn new(portal: &str, username: &str, password: &str) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(TIMEOUT_SECS))
            .build();

        Self {
            base: portal.trim().trim_end_matches('/').to_string(),
            username: username.trim().to_string(),
            password: password.to_string(),
            agent,
            server: String::new(),
        }
    }

    pub fn handshake(&mut self) -> Result<(), String> {
        let data = self.api(&[])?;
        let auth = data
            .get("user_info")
            .and_then(|user| user.get("auth"))
            .and_then(text)
            .unwrap_or_default();

        if auth != "1" {
            return Err("auth failed".to_string());
        }

        if let Some(server) = data.get("server_info") {
            let url = server.get("url").and_then(text).unwrap_or_default();
            let port = server.get("port").and_then(text).unwrap_or_default();

            if !url.is_empty() {
                let mut base = if url.starts_with("http") {
                    url
                } else {
                    format!("http://{url}")
                };

                if !port.is_empty() && port != "80" && port != "443" {
                    base = format!("{base}:{port}");
                }

                self.server = base;
            }
        }

        Ok(())
    }

    pub fn fetch_json(&self, query: &str) -> Result<Value, String> {
        self.dispatch(&query_params(query))
    }

    pub fn fetch_json_pairs(&self, params: &[(&str, &str)]) -> Result<Value, String> {
        self.dispatch(params)
    }

    fn api(&self, extra: &[(&str, &str)]) -> Result<Value, String> {
        let url = format!("{}/player_api.php", self.base);
        let mut params = vec![
            ("username", self.username.as_str()),
            ("password", self.password.as_str()),
        ];
        params.extend(extra.iter().copied());

        let response = self
            .agent
            .get(&url)
            .set("User-Agent", USER_AGENT)
            .set("Accept", "application/json")
            .query_pairs(params.into_iter())
            .call();

        match response {
            Ok(response) => response
                .into_string()
                .map_err(|_| "bad body".to_string())
                .and_then(|body| parse_json(&body).ok_or_else(|| "bad body".to_string())),
            Err(ureq::Error::Status(code, response)) => {
                let body = response.into_string().unwrap_or_default();
                parse_json(&body).ok_or_else(|| format!("HTTP {code}"))
            }
            Err(ureq::Error::Transport(err)) => Err(transport_reason(&err)),
        }
    }

    fn dispatch(&self, params: &[(&str, &str)]) -> Result<Value, String> {
        let get = |name: &str| {
            params
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| *value)
                .unwrap_or("")
        };

        let kind = get("type");
        let action = get("action");

        if action == "create_link" {
            return self.create_link(get("cmd"), get("series"), get("season"));
        }

        match (kind, action) {
            ("stb", "handshake") => self.api(&[]),
            ("stb", "get_profile") | ("account_info", _) => self.account_info(),
            ("itv", "get_genres") => self.categories("get_live_categories"),
            ("vod", "get_categories") => self.categories("get_vod_categories"),
            ("series", "get_categories") => self.categories("get_series_categories"),
            ("itv", "get_ordered_list") => self.streams(
                "get_live_streams",
                "category_id",
                get("genre"),
                StreamKind::Live,
            ),
            ("vod", "get_ordered_list") => self.streams(
                "get_vod_streams",
                "category_id",
                get("category"),
                StreamKind::Movie,
            ),
            ("series", "get_ordered_list") if !get("movie_id").is_empty() => {
                self.seasons(get("movie_id"))
            }
            ("series", "get_ordered_list") => self.streams(
                "get_series",
                "category_id",
                get("category"),
                StreamKind::Series,
            ),
            _ => self.api(&[]),
        }
    }

    fn account_info(&self) -> Result<Value, String> {
        let data = self.api(&[])?;
        let user = data.get("user_info");
        let expiry = user
            .and_then(|user| user.get("exp_date"))
            .and_then(text)
            .and_then(|value| value.parse::<i64>().ok())
            .unwrap_or(0);
        let phone = if expiry > 0 {
            format_expiry(expiry)
        } else {
            String::new()
        };
        let status = user
            .and_then(|user| user.get("status"))
            .and_then(text)
            .unwrap_or_default();

        Ok(json!({
            "js": {
                "phone": phone,
                "username": self.username,
                "status": status,
            }
        }))
    }

    fn categories(&self, action: &str) -> Result<Value, String> {
        let data = self.api(&[("action", action)])?;
        let items = data.as_array().map(Vec::as_slice).unwrap_or(&[]);
        let categories: Vec<Value> = items
            .iter()
            .filter_map(|item| {
                let id = item
                    .get("category_id")
                    .or_else(|| item.get("id"))
                    .and_then(text)?;

                if id == "*" {
                    return None;
                }

                let name = item
                    .get("category_name")
                    .or_else(|| item.get("title"))
                    .or_else(|| item.get("name"))
                    .and_then(text)
                    .unwrap_or_else(|| "Unknown".to_string());

                Some(json!({
                    "id": id,
                    "title": name.clone(),
                    "name": name,
                    "total_items": 0,
                }))
            })
            .collect();

        Ok(json!({ "js": categories }))
    }

    fn streams(
        &self,
        action: &str,
        filter: &str,
        category: &str,
        kind: StreamKind,
    ) -> Result<Value, String> {
        let mut params = vec![("action", action)];

        if !category.is_empty() {
            params.push((filter, category));
        }

        let data = self.api(&params)?;
        let items = data.as_array().map(Vec::as_slice).unwrap_or(&[]);
        let streams: Vec<Value> = items
            .iter()
            .filter_map(|item| self.stream(item, kind))
            .collect();
        let total = streams.len();

        Ok(json!({
            "js": {
                "data": streams,
                "total_items": total,
            }
        }))
    }

    fn stream(&self, item: &Value, kind: StreamKind) -> Option<Value> {
        let id = item
            .get("stream_id")
            .or_else(|| item.get("series_id"))
            .or_else(|| item.get("id"))
            .and_then(text)?;
        let name = item
            .get("name")
            .or_else(|| item.get("title"))
            .and_then(text)
            .unwrap_or_else(|| "Unknown".to_string());
        let logo = item.get("stream_icon").and_then(text).unwrap_or_default();
        let cmd = match kind {
            StreamKind::Live => self.live_url(&id),
            StreamKind::Movie => self.movie_url(&id, &extension(item)),
            StreamKind::Series => self.series_url(&id, &extension(item)),
        };

        Some(json!({
            "id": id.clone(),
            "name": name.clone(),
            "title": name,
            "cmd": cmd,
            "logo": logo,
            "xtream_stream_id": id,
        }))
    }

    fn seasons(&self, series_id: &str) -> Result<Value, String> {
        let data = self.api(&[("action", "get_series_info"), ("series_id", series_id)])?;
        let mut seasons = Vec::new();

        if let Some(episodes) = data.get("episodes").and_then(Value::as_object) {
            let mut keys: Vec<&String> = episodes.keys().collect();
            keys.sort();

            for key in keys {
                let Some(list) = episodes.get(key).and_then(Value::as_array) else {
                    continue;
                };

                let mut numbers = Vec::new();
                for episode in list {
                    if let Some(number) = episode.get("episode_num").and_then(episode_number) {
                        if number > 0 {
                            numbers.push(number);
                        }
                    }
                }

                if numbers.is_empty() {
                    numbers = (1..=list.len()).map(|number| number as u32).collect();
                }

                seasons.push(json!({
                    "id": key,
                    "name": format!("Season {key}"),
                    "series": numbers,
                    "cmd": series_id,
                }));
            }
        }

        let total = seasons.len();

        Ok(json!({
            "js": {
                "data": seasons,
                "total_items": total,
            }
        }))
    }

    fn create_link(&self, cmd: &str, series: &str, season: &str) -> Result<Value, String> {
        if cmd.starts_with("http") {
            return Ok(json!({ "js": cmd }));
        }

        if !series.is_empty() {
            if let Some(url) = self.episode_url(cmd, season, series) {
                return Ok(json!({ "js": url }));
            }
        }

        Err("no cmd".to_string())
    }

    fn episode_url(&self, series_id: &str, season_id: &str, number: &str) -> Option<String> {
        let data = self
            .api(&[("action", "get_series_info"), ("series_id", series_id)])
            .ok()?;
        let episodes = data.get("episodes")?.as_object()?;

        let mut lists: Vec<&Vec<Value>> = Vec::new();

        if !season_id.is_empty() {
            if let Some(list) = episodes.get(season_id).and_then(Value::as_array) {
                lists.push(list);
            }
        } else {
            let mut keys: Vec<&String> = episodes.keys().collect();
            keys.sort();

            for key in keys {
                if let Some(list) = episodes.get(key).and_then(Value::as_array) {
                    lists.push(list);
                }
            }
        }

        let wanted = number.trim().parse::<u32>().ok();

        for list in &lists {
            for episode in *list {
                let matched = match (wanted, episode.get("episode_num").and_then(episode_number)) {
                    (Some(wanted), Some(found)) => wanted == found,
                    _ => false,
                };

                if matched {
                    return self.episode_from(episode);
                }
            }
        }

        let wanted = wanted?;
        let index = wanted.saturating_sub(1) as usize;
        let flat: Vec<&Value> = lists.iter().flat_map(|list| list.iter()).collect();

        flat.get(index).and_then(|episode| self.episode_from(episode))
    }

    fn episode_from(&self, episode: &Value) -> Option<String> {
        let id = episode.get("id").and_then(text)?;
        Some(self.series_url(&id, &extension(episode)))
    }

    fn stream_base(&self) -> &str {
        if self.server.is_empty() {
            &self.base
        } else {
            &self.server
        }
    }

    fn live_url(&self, id: &str) -> String {
        format!(
            "{}/live/{}/{}/{id}.m3u8",
            self.stream_base(),
            self.username,
            self.password
        )
    }

    fn movie_url(&self, id: &str, extension: &str) -> String {
        format!(
            "{}/movie/{}/{}/{id}.{extension}",
            self.stream_base(),
            self.username,
            self.password
        )
    }

    fn series_url(&self, id: &str, extension: &str) -> String {
        format!(
            "{}/series/{}/{}/{id}.{extension}",
            self.stream_base(),
            self.username,
            self.password
        )
    }
}

#[derive(Clone, Copy)]
enum StreamKind {
    Live,
    Movie,
    Series,
}

fn query_params(query: &str) -> Vec<(&str, &str)> {
    query
        .split('&')
        .filter_map(|part| part.split_once('='))
        .collect()
}

fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn extension(item: &Value) -> String {
    item.get("container_extension")
        .and_then(text)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "mp4".to_string())
}

fn episode_number(value: &Value) -> Option<u32> {
    value
        .as_u64()
        .map(|number| number as u32)
        .or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()))
}

fn parse_json(body: &str) -> Option<Value> {
    if let Ok(value) = serde_json::from_str::<Value>(body) {
        return Some(value);
    }

    let start = body.find(|ch| ch == '{' || ch == '[')?;
    let end = body.rfind(|ch| ch == '}' || ch == ']')?;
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

fn format_expiry(epoch: i64) -> String {
    let days = epoch.div_euclid(86_400);
    let seconds = epoch.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = seconds / 3_600;
    let minute = (seconds % 3_600) / 60;
    let hour12 = match hour % 12 {
        0 => 12,
        value => value,
    };
    let suffix = if hour < 12 { "AM" } else { "PM" };
    let name = MONTHS[(month - 1) as usize];

    format!("{name} {day:02}, {year}, {hour12:02}:{minute:02} {suffix}")
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };

    (
        if month <= 2 { year + 1 } else { year },
        month as u32,
        day as u32,
    )
}
