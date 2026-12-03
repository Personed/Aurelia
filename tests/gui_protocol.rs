use aurelia::gui::cli::{CliEvent, parse_cli_event, parse_game_list};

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
