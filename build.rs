use std::{
    env,
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
};

// Generate protobuf messages that steam-vent-proto does not ship, with pure-Rust
// rust-protobuf codegen — no protoc required. Each proto lands in its own
// `$OUT_DIR/<name>/` and is `include!`d from the matching src/steam_client module.
fn main() {
    copy_desktop_assets();

    for (proto, out) in [
        ("proto/service_cloudconfigstore.proto", "cloudconfig"),
        ("proto/service_storequery.proto", "storequery"),
        ("proto/service_wishlist.proto", "wishlist"),
    ] {
        println!("cargo:rerun-if-changed={proto}");
        protobuf_codegen::Codegen::new()
            .pure()
            .include("proto")
            .input(proto)
            .cargo_out_dir(out)
            .run_from_script();
    }
}

/// Stage `/assets/` where Dioxus Desktop looks for them in Cargo builds.
fn copy_desktop_assets() {
    println!("cargo:rerun-if-env-changed=CARGO_FEATURE_DESKTOP_GUI");
    if env::var_os("CARGO_FEATURE_DESKTOP_GUI").is_none() {
        return;
    }

    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let source = manifest_dir.join("assets");
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("build output dir"));
    let profile = env::var("PROFILE").expect("Cargo profile");
    let profile_dir = out_dir
        .ancestors()
        .find(|path| path.file_name() == Some(OsStr::new(&profile)))
        .expect("Cargo target profile directory");
    let asset_root = if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        // Dioxus treats the executable directory as Contents/MacOS.
        profile_dir
            .parent()
            .expect("Cargo target dir")
            .join("Resources")
    } else {
        profile_dir.to_path_buf()
    };
    let destination = asset_root.join("assets");

    if destination.exists() {
        fs::remove_dir_all(&destination).expect("clear stale desktop assets");
    }
    if let Err(error) = copy_dir(&source, &destination) {
        panic!("could not stage desktop assets: {error}");
    }
}

fn copy_dir(source: &Path, destination: &Path) -> io::Result<()> {
    println!("cargo:rerun-if-changed={}", source.display());
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = destination.join(entry.file_name());
        println!("cargo:rerun-if-changed={}", from.display());
        if from.is_dir() {
            copy_dir(&from, &to)?;
        } else {
            fs::copy(from, to)?;
        }
    }
    Ok(())
}
