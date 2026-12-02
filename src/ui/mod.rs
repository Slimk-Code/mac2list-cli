pub const MARGIN: &str = "  ";
pub const FRAME_WIDTH: usize = 65;

mod footer;
mod header;
mod section;

pub use footer::footer;
pub use header::header;
pub use section::section;

pub fn clear() {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("cmd").args(["/C", "cls"]).status();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("clear").status();
    }
}
