use crate::ui::{FRAME_WIDTH, MARGIN};

pub fn render() {
    let header = format!("[#] {:<35}   {}", "Item", "Status");
    println!("{MARGIN}{header}");
    println!("{MARGIN}{}", "-".repeat(FRAME_WIDTH));

    println!("{MARGIN}[1] {:<35}   {}", "Scrape Categories", "0/3 scraped");
    println!();

    println!("{MARGIN}[2] {:<35}   {}", "Live Channels", "Not fetched");
    println!("{MARGIN}[3] {:<35}   {}", "VOD Movies", "Not fetched");
    println!("{MARGIN}[4] {:<35}   {}", "Series", "Not fetched");
    println!();

    println!(
        "{MARGIN}[5] {:<35}   {}",
        "Watch", "0 ch, 0 movies, 0 series"
    );
    println!("{MARGIN}[6] {:<35}   {}", "Export to m3u", "Ready");
}
