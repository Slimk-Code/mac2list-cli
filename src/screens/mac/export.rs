use std::io::Write;
use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use crate::core::m3u::{self, Output};
use crate::core::scrape;
use crate::core::session_store;
use crate::ui::MARGIN;

pub fn run(portal: &str, mac: &str) {
    println!();
    println!();

    match generate(portal, mac) {
        Ok(output) => {
            println!("{MARGIN}-> [OK] M3U files generated:");
            println!("{MARGIN}   Live:   {}", short(&output.live));
            println!("{MARGIN}   Movies: {}", short(&output.movies));
            println!("{MARGIN}   Series: {}", short(&output.series));
        }
        Err(reason) => println!("{MARGIN}-> [!] Export failed — {reason}."),
    }

    let _ = std::io::stdout().flush();
    sleep(Duration::from_secs(2));
}

fn generate(portal: &str, mac: &str) -> Result<Output, String> {
    let record =
        session_store::load(portal, mac).ok_or_else(|| "session not found".to_string())?;
    let output = m3u::generate(&record).map_err(|error| error.to_string())?;

    let _ = session_store::mark_exported(portal, mac, scrape::now_unix());

    Ok(output)
}

/// `C:\...\data\output\<id>\<file>.m3u` -> `output\<id>\<file>.m3u`
fn short(path: &Path) -> String {
    let text = path.display().to_string();

    for marker in ["\\output\\", "/output/"] {
        if let Some(index) = text.find(marker) {
            return text[index + 1..].to_string();
        }
    }

    text
}
