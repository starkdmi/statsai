use super::logout::{
    logout_backend, logout_from_base, post_device_logout, revoke_server_session, ServerRevocation,
};
use super::session::{
    confirm_linked_account, connect_device_url, device_exchange_request,
    device_session_request_error, finish_browser_login, keep_login, with_device_id_retry,
    DeviceSessionRequestError, LinkedAccount, PkcePair,
};
use super::*;
use std::cell::Cell;
use std::io::Write;

#[test]
fn credential_transport_allows_https_and_explicit_loopback_http_only() {
    for url in [
        "https://api.example.com",
        "http://127.0.0.1:8787",
        "http://127.42.0.1:8787",
        "http://[::1]:8787",
    ] {
        validate_credential_transport_url(url, "test endpoint").expect("secure transport");
    }

    for url in [
        "http://api.example.com",
        "http://localhost:8787",
        "http://127.0.0.1.attacker.example",
        "http://127.0.0.1@attacker.example",
        "ftp://127.0.0.1",
    ] {
        let error =
            validate_credential_transport_url(url, "test endpoint").expect_err("unsafe transport");
        assert!(error.to_string().contains("must use HTTPS"));
    }
}

#[test]
fn stored_session_requires_cloudflare_refresh_token() {
    assert!(!has_cloudflare_session(&AuthCredentials {
        backend: Some("legacy".to_string()),
        api_base_url: None,
        cloudflare_refresh_token: None,
        cloudflare_refresh_expires_at_secs: 0,
        cloudflare_access_token: None,
        cloudflare_access_expires_at_secs: 0,
        device_id: None,
    }));
    assert!(has_cloudflare_session(&AuthCredentials {
        backend: Some("cloudflare".to_string()),
        api_base_url: Some("http://127.0.0.1:8787".to_string()),
        cloudflare_refresh_token: Some("refresh-token".to_string()),
        cloudflare_refresh_expires_at_secs: 0,
        cloudflare_access_token: None,
        cloudflare_access_expires_at_secs: 0,
        device_id: Some("device-1".to_string()),
    }));
}

#[test]
fn auth_path_is_scoped_by_api_url() {
    let dir = tempfile::tempdir().expect("tempdir");
    let local = auth_path_for_api_base_url(dir.path(), "http://127.0.0.1:8787");
    let hosted = auth_path_for_api_base_url(dir.path(), "https://api.example.com");

    assert_ne!(local, hosted);
    assert_eq!(
        local
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::len),
        Some("auth-.json".len() + 64)
    );
    assert_eq!(
        hosted
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::len),
        Some("auth-.json".len() + 64)
    );
}

#[test]
fn missing_auth_metadata_does_not_create_a_refresh_lock() {
    let dir = tempfile::tempdir().expect("tempdir");
    let auth_base = dir.path().join("missing-auth-directory");
    let api_base_url = "https://api.example.com";

    let token = get_or_refresh_token_from_base(&auth_base, api_base_url)
        .expect("missing credentials are optional");

    assert_eq!(token, None);
    assert!(!auth_base.exists());
    assert!(!auth_path_for_api_base_url(&auth_base, api_base_url)
        .with_extension("lock")
        .exists());
}

#[cfg(unix)]
#[test]
fn read_only_auth_directory_without_metadata_does_not_require_a_refresh_lock() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("tempdir");
    let auth_base = dir.path().join("read-only-auth-directory");
    std::fs::create_dir(&auth_base).expect("auth directory");
    std::fs::set_permissions(&auth_base, std::fs::Permissions::from_mode(0o500))
        .expect("make auth directory read-only");
    let api_base_url = "https://api.example.com";

    let token = get_or_refresh_token_from_base(&auth_base, api_base_url);

    std::fs::set_permissions(&auth_base, std::fs::Permissions::from_mode(0o700))
        .expect("restore auth directory permissions");
    assert_eq!(token.expect("missing credentials are optional"), None);
    assert!(!auth_path_for_api_base_url(&auth_base, api_base_url)
        .with_extension("lock")
        .exists());
}

#[test]
fn logout_removes_corrupt_scoped_metadata_and_runs_keyring_cleanup() {
    let dir = tempfile::tempdir().expect("tempdir");
    let api_base_url = "https://api.example.com";
    let path = auth_path_for_api_base_url(dir.path(), api_base_url);
    std::fs::write(&path, "{not-json").expect("corrupt auth metadata");
    let pending_path = pending_refresh_rotation_path(&path);
    std::fs::write(&pending_path, "pending").expect("pending rotation");
    let keyring_calls = Cell::new(0);

    let removed = logout_backend(dir.path(), api_base_url, |requested_api_base_url| {
        assert_eq!(requested_api_base_url, api_base_url);
        keyring_calls.set(keyring_calls.get() + 1);
        Ok(())
    })
    .expect("logout");

    assert!(removed);
    assert_eq!(keyring_calls.get(), 1);
    assert!(!path.exists());
    assert!(!pending_path.exists());
}

#[test]
fn logout_removes_metadata_even_when_keyring_cleanup_fails() {
    let dir = tempfile::tempdir().expect("tempdir");
    let api_base_url = "https://api.example.com";
    let path = auth_path_for_api_base_url(dir.path(), api_base_url);
    std::fs::write(&path, "{not-json").expect("corrupt auth metadata");

    let error = logout_backend(dir.path(), api_base_url, |_| {
        bail!("forced keyring deletion failure")
    })
    .expect_err("keyring failure");

    assert!(error.to_string().contains("OS keyring"));
    assert!(!path.exists());
}

#[test]
fn logout_runs_keyring_cleanup_when_legacy_metadata_is_corrupt() {
    let dir = tempfile::tempdir().expect("tempdir");
    let api_base_url = "https://api.example.com";
    let legacy_path = legacy_auth_path(dir.path());
    std::fs::write(&legacy_path, "{not-json").expect("corrupt legacy auth metadata");
    let keyring_calls = Cell::new(0);

    let error = logout_backend(dir.path(), api_base_url, |_| {
        keyring_calls.set(keyring_calls.get() + 1);
        Ok(())
    })
    .expect_err("legacy metadata parse failure");

    assert!(error.to_string().contains("legacy auth metadata"));
    assert_eq!(keyring_calls.get(), 1);
    assert!(legacy_path.exists());
}

#[test]
fn logout_preserves_legacy_metadata_for_another_backend() {
    let dir = tempfile::tempdir().expect("tempdir");
    let requested_backend = "https://api.statsai.dev";
    let other_backend = "https://api-statsai.dev";
    let legacy_path = legacy_scoped_auth_path(dir.path(), other_backend);
    let credentials = AuthCredentials {
        backend: Some("cloudflare".to_string()),
        api_base_url: Some(other_backend.to_string()),
        cloudflare_refresh_token: None,
        cloudflare_refresh_expires_at_secs: 0,
        cloudflare_access_token: None,
        cloudflare_access_expires_at_secs: 0,
        device_id: Some("other-device".to_string()),
    };
    write_credentials(&legacy_path, &credentials).expect("legacy metadata");

    let removed = logout_backend(dir.path(), requested_backend, |_| Ok(())).expect("logout");

    assert!(!removed);
    assert!(legacy_path.exists());
}

fn seed_logout_credentials(
    base: &Path,
    api_base_url: &str,
    refresh_token: Option<&str>,
) -> PathBuf {
    let path = auth_path_for_api_base_url(base, api_base_url);
    let credentials = AuthCredentials {
        backend: Some("cloudflare".to_string()),
        api_base_url: Some(api_base_url.to_string()),
        cloudflare_refresh_token: refresh_token.map(ToOwned::to_owned),
        cloudflare_refresh_expires_at_secs: 10,
        cloudflare_access_token: Some("access-token".to_string()),
        cloudflare_access_expires_at_secs: 10,
        device_id: Some("device-1".to_string()),
    };
    write_credentials(&path, &credentials).expect("seed credentials");
    path
}

/// Accepts one request, replies with `status_line`, and hands back the raw
/// request (headers and body) for inspection.
fn serve_one_logout_request(
    status_line: &'static str,
) -> (String, std::sync::mpsc::Receiver<String>) {
    use std::io::Read;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = listener.local_addr().expect("addr");
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut seen = Vec::new();
        let mut byte = [0_u8; 1];
        while stream.read(&mut byte).unwrap_or(0) == 1 {
            seen.push(byte[0]);
            if seen.ends_with(b"\r\n\r\n") {
                break;
            }
        }
        let length = String::from_utf8_lossy(&seen)
            .lines()
            .find_map(|line| {
                line.to_ascii_lowercase()
                    .strip_prefix("content-length:")
                    .and_then(|value| value.trim().parse::<usize>().ok())
            })
            .unwrap_or(0);
        let mut body = vec![0_u8; length];
        stream.read_exact(&mut body).expect("body");
        seen.extend_from_slice(&body);
        let response = format!("{status_line}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        stream.write_all(response.as_bytes()).expect("respond");
        sender
            .send(String::from_utf8_lossy(&seen).into_owned())
            .expect("send request");
    });
    (format!("http://{address}"), receiver)
}

#[test]
fn logout_revokes_stored_refresh_token_on_the_server() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (api_base_url, request) = serve_one_logout_request("HTTP/1.1 204 No Content");
    seed_logout_credentials(dir.path(), &api_base_url, Some("refresh-secret"));

    let outcome = revoke_server_session(dir.path(), &api_base_url, post_device_logout);

    assert_eq!(outcome, ServerRevocation::Revoked);
    let request = request
        .recv_timeout(Duration::from_secs(5))
        .expect("request");
    assert!(
        request.starts_with("POST /api/devices/logout HTTP/1.1\r\n"),
        "{request}"
    );
    let body = request.split("\r\n\r\n").nth(1).expect("body");
    let json: serde_json::Value = serde_json::from_str(body).expect("json body");
    assert_eq!(
        json,
        serde_json::json!({ "refreshToken": "refresh-secret" })
    );
}

#[test]
fn logout_reports_server_errors_and_still_clears_local_credentials() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (api_base_url, request) = serve_one_logout_request("HTTP/1.1 500 Internal Server Error");
    let path = seed_logout_credentials(dir.path(), &api_base_url, Some("refresh-secret"));

    let outcome = revoke_server_session(dir.path(), &api_base_url, post_device_logout);

    request
        .recv_timeout(Duration::from_secs(5))
        .expect("request");
    match outcome {
        ServerRevocation::Failed(reason) => assert!(reason.contains("HTTP 500"), "{reason}"),
        other => panic!("expected a failed revocation, got {other:?}"),
    }
    assert!(path.exists(), "revocation must not touch local credentials");
    let removed = logout_backend(dir.path(), &api_base_url, |_| Ok(())).expect("logout");
    assert!(removed);
    assert!(!path.exists());
}

#[test]
fn logout_reports_unreachable_server_without_failing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let api_base_url = format!("http://{}", listener.local_addr().expect("addr"));
    drop(listener);
    seed_logout_credentials(dir.path(), &api_base_url, Some("refresh-secret"));

    let outcome = revoke_server_session(dir.path(), &api_base_url, post_device_logout);

    assert!(
        matches!(outcome, ServerRevocation::Failed(_)),
        "{outcome:?}"
    );
}

#[test]
fn logout_skips_the_server_without_a_stored_refresh_token() {
    let dir = tempfile::tempdir().expect("tempdir");
    let api_base_url = "https://api.example.com";
    let calls = Cell::new(0);
    let send = |_: &str, _: &str| {
        calls.set(calls.get() + 1);
        Ok(())
    };

    assert_eq!(
        revoke_server_session(dir.path(), api_base_url, send),
        ServerRevocation::NotAttempted
    );

    seed_logout_credentials(dir.path(), api_base_url, None);
    assert_eq!(
        revoke_server_session(dir.path(), api_base_url, send),
        ServerRevocation::NotAttempted
    );
    assert_eq!(calls.get(), 0);
}

fn auth_refresh_lock_is_held(base: &Path, api_base_url: &str) -> bool {
    let lock_path = auth_path_for_api_base_url(base, api_base_url).with_extension("lock");
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&lock_path)
        .expect("open lock file");
    match file.try_lock() {
        Ok(()) => false,
        Err(std::fs::TryLockError::WouldBlock) => true,
        Err(std::fs::TryLockError::Error(error)) => panic!("try lock: {error}"),
    }
}

#[test]
fn logout_holds_the_refresh_lock_through_revocation_and_cleanup() {
    let dir = tempfile::tempdir().expect("tempdir");
    let api_base_url = "https://api.example.com";
    let path = seed_logout_credentials(dir.path(), api_base_url, Some("refresh-secret"));
    let revoked = std::cell::RefCell::new(None);

    let removed = logout_from_base(
        dir.path(),
        api_base_url,
        false,
        |_, token| {
            assert!(auth_refresh_lock_is_held(dir.path(), api_base_url));
            *revoked.borrow_mut() = Some(token.to_string());
            Ok(())
        },
        |_| {
            assert!(auth_refresh_lock_is_held(dir.path(), api_base_url));
            Ok(())
        },
    )
    .expect("logout");

    assert!(removed);
    assert_eq!(revoked.borrow().as_deref(), Some("refresh-secret"));
    assert!(!path.exists());
    assert!(!auth_refresh_lock_is_held(dir.path(), api_base_url));
}

#[test]
fn local_only_logout_clears_credentials_under_the_refresh_lock() {
    let dir = tempfile::tempdir().expect("tempdir");
    let api_base_url = "https://api.example.com";
    let path = seed_logout_credentials(dir.path(), api_base_url, Some("refresh-secret"));

    let removed = logout_from_base(
        dir.path(),
        api_base_url,
        true,
        |_, _| panic!("--local-only must not contact the server"),
        |_| {
            assert!(auth_refresh_lock_is_held(dir.path(), api_base_url));
            Ok(())
        },
    )
    .expect("logout");

    assert!(removed);
    assert!(!path.exists());
}

#[test]
fn logout_waits_for_an_in_flight_refresh_and_revokes_the_rotated_token() {
    let dir = tempfile::tempdir().expect("tempdir");
    let base = dir.path().to_path_buf();
    let api_base_url = "https://api.example.com";
    let path = seed_logout_credentials(&base, api_base_url, Some("refresh-old"));

    // A sync is mid-refresh: it holds the lock and is about to rotate.
    let refresh_lock = acquire_auth_refresh_lock(&path).expect("refresh lock");
    let (sender, receiver) = std::sync::mpsc::channel();
    let logout_base = base.clone();
    let logout = std::thread::spawn(move || {
        logout_from_base(
            &logout_base,
            api_base_url,
            false,
            |_, token| {
                sender.send(token.to_string()).expect("send token");
                Ok(())
            },
            |_| Ok(()),
        )
    });
    assert!(
        receiver.recv_timeout(Duration::from_millis(200)).is_err(),
        "logout must not read the token while a refresh holds the lock"
    );
    seed_logout_credentials(&base, api_base_url, Some("refresh-rotated"));
    drop(refresh_lock);

    assert_eq!(
        receiver
            .recv_timeout(Duration::from_secs(5))
            .expect("revoked token"),
        "refresh-rotated"
    );
    assert!(logout.join().expect("logout thread").expect("logout"));
    assert!(!path.exists());
}

/// Serves one request per response in order, closing each connection, and
/// hands back every raw request (headers and body).
fn serve_auth_requests(
    responses: Vec<(&'static str, String)>,
) -> (String, std::sync::mpsc::Receiver<String>) {
    use std::io::Read;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = listener.local_addr().expect("addr");
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for (status_line, body) in responses {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let mut seen = Vec::new();
            let mut byte = [0_u8; 1];
            while stream.read(&mut byte).unwrap_or(0) == 1 {
                seen.push(byte[0]);
                if seen.ends_with(b"\r\n\r\n") {
                    break;
                }
            }
            let length = String::from_utf8_lossy(&seen)
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .and_then(|value| value.trim().parse::<usize>().ok())
                })
                .unwrap_or(0);
            let mut request_body = vec![0_u8; length];
            stream.read_exact(&mut request_body).expect("body");
            seen.extend_from_slice(&request_body);
            let response = format!(
                "{status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).expect("respond");
            if sender
                .send(String::from_utf8_lossy(&seen).into_owned())
                .is_err()
            {
                return;
            }
        }
    });
    (format!("http://{address}"), receiver)
}

fn request_json(request: &str) -> serde_json::Value {
    let body = request.split("\r\n\r\n").nth(1).expect("body");
    serde_json::from_str(body).expect("json body")
}

#[test]
fn logout_finishes_an_interrupted_rotation_and_revokes_the_successor() {
    let dir = tempfile::tempdir().expect("tempdir");
    let rotated = serde_json::json!({
        "accessToken": "access-new",
        "accessExpiresAt": 4_102_444_800_u64,
        "refreshToken": "refresh-new",
        "refreshExpiresAt": 4_102_444_800_u64,
    })
    .to_string();
    let (api_base_url, requests) = serve_auth_requests(vec![
        ("HTTP/1.1 200 OK", rotated),
        ("HTTP/1.1 204 No Content", String::new()),
    ]);
    let path = seed_logout_credentials(dir.path(), &api_base_url, Some("refresh-old"));
    // An earlier refresh reached the server, but its response was lost.
    let rotation_id =
        load_or_create_pending_refresh_rotation(&path, "refresh-old").expect("pending rotation");

    let removed = logout_from_base(dir.path(), &api_base_url, false, post_device_logout, |_| {
        Ok(())
    })
    .expect("logout");

    let exchange = requests
        .recv_timeout(Duration::from_secs(5))
        .expect("exchange");
    assert!(
        exchange.starts_with("POST /api/devices/token HTTP/1.1\r\n"),
        "{exchange}"
    );
    let exchange = request_json(&exchange);
    assert_eq!(exchange["refreshToken"], "refresh-old");
    assert_eq!(exchange["rotationId"], rotation_id.as_str());
    let revocation = requests
        .recv_timeout(Duration::from_secs(5))
        .expect("revocation");
    assert!(
        revocation.starts_with("POST /api/devices/logout HTTP/1.1\r\n"),
        "{revocation}"
    );
    assert_eq!(
        request_json(&revocation),
        serde_json::json!({ "refreshToken": "refresh-new" })
    );
    assert!(removed);
    assert!(!path.exists());
    assert!(!pending_refresh_rotation_path(&path).exists());
}

#[test]
fn logout_reports_an_unfinished_rotation_and_still_clears_local_state() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (api_base_url, requests) = serve_auth_requests(vec![(
        "HTTP/1.1 500 Internal Server Error",
        "{}".to_string(),
    )]);
    let path = seed_logout_credentials(dir.path(), &api_base_url, Some("refresh-old"));
    load_or_create_pending_refresh_rotation(&path, "refresh-old").expect("pending rotation");

    let outcome = revoke_server_session(dir.path(), &api_base_url, |_, _| {
        panic!("revoking the possibly rotated-away token would report a false success")
    });
    match outcome {
        ServerRevocation::Failed(reason) => {
            assert!(reason.contains("interrupted token refresh"), "{reason}");
            assert!(reason.contains("HTTP 500"), "{reason}");
        }
        other => panic!("expected a failed revocation, got {other:?}"),
    }
    assert!(requests
        .recv_timeout(Duration::from_secs(5))
        .expect("exchange")
        .starts_with("POST /api/devices/token HTTP/1.1\r\n"));

    let removed = logout_backend(dir.path(), &api_base_url, |_| Ok(())).expect("logout");
    assert!(removed);
    assert!(!path.exists());
    assert!(!pending_refresh_rotation_path(&path).exists());
}

#[test]
fn logout_revocation_refuses_plain_http_to_remote_hosts() {
    let error = post_device_logout("http://api.example.com", "refresh-secret")
        .expect_err("insecure transport");
    assert!(error.to_string().contains("must use HTTPS"), "{error:#}");
}

#[test]
fn atomic_auth_write_preserves_destination_on_serialization_failure() {
    struct FailingSerialize;

    impl Serialize for FailingSerialize {
        fn serialize<S>(&self, _serializer: S) -> std::result::Result<S::Ok, S::Error>
        where
            S: serde::Serializer,
        {
            Err(serde::ser::Error::custom("forced serialization failure"))
        }
    }

    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("auth.json");
    std::fs::write(&path, "complete auth metadata").expect("seed destination");

    write_auth_metadata_atomically(&path, &FailingSerialize)
        .expect_err("serialization should fail");

    assert_eq!(
        std::fs::read_to_string(&path).expect("read destination"),
        "complete auth metadata"
    );
    assert_eq!(
        std::fs::read_dir(dir.path())
            .expect("read auth directory")
            .count(),
        1
    );
}

#[test]
fn atomic_auth_write_replaces_destination_privately() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("auth.json");
    std::fs::write(&path, "stale auth metadata").expect("seed destination");

    write_auth_metadata_atomically(&path, &serde_json::json!({"deviceId": "device-1"}))
        .expect("atomic auth write");

    let content = std::fs::read_to_string(&path).expect("read destination");
    assert!(content.contains("device-1"));
    assert!(!content.contains("stale auth metadata"));
    assert_eq!(
        std::fs::read_dir(dir.path())
            .expect("read auth directory")
            .count(),
        1
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&path)
                .expect("auth metadata")
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }
}

#[test]
fn colliding_legacy_backend_names_have_distinct_auth_namespaces() {
    let dir = tempfile::tempdir().expect("tempdir");
    let dotted = auth_path_for_api_base_url(dir.path(), "https://api.statsai.dev");
    let dashed = auth_path_for_api_base_url(dir.path(), "https://api-statsai.dev");

    assert_eq!(
        legacy_scoped_auth_path(dir.path(), "https://api.statsai.dev"),
        legacy_scoped_auth_path(dir.path(), "https://api-statsai.dev")
    );
    assert_ne!(dotted, dashed);
    assert_ne!(
        keyring_backend_key("https://api.statsai.dev"),
        keyring_backend_key("https://api-statsai.dev")
    );
}

#[test]
fn scoped_auth_file_with_mismatched_backend_is_rejected() {
    let dir = tempfile::tempdir().expect("tempdir");
    let requested_backend = "https://api.statsai.dev";
    let path = auth_path_for_api_base_url(dir.path(), requested_backend);
    let credentials = AuthCredentials {
        backend: Some("cloudflare".to_string()),
        api_base_url: Some("https://attacker.invalid".to_string()),
        cloudflare_refresh_token: Some("must-not-load".to_string()),
        cloudflare_refresh_expires_at_secs: 0,
        cloudflare_access_token: None,
        cloudflare_access_expires_at_secs: 0,
        device_id: Some("device-1".to_string()),
    };
    write_credentials(&path, &credentials).expect("write mismatched credentials");

    assert!(auth_record_from_file(dir.path(), requested_backend)
        .expect("read auth record")
        .is_none());
}

#[test]
fn scoped_auth_file_without_embedded_backend_is_rejected() {
    let dir = tempfile::tempdir().expect("tempdir");
    let requested_backend = "https://api.statsai.dev";
    let path = auth_path_for_api_base_url(dir.path(), requested_backend);
    let credentials = AuthCredentials {
        backend: Some("cloudflare".to_string()),
        api_base_url: None,
        cloudflare_refresh_token: Some("must-not-load".to_string()),
        cloudflare_refresh_expires_at_secs: 0,
        cloudflare_access_token: None,
        cloudflare_access_expires_at_secs: 0,
        device_id: Some("device-1".to_string()),
    };
    write_credentials(&path, &credentials).expect("write credentials");

    assert!(auth_record_from_file(dir.path(), requested_backend)
        .expect("read auth record")
        .is_none());
}

#[test]
fn colliding_legacy_auth_file_is_not_migrated_for_another_backend() {
    let dir = tempfile::tempdir().expect("tempdir");
    let requested_backend = "https://api.statsai.dev";
    let colliding_backend = "https://api-statsai.dev";
    let legacy_path = legacy_scoped_auth_path(dir.path(), colliding_backend);
    let credentials = AuthCredentials {
        backend: Some("cloudflare".to_string()),
        api_base_url: Some(colliding_backend.to_string()),
        cloudflare_refresh_token: Some("must-not-migrate".to_string()),
        cloudflare_refresh_expires_at_secs: 0,
        cloudflare_access_token: None,
        cloudflare_access_expires_at_secs: 0,
        device_id: Some("device-1".to_string()),
    };
    write_credentials(&legacy_path, &credentials).expect("write legacy credentials");

    assert!(auth_record_from_file(dir.path(), requested_backend)
        .expect("read auth record")
        .is_none());
    assert!(!auth_path_for_api_base_url(dir.path(), requested_backend).exists());
}

#[test]
fn legacy_scoped_auth_record_hydrates_before_session_check() {
    let dir = tempfile::tempdir().expect("tempdir");
    let api_base_url = "https://api.statsai.dev";
    let legacy_path = legacy_scoped_auth_path(dir.path(), api_base_url);
    let redacted = AuthCredentials {
        backend: Some("cloudflare".to_string()),
        api_base_url: Some(api_base_url.to_string()),
        cloudflare_refresh_token: None,
        cloudflare_refresh_expires_at_secs: 0,
        cloudflare_access_token: None,
        cloudflare_access_expires_at_secs: 0,
        device_id: Some("device-1".to_string()),
    };
    write_credentials(&legacy_path, &redacted).expect("write legacy credentials");

    let record = auth_record_from_file_with_loader(dir.path(), api_base_url, |path| {
        let mut hydrated = load_credentials_from_file(path)?;
        hydrated.cloudflare_refresh_token = Some("legacy-refresh".to_string());
        Ok(hydrated)
    })
    .expect("migrate legacy auth record");

    let (path, credentials) = record.expect("hydrated auth record");
    assert_eq!(path, auth_path_for_api_base_url(dir.path(), api_base_url));
    assert_eq!(
        credentials.cloudflare_refresh_token.as_deref(),
        Some("legacy-refresh")
    );
    assert!(!legacy_path.exists());
}

#[test]
fn keyring_session_requires_matching_embedded_backend() {
    let session = KeyringSession {
        api_base_url: Some("https://api.statsai.dev".to_string()),
        refresh_token: Some("refresh-token".to_string()),
        access_token: None,
    };

    assert!(keyring_session_matches_backend(
        &session,
        "https://api.statsai.dev/"
    ));
    assert!(!keyring_session_matches_backend(
        &session,
        "https://api-statsai.dev"
    ));
    assert!(!keyring_session_matches_backend(
        &KeyringSession {
            api_base_url: None,
            ..session
        },
        "https://api.statsai.dev"
    ));
}

#[test]
fn legacy_keyring_session_hydrates_validated_upgrade_credentials() {
    let mut credentials = AuthCredentials {
        backend: Some("cloudflare".to_string()),
        api_base_url: Some("https://api.statsai.dev".to_string()),
        cloudflare_refresh_token: None,
        cloudflare_refresh_expires_at_secs: 0,
        cloudflare_access_token: None,
        cloudflare_access_expires_at_secs: 0,
        device_id: Some("device-1".to_string()),
    };
    let legacy_session = KeyringSession {
        api_base_url: None,
        refresh_token: Some("legacy-refresh".to_string()),
        access_token: Some("legacy-access".to_string()),
    };

    let migrated = hydrate_credentials_from_sessions(
        &mut credentials,
        "https://api.statsai.dev",
        None,
        Some(legacy_session),
        None,
    );

    assert!(migrated);
    assert_eq!(
        credentials.cloudflare_refresh_token.as_deref(),
        Some("legacy-refresh")
    );
    assert_eq!(
        credentials.cloudflare_access_token.as_deref(),
        Some("legacy-access")
    );
}

#[test]
fn split_legacy_keyring_tokens_hydrate_validated_upgrade_credentials() {
    let mut credentials = AuthCredentials {
        backend: Some("cloudflare".to_string()),
        api_base_url: Some("https://api.statsai.dev".to_string()),
        cloudflare_refresh_token: None,
        cloudflare_refresh_expires_at_secs: 0,
        cloudflare_access_token: None,
        cloudflare_access_expires_at_secs: 0,
        device_id: Some("device-1".to_string()),
    };
    let split_session = KeyringSession {
        api_base_url: None,
        refresh_token: Some("split-refresh".to_string()),
        access_token: Some("split-access".to_string()),
    };

    let migrated = hydrate_credentials_from_sessions(
        &mut credentials,
        "https://api.statsai.dev",
        None,
        None,
        Some(split_session),
    );

    assert!(migrated);
    assert_eq!(
        credentials.cloudflare_refresh_token.as_deref(),
        Some("split-refresh")
    );
    assert_eq!(
        credentials.cloudflare_access_token.as_deref(),
        Some("split-access")
    );
    assert_eq!(
        legacy_refresh_keyring_account("https://api.statsai.dev"),
        "cf-refresh-https___api_statsai_dev"
    );
    assert_eq!(
        legacy_access_keyring_account("https://api.statsai.dev"),
        "cf-access-https___api_statsai_dev"
    );
    assert_eq!(
        legacy_refresh_keyring_account("https://api.statsai.dev/"),
        "cf-refresh-https___api_statsai_dev_"
    );
}

#[test]
fn legacy_local_cloudflare_session_migrates_to_backend_scoped_path() {
    let dir = tempfile::tempdir().expect("tempdir");
    let legacy_path = legacy_auth_path(dir.path());
    let credentials = AuthCredentials {
        backend: Some("cloudflare".to_string()),
        api_base_url: Some("http://127.0.0.1:8787".to_string()),
        cloudflare_refresh_token: Some("refresh-token".to_string()),
        cloudflare_refresh_expires_at_secs: 0,
        cloudflare_access_token: Some("access-token".to_string()),
        cloudflare_access_expires_at_secs: 123,
        device_id: Some("device-1".to_string()),
    };
    write_credentials(&legacy_path, &credentials).expect("write legacy creds");

    let record = auth_record_for_backend(dir.path(), "http://127.0.0.1:8787").expect("auth record");
    let Some((path, loaded)) = record else {
        panic!("expected migrated auth record");
    };

    assert_eq!(
        path,
        auth_path_for_api_base_url(dir.path(), "http://127.0.0.1:8787")
    );
    assert!(path.exists());
    assert_eq!(loaded.device_id.as_deref(), Some("device-1"));
}

#[test]
fn local_session_does_not_bleed_into_other_backend() {
    let dir = tempfile::tempdir().expect("tempdir");
    let legacy_path = legacy_auth_path(dir.path());
    let credentials = AuthCredentials {
        backend: Some("cloudflare".to_string()),
        api_base_url: Some("http://127.0.0.1:8787".to_string()),
        cloudflare_refresh_token: Some("refresh-token".to_string()),
        cloudflare_refresh_expires_at_secs: 0,
        cloudflare_access_token: Some("access-token".to_string()),
        cloudflare_access_expires_at_secs: 123,
        device_id: Some("device-1".to_string()),
    };
    write_credentials(&legacy_path, &credentials).expect("write legacy creds");

    let record =
        auth_record_for_backend(dir.path(), "https://api.example.com").expect("auth record");
    assert!(record.is_none());
}

#[test]
fn token_refresh_sends_current_collector_metadata() {
    let rotation_id = "a".repeat(64);
    let json = token_refresh_request_payload("refresh-token", &rotation_id);
    assert_eq!(json["refreshToken"].as_str(), Some("refresh-token"));
    assert_eq!(json["rotationId"].as_str(), Some(rotation_id.as_str()));
    assert_eq!(
        json["collectorVersion"].as_str(),
        Some(env!("CARGO_PKG_VERSION"))
    );
    assert_eq!(json["platform"].as_str(), Some(std::env::consts::OS));
}

#[test]
fn refresh_rotation_ids_have_256_bits_of_hex_encoded_entropy() {
    let rotation_id = generate_refresh_rotation_id().expect("rotation id");
    assert_eq!(rotation_id.len(), 64);
    assert!(rotation_id.bytes().all(|byte| byte.is_ascii_hexdigit()));
}

#[test]
fn pending_refresh_rotation_survives_invocations_until_credentials_advance() {
    let dir = tempfile::tempdir().expect("tempdir");
    let auth_path = dir.path().join("auth-test.json");

    let first = {
        let _lock = acquire_auth_refresh_lock(&auth_path).expect("first refresh lock");
        load_or_create_pending_refresh_rotation(&auth_path, "refresh-token-a")
            .expect("first rotation")
    };
    let retry = {
        let _lock = acquire_auth_refresh_lock(&auth_path).expect("retry refresh lock");
        load_or_create_pending_refresh_rotation(&auth_path, "refresh-token-a")
            .expect("retried rotation")
    };
    let next_credentials = {
        let _lock = acquire_auth_refresh_lock(&auth_path).expect("next refresh lock");
        load_or_create_pending_refresh_rotation(&auth_path, "refresh-token-b")
            .expect("next rotation")
    };

    assert_eq!(retry, first);
    assert_ne!(next_credentials, first);
    clear_pending_refresh_rotation(&auth_path).expect("clear pending rotation");
    assert!(!pending_refresh_rotation_path(&auth_path).exists());
}

#[test]
fn concurrent_refresh_processes_share_one_pending_rotation() {
    use std::sync::{Arc, Barrier};

    let dir = tempfile::tempdir().expect("tempdir");
    let auth_path = Arc::new(dir.path().join("auth-test.json"));
    let barrier = Arc::new(Barrier::new(8));
    let threads = (0..8)
        .map(|_| {
            let auth_path = Arc::clone(&auth_path);
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                barrier.wait();
                let _lock = acquire_auth_refresh_lock(&auth_path).expect("refresh lock");
                load_or_create_pending_refresh_rotation(&auth_path, "refresh-token")
                    .expect("pending rotation")
            })
        })
        .collect::<Vec<_>>();
    let rotation_ids = threads
        .into_iter()
        .map(|thread| thread.join().expect("refresh thread"))
        .collect::<Vec<_>>();

    assert!(rotation_ids
        .iter()
        .all(|rotation_id| rotation_id == &rotation_ids[0]));
}

#[test]
fn token_refresh_retries_one_transport_failure() {
    let mut attempts = 0;
    let result = retry_once_if(
        || {
            attempts += 1;
            if attempts == 1 {
                Err("transport")
            } else {
                Ok("response")
            }
        },
        |error| *error == "transport",
    );

    assert_eq!(result, Ok("response"));
    assert_eq!(attempts, 2);
}

#[test]
fn token_refresh_does_not_retry_http_status_failures() {
    let mut attempts = 0;
    let result: Result<(), &str> = retry_once_if(
        || {
            attempts += 1;
            Err("http-status")
        },
        |error| *error == "transport",
    );

    assert_eq!(result, Err("http-status"));
    assert_eq!(attempts, 1);
}

#[test]
fn preferred_auth_device_id_reuses_stored_backend_device_id_when_sidecar_is_missing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let api_base_url = "https://api.example.com";
    let auth_path = auth_path_for_api_base_url(dir.path(), api_base_url);
    let credentials = AuthCredentials {
        backend: Some("cloudflare".to_string()),
        api_base_url: Some(api_base_url.to_string()),
        cloudflare_refresh_token: Some("refresh-token".to_string()),
        cloudflare_refresh_expires_at_secs: 0,
        cloudflare_access_token: Some("access-token".to_string()),
        cloudflare_access_expires_at_secs: 123,
        device_id: Some("device-1".to_string()),
    };
    write_credentials(&auth_path, &credentials).expect("write auth credentials");

    let preferred = preferred_auth_device_id(dir.path(), api_base_url);

    assert_eq!(preferred, "device-1");
    let sidecar = std::fs::read_to_string(auth_device_id_path_for_api_base_url(
        dir.path(),
        api_base_url,
    ))
    .expect("sidecar device id");
    assert_eq!(sidecar.trim(), "device-1");
}

#[test]
fn preferred_auth_device_id_falls_back_when_auth_record_is_corrupt() {
    let dir = tempfile::tempdir().expect("tempdir");
    let api_base_url = "https://api.example.com";
    let auth_path = auth_path_for_api_base_url(dir.path(), api_base_url);
    std::fs::write(&auth_path, "{not-json").expect("write corrupt auth file");

    let preferred = preferred_auth_device_id_with_fallback(dir.path(), api_base_url, || {
        "fallback-device".to_string()
    });

    assert_eq!(preferred, "fallback-device");
}

#[test]
fn with_device_id_retry_retries_after_invalid_device_id() {
    let mut seen_device_ids = Vec::new();
    let result = with_device_id_retry("remembered-device", "retry exhausted", |device_id| {
        seen_device_ids.push(device_id.to_string());
        if seen_device_ids.len() == 1 {
            Err(DeviceSessionRequestError::InvalidDeviceId)
        } else {
            Ok("ok")
        }
    })
    .expect("retry succeeds");

    assert_eq!(result, "ok");
    assert_eq!(seen_device_ids.len(), 2);
    assert_eq!(seen_device_ids[0], "remembered-device");
    assert_ne!(seen_device_ids[1], "remembered-device");
}

#[test]
fn with_device_id_retry_propagates_fatal_errors() {
    let error = with_device_id_retry("remembered-device", "retry exhausted", |_device_id| {
        Err::<(), _>(DeviceSessionRequestError::Fatal(anyhow::anyhow!(
            "fatal problem"
        )))
    })
    .expect_err("fatal error should propagate");

    assert!(error.to_string().contains("fatal problem"));
}

#[test]
fn oauth_callback_keeps_state_checks_and_header_limits() {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::Duration;

    let server = statsai_daemon::http::Server::http("127.0.0.1:0").expect("bind");
    let address = server.server_addr().to_string();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let code =
            super::session::listen_for_callback(&server, "state-expected").expect("callback");
        sender.send(code).expect("send code");
    });

    let mut oversized = TcpStream::connect(&address).expect("connect");
    oversized
        .set_read_timeout(Some(Duration::from_secs(2)))
        .expect("timeout");
    oversized
        .write_all(b"GET /callback?code=early&state=state-expected HTTP/1.1\r\n")
        .expect("write");
    oversized
        .write_all(&vec![b'h'; statsai_daemon::http::MAX_HEADER_LINE_BYTES + 8])
        .expect("write");
    oversized.write_all(b"\r\n\r\n").expect("write");
    let rejected = read_socket(&mut oversized);
    assert!(rejected.contains("431"), "{rejected}");

    let started = std::time::Instant::now();
    let mut huge = TcpStream::connect(&address).expect("connect");
    huge.set_read_timeout(Some(Duration::from_secs(2)))
        .expect("timeout");
    huge.write_all(
        b"GET /callback?code=early&state=wrong HTTP/1.1\r\nHost: localhost\r\nContent-Length: 4000000000\r\n\r\n",
    )
    .expect("write");
    let huge_response = read_socket(&mut huge);
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{huge_response}"
    );
    assert!(huge_response.contains("400"), "{huge_response}");
    assert_eq!(huge.read(&mut [0; 8]).unwrap_or(1), 0);
    assert!(receiver.try_recv().is_err());

    let mut invalid = TcpStream::connect(&address).expect("connect");
    invalid
        .set_read_timeout(Some(Duration::from_secs(2)))
        .expect("timeout");
    invalid
        .write_all(b"GET /callback?code=nope&state=wrong HTTP/1.1\r\nHost: localhost\r\n\r\n")
        .expect("write");
    let rejected = read_socket(&mut invalid);
    assert!(rejected.contains("400"), "{rejected}");
    assert!(receiver.try_recv().is_err());

    for query in [
        "code=%FF&state=state-expected",
        "code=abc&state=%FF",
        "code=abc&state=%C3",
    ] {
        let mut malformed = TcpStream::connect(&address).expect("connect");
        malformed
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("timeout");
        malformed
            .write_all(
                format!("GET /callback?{query} HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes(),
            )
            .expect("write");
        let rejected = read_socket(&mut malformed);
        assert!(rejected.contains("400"), "{query}: {rejected}");
        assert!(receiver.try_recv().is_err(), "{query}");
    }

    let mut valid = TcpStream::connect(&address).expect("connect");
    valid
        .set_read_timeout(Some(Duration::from_secs(2)))
        .expect("timeout");
    valid
        .write_all(
            b"GET /callback?code=abc%20123&state=state-expected HTTP/1.1\r\nHost: localhost\r\n\r\n",
        )
        .expect("write");
    let accepted = read_socket(&mut valid);
    assert!(accepted.contains("200"), "{accepted}");
    assert!(accepted.contains("Device linked"), "{accepted}");
    assert_eq!(
        receiver.recv_timeout(Duration::from_secs(2)).expect("code"),
        "abc 123"
    );
}

fn read_socket(stream: &mut std::net::TcpStream) -> String {
    use std::io::Read;
    use std::time::{Duration, Instant};

    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 1024];
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => buffer.extend_from_slice(&chunk[..count]),
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock
                    || error.kind() == std::io::ErrorKind::TimedOut =>
            {
                if !buffer.is_empty() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(_) => break,
        }
    }
    String::from_utf8_lossy(&buffer).into_owned()
}

#[test]
fn oversized_token_refresh_does_not_replace_credentials() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = listener.local_addr().expect("addr");
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        read_http_headers(&mut stream);
        let body = vec![b'x'; statsai_core::JSON_RESPONSE_LIMIT_AUTH + 1];
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream.write_all(header.as_bytes()).expect("header");
        stream.write_all(&body).ok();
    });
    let api = format!("http://{address}");
    let directory = tempfile::tempdir().expect("tempdir");
    let path = directory.path().join("auth.json");
    let mut credentials = AuthCredentials {
        backend: Some("cloudflare".to_string()),
        api_base_url: Some(api.clone()),
        cloudflare_refresh_token: Some("refresh-old".to_string()),
        cloudflare_refresh_expires_at_secs: 10,
        cloudflare_access_token: Some("access-old".to_string()),
        cloudflare_access_expires_at_secs: 10,
        device_id: Some("device-old".to_string()),
    };
    write_credentials(&path, &credentials).expect("seed");
    let before = std::fs::read(&path).expect("read seed");
    let error = refresh_cloudflare_access_token(&path, &mut credentials, &api)
        .expect_err("oversized refresh");
    let message = format!("{error:#}");
    assert!(message.contains("byte limit"), "{message}");
    assert_eq!(std::fs::read(&path).expect("read after"), before);
    assert_eq!(
        credentials.cloudflare_refresh_token.as_deref(),
        Some("refresh-old")
    );
    assert_eq!(
        credentials.cloudflare_access_token.as_deref(),
        Some("access-old")
    );
}

#[test]
fn malformed_token_refresh_does_not_replace_credentials() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = listener.local_addr().expect("addr");
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        read_http_headers(&mut stream);
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 1\r\nConnection: close\r\n\r\n{")
            .expect("write");
    });
    let api = format!("http://{address}");
    let directory = tempfile::tempdir().expect("tempdir");
    let path = directory.path().join("auth.json");
    let mut credentials = AuthCredentials {
        backend: Some("cloudflare".to_string()),
        api_base_url: Some(api.clone()),
        cloudflare_refresh_token: Some("refresh-old".to_string()),
        cloudflare_refresh_expires_at_secs: 10,
        cloudflare_access_token: Some("access-old".to_string()),
        cloudflare_access_expires_at_secs: 10,
        device_id: Some("device-old".to_string()),
    };
    write_credentials(&path, &credentials).expect("seed");
    let before = std::fs::read(&path).expect("read seed");
    let error = refresh_cloudflare_access_token(&path, &mut credentials, &api)
        .expect_err("malformed refresh");
    assert!(
        format!("{error:#}").contains("parse JSON") || format!("{error:#}").contains("expected"),
        "{error:#}"
    );
    assert_eq!(std::fs::read(&path).expect("read after"), before);
    assert_eq!(
        credentials.cloudflare_access_token.as_deref(),
        Some("access-old")
    );
}

fn read_http_headers(stream: &mut std::net::TcpStream) {
    use std::io::Read;
    let mut seen = Vec::new();
    let mut byte = [0_u8; 1];
    while stream.read(&mut byte).unwrap_or(0) == 1 {
        seen.push(byte[0]);
        if seen.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    let text = String::from_utf8_lossy(&seen);
    let mut length = 0_usize;
    for line in text.lines() {
        if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut left = length;
    let mut trash = [0_u8; 1024];
    while left > 0 {
        let chunk = left.min(trash.len());
        let count = stream.read(&mut trash[..chunk]).unwrap_or(0);
        if count == 0 {
            break;
        }
        left -= count;
    }
}

#[cfg(target_os = "linux")]
#[test]
fn linux_secret_service_negotiates_an_encrypted_session() {
    if std::env::var_os("STATSAI_KEYRING_CHILD").is_some() {
        run_encrypted_session_probe();
        return;
    }

    let isolated = IsolatedSecretService::start();
    isolated.assert_default_alias_survives_a_new_connection();
    let child = isolated
        .command(std::env::current_exe().expect("test binary"))
        .env("STATSAI_KEYRING_CHILD", "1")
        .args([
            "--exact",
            "auth::tests::linux_secret_service_negotiates_an_encrypted_session",
            "--nocapture",
        ])
        .output()
        .expect("spawn keyring child");
    assert!(
        child.status.success(),
        "encrypted session child failed: {}\n{}\n{}",
        String::from_utf8_lossy(&child.stdout),
        String::from_utf8_lossy(&child.stderr),
        isolated.daemon_stderr()
    );
    let log = isolated.finish();
    let algorithms = open_session_algorithms(&log);
    assert!(
        algorithms
            .iter()
            .any(|algorithm| algorithm == "dh-ietf1024-sha256-aes128-cbc-pkcs7"),
        "{log}"
    );
    assert!(
        algorithms.iter().all(|algorithm| algorithm != "plain"),
        "{log}"
    );
}

#[cfg(target_os = "linux")]
fn run_encrypted_session_probe() {
    let entry = session_entry("http://127.0.0.1:9").expect("session entry");
    entry
        .set_password("encrypted-session-secret")
        .expect("store session");
    assert_eq!(
        entry.get_password().expect("read session"),
        "encrypted-session-secret"
    );
}

#[cfg(target_os = "linux")]
struct IsolatedSecretService {
    dbus_pid: u32,
    keyring_pid: u32,
    monitor: std::process::Child,
    log_path: std::path::PathBuf,
    stderr_path: std::path::PathBuf,
    address: String,
    runtime: std::path::PathBuf,
    data: std::path::PathBuf,
    home: std::path::PathBuf,
    _directory: tempfile::TempDir,
}

#[cfg(target_os = "linux")]
impl IsolatedSecretService {
    fn start() -> Self {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().expect("isolated dbus dir");
        let runtime = directory.path().join("runtime");
        let data = directory.path().join("data");
        let home = directory.path().join("home");
        let keyrings = data.join("keyrings");
        std::fs::create_dir_all(&runtime).expect("runtime");
        std::fs::create_dir_all(&home).expect("home");
        std::fs::create_dir_all(&keyrings).expect("keyrings");
        std::fs::set_permissions(&runtime, std::fs::Permissions::from_mode(0o700))
            .expect("runtime permissions");
        std::fs::set_permissions(&keyrings, std::fs::Permissions::from_mode(0o700))
            .expect("keyrings permissions");
        std::fs::write(keyrings.join("default"), "session\n").expect("persist default alias");

        let socket = directory.path().join("bus");
        let output = std::process::Command::new("dbus-daemon")
            .args([
                "--session",
                "--fork",
                "--nopidfile",
                "--print-address=1",
                "--print-pid=1",
                &format!("--address=unix:path={}", socket.display()),
            ])
            .output()
            .expect("start dbus-daemon");
        assert!(
            output.status.success(),
            "dbus-daemon failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let text = String::from_utf8(output.stdout).expect("dbus output");
        let mut lines = text.lines();
        let address = lines.next().expect("dbus address").to_string();
        let dbus_pid = lines
            .next()
            .and_then(|line| line.trim().parse().ok())
            .expect("dbus pid");

        let stderr_path = directory.path().join("gnome-keyring.err");
        let stderr_file = std::fs::File::create(&stderr_path).expect("gnome-keyring stderr");
        let started = IsolatedSecretService::command_with(
            "gnome-keyring-daemon",
            &address,
            &runtime,
            &data,
            &home,
        )
        .args(["--start", "--components=secrets", "--daemonize"])
        .stderr(std::process::Stdio::from(stderr_file))
        .output()
        .expect("start gnome-keyring");
        assert!(
            started.status.success(),
            "gnome-keyring start failed: {}\n{}",
            String::from_utf8_lossy(&started.stdout),
            std::fs::read_to_string(&stderr_path).unwrap_or_default()
        );

        let keyring_pid = wait_for_secret_service_pid(&address);
        let mut unlock = IsolatedSecretService::command_with(
            "gnome-keyring-daemon",
            &address,
            &runtime,
            &data,
            &home,
        )
        .arg("--unlock")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn gnome-keyring unlock");
        unlock
            .stdin
            .take()
            .expect("unlock stdin")
            .write_all(b"statsai-test")
            .expect("password");
        let unlock = unlock.wait_with_output().expect("unlock");
        assert!(
            unlock.status.success(),
            "gnome-keyring unlock failed: {}\n{}",
            String::from_utf8_lossy(&unlock.stderr),
            std::fs::read_to_string(&stderr_path).unwrap_or_default()
        );

        let isolated = Self {
            dbus_pid,
            keyring_pid,
            monitor: IsolatedSecretService::command_with(
                "dbus-monitor",
                &address,
                &runtime,
                &data,
                &home,
            )
            .arg("--session")
            .stdout(
                std::fs::File::create(directory.path().join("monitor.log")).expect("monitor log"),
            )
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("dbus-monitor"),
            log_path: directory.path().join("monitor.log"),
            stderr_path,
            address,
            runtime,
            data,
            home,
            _directory: directory,
        };
        isolated.provision_unlocked_default_collection();
        std::thread::sleep(std::time::Duration::from_millis(200));
        isolated
    }

    fn command_with(
        name: impl AsRef<std::ffi::OsStr>,
        address: &str,
        runtime: &std::path::Path,
        data: &std::path::Path,
        home: &std::path::Path,
    ) -> std::process::Command {
        let mut command = std::process::Command::new(name);
        command
            .env("DBUS_SESSION_BUS_ADDRESS", address)
            .env("XDG_RUNTIME_DIR", runtime)
            .env("XDG_DATA_HOME", data)
            .env("HOME", home)
            .env_remove("GNOME_KEYRING_CONTROL")
            .env_remove("GNOME_KEYRING_PID");
        command
    }

    fn command(&self, name: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
        IsolatedSecretService::command_with(
            name,
            &self.address,
            &self.runtime,
            &self.data,
            &self.home,
        )
    }

    fn dbus_send(&self, args: &[&str]) -> std::process::Output {
        self.command("dbus-send")
            .args(args)
            .output()
            .expect("dbus-send")
    }

    fn provision_unlocked_default_collection(&self) {
        let listed = self.dbus_send(&[
            "--session",
            "--print-reply",
            "--dest=org.freedesktop.secrets",
            "/org/freedesktop/secrets",
            "org.freedesktop.DBus.Properties.Get",
            "string:org.freedesktop.Secret.Service",
            "string:Collections",
        ]);
        let text = String::from_utf8_lossy(&listed.stdout);
        let mut paths = text
            .lines()
            .filter_map(|line| {
                let start = line.find('"')?;
                let rest = &line[start + 1..];
                let end = rest.find('"')?;
                let path = &rest[..end];
                path.starts_with("/org/freedesktop/secrets/collection/")
                    .then(|| path.to_string())
            })
            .collect::<Vec<_>>();
        paths.sort_by_key(|path| !path.ends_with("/session"));
        let Some(path) = paths.first() else {
            panic!(
                "secret service has no collection:\n{text}\n{}",
                self.daemon_stderr()
            );
        };
        let aliased = self.dbus_send(&[
            "--session",
            "--print-reply",
            "--dest=org.freedesktop.secrets",
            "/org/freedesktop/secrets",
            "org.freedesktop.Secret.Service.SetAlias",
            "string:default",
            &format!("objpath:{path}"),
        ]);
        assert!(
            aliased.status.success(),
            "alias default collection failed: {}\n{}\n{}",
            String::from_utf8_lossy(&aliased.stdout),
            String::from_utf8_lossy(&aliased.stderr),
            self.daemon_stderr()
        );
        let collection = path
            .rsplit('/')
            .next()
            .filter(|name| !name.is_empty())
            .expect("collection name");
        std::fs::write(
            self.data.join("keyrings").join("default"),
            format!("{collection}\n"),
        )
        .expect("rewrite default alias file");
        self.assert_default_alias_survives_a_new_connection();
    }

    fn assert_default_alias_survives_a_new_connection(&self) {
        let output = self.dbus_send(&[
            "--session",
            "--print-reply",
            "--dest=org.freedesktop.secrets",
            "/org/freedesktop/secrets",
            "org.freedesktop.Secret.Service.ReadAlias",
            "string:default",
        ]);
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success()
                && text.contains("/org/freedesktop/secrets/collection/")
                && !text.contains("object path \"/\""),
            "ReadAlias(default) must resolve from a fresh connection: {}\n{}\n{}",
            text,
            String::from_utf8_lossy(&output.stderr),
            self.daemon_stderr()
        );
    }

    fn daemon_stderr(&self) -> String {
        std::fs::read_to_string(&self.stderr_path).unwrap_or_default()
    }

    /// Stops dbus-monitor once it has logged the child's calls.
    ///
    /// dbus-monitor writes each message when it reads it, so on a busy machine
    /// it can still be behind when the child exits. The child got a reply to
    /// each of its calls before it exited, so the bus had already copied those
    /// calls to the monitor before the marker sent now. Once the marker is in
    /// the log, so is every call the child waited on a reply for.
    fn finish(mut self) -> String {
        use std::time::{Duration, Instant};

        let marker = format!("statsai-monitor-drained-{}", std::process::id());
        let sent = self.dbus_send(&[
            "--session",
            "--type=signal",
            "/org/statsai/Test",
            "org.statsai.Test.Drained",
            &format!("string:{marker}"),
        ]);
        assert!(
            sent.status.success(),
            "send monitor drain marker failed: {}",
            String::from_utf8_lossy(&sent.stderr)
        );
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline
            && !std::fs::read_to_string(&self.log_path)
                .unwrap_or_default()
                .contains(&marker)
        {
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = self.monitor.kill();
        let _ = self.monitor.wait();
        let log = std::fs::read_to_string(&self.log_path).unwrap_or_default();
        assert!(
            log.contains(&marker),
            "dbus-monitor did not log the drain marker within 10s:\n{log}"
        );
        log
    }
}

#[cfg(target_os = "linux")]
impl Drop for IsolatedSecretService {
    fn drop(&mut self) {
        let _ = self.monitor.kill();
        let _ = std::process::Command::new("kill")
            .args(["-TERM", &self.keyring_pid.to_string()])
            .status();
        let _ = std::process::Command::new("kill")
            .args(["-TERM", &self.dbus_pid.to_string()])
            .status();
    }
}

#[cfg(target_os = "linux")]
fn wait_for_secret_service_pid(address: &str) -> u32 {
    let started = std::time::Instant::now();
    let mut last = String::new();
    while started.elapsed() < std::time::Duration::from_secs(5) {
        match secret_service_pid(address) {
            Ok(pid) => return pid,
            Err(error) => last = error,
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("secret service did not register: {last}");
}

#[cfg(target_os = "linux")]
fn secret_service_pid(address: &str) -> Result<u32, String> {
    let output = std::process::Command::new("dbus-send")
        .env("DBUS_SESSION_BUS_ADDRESS", address)
        .args([
            "--session",
            "--dest=org.freedesktop.DBus",
            "--print-reply",
            "--type=method_call",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus.GetConnectionUnixProcessID",
            "string:org.freedesktop.secrets",
        ])
        .output()
        .map_err(|error| error.to_string())?;
    let text = String::from_utf8_lossy(&output.stdout);
    text.split_whitespace()
        .find_map(|token| token.parse::<u32>().ok())
        .ok_or_else(|| format!("{}\n{}", text, String::from_utf8_lossy(&output.stderr)))
}

#[cfg(target_os = "linux")]
fn open_session_algorithms(log: &str) -> Vec<String> {
    let mut algorithms = Vec::new();
    let mut lines = log.lines();
    while let Some(line) = lines.next() {
        if !line.contains("member=OpenSession") {
            continue;
        }
        let Some(next) = lines.next() else {
            break;
        };
        if let Some(start) = next.find('"') {
            if let Some(end) = next[start + 1..].find('"') {
                algorithms.push(next[start + 1..start + 1 + end].to_string());
            }
        }
    }
    algorithms
}

#[test]
fn device_session_errors_escape_terminal_controls_in_the_body() {
    let DeviceSessionRequestError::Fatal(error) = device_session_request_error(
        "device exchange failed",
        500,
        "denied\u{1b}]52;c;eA==\u{7}".to_string(),
    ) else {
        panic!("a 500 is fatal");
    };
    assert_eq!(
        error.to_string(),
        "device exchange failed (HTTP 500): denied\\u{1b}]52;c;eA==\\u{7}"
    );

    assert!(matches!(
        device_session_request_error("x", 409, r#"{"error":"invalid_device_id"}"#.to_string()),
        DeviceSessionRequestError::InvalidDeviceId
    ));
}

#[test]
fn pkce_challenge_is_the_s256_of_the_verifier() {
    // RFC 7636, appendix B.
    let pair = PkcePair::from_verifier("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk".to_string());
    assert_eq!(
        pair.challenge,
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );

    let first = PkcePair::generate().expect("pkce");
    let second = PkcePair::generate().expect("pkce");
    assert_ne!(first.verifier, second.verifier);
    for pair in [&first, &second] {
        // 32 random bytes: the shortest verifier RFC 7636 allows, 43 characters.
        assert_eq!(pair.verifier.len(), 43);
        assert!(pair
            .verifier
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'));
        assert_eq!(
            pair.challenge,
            PkcePair::from_verifier(pair.verifier.clone()).challenge
        );
        assert_eq!(pair.challenge.len(), 43);
    }
}

#[test]
fn device_exchange_sends_the_pkce_verifier() {
    let body = device_exchange_request("code-1", "state-1", "verifier-1", "device-1", "Laptop");
    assert_eq!(body["code"], "code-1");
    assert_eq!(body["state"], "state-1");
    assert_eq!(body["codeVerifier"], "verifier-1");
    assert_eq!(body["deviceId"], "device-1");
    assert_eq!(body["deviceName"], "Laptop");
}

#[test]
fn linked_account_is_read_from_the_exchange_response() {
    assert_eq!(
        LinkedAccount::from_exchange_response(&serde_json::json!({
            "accessToken": "a",
            "account": { "email": "person@example.com", "name": " Person " }
        })),
        LinkedAccount {
            email: Some("person@example.com".to_string()),
            name: Some("Person".to_string()),
        }
    );
    // A server from before the field, and empty or non-string values.
    assert_eq!(
        LinkedAccount::from_exchange_response(&serde_json::json!({ "accessToken": "a" })),
        LinkedAccount::default()
    );
    assert_eq!(
        LinkedAccount::from_exchange_response(&serde_json::json!({
            "account": { "email": "", "name": 7 }
        })),
        LinkedAccount::default()
    );
}

fn confirm(account: &LinkedAccount, interactive: bool, answer: &str) -> (bool, String) {
    let mut output = Vec::new();
    let confirmed = confirm_linked_account(
        account,
        interactive,
        &mut std::io::Cursor::new(answer.as_bytes().to_vec()),
        &mut output,
    )
    .expect("confirm");
    (confirmed, String::from_utf8(output).expect("utf8"))
}

#[test]
fn login_asks_before_keeping_the_linked_account() {
    let account = LinkedAccount {
        email: Some("person@example.com".to_string()),
        name: Some("Person".to_string()),
    };
    for answer in ["y\n", "Y\n", "yes\n", " YES \n"] {
        let (confirmed, output) = confirm(&account, true, answer);
        assert!(confirmed, "{answer:?}");
        assert_eq!(
            output,
            "Link this computer to the StatsAI account Person <person@example.com>? [y/N] "
        );
    }
    for answer in ["\n", "n\n", "no\n", "sure\n", ""] {
        assert!(!confirm(&account, true, answer).0, "{answer:?}");
    }

    // Without a terminal to ask at, it shows the account and keeps it.
    let (confirmed, output) = confirm(&account, false, "");
    assert!(confirmed);
    assert_eq!(
        output,
        "Linked to the StatsAI account Person <person@example.com>.\n"
    );

    let email_only = LinkedAccount {
        email: Some("person@example.com".to_string()),
        name: None,
    };
    assert_eq!(
        confirm(&email_only, false, "").1,
        "Linked to the StatsAI account person@example.com.\n"
    );

    // A server that does not report the account: nothing to show or ask.
    assert_eq!(
        confirm(&LinkedAccount::default(), true, ""),
        (true, String::new())
    );
}

#[test]
fn linked_account_label_escapes_terminal_controls() {
    let account = LinkedAccount {
        email: Some("person@example.com".to_string()),
        name: Some("Person\u{1b}]52;c;eA==\u{7}".to_string()),
    };
    let (_, output) = confirm(&account, false, "");
    assert!(!output.contains('\u{1b}'));
    assert!(!output.contains('\u{7}'));
}

#[test]
fn linked_account_question_stays_on_one_line() {
    // Whoever approved the link chose this name. On its own line it would read
    // as the question, naming another account.
    let account = LinkedAccount {
        email: Some("person@example.com".to_string()),
        name: Some(
            "Mallory\r\nLink this computer to the StatsAI account you@example.com?\u{2028}\u{2029}\n"
                .to_string(),
        ),
    };
    let (confirmed, output) = confirm(&account, true, "y\n");
    assert!(confirmed);
    assert!(output.starts_with("Link this computer to the StatsAI account Mallory\\u{d}\\u{a}"));
    assert!(output.ends_with(" <person@example.com>? [y/N] "));
    for ch in ['\n', '\r', '\u{2028}', '\u{2029}'] {
        assert!(!output.contains(ch), "{ch:?} in {output:?}");
    }
}

#[test]
fn connect_device_link_carries_the_pkce_challenge_and_never_the_verifier() {
    let pair = PkcePair::from_verifier("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk".to_string());
    let url = connect_device_url(
        "https://statsai.dev/",
        "http://127.0.0.1:3001/callback",
        "state-1",
        &pair.challenge,
    );
    assert_eq!(
        url,
        "https://statsai.dev/connect-device?redirect_uri=http%3A%2F%2F127%2E0%2E0%2E1%3A3001%2Fcallback\
         &state=state-1&code_challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM\
         &code_challenge_method=S256"
    );
    assert!(!url.contains(&pair.verifier));
}

fn browser_login_credentials(device_id: &str) -> AuthCredentials {
    AuthCredentials {
        backend: Some("cloudflare".to_string()),
        api_base_url: Some("https://api.example.com".to_string()),
        cloudflare_refresh_token: Some("refresh-new".to_string()),
        cloudflare_refresh_expires_at_secs: 0,
        cloudflare_access_token: Some("access-new".to_string()),
        cloudflare_access_expires_at_secs: 0,
        device_id: Some(device_id.to_string()),
    }
}

/// Runs the end of a browser login with `answer` typed at the terminal (or
/// `output` failing), and returns the tokens revoked, the device ids kept and
/// the result.
fn finish_with(
    answer: &str,
    output: &mut impl Write,
    revoke_result: fn() -> Result<()>,
) -> (Vec<String>, Vec<String>, Result<()>) {
    let account = LinkedAccount {
        email: Some("person@example.com".to_string()),
        name: None,
    };
    let revoked = std::cell::RefCell::new(Vec::new());
    let kept = std::cell::RefCell::new(Vec::new());
    let result = finish_browser_login(
        browser_login_credentials("device-new"),
        &account,
        true,
        &mut std::io::Cursor::new(answer.as_bytes().to_vec()),
        output,
        |token| {
            revoked.borrow_mut().push(token.to_string());
            revoke_result()
        },
        |credentials| {
            kept.borrow_mut()
                .push(credentials.device_id.unwrap_or_default());
            Ok(())
        },
    );
    (revoked.into_inner(), kept.into_inner(), result)
}

struct FailingWriter;

impl Write for FailingWriter {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("terminal gone"))
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Err(std::io::Error::other("terminal gone"))
    }
}

#[test]
fn a_declined_browser_login_ends_the_new_session_and_keeps_nothing() {
    let (revoked, kept, result) = finish_with("n\n", &mut Vec::new(), || Ok(()));
    assert_eq!(revoked, ["refresh-new"]);
    assert!(kept.is_empty());
    assert!(format!("{:#}", result.unwrap_err()).contains("Login cancelled. Nothing was saved"));

    // A revocation that fails still cancels: the person is told to revoke it.
    let (revoked, kept, result) = finish_with("n\n", &mut Vec::new(), || bail!("HTTP 503"));
    assert_eq!(revoked, ["refresh-new"]);
    assert!(kept.is_empty());
    assert!(format!("{:#}", result.unwrap_err()).contains("Login cancelled"));
}

#[test]
fn an_accepted_browser_login_is_kept_and_its_session_left_alone() {
    let (revoked, kept, result) = finish_with("y\n", &mut Vec::new(), || Ok(()));
    result.expect("kept");
    assert!(revoked.is_empty());
    assert_eq!(kept, ["device-new"]);
}

#[test]
fn a_browser_login_that_cannot_ask_ends_the_new_session() {
    let (revoked, kept, result) = finish_with("y\n", &mut FailingWriter, || Ok(()));
    assert_eq!(revoked, ["refresh-new"]);
    assert!(kept.is_empty());
    let message = format!("{:#}", result.unwrap_err());
    assert!(
        message.contains("could not ask whether to keep the linked account"),
        "{message}"
    );
    assert!(message.contains("terminal gone"), "{message}");
}

#[test]
fn a_browser_login_with_no_terminal_is_kept_when_the_account_line_cannot_be_written() {
    let account = LinkedAccount {
        email: Some("person@example.com".to_string()),
        name: None,
    };
    let revoked = std::cell::RefCell::new(Vec::new());
    let kept = std::cell::RefCell::new(Vec::new());
    let result = finish_browser_login(
        browser_login_credentials("device-new"),
        &account,
        false,
        &mut std::io::Cursor::new(Vec::new()),
        &mut FailingWriter,
        |token| {
            revoked.borrow_mut().push(token.to_string());
            Ok(())
        },
        |credentials| {
            kept.borrow_mut()
                .push(credentials.device_id.unwrap_or_default());
            Ok(())
        },
    );
    result.expect("kept");
    assert!(revoked.into_inner().is_empty());
    assert_eq!(kept.into_inner(), ["device-new"]);
}

#[test]
fn only_a_kept_login_changes_the_remembered_device_id() {
    let dir = tempfile::tempdir().expect("tempdir");
    let api_base_url = "https://api.example.com";
    remember_auth_device_id_in_base(dir.path(), api_base_url, "device-old");
    let account = LinkedAccount {
        email: Some("person@example.com".to_string()),
        name: None,
    };
    let finish = |answer: &str| {
        let saved = Cell::new(false);
        let result = finish_browser_login(
            browser_login_credentials("device-new"),
            &account,
            true,
            &mut std::io::Cursor::new(answer.as_bytes().to_vec()),
            &mut Vec::new(),
            |_| Ok(()),
            |credentials| {
                keep_login(dir.path(), api_base_url, credentials, |_| {
                    saved.set(true);
                    Ok(())
                })
            },
        );
        (result.is_ok(), saved.get())
    };

    assert_eq!(finish("n\n"), (false, false));
    assert_eq!(
        remembered_auth_device_id_from_base(dir.path(), api_base_url).as_deref(),
        Some("device-old")
    );

    assert_eq!(finish("y\n"), (true, true));
    assert_eq!(
        remembered_auth_device_id_from_base(dir.path(), api_base_url).as_deref(),
        Some("device-new")
    );
}
