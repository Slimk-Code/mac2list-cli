use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::session_store::{self, Section, SessionRecord};

pub struct Output {
    pub live: PathBuf,
    pub movies: PathBuf,
    pub series: PathBuf,
}

pub fn generate(record: &SessionRecord) -> io::Result<Output> {
    let id = session_store::session_id(&record.session.portal, &record.session.mac);
    let dir = session_store::data_dir()?.join("output").join(&id);
    fs::create_dir_all(&dir)?;

    let live = dir.join(format!("{id}_LIVE.m3u"));
    let movies = dir.join(format!("{id}_MOVIE.m3u"));
    let series = dir.join(format!("{id}_SERIE.m3u"));

    let live_text = live_playlist(&record.data.live);
    let movie_text = movie_playlist(&record.data.vod);
    let series_text = series_playlist(&record.data.series);

    write(&live, &live_text)?;
    write(&movies, &movie_text)?;
    write(&series, &series_text)?;

    Ok(Output {
        live,
        movies,
        series,
    })
}

fn live_playlist(section: &Section) -> String {
    let mut lines = vec!["#EXTM3U".to_string()];

    for category in &section.categories {
        if category.id == "*" {
            continue;
        }

        let group = text(&category.title, "General");
        for channel in &category.channels {
            let url = channel.resolved_url.trim();
            if url.is_empty() {
                continue;
            }

            let name = text(&channel.name, "Unknown");
            lines.push(format!(
                "#EXTINF:-1 tvg-id=\"{}\" tvg-name=\"{}\" tvg-logo=\"\" group-title=\"{}\",{}",
                clean(&channel.id),
                name,
                group,
                name
            ));
            lines.push(url.to_string());
        }
    }

    finish(lines)
}

fn movie_playlist(section: &Section) -> String {
    let mut lines = vec!["#EXTM3U".to_string()];

    for category in &section.categories {
        if category.id == "*" {
            continue;
        }

        let group = text(&category.title, "Movies");
        for item in &category.items {
            let url = item.resolved_url.trim();
            if url.is_empty() {
                continue;
            }

            let name = text(&item.name, "Unknown");
            lines.push(format!(
                "#EXTINF:-1 tvg-id=\"{}\" tvg-name=\"{}\" tvg-logo=\"\" group-title=\"{}\",{}",
                clean(&item.id),
                name,
                group,
                name
            ));
            lines.push(url.to_string());
        }
    }

    finish(lines)
}

fn series_playlist(section: &Section) -> String {
    let mut lines = vec!["#EXTM3U".to_string()];

    for category in &section.categories {
        if category.id == "*" {
            continue;
        }

        for item in &category.items {
            let series_name = text(&item.name, "Unknown");

            for (index, season) in item.seasons.iter().enumerate() {
                let season_name = if season.name.trim().is_empty() {
                    format!("Season {}", season.number(index))
                } else {
                    clean(season.name.trim())
                };

                for &episode in &season.episodes {
                    let key = format!("resolved_ep_{episode}");
                    let Some(url) = season.resolved.get(&key) else {
                        continue;
                    };
                    let url = url.trim();
                    if url.is_empty() {
                        continue;
                    }

                    let title = format!("{series_name} - {season_name} E{episode:02}");
                    lines.push(format!(
                        "#EXTINF:-1 tvg-name=\"{}\" group-title=\"Series\",{}",
                        series_name, title
                    ));
                    lines.push(url.to_string());
                }
            }
        }
    }

    finish(lines)
}

fn finish(lines: Vec<String>) -> String {
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

fn clean(value: &str) -> String {
    value
        .chars()
        .map(|ch| match ch {
            '"' => '\'',
            '\r' | '\n' | '\t' => ' ',
            other => other,
        })
        .collect()
}

fn text(value: &str, fallback: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        fallback.to_string()
    } else {
        clean(value)
    }
}

fn write(path: &Path, text: &str) -> io::Result<()> {
    let temp = path.with_extension("m3u.tmp");

    if fs::write(&temp, text).is_err() {
        return fs::write(path, text);
    }

    match fs::rename(&temp, path) {
        Ok(()) => Ok(()),
        Err(_) => {
            let result = fs::write(path, text);
            let _ = fs::remove_file(&temp);
            result
        }
    }
}
