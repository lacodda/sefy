// A console window would appear behind the app on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    match sefy_gui::answers_for_itself(std::env::args_os()) {
        // Not `println!`, which panics when nobody reads it.
        Some(answer) => {
            let _ = std::io::Write::write_all(&mut std::io::stdout(), format!("{answer}\n").as_bytes());
        }
        None => sefy_gui::run(),
    }
}
