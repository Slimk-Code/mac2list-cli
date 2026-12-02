mod screens;
mod ui;

#[cfg(windows)]
fn use_utf8_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleOutputCP(code_page: u32) -> i32;
    }

    unsafe {
        SetConsoleOutputCP(65001);
    }
}

#[cfg(not(windows))]
fn use_utf8_console() {}

enum Screen {
    Mac,
    Xtream,
}

fn main() {
    use_utf8_console();
    let mut screen = Screen::Mac;

    loop {
        match screen {
            Screen::Mac => screens::mac::render(),
            Screen::Xtream => screens::xtream::render(),
        }

        let mut input = String::new();
        if std::io::stdin().read_line(&mut input).unwrap_or(0) == 0 {
            break;
        }

        match input.trim().to_uppercase().as_str() {
            "X" => screen = Screen::Xtream,
            "M" => screen = Screen::Mac,
            "Q" => break,
            _ => {}
        }
    }
}
