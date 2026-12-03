#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

fn main() {
    if std::env::args().any(|arg| arg == "--smoke-test") {
        if let Err(error) = aurelia::gui::smoke_test() {
            eprintln!("Aurelia GUI smoke test failed: {error}");
            std::process::exit(1);
        }
        return;
    }

    aurelia::gui::run();
}
