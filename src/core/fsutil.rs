//! Filesystem helpers.

use std::path::Path;

use anyhow::Result;

use walkdir::WalkDir;

/// Whether `a` and `b` are on one volume, if that can be told. Windows can't
/// tell a junctioned folder's volume this way.
pub fn same_volume(a: &Path, b: &Path) -> Option<bool> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Some(std::fs::metadata(a).ok()?.dev() == std::fs::metadata(b).ok()?.dev())
    }
    #[cfg(not(unix))]
    {
        let _ = (a, b);
        None
    }
}

/// Free bytes on `path`'s filesystem.
pub fn available_space(path: &Path) -> Option<u64> {
    let path = path.to_path_buf();
    // Hard NFS mounts can hang while resolving or querying the path.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let free = std::path::absolute(&path)
            .ok()
            .and_then(|absolute| probe_available_space(&absolute));
        let _ = tx.send(free);
    });
    rx.recv_timeout(std::time::Duration::from_secs(5))
        .ok()
        .flatten()
}

#[cfg(target_os = "linux")]
fn probe_available_space(path: &Path) -> Option<u64> {
    use std::ffi::CString;
    use std::io::ErrorKind;
    use std::mem::MaybeUninit;
    use std::os::unix::ffi::OsStrExt;

    for ancestor in path.ancestors() {
        let name = CString::new(ancestor.as_os_str().as_bytes()).ok()?;
        let mut stat = MaybeUninit::<libc::statvfs>::uninit();
        // SAFETY: The NUL-terminated path and writable output live through the call.
        if unsafe { libc::statvfs(name.as_ptr(), stat.as_mut_ptr()) } == 0 {
            // SAFETY: A successful call initializes the output structure.
            let stat = unsafe { stat.assume_init() };
            let free = u128::from(stat.f_bavail) * u128::from(stat.f_frsize);
            return Some(u64::try_from(free).unwrap_or(u64::MAX));
        }
        // A missing destination can be created on its parent's filesystem.
        // A dangling symlink cannot, so avoid reporting the link's own volume.
        if std::io::Error::last_os_error().kind() != ErrorKind::NotFound
            || ancestor.symlink_metadata().is_ok()
        {
            return None;
        }
    }
    None
}

#[cfg(not(target_os = "linux"))]
fn probe_available_space(path: &Path) -> Option<u64> {
    free_bytes(path.ancestors().find(|ancestor| ancestor.exists())?)
}

/// Ask the filesystem holding `path`.
#[cfg(all(unix, not(target_os = "linux")))]
fn free_bytes(path: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c_path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) } != 0 {
        return None;
    }
    // Field widths differ per platform.
    let blocks = stat.f_bavail as u64;
    let block_size = stat.f_frsize as u64;
    Some(blocks.saturating_mul(block_size))
}

/// Ask the volume holding `path`.
#[cfg(windows)]
fn free_bytes(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free: u64 = 0;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(free)
}

#[cfg(not(any(unix, windows)))]
fn free_bytes(_path: &Path) -> Option<u64> {
    None
}

/// Whether `dir` can hold symlinks; cached.
pub fn supports_symlinks(dir: &Path) -> bool {
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::{Mutex, OnceLock};

    static CACHE: OnceLock<Mutex<HashMap<PathBuf, bool>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(known) = cache.lock().ok().and_then(|c| c.get(dir).copied()) {
        return known;
    }
    let supported = probe_symlinks(dir);
    if let Ok(mut cache) = cache.lock() {
        cache.insert(dir.to_path_buf(), supported);
    }
    supported
}

/// Try creating a symlink in `dir`.
#[cfg(unix)]
fn probe_symlinks(dir: &Path) -> bool {
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_PROBE: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT_PROBE.fetch_add(1, Ordering::Relaxed);
    let probe = dir.join(format!(
        ".aurelia-symlink-probe-{}-{sequence}",
        std::process::id()
    ));
    match std::os::unix::fs::symlink("probe-target", &probe) {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        // exFAT/FAT answer EPERM; others unknown.
        Err(e) => !matches!(
            e.raw_os_error(),
            Some(libc::EPERM | libc::EOPNOTSUPP | libc::ENOSYS)
        ),
    }
}

/// Only Unix libraries carry Proton prefixes.
#[cfg(not(unix))]
fn probe_symlinks(_dir: &Path) -> bool {
    true
}

/// Regular-file bytes under `path`; 0 if missing.
pub fn dir_size(path: &Path) -> u64 {
    WalkDir::new(path)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

/// Writes `steam_appid.txt` only when missing.
pub fn ensure_steam_appid(dir: &Path, app_id: u32) -> std::io::Result<bool> {
    let path = dir.join("steam_appid.txt");
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
    {
        Ok(file) => {
            write_appid_or_remove(&path, file, app_id)?;
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(e),
    }
}

/// Writes; removes `path` on failure.
fn write_appid_or_remove(
    path: &Path,
    mut file: impl std::io::Write,
    app_id: u32,
) -> std::io::Result<()> {
    let result = file
        .write_all(app_id.to_string().as_bytes())
        .and_then(|()| file.flush());
    drop(file);
    if let Err(e) = result {
        // Partial file blocks later retries.
        let _ = std::fs::remove_file(path);
        return Err(e);
    }
    Ok(())
}

/// [`ensure_steam_appid`] that logs instead of failing.
pub fn ensure_steam_appid_logged(dir: &Path, app_id: u32) {
    match ensure_steam_appid(dir, app_id) {
        Ok(true) => tracing::debug!("wrote steam_appid.txt in {}", dir.display()),
        Ok(false) => tracing::debug!("keeping existing steam_appid.txt in {}", dir.display()),
        Err(e) => tracing::warn!("could not write steam_appid.txt in {}: {e}", dir.display()),
    }
}

pub fn copy_dir_all(src: impl AsRef<Path>, dst: impl AsRef<Path>) -> Result<()> {
    std::fs::create_dir_all(&dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_dir_all(entry.path(), dst.as_ref().join(entry.file_name()))?;
        } else {
            std::fs::copy(entry.path(), dst.as_ref().join(entry.file_name()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
