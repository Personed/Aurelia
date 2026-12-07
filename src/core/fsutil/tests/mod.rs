mod available_space;
mod steam_appid;
#[cfg(unix)]
mod symlinks;

#[cfg(target_os = "linux")]
#[test]
fn available_space_handles_relative_and_missing_directories() {
    use std::path::Path;

    assert!(super::available_space(Path::new(".")).is_some());

    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("target");
    std::fs::create_dir(&target).unwrap();
    let link = dir.path().join("library");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    assert!(super::available_space(&link.join("new/game")).is_some());

    std::fs::remove_dir(&target).unwrap();
    assert_eq!(super::available_space(&link.join("new/game")), None);
}
