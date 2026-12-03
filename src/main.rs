mod core;
mod screens;
mod sections;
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
    MacProvider { portal: String, mac: String },
    Xtream,
}

fn main() {
    use_utf8_console();
    let mut screen = Screen::Mac;

    loop {
        match &screen {
            Screen::Mac => screens::mac::render(),
            Screen::MacProvider { portal, mac } => screens::mac::provider::render(portal, mac),
            Screen::Xtream => screens::xtream::render(),
        }

        let mut input = String::new();
        if std::io::stdin().read_line(&mut input).unwrap_or(0) == 0 {
            break;
        }

        let choice = input.trim().to_uppercase();
        let mut next_screen = None;

        match &screen {
            Screen::Mac => match choice.as_str() {
                "N" => {
                    if let Some((portal, mac)) = screens::mac::new_session::run() {
                        if let Err(err) = crate::core::session_store::save(&portal, &mac) {
                            println!("  [!] Could not save session: {err}");
                        }
                    }
                }
                "X" => next_screen = Some(Screen::Xtream),
                "Q" => break,
                other => next_screen = open_session(other),
            },
            Screen::MacProvider { .. } => match choice.as_str() {
                "B" => next_screen = Some(Screen::Mac),
                "Q" => break,
                _ => {}
            },
            Screen::Xtream => match choice.as_str() {
                "M" => next_screen = Some(Screen::Mac),
                "Q" => break,
                _ => {}
            },
        }

        if let Some(next) = next_screen {
            screen = next;
        }
    }
}

fn open_session(choice: &str) -> Option<Screen> {
    let index = choice.parse::<usize>().ok()?;
    if index == 0 {
        return None;
    }

    let sessions = crate::core::session_store::list().ok()?;
    let session = sessions.get(index - 1)?;

    Some(Screen::MacProvider {
        portal: session.portal.clone(),
        mac: session.mac.clone(),
    })
}
