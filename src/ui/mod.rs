pub const MARGIN: &str = "  ";
pub const FRAME_WIDTH: usize = 65;
pub const APP_NAME: &str = concat!("Mac2List v", env!("CARGO_PKG_VERSION"));

/// Tallest body in the app (a full page: column header, rule, 15 rows).
/// Every screen pads its body to this so the footer never moves.
pub const BODY_LINES: usize = 17;

mod footer;
mod header;

pub use footer::{footer, footer_back, footer_right, pad_body};
pub use header::header;

/// Set the console window title (title bar / taskbar tab).
pub fn set_window_title(title: &str) {
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn SetConsoleTitleW(title: *const u16) -> i32;
        }

        let wide: Vec<u16> = OsStr::new(title)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        unsafe {
            SetConsoleTitleW(wide.as_ptr());
        }
    }

    #[cfg(not(windows))]
    {
        use std::io::Write;

        print!("\x1b]0;{title}\x07");
        let _ = std::io::stdout().flush();
    }
}

pub fn clear() {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "cls"])
            .status();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("clear").status();
    }
}
