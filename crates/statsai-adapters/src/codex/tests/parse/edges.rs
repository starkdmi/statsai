use super::*;
use std::fs::File;
use std::io::Write;

fn scan_bytes(bytes: &[u8]) -> crate::AdapterScan {
    let dir = tempfile::tempdir().expect("tempdir");
    let sessions = dir.path().join("sessions");
    std::fs::create_dir_all(&sessions).expect("sessions");
    std::fs::write(sessions.join("session.jsonl"), bytes).expect("fixture");
    let source = SourceLocation::local_adapter(
        CODEX_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );
    scan_codex_source(&CodexAdapter, &source, &options()).expect("scan")
}

fn scan_text(text: &str) -> crate::AdapterScan {
    scan_bytes(text.as_bytes())
}

fn usage_line(timestamp: &str, input: u64, output: u64) -> String {
    format!(
        r#"{{"timestamp":"{timestamp}","usage":{{"input_tokens":{input},"output_tokens":{output}}}}}"#
    )
}

#[test]
fn codex_blank_lines_are_not_rows() {
    let scan = scan_text(&format!(
        "\n  \n{}\r\n\n",
        usage_line("2026-05-01T00:00:00Z", 1, 2)
    ));

    assert_eq!(scan.events.len(), 1);
    assert_eq!(scan.events[0].usage.computed_total(), 3);
    assert_eq!(
        scan.diagnostics.raw_rows, 1,
        "empty, whitespace, and CR-LF lines are not rows"
    );
    assert_eq!(scan.diagnostics.invalid_rows, 0);
}

#[test]
fn codex_invalid_utf8_lines_count_as_invalid_rows() {
    let mut bytes = usage_line("2026-05-01T00:00:00Z", 1, 2).into_bytes();
    bytes.push(b'\n');
    bytes.extend_from_slice(&[0xff, 0xfe, b'\n']);
    bytes.extend(usage_line("2026-05-01T00:00:01Z", 3, 4).into_bytes());
    bytes.push(b'\n');

    let scan = scan_bytes(&bytes);

    assert_eq!(scan.events.len(), 2);
    assert_eq!(scan.diagnostics.invalid_rows, 1);
    assert_eq!(scan.diagnostics.raw_rows, 3);
}

#[test]
fn codex_truncated_token_count_is_invalid_and_keeps_the_surrounding_usage() {
    // A truncated `token_count` still matches the header classifier, so the
    // later JSON parse is what marks it invalid. A truncated line that never
    // names a known kind is skipped as irrelevant instead.
    let scan = scan_text(&format!(
        "{}\n{{\"timestamp\":\"2026-05-01T00:00:01Z\",\"type\":\"event_msg\",\"payload\":{{\"type\":\"token_count\"\n{}\n",
        usage_line("2026-05-01T00:00:00Z", 1, 2),
        usage_line("2026-05-01T00:00:02Z", 3, 4),
    ));

    assert_eq!(scan.events.len(), 2);
    assert_eq!(scan.diagnostics.invalid_rows, 1);
    assert_eq!(
        scan.events
            .iter()
            .map(|event| event.usage.computed_total())
            .sum::<u64>(),
        10
    );
}

#[test]
fn codex_zero_token_usage_rows_are_skipped() {
    let scan = scan_text(&format!(
        "{}\n{}\n",
        usage_line("2026-05-01T00:00:00Z", 0, 0),
        usage_line("2026-05-01T00:00:01Z", 3, 4),
    ));

    assert_eq!(scan.events.len(), 1);
    assert_eq!(scan.events[0].usage.computed_total(), 7);
    assert_eq!(scan.diagnostics.skipped_zero_events, 1);
}

#[test]
fn codex_camel_case_session_id_keeps_interleaved_token_counts_apart() {
    // Legacy interleaved rollouts can name the session as `sessionId`. Each
    // session keeps its own cumulative total, so B's first total is not a
    // repeat of A's.
    let token_count = |timestamp: &str, session: &str, last: u64, total: u64| {
        format!(
            r#"{{"timestamp":"{timestamp}","sessionId":"{session}","type":"event_msg","payload":{{"type":"token_count","info":{{"last_token_usage":{{"input_tokens":{last},"output_tokens":0,"total_tokens":{last}}},"total_token_usage":{{"input_tokens":{total},"output_tokens":0,"total_tokens":{total}}}}}}}}}"#
        )
    };
    let scan = scan_text(&format!(
        "{}\n{}\n{}\n",
        token_count("2026-05-01T00:00:00Z", "session-a", 100, 100),
        token_count("2026-05-01T00:00:01Z", "session-b", 100, 100),
        token_count("2026-05-01T00:00:02Z", "session-a", 40, 140),
    ));

    let mut totals = scan
        .events
        .iter()
        .map(|event| {
            (
                event.session.local_session_id_hash.clone(),
                event.usage.computed_total(),
            )
        })
        .collect::<Vec<_>>();
    totals.sort();
    let mut expected = vec![
        (Some(hash_text("session-a")), 100),
        (Some(hash_text("session-a")), 40),
        (Some(hash_text("session-b")), 100),
    ];
    expected.sort();
    assert_eq!(totals, expected);
}

#[test]
fn codex_legacy_headless_usage_shapes_are_parsed() {
    let cases = [
        (
            "result",
            r#"{"timestamp":"2026-05-01T00:00:00Z","result":{"usage":{"prompt_tokens":10,"completion_tokens":5,"cached_tokens":3}}}"#,
        ),
        (
            "response",
            r#"{"timestamp":"2026-05-01T00:00:00Z","response":{"usage":{"input_tokens":10,"output_tokens":5,"cached_input_tokens":3}}}"#,
        ),
        (
            "token_count",
            r#"{"timestamp":"2026-05-01T00:00:00Z","token_count":{"input_tokens":10,"output_tokens":5,"cached_input_tokens":3}}"#,
        ),
        (
            "event_msg",
            r#"{"timestamp":"2026-05-01T00:00:00Z","event_msg":{"token_count":{"input_tokens":10,"output_tokens":5,"cached_input_tokens":3}}}"#,
        ),
    ];

    for (name, line) in cases {
        let scan = scan_text(&format!("{line}\n"));
        assert_eq!(scan.events.len(), 1, "{name}");
        assert_eq!(scan.events[0].usage.input_tokens, Some(7), "{name}");
        assert_eq!(scan.events[0].usage.output_tokens, Some(5), "{name}");
        assert_eq!(scan.events[0].usage.cache_read_tokens, Some(3), "{name}");
    }
}

#[test]
fn codex_infers_missing_output_from_the_reported_total() {
    let usage = codex_usage_counts_from_value(&serde_json::json!({
        "input_tokens": 10,
        "cached_input_tokens": 3,
        "total_tokens": 15
    }));

    assert_eq!(usage.input_tokens, Some(7));
    assert_eq!(usage.cache_read_tokens, Some(3));
    assert_eq!(usage.output_tokens, Some(5));
    assert_eq!(usage.computed_total(), 15);
}

#[test]
fn codex_session_meta_id_replaces_the_path_derived_session() {
    let dir = tempfile::tempdir().expect("tempdir");
    let sessions = dir.path().join("sessions");
    std::fs::create_dir_all(&sessions).expect("sessions");
    let path = sessions.join("rollout.jsonl");
    let mut file = File::create(&path).expect("fixture");
    writeln!(
        file,
        r#"{{"timestamp":"2026-05-01T00:00:00Z","type":"session_meta","payload":{{"id":"declared-thread"}}}}"#
    )
    .expect("meta");
    writeln!(file, "{}", usage_line("2026-05-01T00:00:01Z", 3, 4)).expect("usage");
    drop(file);

    let source = SourceLocation::local_adapter(
        CODEX_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );
    let scan = scan_codex_source(&CodexAdapter, &source, &options()).expect("scan");
    let path_session = crate::codex::codex_session_id(&sessions, &path);

    assert_eq!(scan.events.len(), 1);
    assert_eq!(
        scan.events[0].session.local_session_id_hash.as_deref(),
        Some(hash_text("declared-thread").as_str())
    );
    assert_ne!(
        scan.events[0].session.local_session_id_hash.as_deref(),
        Some(hash_text(&path_session).as_str())
    );
}

#[test]
fn codex_missing_session_meta_id_keeps_the_path_derived_session() {
    let dir = tempfile::tempdir().expect("tempdir");
    let sessions = dir.path().join("sessions");
    std::fs::create_dir_all(&sessions).expect("sessions");
    let path = sessions.join("rollout.jsonl");
    std::fs::write(
        &path,
        format!("{}\n", usage_line("2026-05-01T00:00:00Z", 3, 4)),
    )
    .expect("fixture");

    let source = SourceLocation::local_adapter(
        CODEX_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );
    let scan = scan_codex_source(&CodexAdapter, &source, &options()).expect("scan");
    let path_session = crate::codex::codex_session_id(&sessions, &path);

    assert_eq!(scan.events.len(), 1);
    assert_eq!(
        scan.events[0].session.local_session_id_hash.as_deref(),
        Some(hash_text(&path_session).as_str())
    );
}

#[test]
fn codex_malformed_fixture_keeps_the_valid_token_count() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/codex/malformed");
    let source = SourceLocation::local_adapter(
        CODEX_PROVIDER,
        "test",
        "0",
        &root,
        LocationOrigin::Configured,
    );
    let scan = scan_codex_source(&CodexAdapter, &source, &options()).expect("scan");

    assert_eq!(scan.events.len(), 1);
    assert_eq!(scan.events[0].usage.computed_total(), 7155);
    assert_eq!(scan.diagnostics.invalid_rows, 1);
}

#[test]
fn codex_resumed_rollout_counts_only_the_new_cumulative_delta() {
    // After a resume the same file keeps writing days later. This line has no
    // `last_token_usage`, so the usage is the rise in the cumulative total.
    // A date gap must not forget the previous total and count 140 again.
    let first = serde_json::json!({
        "input_tokens": 80,
        "output_tokens": 20,
        "total_tokens": 100
    });
    let second = serde_json::json!({
        "input_tokens": 110,
        "output_tokens": 30,
        "total_tokens": 140
    });
    let scan = scan_text(&format!(
        "{}\n{}\n",
        format_args!(
            r#"{{"timestamp":"2026-05-01T00:00:00Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{first}}}}}}}"#
        ),
        format_args!(
            r#"{{"timestamp":"2026-05-04T09:00:00Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{second}}}}}}}"#
        ),
    ));

    let mut totals = scan
        .events
        .iter()
        .map(|event| event.usage.computed_total())
        .collect::<Vec<_>>();
    totals.sort_unstable();
    assert_eq!(totals, vec![40, 100]);
}
