//! Proton/Wine runtime download manager.
//!
//! Lists, downloads and removes Proton/Wine compatibility tools from two sources:
//!
//! - **Valve official Proton** — distributed as free Steam apps (depots). These are
//!   installed through the normal content pipeline ([`crate::steam_client`]) and land
//!   under `steamapps/common`, where Steam itself also finds them.
//! - **GE community builds** — GloriousEggroll's `proton-ge-custom` (`.tar.gz`) and
//!   `wine-ge-custom` (`.tar.xz`), published as GitHub release assets. These are
//!   downloaded and extracted into Steam's `compatibilitytools.d`.
//!
//! Installed runtimes are discovered by scanning both locations. The "global default"
//! Proton lives in [`crate::core::config::LauncherConfig::proton_version`]; a fresh install
//! sets it (so the default is the most recently downloaded runtime).

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static DOWNLOAD_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Where an installable package comes from.
#[derive(Debug, Clone)]
pub enum ProtonSource {
    /// Official Valve Proton: a free Steam app installed via the content pipeline.
    Valve { app_id: u32 },
    /// A GitHub release asset (GE builds), downloaded + extracted directly.
    Github {
        url: String,
        ext: String,
        digest: Option<String>,
        checksum_url: Option<String>,
        asset_name: String,
    },
}

/// A runtime that can be installed.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ProtonPackage {
    /// The name used to install/select it (e.g. `GE-Proton9-20`, `Proton 9.0`).
    pub name: String,
    /// Human label for the source family (`Valve`, `Proton-GE`, `Wine-GE`).
    pub label: String,
    /// Download size in bytes (`0` when unknown, e.g. Valve apps before PICS).
    pub size: u64,
    #[serde(skip)]
    pub source: ProtonSource,
}

/// A runtime already present on disk.
#[derive(Debug, Clone, serde::Serialize)]
pub struct InstalledProton {
    pub name: String,
    /// `steam` (`steamapps/common`) or `custom` (`compatibilitytools.d`).
    pub location: &'static str,
    pub path: PathBuf,
}

/// Curated set of official Valve Proton apps (name → Steam app id). These are free
/// tools licensed to every account, installed like any other app.
const VALVE_PROTONS: &[(&str, u32)] = &[
    // Names must match Steam's on-disk install directory under steamapps/common so
    // a selected runtime resolves at launch (Experimental uses a dashed dir name).
    ("Proton - Experimental", 1493710),
    ("Proton 9.0", 2805730),
    ("Proton 8.0", 2348590),
    ("Proton 7.0", 1887720),
    ("Proton 6.3", 1580130),
    ("Proton 5.13", 1420170),
];

/// A GitHub repo serving GE runtime tarballs, and the asset extension to pick.
struct GithubSource {
    repo: &'static str,
    label: &'static str,
    ext: &'static str,
    /// When set, this source ships CPU-microarch-specific assets (e.g. Proton-CachyOS
    /// `x86_64_v3` vs `x86_64`). Asset selection then prefers the best match for the
    /// host CPU (see [`host_cachyos_microarch`]).
    microarch: bool,
}

const GE_SOURCES: &[GithubSource] = &[
    GithubSource {
        repo: "GloriousEggroll/proton-ge-custom",
        label: "Proton-GE",
        ext: ".tar.gz",
        microarch: false,
    },
    GithubSource {
        repo: "GloriousEggroll/wine-ge-custom",
        label: "Wine-GE",
        ext: ".tar.xz",
        microarch: false,
    },
    // Proton-CachyOS ships two microarch builds per release: a baseline `x86_64` and
    // an AVX2-optimized `x86_64_v3`. We pick the best one for the host CPU.
    GithubSource {
        repo: "CachyOS/proton-cachyos",
        label: "Proton-CachyOS",
        ext: ".tar.xz",
        microarch: true,
    },
];

/// How many recent releases to list per GE repo.
const GE_RELEASES_PER_REPO: usize = 8;

// ---------------------------------------------------------------------------
// Modern unified-layout component discovery (shared constants)
// ---------------------------------------------------------------------------
//
// Modern runners (Proton 11+, GE, Proton-CachyOS) use a unified layout where
// graphics components live under `<lib-root>/wine/<component>/<arch>` alongside the
// bare base dirs that hold the WOW64 unix-bridge `.so` libraries. These constants
// are the single source of truth shared by `core::components`, `dll_provider_resolver`, and the
// `wine_tkg` runner so discovery paths stay consistent and de-duplicated.

/// Lib roots a runner may use. The `*/wine` roots host the arch-split component
/// folders; the bare base dirs (`files/lib`, `files/lib64`) hold the WOW64 unix-bridge
/// `.so` loaders that a modern WOW64 build needs on `WINEDLLPATH`.
pub(crate) const UNIFIED_LIB_SUBDIRS: &[&str] = &[
    "lib/wine",
    "lib64/wine",
    "files/lib/wine",
    "files/lib64/wine",
    "dist/lib/wine",
    "dist/lib64/wine",
    // Bare base dirs — WOW64 unix bridge `.so` libs (ntdll.so, etc.).
    "files/lib",
    "files/lib64",
];

/// Architecture subdirectories a component may split into. The `-windows` dirs hold
/// the PE DLLs; the `-unix` dirs are the WOW64 bridge dirs (host-side `.so`).
pub(crate) const ARCH_SUBDIRS: &[&str] =
    &["x86_64-windows", "i386-windows", "x86_64-unix", "i386-unix"];

/// Graphics component families discovered inside a runner.
pub(crate) const COMPONENT_FAMILIES: &[&str] = &["dxvk", "vkd3d", "vkd3d-proton", "nvapi"];

/// The `<lib-root>/wine/<family>` component directories across every unified/legacy
/// lib layout (excludes the bare base dirs, which never host components).
pub(crate) fn wine_component_dirs(family: &str) -> Vec<String> {
    UNIFIED_LIB_SUBDIRS
        .iter()
        .filter(|l| l.ends_with("wine"))
        .map(|l| format!("{l}/{family}"))
        .collect()
}

/// All candidate relative dirs where a component's DLLs may live: every
/// `<lib-root>/wine/<family>/<arch>` plus the bare `<lib-root>/wine/<family>`
/// (arch-neutral / legacy split-lib layouts).
pub(crate) fn component_dll_subdirs(family: &str) -> Vec<String> {
    let mut out = Vec::new();
    for lib in UNIFIED_LIB_SUBDIRS.iter().filter(|l| l.ends_with("wine")) {
        for arch in ARCH_SUBDIRS {
            out.push(format!("{lib}/{family}/{arch}"));
        }
        out.push(format!("{lib}/{family}"));
    }
    out
}

/// The best Proton-CachyOS microarch asset infix for the host CPU: `x86_64_v3` when
/// the host supports AVX2, else the baseline `x86_64`. Detection runs on the build
/// host CPU via `is_x86_feature_detected!`, which is portable and needs no target
/// cfg beyond the x86_64 guard.
pub(crate) fn host_cachyos_microarch() -> &'static str {
    #[cfg(target_arch = "x86_64")]
    {
        if std::is_x86_feature_detected!("avx2") {
            return "x86_64_v3";
        }
    }
    "x86_64"
}

// ---------------------------------------------------------------------------
// Paths
// ---------------------------------------------------------------------------

/// Steam's `compatibilitytools.d` directory, where custom (GE) runtimes live.
/// Derived from the detected Steam root, falling back to the conventional path.
pub fn compat_tools_dir() -> Result<PathBuf> {
    if let Some(steam) = crate::core::config::detect_steam_path() {
        return Ok(steam.join("compatibilitytools.d"));
    }
    let home = crate::core::config::home_dir()?;
    Ok(home.join(".local/share/Steam/compatibilitytools.d"))
}

// ---------------------------------------------------------------------------
// Discovery
// ---------------------------------------------------------------------------

/// Installed runtimes across all Steam libraries.
pub fn list_installed(steam_library_path: &Path) -> Vec<InstalledProton> {
    let tools = compat_tools_dir().ok();
    let libraries = crate::core::runner::runner_library_roots(
        steam_library_path,
        &crate::library::steam_root_candidates(),
    );
    let mut out: Vec<InstalledProton> = Vec::new();
    for (i, lib) in libraries.iter().enumerate() {
        // Tools dir scanned once.
        let tools = if i == 0 { tools.as_deref() } else { None };
        out.extend(list_installed_in(&lib.join("steamapps/common"), tools));
    }
    let mut seen_paths = std::collections::HashSet::new();
    out.retain(|p| {
        let key = std::fs::canonicalize(&p.path).unwrap_or_else(|_| p.path.clone());
        seen_paths.insert(key)
    });
    // Stable sort keeps configured first.
    out.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
    });
    out.dedup_by(|a, b| a.name == b.name);
    out
}

/// Scan given common and tools dirs.
pub fn list_installed_in(common: &Path, tools: Option<&Path>) -> Vec<InstalledProton> {
    let mut out = Vec::new();

    // Steam-managed Proton under steamapps/common.
    if let Ok(entries) = std::fs::read_dir(common) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if path.is_dir()
                && name.to_ascii_lowercase().contains("proton")
                && path.join("proton").is_file()
            {
                out.push(InstalledProton {
                    name,
                    location: "steam",
                    path,
                });
            }
        }
    }

    // Custom tools (GE etc.).
    if let Some(Ok(entries)) = tools.map(std::fs::read_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && is_custom_tool_dir(&path) {
                out.push(InstalledProton {
                    name: entry.file_name().to_string_lossy().to_string(),
                    location: "custom",
                    path,
                });
            }
        }
    }

    // Drop duplicate physical directories reached via different library roots,
    // symlinks, or a `compatibilitytools.d` that overlaps the scanned library
    // (canonicalize so the same runtime isn't listed twice).
    let mut seen_paths = std::collections::HashSet::new();
    out.retain(|p| {
        let key = std::fs::canonicalize(&p.path).unwrap_or_else(|_| p.path.clone());
        seen_paths.insert(key)
    });

    out.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
    });
    out.dedup_by(|a, b| a.name == b.name);
    out
}

/// Tools dir entry looks runnable.
fn is_custom_tool_dir(path: &Path) -> bool {
    path.join("proton").is_file()
        || path.join("compatibilitytool.vdf").is_file()
        || path.join("bin/wine").is_file()
}

/// Build the [`ProtonPackage`] for a curated Valve entry (name + Steam app id).
fn valve_package(name: &str, app_id: u32) -> ProtonPackage {
    ProtonPackage {
        name: name.to_string(),
        label: "Valve".to_string(),
        size: 0,
        source: ProtonSource::Valve { app_id },
    }
}

/// List everything installable: the curated Valve Proton set plus recent GE
/// releases fetched from GitHub. GitHub failures (offline, rate-limited) are logged
/// and that source is skipped rather than failing the whole listing.
pub async fn list_available() -> Result<Vec<ProtonPackage>> {
    let mut out: Vec<ProtonPackage> = VALVE_PROTONS
        .iter()
        .map(|(name, app_id)| valve_package(name, *app_id))
        .collect();

    for src in GE_SOURCES {
        match fetch_github_releases(src, GE_RELEASES_PER_REPO).await {
            Ok(mut pkgs) => out.append(&mut pkgs),
            Err(e) => tracing::warn!("could not list {} releases: {e:#}", src.label),
        }
    }
    Ok(out)
}

/// Resolve a single package by name (case-insensitive). Checks the Valve set first,
/// then each GE repo's release tags.
pub async fn resolve_package(name: &str) -> Result<ProtonPackage> {
    let needle = normalize_name(name);
    if let Some((vname, app_id)) = VALVE_PROTONS
        .iter()
        .find(|(n, _)| normalize_name(n) == needle)
    {
        return Ok(valve_package(vname, *app_id));
    }

    for src in GE_SOURCES {
        if let Some(pkg) = fetch_github_release_by_tag(src, name).await? {
            return Ok(pkg);
        }
    }

    bail!(
        "no Proton/Wine package named '{name}' (try `aurelia proton list` to see available names)"
    )
}

// ---------------------------------------------------------------------------
// GitHub
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub(crate) struct GhRelease {
    pub(crate) tag_name: String,
    #[serde(default)]
    pub(crate) assets: Vec<GhAsset>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct GhAsset {
    pub(crate) name: String,
    pub(crate) browser_download_url: String,
    #[serde(default)]
    pub(crate) size: u64,
    /// GitHub's immutable asset digest (for example `sha256:<hex>`).
    #[serde(default)]
    pub(crate) digest: Option<String>,
}

/// Build a reqwest client with the headers GitHub requires (a User-Agent) and an
/// optional `GITHUB_TOKEN` to lift the unauthenticated rate limit.
pub(crate) fn github_client() -> Result<reqwest::Client> {
    let mut builder = reqwest::Client::builder().user_agent("aurelia-proton-manager");
    if let Some(token) = std::env::var("GITHUB_TOKEN").ok().filter(|t| !t.is_empty()) {
        let mut headers = reqwest::header::HeaderMap::new();
        if let Ok(value) = format!("Bearer {token}").parse() {
            headers.insert(reqwest::header::AUTHORIZATION, value);
        }
        builder = builder.default_headers(headers);
    }
    builder
        .build()
        .context("failed to build the GitHub HTTP client")
}

/// Pick the release asset to download: among assets with the source's extension
/// (skipping checksum/`.sha*` files), match the host CPU architecture, then honor
/// CPU microarch when `microarch` is set — prefer the `x86_64_v3` (AVX2) build when
/// the host supports it, otherwise the generic `x86_64` build. Falls back to the
/// first matching asset.
fn choose_asset(assets: Vec<GhAsset>, ext: &str, microarch: Option<&str>) -> Option<GhAsset> {
    choose_asset_for_host(assets, ext, microarch, cfg!(target_arch = "aarch64"))
}

/// Whether a release asset name marks an ARM64 build (e.g. GE-Proton's
/// `GE-Proton11-11-aarch64.tar.gz`). Untagged assets are x86_64.
fn is_arm64_asset(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("aarch64") || lower.contains("arm64")
}

/// [`choose_asset`] with the host architecture passed in, so both hosts are testable.
fn choose_asset_for_host(
    assets: Vec<GhAsset>,
    ext: &str,
    microarch: Option<&str>,
    host_is_arm64: bool,
) -> Option<GhAsset> {
    let mut matching: Vec<GhAsset> = assets
        .into_iter()
        .filter(|a| a.name.ends_with(ext))
        .collect();

    // Releases can ship an ARM64 build beside the x86_64 one, and it may sort
    // first. Never hand an x86_64 host the ARM64 build; prefer it on ARM64.
    if host_is_arm64 {
        if let Some(i) = matching.iter().position(|a| is_arm64_asset(&a.name)) {
            return Some(matching.swap_remove(i));
        }
    } else {
        matching.retain(|a| !is_arm64_asset(&a.name));
    }

    if let Some(arch) = microarch {
        if arch == "x86_64_v3"
            && let Some(i) = matching.iter().position(|a| a.name.contains("x86_64_v3"))
        {
            return Some(matching.swap_remove(i));
        }
        // Baseline host (or no v3 asset): pick the generic x86_64 build, never a
        // higher microarch level the CPU may not support.
        if let Some(i) = matching.iter().position(|a| {
            a.name.contains("x86_64")
                && !a.name.contains("x86_64_v3")
                && !a.name.contains("x86_64_v4")
        }) {
            return Some(matching.swap_remove(i));
        }
    }

    matching.into_iter().next()
}

/// Map a GitHub release to a package, picking the best asset for the source (and
/// host CPU, for microarch sources). Returns `None` if no asset matches.
fn release_to_package(src: &GithubSource, rel: GhRelease) -> Option<ProtonPackage> {
    let microarch = src.microarch.then(host_cachyos_microarch);
    let asset = choose_asset(rel.assets.clone(), src.ext, microarch)?;
    let checksum_url = checksum_asset(&rel.assets, &asset).map(|a| a.browser_download_url.clone());
    // For microarch sources, surface the selected build in the label so `proton list`
    // shows whether the AVX2-optimized asset was chosen.
    let label = if src.microarch && asset.name.contains("x86_64_v3") {
        format!("{} (x86_64_v3 — AVX2 optimized)", src.label)
    } else {
        src.label.to_string()
    };
    Some(ProtonPackage {
        name: rel.tag_name,
        label,
        size: asset.size,
        source: ProtonSource::Github {
            url: asset.browser_download_url,
            ext: src.ext.to_string(),
            digest: asset.digest,
            checksum_url,
            asset_name: asset.name,
        },
    })
}

async fn fetch_github_releases(src: &GithubSource, per_page: usize) -> Result<Vec<ProtonPackage>> {
    let url = format!(
        "https://api.github.com/repos/{}/releases?per_page={per_page}",
        src.repo
    );
    let client = github_client()?;
    let releases: Vec<GhRelease> = crate::core::net::send_with_retry(&client, client.get(&url))
        .await
        .with_context(|| format!("failed requesting {url}"))?
        .error_for_status()
        .with_context(|| format!("GitHub returned an error for {}", src.repo))?
        .json()
        .await
        .context("failed parsing GitHub releases JSON")?;

    Ok(releases
        .into_iter()
        .filter_map(|rel| release_to_package(src, rel))
        .collect())
}

async fn fetch_github_release_by_tag(
    src: &GithubSource,
    tag: &str,
) -> Result<Option<ProtonPackage>> {
    let url = format!(
        "https://api.github.com/repos/{}/releases/tags/{tag}",
        src.repo
    );
    let client = github_client()?;
    let resp = crate::core::net::send_with_retry(&client, client.get(&url))
        .await
        .with_context(|| format!("failed requesting {url}"))?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let rel: GhRelease = resp
        .error_for_status()
        .with_context(|| format!("GitHub returned an error for {}/{tag}", src.repo))?
        .json()
        .await
        .context("failed parsing GitHub release JSON")?;
    Ok(release_to_package(src, rel))
}

// ---------------------------------------------------------------------------
// Install / remove (GE)
// ---------------------------------------------------------------------------

/// Download a GE package's tarball and extract it into `compatibilitytools.d`.
/// `on_progress(downloaded, total)` is called as bytes arrive (`total` is `0` when
/// the server sends no Content-Length). Returns the installed directory.
///
/// Only valid for [`ProtonSource::Github`] packages; Valve packages install through
/// the Steam content pipeline instead (see the `proton install` command).
pub async fn install_github_package(
    pkg: &ProtonPackage,
    on_progress: &mut (dyn FnMut(u64, u64) + Send),
) -> Result<PathBuf> {
    let (url, ext, digest, checksum_url, asset_name) = match &pkg.source {
        ProtonSource::Github {
            url,
            ext,
            digest,
            checksum_url,
            asset_name,
        } => (url, ext, digest, checksum_url, asset_name),
        ProtonSource::Valve { .. } => {
            bail!(
                "'{}' is an official Valve Proton — install it via Steam, not the GE downloader",
                pkg.name
            )
        }
    };

    let dest_dir = compat_tools_dir()?;
    std::fs::create_dir_all(&dest_dir)
        .with_context(|| format!("failed creating {}", dest_dir.display()))?;

    // Download to a temp file alongside the destination so extraction is a local move.
    let tmp = dest_dir.join(format!(".{}.download{}", pkg.name, ext));
    download_to(
        url,
        &tmp,
        digest.as_deref(),
        checksum_url.as_deref(),
        asset_name,
        on_progress,
    )
    .await
    .with_context(|| format!("failed downloading {}", pkg.name))?;

    if !crate::core::paths::is_safe_dir_name(&pkg.name) {
        bail!("invalid runtime name {:?}", pkg.name);
    }
    // Extract into a staging dir, then install under the release name: the
    // tarball's own top dir often differs (`GE-Proton11-11-x86_64`,
    // `lutris-GE-Proton8-26-x86_64`), and `proton default`/`uninstall` and the
    // saved default all address the runtime by the release name.
    let staging = dest_dir.join(format!(".{}.extract", pkg.name));
    let _ = std::fs::remove_dir_all(&staging);
    let result = extract_tarball(&tmp, ext, &staging)
        .with_context(|| format!("failed extracting {}", pkg.name));
    // Always clean up the temp tarball, success or failure.
    let _ = std::fs::remove_file(&tmp);
    let target = dest_dir.join(&pkg.name);
    let result = result.and_then(|()| place_extracted(&staging, &target));
    let _ = std::fs::remove_dir_all(&staging);
    result?;

    Ok(target)
}

/// Move an extracted archive from `staging` to `target`, replacing any previous
/// install. A single top-level directory is unwrapped; anything else moves as is.
pub(crate) fn place_extracted(staging: &Path, target: &Path) -> Result<()> {
    let entries: Vec<PathBuf> = std::fs::read_dir(staging)
        .with_context(|| format!("failed reading {}", staging.display()))?
        .flatten()
        .map(|e| e.path())
        .collect();
    let source = match entries.as_slice() {
        [only] if only.is_dir() => only.clone(),
        _ => staging.to_path_buf(),
    };
    if target.exists() {
        std::fs::remove_dir_all(target)
            .with_context(|| format!("failed replacing {}", target.display()))?;
    }
    std::fs::rename(&source, target)
        .with_context(|| format!("failed moving runtime into {}", target.display()))
}

/// Stream `url` to `dest`, verifying its release digest before publishing the file.
pub(crate) async fn download_to(
    url: &str,
    dest: &Path,
    digest: Option<&str>,
    checksum_url: Option<&str>,
    asset_name: &str,
    on_progress: &mut (dyn FnMut(u64, u64) + Send),
) -> Result<()> {
    use tokio::io::AsyncWriteExt;

    let expected = expected_digest(digest, checksum_url, asset_name).await?;
    let url = require_https_url(url)?;
    let partial = dest.with_file_name(format!(
        ".{}.{}.{}.part",
        dest.file_name().unwrap_or_default().to_string_lossy(),
        std::process::id(),
        DOWNLOAD_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let result = async {
        let client = release_download_client(&url)?;
        let mut resp = client
            .get(url.clone())
            .send()
            .await
            .with_context(|| format!("failed requesting {url}"))?
            .error_for_status()
            .context("download request failed")?;
        if resp.url().scheme() != "https" {
            bail!("release download redirected away from HTTPS: {url}");
        }

        let total = resp.content_length().unwrap_or(0);
        let mut file = tokio::fs::File::create(&partial)
            .await
            .with_context(|| format!("failed creating {}", partial.display()))?;

        let mut downloaded = 0u64;
        let mut hasher = expected.hasher();
        on_progress(0, total);
        while let Some(chunk) = resp
            .chunk()
            .await
            .context("failed reading download stream")?
        {
            file.write_all(&chunk)
                .await
                .with_context(|| format!("failed writing {}", partial.display()))?;
            hasher.update(&chunk);
            downloaded += chunk.len() as u64;
            on_progress(downloaded, total);
        }
        file.flush()
            .await
            .with_context(|| format!("failed flushing {}", partial.display()))?;
        drop(file);

        let actual = hasher.finish();
        expected.verify(&actual, asset_name)?;
        Ok(())
    }
    .await;

    if let Err(err) = result {
        let _ = tokio::fs::remove_file(&partial).await;
        return Err(err);
    }
    if dest.exists() {
        std::fs::remove_file(dest)
            .with_context(|| format!("failed replacing temporary download {}", dest.display()))?;
    }
    std::fs::rename(&partial, dest)
        .with_context(|| format!("failed publishing verified download {}", dest.display()))?;
    Ok(())
}

#[derive(Debug, Clone, Copy)]
enum DigestAlgorithm {
    Sha256,
    Sha512,
}

impl DigestAlgorithm {
    fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "sha256" | "sha-256" => Some(Self::Sha256),
            "sha512" | "sha-512" => Some(Self::Sha512),
            _ => None,
        }
    }

    fn from_hex(hex: &str) -> Option<Self> {
        match hex.len() {
            64 => Some(Self::Sha256),
            128 => Some(Self::Sha512),
            _ => None,
        }
    }

    fn bits(self) -> u16 {
        match self {
            Self::Sha256 => 256,
            Self::Sha512 => 512,
        }
    }
}

struct ExpectedDigest {
    algorithm: DigestAlgorithm,
    hex: String,
}

impl ExpectedDigest {
    fn parse(algorithm: DigestAlgorithm, value: &str) -> Result<Self> {
        let value = value.trim();
        let expected_len = match algorithm {
            DigestAlgorithm::Sha256 => 64,
            DigestAlgorithm::Sha512 => 128,
        };
        if value.len() != expected_len || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
            bail!("invalid SHA-{} digest", algorithm.bits());
        }
        Ok(Self {
            algorithm,
            hex: value.to_ascii_lowercase(),
        })
    }

    fn hasher(&self) -> DownloadHasher {
        use sha2::Digest;
        match self.algorithm {
            DigestAlgorithm::Sha256 => DownloadHasher::Sha256(sha2::Sha256::new()),
            DigestAlgorithm::Sha512 => DownloadHasher::Sha512(sha2::Sha512::new()),
        }
    }

    fn verify(&self, actual: &str, asset_name: &str) -> Result<()> {
        if !actual.eq_ignore_ascii_case(&self.hex) {
            bail!(
                "SHA-{} mismatch for {} (expected {}, got {})",
                self.algorithm.bits(),
                asset_name,
                self.hex,
                actual
            );
        }
        Ok(())
    }
}

enum DownloadHasher {
    Sha256(sha2::Sha256),
    Sha512(sha2::Sha512),
}

impl DownloadHasher {
    fn update(&mut self, bytes: &[u8]) {
        use sha2::Digest;
        match self {
            Self::Sha256(h) => h.update(bytes),
            Self::Sha512(h) => h.update(bytes),
        }
    }

    fn finish(self) -> String {
        use sha2::Digest;
        match self {
            Self::Sha256(h) => hex::encode(h.finalize()),
            Self::Sha512(h) => hex::encode(h.finalize()),
        }
    }
}

async fn expected_digest(
    digest: Option<&str>,
    checksum_url: Option<&str>,
    asset_name: &str,
) -> Result<ExpectedDigest> {
    if let Some(digest) = digest {
        return parse_digest_field(digest).context("invalid release asset digest");
    }
    let checksum_url =
        checksum_url.context("release asset has no published SHA-256/SHA-512 digest")?;
    let url = require_https_url(checksum_url)?;
    let response = release_download_client(&url)?
        .get(url)
        .send()
        .await
        .with_context(|| format!("failed requesting checksum for {asset_name}"))?
        .error_for_status()
        .with_context(|| format!("checksum server returned an error for {asset_name}"))?;
    if response.url().scheme() != "https" {
        bail!("checksum download redirected away from HTTPS for {asset_name}");
    }
    let body = response
        .text()
        .await
        .context("failed reading checksum response")?;
    parse_checksum_file(&body, asset_name)
}

fn require_https_url(raw: &str) -> Result<reqwest::Url> {
    let url = reqwest::Url::parse(raw).context("invalid release asset URL")?;
    if url.scheme() != "https" {
        bail!("refusing release asset URL that is not HTTPS: {raw}");
    }
    Ok(url)
}

/// Attach a GitHub token only to GitHub-hosted release assets. Plugin metadata from
/// Codeberg must never receive the user's `GITHUB_TOKEN` in a request header.
fn release_download_client(url: &reqwest::Url) -> Result<reqwest::Client> {
    let host = url.host_str().unwrap_or_default();
    if host.eq_ignore_ascii_case("github.com") || host.eq_ignore_ascii_case("api.github.com") {
        github_client()
    } else {
        reqwest::Client::builder()
            .user_agent("aurelia-runtime-downloader")
            .build()
            .context("failed to build the runtime download client")
    }
}

fn parse_digest_field(digest: &str) -> Result<ExpectedDigest> {
    let (algorithm, value) = digest
        .split_once(':')
        .context("digest must be formatted as algorithm:hex")?;
    let algorithm = DigestAlgorithm::from_name(algorithm)
        .context("only SHA-256 and SHA-512 asset digests are accepted")?;
    ExpectedDigest::parse(algorithm, value)
}

fn parse_checksum_file(body: &str, asset_name: &str) -> Result<ExpectedDigest> {
    let mut entries = Vec::new();
    for line in body
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        let mut parts = line.split_whitespace();
        let Some(value) = parts.next() else { continue };
        let filename = parts.collect::<Vec<_>>().join(" ");
        let filename = filename.trim_start_matches('*');
        let algorithm = DigestAlgorithm::from_hex(value).context("unsupported checksum format")?;
        entries.push((
            ExpectedDigest::parse(algorithm, value)?,
            filename.to_string(),
        ));
    }
    if entries.len() == 1 && entries[0].1.is_empty() {
        return Ok(entries.remove(0).0);
    }
    entries
        .into_iter()
        .find(|(_, filename)| {
            let filename = filename.rsplit(['/', '\\']).next().unwrap_or(filename);
            filename.eq_ignore_ascii_case(asset_name)
        })
        .map(|(digest, _)| digest)
        .context("checksum file has no entry matching the downloaded archive")
}

pub(crate) fn checksum_asset<'a>(assets: &'a [GhAsset], archive: &GhAsset) -> Option<&'a GhAsset> {
    let full = &archive.name;
    let stem = archive
        .name
        .strip_suffix(".tar.gz")
        .or_else(|| archive.name.strip_suffix(".tar.xz"))
        .or_else(|| archive.name.strip_suffix(".tar"))
        .unwrap_or(&archive.name);
    let candidates = [
        format!("{full}.sha512"),
        format!("{full}.sha512sum"),
        format!("{full}.sha256"),
        format!("{full}.sha256sum"),
        format!("{stem}.sha512sum"),
        format!("{stem}.sha512"),
        format!("{stem}.sha256sum"),
        format!("{stem}.sha256"),
    ];
    candidates.iter().find_map(|candidate| {
        assets
            .iter()
            .find(|asset| asset.name.eq_ignore_ascii_case(candidate))
    })
}

/// Extract a `.tar.gz`, `.tar.xz` or uncompressed `.tar` into `dest_parent` (the
/// tarball's own top-level directory becomes the runtime folder).
pub(crate) fn extract_tarball(archive: &Path, ext: &str, dest_parent: &Path) -> Result<()> {
    std::fs::create_dir_all(dest_parent)
        .with_context(|| format!("failed creating {}", dest_parent.display()))?;
    let file = std::fs::File::open(archive)
        .with_context(|| format!("failed opening {}", archive.display()))?;
    match ext {
        ".tar.gz" => unpack_guarded(flate2::read::GzDecoder::new(file), dest_parent),
        ".tar.xz" => unpack_guarded(xz2::read::XzDecoder::new(file), dest_parent),
        ".tar" => unpack_guarded(file, dest_parent),
        other => bail!("unsupported runtime archive type '{other}'"),
    }
}

/// Unpack a tar stream while refusing any entry whose path would escape
/// `dest_parent` (absolute paths or `..` components). These runtimes are fetched
/// from the network, so a crafted archive must not be able to write outside the
/// target directory (zip-slip). Legitimate archives only contain relative paths,
/// so this guard is transparent to them.
fn unpack_guarded<R: std::io::Read>(reader: R, dest_parent: &Path) -> Result<()> {
    use std::path::Component;
    let mut archive = tar::Archive::new(reader);
    for entry in archive
        .entries()
        .context("reading runtime archive entries")?
    {
        let mut entry = entry.context("reading runtime archive entry")?;
        let path = entry
            .path()
            .context("decoding archive entry path")?
            .into_owned();
        if path.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        }) {
            bail!(
                "refusing unsafe path '{}' in runtime archive",
                path.display()
            );
        }
        entry
            .unpack_in(dest_parent)
            .with_context(|| format!("extracting '{}'", path.display()))?;
    }
    Ok(())
}

/// Remove an installed custom (GE) runtime by name from `compatibilitytools.d`.
/// Refuses to touch Steam-managed Proton under `steamapps/common` (uninstall those
/// through Steam). Errors if the named runtime isn't an installed custom tool.
pub fn remove(name: &str) -> Result<()> {
    if !crate::core::paths::is_safe_dir_name(name) {
        bail!("invalid runtime name {name:?}");
    }
    let base = compat_tools_dir()?;
    let dir = base.join(name);
    if !dir.exists() {
        bail!(
            "'{name}' is not an installed custom runtime in {} \
             (official Valve Proton is removed via Steam)",
            base.display()
        );
    }
    std::fs::remove_dir_all(&dir).with_context(|| format!("failed removing {}", dir.display()))?;
    Ok(())
}

/// Normalize a runtime name for tolerant matching: lowercase, alphanumerics only.
/// Lets `Proton Experimental`, `proton experimental` and the canonical
/// `Proton - Experimental` all match.
fn normalize_name(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Look up the app id of a curated Valve Proton by name (punctuation-insensitive).
pub fn valve_app_id(name: &str) -> Option<u32> {
    let needle = normalize_name(name);
    VALVE_PROTONS
        .iter()
        .find(|(n, _)| normalize_name(n) == needle)
        .map(|(_, id)| *id)
}

#[cfg(test)]
mod tests;
