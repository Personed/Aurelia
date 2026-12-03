use super::super::*;

#[test]
fn valve_lookup_is_case_insensitive() {
    assert_eq!(valve_app_id("Proton 9.0"), Some(2805730));
    assert_eq!(valve_app_id("proton experimental"), Some(1493710));
    assert_eq!(valve_app_id("GE-Proton9-20"), None);
}

#[test]
fn release_picks_matching_asset() {
    let src = &GE_SOURCES[0]; // proton-ge, .tar.gz
    let rel = GhRelease {
        tag_name: "GE-Proton9-20".to_string(),
        assets: vec![
            GhAsset {
                name: "GE-Proton9-20.sha512sum".to_string(),
                browser_download_url: "http://x/sum".to_string(),
                size: 10,
                digest: None,
            },
            GhAsset {
                name: "GE-Proton9-20.tar.gz".to_string(),
                browser_download_url: "http://x/tar".to_string(),
                size: 12345,
                digest: Some(format!("sha256:{}", "cd".repeat(32))),
            },
        ],
    };
    let pkg = release_to_package(src, rel).unwrap();
    assert_eq!(pkg.name, "GE-Proton9-20");
    assert_eq!(pkg.label, "Proton-GE");
    assert_eq!(pkg.size, 12345);
    match pkg.source {
        ProtonSource::Github {
            url,
            ext,
            digest,
            checksum_url,
            asset_name,
        } => {
            assert_eq!(url, "http://x/tar");
            assert_eq!(ext, ".tar.gz");
            assert_eq!(digest, Some(format!("sha256:{}", "cd".repeat(32))));
            assert_eq!(checksum_url.as_deref(), Some("http://x/sum"));
            assert_eq!(asset_name, "GE-Proton9-20.tar.gz");
        }
        _ => panic!("expected Github source"),
    }
}

#[test]
fn release_without_matching_asset_is_skipped() {
    let src = &GE_SOURCES[0];
    let rel = GhRelease {
        tag_name: "GE-Proton9-20".to_string(),
        assets: vec![GhAsset {
            name: "notes.txt".to_string(),
            browser_download_url: "http://x/notes".to_string(),
            size: 1,
            digest: None,
        }],
    };
    assert!(release_to_package(src, rel).is_none());
}

fn cachyos_assets() -> Vec<GhAsset> {
    vec![
        GhAsset {
            name: "proton-cachyos-10.0-20250101-slr-x86_64.tar.xz".to_string(),
            browser_download_url: "http://x/base".to_string(),
            size: 100,
            digest: None,
        },
        GhAsset {
            name: "proton-cachyos-10.0-20250101-slr-x86_64_v3.tar.xz".to_string(),
            browser_download_url: "http://x/v3".to_string(),
            size: 200,
            digest: None,
        },
        GhAsset {
            name: "proton-cachyos-10.0-20250101-slr.sha512sum".to_string(),
            browser_download_url: "http://x/sum".to_string(),
            size: 1,
            digest: None,
        },
    ]
}

#[test]
fn host_microarch_is_a_known_value() {
    let m = host_cachyos_microarch();
    assert!(
        m == "x86_64" || m == "x86_64_v3",
        "unexpected microarch: {m}"
    );
}

#[test]
fn cachyos_prefers_v3_when_host_supports_avx2() {
    let a = choose_asset(cachyos_assets(), ".tar.xz", Some("x86_64_v3")).unwrap();
    assert_eq!(a.browser_download_url, "http://x/v3");
    assert!(a.name.contains("x86_64_v3"));
}

#[test]
fn cachyos_falls_back_to_generic_without_avx2() {
    let a = choose_asset(cachyos_assets(), ".tar.xz", Some("x86_64")).unwrap();
    assert_eq!(a.browser_download_url, "http://x/base");
    assert!(!a.name.contains("x86_64_v3"));
}

#[test]
fn cachyos_v3_falls_back_to_generic_when_no_v3_asset() {
    let only_base = vec![GhAsset {
        name: "proton-cachyos-10.0-x86_64.tar.xz".to_string(),
        browser_download_url: "http://x/base".to_string(),
        size: 100,
        digest: None,
    }];
    let a = choose_asset(only_base, ".tar.xz", Some("x86_64_v3")).unwrap();
    assert_eq!(a.browser_download_url, "http://x/base");
}

#[test]
fn cachyos_release_labels_v3_selection() {
    let src = GE_SOURCES
        .iter()
        .find(|s| s.repo == "CachyOS/proton-cachyos")
        .unwrap();
    // Force a v3 pick by giving only a v3 asset (host-independent).
    let rel = GhRelease {
        tag_name: "cachyos-10.0".to_string(),
        assets: vec![GhAsset {
            name: "proton-cachyos-10.0-x86_64_v3.tar.xz".to_string(),
            browser_download_url: "http://x/v3".to_string(),
            size: 200,
            digest: None,
        }],
    };
    // Only meaningful on an AVX2 host; otherwise choose_asset would skip the v3
    // asset. Assert the label reflects whatever asset was actually chosen.
    if let Some(pkg) = release_to_package(src, rel)
        && pkg.size == 200
    {
        assert!(pkg.label.contains("x86_64_v3"), "label was {}", pkg.label);
    }
}

#[test]
fn non_microarch_source_keeps_plain_label() {
    let src = &GE_SOURCES[0]; // Proton-GE, microarch = false
    let rel = GhRelease {
        tag_name: "GE-Proton9-20".to_string(),
        assets: vec![GhAsset {
            name: "GE-Proton9-20.tar.gz".to_string(),
            browser_download_url: "http://x/tar".to_string(),
            size: 5,
            digest: None,
        }],
    };
    assert_eq!(release_to_package(src, rel).unwrap().label, "Proton-GE");
}

/// GE-Proton 11 ships an ARM64 tarball beside the x86_64 one, and it sorts first.
fn ge_arm_and_x86_assets() -> Vec<GhAsset> {
    [
        "GE-Proton11-11-aarch64.tar.gz",
        "GE-Proton11-11.tar.gz",
        "GE-Proton11-11.sha512sum",
    ]
    .iter()
    .map(|name| GhAsset {
        name: name.to_string(),
        browser_download_url: format!("http://x/{name}"),
        size: 1,
        digest: None,
    })
    .collect()
}

#[test]
fn x86_64_host_never_gets_the_arm64_build() {
    let a = choose_asset_for_host(ge_arm_and_x86_assets(), ".tar.gz", None, false).unwrap();
    assert_eq!(a.name, "GE-Proton11-11.tar.gz");
}

#[test]
fn arm64_host_prefers_the_arm64_build() {
    let a = choose_asset_for_host(ge_arm_and_x86_assets(), ".tar.gz", None, true).unwrap();
    assert_eq!(a.name, "GE-Proton11-11-aarch64.tar.gz");
}

#[test]
fn x86_64_host_with_only_arm64_build_gets_nothing() {
    let only_arm = vec![GhAsset {
        name: "GE-Proton11-11-aarch64.tar.gz".to_string(),
        browser_download_url: "http://x/arm".to_string(),
        size: 1,
        digest: None,
    }];
    assert!(choose_asset_for_host(only_arm, ".tar.gz", None, false).is_none());
}

#[test]
fn parses_github_asset_digest() {
    let expected = parse_digest_field(&format!("sha256:{}", "ab".repeat(32))).unwrap();
    assert_eq!(expected.algorithm.bits(), 256);
    assert_eq!(expected.hex, "ab".repeat(32));
}

#[test]
fn parses_sha512_sidecar_for_the_matching_asset() {
    let wanted = "a1".repeat(64);
    let other = "b2".repeat(64);
    let sums = format!("{other}  different.tar.xz\n{wanted} *runtime.tar.xz\n");
    let expected = parse_checksum_file(&sums, "runtime.tar.xz").unwrap();
    assert_eq!(expected.algorithm.bits(), 512);
    assert_eq!(expected.hex, wanted);
}

#[test]
fn rejects_missing_or_malformed_checksum_entries() {
    assert!(parse_checksum_file("not a checksum", "runtime.tar.xz").is_err());
    assert!(
        parse_checksum_file(
            &format!("{}  other.tar.xz", "ab".repeat(32)),
            "runtime.tar.xz"
        )
        .is_err()
    );
    assert!(parse_digest_field("sha256:xyz").is_err());
}

#[test]
fn streamed_digest_verification_accepts_only_matching_bytes() {
    let expected = parse_digest_field(
        "sha256:2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
    )
    .unwrap();
    let mut hasher = expected.hasher();
    hasher.update(b"he");
    hasher.update(b"llo");
    expected.verify(&hasher.finish(), "runtime.tar.gz").unwrap();
    assert!(expected.verify(&"00".repeat(32), "runtime.tar.gz").is_err());
}

#[test]
fn release_urls_must_use_https() {
    assert!(require_https_url("https://github.com/example/release.tar.gz").is_ok());
    assert!(require_https_url("http://example.com/release.tar.gz").is_err());
}

#[tokio::test]
async fn missing_digest_and_sidecar_fail_closed() {
    let error = expected_digest(None, None, "runtime.tar.gz")
        .await
        .err()
        .expect("unverified downloads must be refused");
    assert!(
        error
            .to_string()
            .contains("no published SHA-256/SHA-512 digest")
    );
}

#[test]
fn finds_checksum_sidecars_with_and_without_archive_extension() {
    let archive = GhAsset {
        name: "runtime.tar.xz".into(),
        browser_download_url: "https://example.invalid/runtime.tar.xz".into(),
        size: 1,
        digest: None,
    };
    let sidecar = GhAsset {
        name: "runtime.tar.xz.sha512".into(),
        browser_download_url: "https://example.invalid/runtime.tar.xz.sha512".into(),
        size: 1,
        digest: None,
    };
    assert_eq!(
        checksum_asset(std::slice::from_ref(&sidecar), &archive).map(|a| a.name.as_str()),
        Some("runtime.tar.xz.sha512")
    );

    let cachyos_sidecar = GhAsset {
        name: "runtime.sha512sum".into(),
        browser_download_url: "https://example.invalid/runtime.sha512sum".into(),
        size: 1,
        digest: None,
    };
    let cachyos_archive = GhAsset {
        name: "runtime.tar.xz".into(),
        browser_download_url: "https://example.invalid/runtime.tar.xz".into(),
        size: 1,
        digest: None,
    };
    assert!(checksum_asset(&[cachyos_sidecar], &cachyos_archive).is_some());
}

#[test]
fn extracted_top_dir_is_installed_under_the_release_name() {
    // GE-Proton 11 tarballs unpack to `GE-Proton11-11-x86_64/`.
    let tmp = tempfile::tempdir().unwrap();
    let staging = tmp.path().join(".GE-Proton11-11.extract");
    std::fs::create_dir_all(staging.join("GE-Proton11-11-x86_64/files/bin")).unwrap();
    std::fs::write(staging.join("GE-Proton11-11-x86_64/proton"), "x").unwrap();
    let target = tmp.path().join("GE-Proton11-11");
    place_extracted(&staging, &target).unwrap();
    assert!(target.join("proton").is_file());
    assert!(target.join("files/bin").is_dir());
}

#[test]
fn extraction_without_a_single_top_dir_moves_everything() {
    let tmp = tempfile::tempdir().unwrap();
    let staging = tmp.path().join(".pkg.extract");
    std::fs::create_dir_all(staging.join("files")).unwrap();
    std::fs::write(staging.join("proton"), "x").unwrap();
    let target = tmp.path().join("pkg");
    place_extracted(&staging, &target).unwrap();
    assert!(target.join("proton").is_file());
    assert!(target.join("files").is_dir());
}

#[test]
fn reinstall_replaces_the_previous_runtime() {
    let tmp = tempfile::tempdir().unwrap();
    let target = tmp.path().join("GE-Proton11-11");
    std::fs::create_dir_all(&target).unwrap();
    std::fs::write(target.join("stale"), "x").unwrap();
    let staging = tmp.path().join(".GE-Proton11-11.extract");
    std::fs::create_dir_all(staging.join("GE-Proton11-11-x86_64")).unwrap();
    std::fs::write(staging.join("GE-Proton11-11-x86_64/proton"), "x").unwrap();
    place_extracted(&staging, &target).unwrap();
    assert!(target.join("proton").is_file());
    assert!(!target.join("stale").exists());
}

#[test]
fn plain_tar_is_extracted() {
    // umu-launcher ships its zipapp as an uncompressed `.tar`.
    let tmp = tempfile::tempdir().unwrap();
    let archive = tmp.path().join("umu.tar");
    let mut builder = tar::Builder::new(std::fs::File::create(&archive).unwrap());
    let mut header = tar::Header::new_gnu();
    header.set_size(1);
    header.set_mode(0o755);
    header.set_cksum();
    builder
        .append_data(&mut header, "umu/umu-run", &b"x"[..])
        .unwrap();
    builder.finish().unwrap();
    drop(builder);
    let out = tmp.path().join("out");
    extract_tarball(&archive, ".tar", &out).unwrap();
    assert!(out.join("umu/umu-run").is_file());
}

#[test]
fn list_installed_requires_proton_launcher() {
    let tmp = tempfile::tempdir().unwrap();
    let common = tmp.path().join("common");
    let tools = tmp.path().join("compatibilitytools.d");
    for d in [
        "Proton 9.0",
        "Proton EasyAntiCheat Runtime",
        "proton_cachyos_prefix",
    ] {
        std::fs::create_dir_all(common.join(d)).unwrap();
    }
    std::fs::write(common.join("Proton 9.0/proton"), "").unwrap();
    std::fs::create_dir_all(tools.join("GE-Proton9-20")).unwrap();
    std::fs::write(tools.join("GE-Proton9-20/proton"), "").unwrap();
    std::fs::create_dir_all(tools.join("wine-tkg/bin")).unwrap();
    std::fs::write(tools.join("wine-tkg/bin/wine"), "").unwrap();
    std::fs::create_dir_all(tools.join("junk")).unwrap();

    let names: Vec<String> = list_installed_in(&common, Some(&tools))
        .into_iter()
        .map(|p| p.name)
        .collect();
    assert_eq!(names, vec!["GE-Proton9-20", "Proton 9.0", "wine-tkg"]);
}
