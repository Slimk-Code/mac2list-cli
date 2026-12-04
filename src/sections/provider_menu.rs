use crate::ui::{FRAME_WIDTH, MARGIN};

#[derive(Default)]
pub struct Info {
    pub scraped_sections: usize,
    pub updated: String,
    pub live_total: usize,
    pub vod_total: usize,
    pub series_total: usize,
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
        item_status(info.live_total, "ch")
    );
    println!(
        "{MARGIN}[3] {:<35}   {}",
        "VOD Movies",
        item_status(info.vod_total, "movies")
    );
    println!(
        "{MARGIN}[4] {:<35}   {}",
        "Series",
        item_status(info.series_total, "series")
    );
    println!();

    println!(
        "{MARGIN}[5] {:<35}   {}",
        "Watch", "0 ch, 0 movies, 0 series"
    );
    println!("{MARGIN}[6] {:<35}   {}", "Export to m3u", "Ready");
}

fn scrape_status(info: &Info) -> String {
    if info.updated.is_empty() {
        format!("{}/3 scraped", info.scraped_sections)
    } else {
        info.updated.clone()
    }
}

fn item_status(total: usize, unit: &str) -> String {
    if total == 0 {
        "Not fetched".to_string()
    } else {
        format!("0/{total} {unit}")
    }
}
