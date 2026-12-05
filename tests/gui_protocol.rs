use aurelia::gui::cli::{
    CliEvent, parse_cli_event, parse_game_list, parse_install_preview, parse_libraries_json,
    parse_store_app_detail, parse_store_events, parse_store_results, parse_wishlist_json,
};

#[test]
fn parses_game_arrays_with_artwork_and_install_state() {
    let games = parse_game_list(
        r#"[{"app_id":440,"name":"Team Fortress 2","is_installed":true,"update_available":false,"install_path":"C:/Games/TF2","platform":"windows","assets":{"header":"https://cdn/header.jpg","hero":"https://cdn/hero.jpg"}}]"#,
    )
    .unwrap();

    assert_eq!(games.len(), 1);
    assert_eq!(games[0].app_id, 440);
    assert!(games[0].is_installed);
    assert_eq!(
        games[0].assets.header.as_deref(),
        Some("https://cdn/header.jpg")
    );
}

#[test]
fn rejects_cli_error_objects_instead_of_treating_them_as_empty_library() {
    let error = parse_game_list(r#"{"error":"Steam session expired"}"#).unwrap_err();
    assert!(error.to_string().contains("Steam session expired"));
}

#[test]
fn parses_download_progress_event_fields() {
    let event = parse_cli_event(
        r#"{"event":"progress","state":"downloading","bytes_downloaded":1250,"total_bytes":5000,"percent":25,"speed_bps":1000,"file":"data/game.pak"}"#,
    )
    .unwrap();

    assert_eq!(
        event,
        CliEvent::Progress {
            state: "downloading".into(),
            bytes_done: 1250,
            total_bytes: 5000,
            percent: 25.0,
            speed_bps: 1000,
            file: Some("data/game.pak".into()),
        }
    );
}

#[test]
fn parses_qr_login_challenge_and_scan_events() {
    assert_eq!(
        parse_cli_event(r#"{"event":"qr_challenge","url":"https://s.team/q/abc"}"#),
        Some(CliEvent::QrChallenge {
            url: "https://s.team/q/abc".into(),
        })
    );
    assert_eq!(
        parse_cli_event(r#"{"event":"qr_scanned"}"#),
        Some(CliEvent::QrScanned)
    );
}

#[test]
fn parses_login_confirmation_and_typed_results() {
    assert_eq!(
        parse_cli_event(r#"{"event":"guard_required","type":"email"}"#),
        Some(CliEvent::GuardRequired {
            kind: "email".into(),
        })
    );
    assert!(matches!(
        parse_cli_event(r#"{"event":"awaiting_confirmation","message":"Approve on your phone"}"#),
        Some(CliEvent::AwaitingConfirmation { message }) if message == "Approve on your phone"
    ));
    assert!(matches!(
        parse_cli_event(r#"{"event":"result","ok":true,"type":"approved","account":"player"}"#),
        Some(CliEvent::Result { ok: true, kind, message }) if kind == "approved" && message == "player"
    ));
    assert_eq!(
        parse_cli_event(r#"{"event":"result","status":"installed","app_id":440}"#),
        Some(CliEvent::Result {
            ok: true,
            kind: "installed".into(),
            message: "installed".into(),
        })
    );
}

#[test]
fn parses_cli_errors_and_ignores_malformed_or_unknown_lines() {
    assert_eq!(
        parse_cli_event(r#"{"event":"error","message":"network unavailable"}"#),
        Some(CliEvent::Error {
            message: "network unavailable".into(),
        })
    );
    assert_eq!(parse_cli_event("not json"), None);
    assert_eq!(parse_cli_event(r#"{"event":"future_event"}"#), None);
}

#[test]
fn parses_libraries_and_install_dry_run_preview() {
    let libs = parse_libraries_json(
        r#"{"libraries":[{"path":"C:\\Steam","free_bytes":12345},{"path":"D:\\Games","free_bytes":null}]}"#,
    )
    .unwrap();
    assert_eq!(libs.len(), 2);
    assert_eq!(libs[0], (r"C:\Steam".into(), Some(12345)));
    assert_eq!(libs[1], (r"D:\Games".into(), None));

    let preview = parse_install_preview(
        r#"{"app_id":570,"platform":"windows","download_size":1000,"disk_size":2000,"languages":["english","portuguese"],"default_language":"english"}"#,
    )
    .unwrap();
    assert_eq!(preview.app_id, 570);
    assert_eq!(preview.download_size, 1000);
    assert_eq!(preview.disk_size, 2000);
    assert_eq!(preview.languages, vec!["english", "portuguese"]);
}

#[test]
fn parses_store_deals_events_wishlist_and_app_detail() {
    let rows = parse_store_results(
        r#"{"results":[{"app_id":730,"name":"Counter-Strike 2","is_free":true,"discount_pct":0,"platforms":["windows","linux"]}]}"#,
    )
    .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].display_name(), "Counter-Strike 2");
    assert!(rows[0].header_url().contains("730"));

    let events = parse_store_events(
        r#"{"events":[{"gid":1,"title":"Weekend Deal","kind":"WeekendDeal","associated_id":440}]}"#,
    )
    .unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].associated_id, 440);

    let wish = parse_wishlist_json(
        r#"{"total":1,"items":[{"app_id":570,"name":"Dota 2","is_free":true}]}"#,
    )
    .unwrap();
    assert_eq!(wish.total, 1);
    assert_eq!(wish.items[0].app_id, 570);

    let detail = parse_store_app_detail(
        r#"{"app_id":440,"name":"Team Fortress 2","is_free":true,"developers":["Valve"],"tags":[{"id":1,"name":"FPS"}]}"#,
    )
    .unwrap();
    assert_eq!(detail.name, "Team Fortress 2");
    assert_eq!(detail.developers, vec!["Valve"]);
    assert_eq!(detail.tags[0].name.as_deref(), Some("FPS"));
}
