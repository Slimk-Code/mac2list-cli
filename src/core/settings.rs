use std::fs;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::session_store;

const FILE_NAME: &str = "settings.json";

#[derive(Default, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub vlc_path: String,
}

pub fn load() -> Settings {
    let Ok(path) = path() else {
        return Settings::default();
    };
    let Ok(text) = fs::read_to_string(path) else {
        return Settings::default();
    };

    serde_json::from_str(&text).unwrap_or_default()
}

pub fn save(settings: &Settings) -> io::Result<PathBuf> {
    let dir = session_store::data_dir()?;
    fs::create_dir_all(&dir)?;

    let path = dir.join(FILE_NAME);
    let json = serde_json::to_string_pretty(settings).map_err(io::Error::other)?;
    fs::write(&path, json)?;

    Ok(path)
}

pub fn path() -> io::Result<PathBuf> {
    Ok(session_store::data_dir()?.join(FILE_NAME))
}
