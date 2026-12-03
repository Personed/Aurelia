//! Cross-platform local IPC endpoint: a Unix domain socket on Unix, a named pipe
//! on Windows. Both stream types implement `AsyncRead + AsyncWrite`, so the server
//! and client code stay generic over the concrete type.
//!
//! The endpoint path can be overridden with `AURELIA_DAEMON_SOCKET` (used by the
//! `--socket` flag) so a driver can isolate its own daemon.

/// Human-readable endpoint (socket path / pipe name), for logging.
pub fn endpoint() -> String {
    imp::endpoint()
}

/// Endpoint suffix for non-default config.
fn config_dir_tag() -> Option<String> {
    let dir = std::env::var_os("AURELIA_CONFIG_DIR").filter(|v| !v.is_empty())?;
    let default = aurelia::core::config::home_dir()
        .ok()
        .map(|h| canonical(&h.join(".config").join("Aurelia")));
    config_tag_for(&canonical(std::path::Path::new(&dir)), default.as_deref())
}

/// Canonical path, else the input.
pub(crate) fn canonical(p: &std::path::Path) -> std::path::PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

/// Short hash tag, none for default.
pub(super) fn config_tag_for(
    dir: &std::path::Path,
    default: Option<&std::path::Path>,
) -> Option<String> {
    if default == Some(dir) {
        return None;
    }
    let key = dir.to_string_lossy();
    Some(format!(
        "{:08x}",
        aurelia::steam_client::connection::stable_logon_id(&key)
    ))
}

/// Socket name from override, tag, base.
#[cfg_attr(not(unix), allow(dead_code))]
pub(super) fn unix_endpoint_for(
    socket_override: Option<String>,
    tag: Option<&str>,
    base: &std::path::Path,
    uid: u32,
) -> String {
    if let Some(p) = socket_override {
        return p;
    }
    let name = match tag {
        Some(t) => format!("aurelia-{uid}-{t}.sock"),
        None => format!("aurelia-{uid}.sock"),
    };
    base.join(name).to_string_lossy().into_owned()
}

/// Filesystem path of the daemon's identity marker (version + pid), written by the
/// running daemon and read by thin clients to detect a version mismatch. Kept next to
/// the socket so a custom `AURELIA_DAEMON_SOCKET` gets its own isolated marker.
pub fn version_marker_path() -> std::path::PathBuf {
    imp::version_marker_path()
}

/// Remove our socket file, if any.
pub fn remove_endpoint() {
    imp::remove_endpoint()
}

/// Whether marker and socket are ours.
pub fn location_trusted() -> bool {
    imp::location_trusted()
}

#[cfg(unix)]
mod imp {
    use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt};
    use std::path::{Path, PathBuf};
    use tokio::net::{UnixListener, UnixStream};

    fn uid() -> u32 {
        unsafe { libc::getuid() }
    }

    /// Runtime dir, else private temp dir.
    fn base_dir() -> PathBuf {
        let uid = uid();
        std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| std::env::temp_dir().join(format!("aurelia-{uid}")))
    }

    pub fn endpoint() -> String {
        let socket = std::env::var("AURELIA_DAEMON_SOCKET").ok();
        // Skip hashing when overridden anyway.
        let tag = socket.is_none().then(super::config_dir_tag).flatten();
        super::unix_endpoint_for(socket, tag.as_deref(), &base_dir(), uid())
    }

    pub fn version_marker_path() -> PathBuf {
        // Next to the socket.
        PathBuf::from(endpoint()).with_extension("info")
    }

    /// Ours, a directory, not group/other-writable.
    pub(super) fn dir_is_private(dir: &Path) -> bool {
        std::fs::symlink_metadata(dir)
            .is_ok_and(|m| m.file_type().is_dir() && m.uid() == uid() && m.mode() & 0o022 == 0)
    }

    /// Create or tighten the endpoint's directory.
    pub(super) fn ensure_private_dir(dir: &Path) -> std::io::Result<()> {
        match std::fs::symlink_metadata(dir) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                std::fs::DirBuilder::new()
                    .recursive(true)
                    .mode(0o700)
                    .create(dir)?;
            }
            Err(e) => return Err(e),
            Ok(_) => {}
        }
        let meta = std::fs::symlink_metadata(dir)?;
        if !meta.file_type().is_dir() || meta.uid() != uid() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                format!("{} is not a directory owned by this user", dir.display()),
            ));
        }
        if meta.mode() & 0o022 != 0 {
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
        }
        Ok(())
    }

    /// Whether endpoint files are trustworthy.
    pub fn location_trusted() -> bool {
        let path = PathBuf::from(endpoint());
        let parent_ok = path.parent().is_some_and(|dir| {
            // Custom socket: caller's choice.
            dir_is_private(dir) || std::env::var_os("AURELIA_DAEMON_SOCKET").is_some()
        });
        let socket_ok = std::fs::symlink_metadata(&path).map_or(true, |m| m.uid() == uid());
        parent_ok && socket_ok
    }

    pub fn remove_endpoint() {
        let path = PathBuf::from(endpoint());
        let ours = std::fs::symlink_metadata(&path)
            .is_ok_and(|m| m.file_type().is_socket() && m.uid() == uid());
        if ours {
            let _ = std::fs::remove_file(&path);
        }
    }

    pub struct Listener(UnixListener);

    impl Listener {
        pub async fn bind() -> std::io::Result<Self> {
            let path = PathBuf::from(endpoint());
            if std::env::var_os("AURELIA_DAEMON_SOCKET").is_none()
                && let Some(parent) = path.parent()
            {
                ensure_private_dir(parent)?;
            }
            // Only clear our own stale socket.
            if let Ok(meta) = std::fs::symlink_metadata(&path) {
                if !meta.file_type().is_socket() || meta.uid() != uid() {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::AlreadyExists,
                        format!("{} exists and is not our socket", path.display()),
                    ));
                }
                std::fs::remove_file(&path)?;
            }
            let listener = UnixListener::bind(&path)?;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
            Ok(Self(listener))
        }

        pub async fn next(&mut self) -> std::io::Result<UnixStream> {
            loop {
                let (stream, _addr) = self.0.accept().await?;
                match stream.peer_cred() {
                    Ok(cred) if cred.uid() == uid() => return Ok(stream),
                    Ok(cred) => {
                        tracing::warn!("daemon: rejected connection from uid {}", cred.uid());
                    }
                    Err(e) => tracing::warn!("daemon: unreadable peer credentials: {e}"),
                }
            }
        }
    }

    pub async fn connect() -> std::io::Result<UnixStream> {
        if !location_trusted() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                format!("untrusted daemon endpoint {}", endpoint()),
            ));
        }
        UnixStream::connect(endpoint()).await
    }
}

#[cfg(windows)]
mod imp {
    use std::os::windows::io::AsRawHandle;
    use tokio::net::windows::named_pipe::{
        ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions,
    };
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LocalFree};
    use windows_sys::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        SDDL_REVISION_1,
    };
    use windows_sys::Win32::Security::{
        GetTokenInformation, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
    };
    use windows_sys::Win32::System::Pipes::{
        GetNamedPipeClientProcessId, GetNamedPipeServerProcessId,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    const ERROR_PIPE_BUSY: i32 = 231;

    pub fn endpoint() -> String {
        if let Ok(p) = std::env::var("AURELIA_DAEMON_SOCKET") {
            return p;
        }
        let user: String = std::env::var("USERNAME")
            .unwrap_or_else(|_| "default".to_string())
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        match super::config_dir_tag() {
            Some(tag) => format!(r"\\.\pipe\aurelia-{user}-{tag}"),
            None => format!(r"\\.\pipe\aurelia-{user}"),
        }
    }

    pub fn location_trusted() -> bool {
        is_local_pipe_name(&endpoint())
    }

    pub fn remove_endpoint() {}

    pub fn version_marker_path() -> std::path::PathBuf {
        // A named pipe has no filesystem path, so keep the marker in the temp dir —
        // keyed by the *endpoint name* (sanitized), so an AURELIA_DAEMON_SOCKET
        // override gets its own isolated marker instead of sharing (and clobbering)
        // the default daemon's identity.
        let name: String = endpoint()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '.' {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        std::env::temp_dir().join(format!("{name}.info"))
    }

    pub struct Listener {
        name: String,
        server: NamedPipeServer,
    }

    impl Listener {
        pub async fn bind() -> std::io::Result<Self> {
            let name = endpoint();
            if !is_local_pipe_name(&name) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "daemon named pipe must be in the local \\\\.\\pipe namespace",
                ));
            }
            let server = create_server(&name, true)?;
            Ok(Self { name, server })
        }

        pub async fn next(&mut self) -> std::io::Result<NamedPipeServer> {
            loop {
                self.server.connect().await?;
                let next = create_server(&self.name, false)?;
                let connected = std::mem::replace(&mut self.server, next);
                match pipe_peer_is_same_user(connected.as_raw_handle() as HANDLE, true) {
                    Ok(true) => return Ok(connected),
                    Ok(false) => tracing::warn!(
                        "daemon: rejected named-pipe client with a different user SID"
                    ),
                    Err(e) => tracing::warn!("daemon: could not validate named-pipe client: {e}"),
                }
            }
        }
    }

    pub async fn connect() -> std::io::Result<NamedPipeClient> {
        let name = endpoint();
        if !location_trusted() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                format!("untrusted daemon endpoint {name}"),
            ));
        }
        loop {
            match ClientOptions::new().open(&name) {
                Ok(client) => match pipe_peer_is_same_user(client.as_raw_handle() as HANDLE, false)
                {
                    Ok(true) => return Ok(client),
                    Ok(false) => {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::PermissionDenied,
                            "daemon named-pipe server belongs to a different user",
                        ));
                    }
                    Err(e) => {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::PermissionDenied,
                            format!("could not validate daemon named-pipe server: {e}"),
                        ));
                    }
                },
                // The pipe exists but every instance is momentarily busy; retry.
                Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY) => {
                    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                }
                Err(e) => return Err(e),
            }
        }
    }

    fn is_local_pipe_name(name: &str) -> bool {
        const PREFIX: &str = "\\\\.\\pipe\\";
        let Some(rest) = name
            .get(..PREFIX.len())
            .filter(|prefix| prefix.eq_ignore_ascii_case(PREFIX))
            .map(|_| &name[PREFIX.len()..])
        else {
            return false;
        };
        !rest.is_empty() && !rest.contains('\\') && !rest.contains('/')
    }

    /// Create a local-only pipe with a protected DACL granting access only to its
    /// owner (the current user's SID). The descriptor is copied by CreateNamedPipeW
    /// before this function frees it.
    fn create_server(name: &str, first_instance: bool) -> std::io::Result<NamedPipeServer> {
        let sddl: Vec<u16> = "D:P(A;;GA;;;OW)\0".encode_utf16().collect();
        let mut descriptor = std::ptr::null_mut();
        let converted = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                std::ptr::null_mut(),
            )
        };
        if converted == 0 {
            return Err(std::io::Error::last_os_error());
        }

        let mut attributes = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor,
            bInheritHandle: 0,
        };
        let mut options = ServerOptions::new();
        options
            .first_pipe_instance(first_instance)
            .reject_remote_clients(true);
        // SAFETY: `attributes` and its descriptor remain valid for the synchronous
        // CreateNamedPipeW call made by Tokio; the descriptor is freed afterwards.
        let result = unsafe {
            options.create_with_security_attributes_raw(
                name,
                (&mut attributes as *mut SECURITY_ATTRIBUTES).cast(),
            )
        };
        unsafe {
            LocalFree(descriptor);
        }
        result
    }

    struct OwnedHandle(HANDLE);

    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }

    fn process_user_sid(pid: Option<u32>) -> std::io::Result<String> {
        let process = if let Some(pid) = pid {
            let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
            if handle.is_null() {
                return Err(std::io::Error::last_os_error());
            }
            Some(OwnedHandle(handle))
        } else {
            None
        };
        let process_handle = process
            .as_ref()
            .map_or_else(|| unsafe { GetCurrentProcess() }, |handle| handle.0);
        let mut token = std::ptr::null_mut();
        if unsafe { OpenProcessToken(process_handle, TOKEN_QUERY, &mut token) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let _token = OwnedHandle(token);

        // TOKEN_USER contains a SID and fits comfortably in this aligned buffer.
        let mut storage = vec![0usize; 128];
        let mut returned = 0;
        if unsafe {
            GetTokenInformation(
                token,
                TokenUser,
                storage.as_mut_ptr().cast(),
                std::mem::size_of_val(storage.as_slice()) as u32,
                &mut returned,
            )
        } == 0
        {
            return Err(std::io::Error::last_os_error());
        }
        let user = unsafe { &*storage.as_ptr().cast::<TOKEN_USER>() };
        let mut sid_string = std::ptr::null_mut();
        if unsafe { ConvertSidToStringSidW(user.User.Sid, &mut sid_string) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let mut length = 0;
        unsafe {
            while length < 256 && *sid_string.add(length) != 0 {
                length += 1;
            }
        }
        let result = if length == 256 {
            Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Windows returned an invalid SID string",
            ))
        } else {
            let units = unsafe { std::slice::from_raw_parts(sid_string, length) };
            String::from_utf16(units)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
        };
        unsafe {
            LocalFree(sid_string.cast());
        }
        result
    }

    /// Check that the process on the other end of this pipe has the same user SID.
    fn pipe_peer_is_same_user(pipe: HANDLE, peer_is_client: bool) -> std::io::Result<bool> {
        let mut pid = 0;
        let found = unsafe {
            if peer_is_client {
                GetNamedPipeClientProcessId(pipe, &mut pid)
            } else {
                GetNamedPipeServerProcessId(pipe, &mut pid)
            }
        };
        if found == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(process_user_sid(None)? == process_user_sid(Some(pid))?)
    }

    #[cfg(test)]
    mod tests {
        use super::is_local_pipe_name;

        #[test]
        fn accepts_only_local_named_pipe_endpoints() {
            assert!(is_local_pipe_name(r"\\.\pipe\aurelia-user"));
            assert!(is_local_pipe_name(r"\\.\pipe\aurelia-user..test"));
            assert!(!is_local_pipe_name(r"\\server\pipe\aurelia-user"));
            assert!(!is_local_pipe_name(r"C:\\pipe\aurelia-user"));
            assert!(!is_local_pipe_name(r"\\.\pipe\aurelia\other"));
        }

        #[tokio::test]
        async fn secure_pipe_creation_and_same_user_validation_work() {
            use super::{ClientOptions, HANDLE, create_server, pipe_peer_is_same_user};
            use std::os::windows::io::AsRawHandle;

            let name = format!(r"\\.\pipe\aurelia-test-{}", std::process::id());
            let server = create_server(&name, true).expect("create owner-only pipe");
            let client = ClientOptions::new()
                .open(&name)
                .expect("connect as current user");
            server.connect().await.expect("accept test client");
            assert!(pipe_peer_is_same_user(server.as_raw_handle() as HANDLE, true).unwrap());
            assert!(pipe_peer_is_same_user(client.as_raw_handle() as HANDLE, false).unwrap());
        }
    }
}

pub use imp::{Listener, connect};

#[cfg(test)]
mod tests;
