use crate::core::filters;

use super::{
    categories_of, extract_cmd, health, page_items, strip_ffmpeg, Movie, Scan, StepError, VodMovie,
    VodPage, MAX_CATEGORIES,
};

const MAX_MOVIES: usize = 20;

pub fn categories(scan: &mut Scan) -> Result<String, StepError> {
    let data = scan
        .portal
        .fetch_json("type=vod&action=get_categories&JsHttpRequest=1-xml")
        .map_err(|reason| StepError::new("vod", reason))?;

    let mut categories = categories_of(&data);
    categories.retain(|category| category.id != "*");
    categories.truncate(MAX_CATEGORIES);

    let count = categories.len();
    scan.vod_categories = categories;

    Ok(format!("[OK] {count} VOD categories."))
}

pub fn pages(
    scan: &mut Scan,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<String, StepError> {
    let total = scan.vod_categories.len();
    if total == 0 {
        scan.vod_pages = Vec::new();
        return Ok("[OK] 0 VOD pages.".to_string());
    }

    let mut pages = Vec::with_capacity(total);
    let mut fetched = 0usize;
    let mut first_error: Option<String> = None;

    for (index, category) in scan.vod_categories.iter().enumerate() {
        let query = format!(
            "type=vod&action=get_ordered_list&category={}&p=1&fav=0&sortby=added&hd=0&JsHttpRequest=1-xml",
            category.id
        );

        match scan.portal.fetch_json(&query) {
            Ok(data) => match page_items(&data) {
                Some(items) => {
                    pages.push(VodPage {
                        category_id: category.id.clone(),
                        items,
                    });
                    fetched += 1;
                }
                None => {
                    if first_error.is_none() {
                        first_error = Some("no channel".to_string());
                    }
                }
            },
            Err(reason) => {
                if first_error.is_none() {
                    first_error = Some(reason);
                }
            }
        }

        progress(index + 1, total);
    }

    scan.vod_pages = pages;

    if fetched == 0 {
        return Err(StepError::new(
            "vod",
            first_error.unwrap_or_else(|| "no channel".to_string()),
        ));
    }

    Ok(format!("[OK] {fetched} VOD pages."))
}

pub fn filter(scan: &mut Scan) -> Result<String, StepError> {
    let all: Vec<(String, Movie)> = scan
        .vod_pages
        .iter()
        .flat_map(|page| {
            page.items
                .iter()
                .cloned()
                .map(|item| (page.category_id.clone(), item))
        })
        .collect();

    let mut kept: Vec<(String, Movie)> = all
        .iter()
        .filter(|(_, movie)| filters::movie_title_ok(&movie.name))
        .take(MAX_MOVIES)
        .cloned()
        .collect();

    if kept.len() < MAX_MOVIES {
        let fill = all
            .iter()
            .filter(|(_, movie)| !filters::movie_title_ok(&movie.name))
            .take(MAX_MOVIES - kept.len())
            .cloned();
        kept.extend(fill);
    }

    let count = kept.len();
    scan.vod_movies = kept
        .into_iter()
        .map(|(category_id, movie)| VodMovie {
            category_id,
            movie,
        })
        .collect();

    Ok(format!("[OK] {count} VOD movies."))
}

pub fn resolve(
    scan: &mut Scan,
    progress: &mut dyn FnMut(usize, usize, usize, usize),
) -> Result<String, StepError> {
    let total = scan.vod_movies.len();
    if total == 0 {
        return Err(StepError::new("vod", "no channel"));
    }

    let agent = health::agent();
    let mut alive = 0usize;
    let mut dead = 0usize;
    let mut unresolved = 0usize;
    let mut checked = 0usize;

    for (index, vod) in scan.vod_movies.iter_mut().enumerate() {
        let cmd = vod.movie.cmd.clone();

        if cmd.is_empty() {
            unresolved += 1;
        } else {
            let params = [
                ("type", "vod"),
                ("action", "create_link"),
                ("cmd", cmd.as_str()),
                ("series", ""),
                ("forced_storage", "undefined"),
                ("disable_ad", "0"),
                ("download", "0"),
                ("JsHttpRequest", "1-xml"),
            ];

            match scan.portal.fetch_json_pairs(&params) {
                Ok(data) => match extract_cmd(&data) {
                    Some(server_cmd) => {
                        let url = strip_ffmpeg(&server_cmd);
                        vod.movie.resolved_url = url.clone();

                        checked += 1;

                        if health::check_link(&agent, &url).is_ok() {
                            alive += 1;
                        } else {
                            dead += 1;
                        }
                    }
                    None => unresolved += 1,
                },
                Err(_) => unresolved += 1,
            }
        }

        progress(index + 1, total, dead + unresolved, alive);

        if alive >= health::ALIVE_TARGET {
            break;
        }
    }

    scan.vod_checked = checked;
    scan.vod_alive = alive;

    Ok(format!(
        "[OK] {alive}/{checked} VOD healthy ({unresolved} unresolved)."
    ))
}
