#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

fn main() {
    #[cfg(windows)]
    {
        let mut args = std::env::args_os().skip(1);
        if args.next().as_deref() == Some(std::ffi::OsStr::new("--check-render")) {
            let output = args
                .next()
                .expect("--check-render requires an output directory");
            aurelia::gui::check_render(output.into());
            return;
        }
    }

    if std::env::args().any(|arg| arg == "--smoke-test") {
        if let Err(error) = aurelia::gui::smoke_test() {
            eprintln!("Aurelia GUI smoke test failed: {error}");
            std::process::exit(1);
        }
        return;
    }

    aurelia::gui::run();
}
