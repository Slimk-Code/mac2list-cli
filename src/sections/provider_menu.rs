use crate::ui::{FRAME_WIDTH, MARGIN};

#[derive(Default)]
pub struct Info {
    pub scraped_sections: usize,
    pub updated: String,
    pub live_resolved: usize,
    pub live_total: usize,
    pub vod_resolved: usize,
    pub vod_total: usize,
    pub series_resolved: usize,
    pub series_total: usize,
    pub watch_live: usize,
    pub watch_vod: usize,
    pub watch_series: usize,
    pub exported: bool,
}

pub fn render(info: &Info) {
    let header = format!("[#] {:<35}   {}", "Item", "Status");
    println!("{MARGIN}{header}");
    println!("{MARGIN}{}", "-".repeat(FRAME_WIDTH));

    println!(
        "{MARGIN}[1] {:<35}   {}",
        "Scrape Categories",
        scrape_status(info)
    );
    println!();

    println!(
        "{MARGIN}[2] {:<35}   {}",
        "Live Channels",
        item_status(info.live_resolved, info.live_total, "ch")
    );
    println!(
        "{MARGIN}[3] {:<35}   {}",
        "VOD Movies",
        item_status(info.vod_resolved, info.vod_total, "movies")
    );
    println!(
        "{MARGIN}[4] {:<35}   {}",
        "Series",
        item_status(info.series_resolved, info.series_total, "series")
    );
    println!();

    println!(
        "{MARGIN}[5] {:<35}   {} ch, {} movies, {} series",
        "Watch", info.watch_live, info.watch_vod, info.watch_series
    );
    println!(
        "{MARGIN}[6] {:<35}   {}",
        "Download", "Coming soon"
    );
    println!(
        "{MARGIN}[7] {:<35}   {}",
        "Export to m3u",
        if info.exported { "Exported" } else { "Ready" }
    );
}

fn scrape_status(info: &Info) -> String {
    if info.updated.is_empty() {
        format!("{}/3 scraped", info.scraped_sections)
    } else {
        info.updated.clone()
    }
}

fn item_status(resolved: usize, total: usize, unit: &str) -> String {
    if total == 0 {
        "Not fetched".to_string()
    } else {
        format!("{resolved}/{total} {unit}")
    }
}
