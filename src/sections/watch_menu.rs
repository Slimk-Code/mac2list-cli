use crate::ui::{FRAME_WIDTH, MARGIN};

pub struct Info {
    pub live: usize,
    pub movies: usize,
    pub series: usize,
}

pub fn render(info: &Info) {
    let header = format!("[#] {:<22}{}", "Item", "Count");
    println!("{MARGIN}{header}");
    println!("{MARGIN}{}", "-".repeat(FRAME_WIDTH));

    println!(
        "{MARGIN}[1] {:<22} {} channels",
        "Live Channels", info.live
    );
    println!("{MARGIN}[2] {:<22} {} movies", "VOD Movies", info.movies);
    println!("{MARGIN}[3] {:<22} {} series", "Series", info.series);
    println!();
}
