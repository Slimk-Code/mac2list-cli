use crate::core::session_store;
use crate::core::settings as core_settings;
use crate::sections;
use crate::ui;

pub fn render() {
    let settings = core_settings::load();

    let vlc = if settings.vlc_path.trim().is_empty() {
        "Not set".to_string()
    } else {
        settings.vlc_path.clone()
    };

    let data = session_store::data_dir()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "data/".to_string());

    let rows = vec![
        sections::menu::Row::section("Playback"),
        sections::menu::Row::item("1", "VLC path", &vlc),
        sections::menu::Row::item("2", "Test VLC", "-"),
        sections::menu::Row::section("Scan limits"),
        sections::menu::Row::item("3", "Categories / live", "20"),
        sections::menu::Row::item("4", "Channels / category", "20"),
        sections::menu::Row::item("5", "Movies / category", "20"),
        sections::menu::Row::item("6", "Alive target", "10"),
        sections::menu::Row::section("Metrics"),
        sections::menu::Row::item("7", "Connections", "10"),
        sections::menu::Row::item("8", "Timeout", "60s"),
        sections::menu::Row::section("Storage"),
        sections::menu::Row::item("9", "Data folder", &data),
        sections::menu::Row::section("Danger"),
        sections::menu::Row::item("D", "Reset settings", "Confirm"),
    ];

    ui::clear();
    ui::header("More / Settings", "defaults");
    sections::menu::render(&rows, "Setting", "Value");
    ui::pad_body(17);
    ui::footer_back("[1-9] Edit  |  [D] Reset");
}
