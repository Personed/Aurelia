use super::super::supports_symlinks;

#[test]
fn probing_preserves_an_existing_file() {
    let dir = tempfile::tempdir().unwrap();
    let existing = dir
        .path()
        .join(format!(".aurelia-symlink-probe-{}", std::process::id()));
    std::fs::write(&existing, b"keep this file").unwrap();

    assert!(supports_symlinks(dir.path()));
    assert_eq!(std::fs::read(&existing).unwrap(), b"keep this file");
}
