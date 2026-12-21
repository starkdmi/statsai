use super::*;

#[test]
fn claude_normalizes_projects_path_to_config_root() {
    let adapter = ClaudeCodeAdapter;
    let source = claude_source_for_root(
        &adapter,
        Path::new("/tmp/claude-home/projects"),
        LocationOrigin::Configured,
    );

    assert_eq!(source.provider, CLAUDE_CODE_PROVIDER);
    assert_eq!(source.path_label.as_deref(), Some("/tmp/claude-home"));
}

#[test]
fn claude_extracts_project_path_and_git_metadata_from_sessions_index() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    let projects = root.join("projects");
    let project_store = projects.join("example-workspace");
    let workspace = root.join("workspace").join("ExampleWorkspace");
    std::fs::create_dir_all(&project_store).expect("project store");
    std::fs::create_dir_all(&workspace).expect("workspace");
    write_git_fixture(
        &workspace,
        "https://github.com/example-org/example-workspace.git",
        "main",
    );

    let session_path = project_store.join("session.jsonl");
    std::fs::write(
        &session_path,
        "{\"timestamp\":\"2026-05-01T00:00:00Z\",\"message\":{\"usage\":{\"input_tokens\":1,\"output_tokens\":2}}}\n",
    )
    .expect("session");
    std::fs::write(
        project_store.join("sessions-index.json"),
        format!(
            "{{\"version\":1,\"entries\":[{{\"sessionId\":\"abc\",\"fullPath\":\"{}\",\"gitBranch\":\"main\",\"projectPath\":\"{}\"}}]}}",
            session_path.display(),
            workspace.display()
        ),
    )
    .expect("session index");

    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        root,
        LocationOrigin::Configured,
    );
    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");

    assert_eq!(scan.events.len(), 1);
    let project = scan.events[0].project.as_ref().expect("project");
    assert_eq!(
        project.path_label.as_deref(),
        Some(workspace.to_string_lossy().as_ref())
    );
    assert_eq!(project.project_label.as_deref(), Some("ExampleWorkspace"));
    assert_eq!(
        project.repo_label.as_deref(),
        Some("example-org/example-workspace")
    );
    assert_eq!(project.branch_label.as_deref(), Some("main"));
}

#[test]
fn claude_subagent_transcripts_inherit_project_path_from_sessions_index() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    let projects = root.join("projects");
    let project_store = projects.join("example-workspace");
    let workspace = root.join("workspace").join("ExampleWorkspace");
    std::fs::create_dir_all(&project_store).expect("project store");
    std::fs::create_dir_all(&workspace).expect("workspace");
    write_git_fixture(
        &workspace,
        "https://github.com/example-org/example-workspace.git",
        "feature/example-subagent-fix",
    );

    let session_file = project_store.join("session-123.jsonl");
    let subagent_dir = project_store.join("session-123").join("subagents");
    std::fs::create_dir_all(&subagent_dir).expect("subagent dir");
    let subagent_file = subagent_dir.join("agent-a.jsonl");
    std::fs::write(
        &subagent_file,
        "{\"timestamp\":\"2026-05-01T00:00:00Z\",\"message\":{\"usage\":{\"input_tokens\":1,\"output_tokens\":2}}}\n",
    )
    .expect("subagent session");
    std::fs::write(
        project_store.join("sessions-index.json"),
        format!(
            "{{\"version\":1,\"entries\":[{{\"sessionId\":\"session-123\",\"fullPath\":\"{}\",\"gitBranch\":\"feature/example-subagent-fix\",\"projectPath\":\"{}\"}}]}}",
            session_file.display(),
            workspace.display()
        ),
    )
    .expect("session index");

    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        root,
        LocationOrigin::Configured,
    );
    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");

    assert_eq!(scan.events.len(), 1);
    let project = scan.events[0].project.as_ref().expect("project");
    assert_eq!(
        project.path_label.as_deref(),
        Some(workspace.to_string_lossy().as_ref())
    );
    assert_eq!(project.project_label.as_deref(), Some("ExampleWorkspace"));
    assert_eq!(
        project.repo_label.as_deref(),
        Some("example-org/example-workspace")
    );
    assert_eq!(
        project.branch_label.as_deref(),
        Some("feature/example-subagent-fix")
    );
}

#[test]
fn claude_project_store_root_falls_back_to_original_path_when_session_index_misses() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    let projects = root.join("projects");
    let project_store = projects.join("-home-example-src-ExampleWorkspace");
    let workspace = root.join("workspace").join("ExampleWorkspace");
    std::fs::create_dir_all(&project_store).expect("project store");
    std::fs::create_dir_all(&workspace).expect("workspace");
    write_git_fixture(
        &workspace,
        "https://github.com/example-org/example-workspace.git",
        "main",
    );

    let subagent_dir = project_store.join("unindexed-session").join("subagents");
    std::fs::create_dir_all(&subagent_dir).expect("subagent dir");
    let subagent_file = subagent_dir.join("agent-a.jsonl");
    std::fs::write(
        &subagent_file,
        "{\"timestamp\":\"2026-05-01T00:00:00Z\",\"message\":{\"usage\":{\"input_tokens\":1,\"output_tokens\":2}}}\n",
    )
    .expect("subagent session");
    std::fs::write(
        project_store.join("sessions-index.json"),
        format!(
            "{{\"version\":1,\"originalPath\":\"{}\",\"entries\":[{{\"sessionId\":\"indexed-session\",\"fullPath\":\"{}\",\"gitBranch\":\"main\",\"projectPath\":\"{}\"}}]}}",
            workspace.display(),
            project_store.join("indexed-session.jsonl").display(),
            workspace.display()
        ),
    )
    .expect("session index");

    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        root,
        LocationOrigin::Configured,
    );
    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");

    assert_eq!(scan.events.len(), 1);
    let project = scan.events[0].project.as_ref().expect("project");
    assert_eq!(
        project.path_label.as_deref(),
        Some(workspace.to_string_lossy().as_ref())
    );
    assert_eq!(project.project_label.as_deref(), Some("ExampleWorkspace"));
    assert_eq!(
        project.repo_label.as_deref(),
        Some("example-org/example-workspace")
    );
}

#[test]
fn claude_extracts_project_context_from_jsonl_when_session_index_is_missing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    let project_store = root
        .join("projects")
        .join("-home-example-src-ExampleWorkspace");
    let workspace = root.join("workspace").join("ExampleWorkspace");
    std::fs::create_dir_all(&project_store).expect("project store");
    std::fs::create_dir_all(&workspace).expect("workspace");
    write_git_fixture(
        &workspace,
        "https://github.com/example-org/example-workspace.git",
        "main",
    );

    let session_path = project_store.join("session.jsonl");
    std::fs::write(
        &session_path,
        format!(
            "{{\"timestamp\":\"2026-05-01T00:00:00Z\",\"cwd\":\"{}\",\"gitBranch\":\"feature/jsonl-project\",\"message\":{{\"usage\":{{\"input_tokens\":1,\"output_tokens\":2}}}}}}\n",
            workspace.display()
        ),
    )
    .expect("session");

    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        root,
        LocationOrigin::Configured,
    );
    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");

    assert_eq!(scan.events.len(), 1);
    let project = scan.events[0].project.as_ref().expect("project");
    assert_eq!(
        project.path_label.as_deref(),
        Some(workspace.to_string_lossy().as_ref())
    );
    assert_eq!(project.project_label.as_deref(), Some("ExampleWorkspace"));
    assert_eq!(
        project.repo_label.as_deref(),
        Some("example-org/example-workspace")
    );
    assert_eq!(
        project.branch_label.as_deref(),
        Some("feature/jsonl-project")
    );
}

#[test]
fn claude_falls_back_to_valid_project_path_when_cwd_is_invalid() {
    let dir = tempfile::tempdir().expect("tempdir");
    let workspace = dir.path().join("workspace").join("ExampleWorkspace");
    std::fs::create_dir_all(&workspace).expect("workspace");
    write_git_fixture(
        &workspace,
        "https://github.com/example-org/example-workspace.git",
        "main",
    );

    for invalid_cwd in [Value::Null, serde_json::json!(42), serde_json::json!("   ")] {
        let value = serde_json::json!({
            "cwd": invalid_cwd,
            "projectPath": workspace.to_string_lossy(),
            "gitBranch": "main"
        });
        let mut cache = ProjectContextCache::new();
        let project = claude_project_context_from_value(&value, None, &mut cache)
            .expect("projectPath fallback");

        assert_eq!(
            project.path_label.as_deref(),
            Some(workspace.to_string_lossy().as_ref())
        );
        assert_eq!(
            project.repo_label.as_deref(),
            Some("example-org/example-workspace")
        );
    }
}

#[test]
fn claude_jsonl_project_context_overrides_stale_session_index_path() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    let project_store = root.join("projects").join("example-workspace");
    let stale_workspace = root.join("workspace").join("OldWorkspace");
    let current_workspace = root.join("workspace").join("CurrentWorkspace");
    std::fs::create_dir_all(&project_store).expect("project store");
    std::fs::create_dir_all(&stale_workspace).expect("stale workspace");
    std::fs::create_dir_all(&current_workspace).expect("current workspace");
    write_git_fixture(
        &stale_workspace,
        "https://github.com/example-org/old-workspace.git",
        "old-branch",
    );
    write_git_fixture(
        &current_workspace,
        "https://github.com/example-org/current-workspace.git",
        "main",
    );

    let session_path = project_store.join("session.jsonl");
    std::fs::write(
        &session_path,
        format!(
            "{{\"timestamp\":\"2026-05-01T00:00:00Z\",\"sessionId\":\"abc\",\"cwd\":\"{}\",\"message\":{{\"usage\":{{\"input_tokens\":1,\"output_tokens\":2}}}}}}\n",
            current_workspace.display()
        ),
    )
    .expect("session");
    std::fs::write(
        project_store.join("sessions-index.json"),
        format!(
            "{{\"version\":1,\"entries\":[{{\"sessionId\":\"abc\",\"fullPath\":\"{}\",\"gitBranch\":\"old-branch\",\"projectPath\":\"{}\"}}]}}",
            session_path.display(),
            stale_workspace.display()
        ),
    )
    .expect("session index");

    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        root,
        LocationOrigin::Configured,
    );
    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");

    assert_eq!(scan.events.len(), 1);
    let project = scan.events[0].project.as_ref().expect("project");
    assert_eq!(
        project.path_label.as_deref(),
        Some(current_workspace.to_string_lossy().as_ref())
    );
    assert_eq!(project.project_label.as_deref(), Some("CurrentWorkspace"));
    assert_eq!(
        project.repo_label.as_deref(),
        Some("example-org/current-workspace")
    );
    // The stale index's branch belongs to another directory, and the line
    // records none, so the checkout's HEAD must not stand in for it.
    assert_eq!(project.branch_label, None);
    assert_eq!(project.branch_hash, None);

    assert_eq!(scan.task_spans.len(), 1);
    let task = &scan.task_spans[0];
    assert_eq!(task.project.as_ref(), Some(project));
    assert_eq!(task.project_bucket, project_bucket_key(Some(project)));
    assert_eq!(task.linked_event_ids, vec![scan.events[0].event_id.clone()]);
}

#[test]
fn claude_source_scans_projects_child_when_config_root_is_given() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects");
    let transcripts = dir.path().join("transcripts");
    std::fs::create_dir_all(&projects).expect("projects");
    std::fs::create_dir_all(&transcripts).expect("transcripts");

    let mut project_file = File::create(projects.join("session.jsonl")).expect("project file");
    writeln!(
        project_file,
        "{{\"timestamp\":\"2026-05-01T00:00:00Z\",\"message\":{{\"usage\":{{\"input_tokens\":1,\"output_tokens\":2}}}}}}"
    )
    .expect("write project");
    let mut transcript_file =
        File::create(transcripts.join("transcript.jsonl")).expect("transcript file");
    writeln!(
        transcript_file,
        "{{\"message\":{{\"usage\":{{\"input_tokens\":3,\"output_tokens\":4}}}}}}"
    )
    .expect("write transcript");

    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );

    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");
    assert_eq!(scan.events.len(), 1);
    assert_eq!(scan.diagnostics.raw_rows, 1);
    assert_eq!(scan.events[0].usage.computed_total(), 3);
}

#[test]
fn claude_deduplicates_repeated_usage_by_message_and_request_id() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects");
    std::fs::create_dir_all(&projects).expect("projects");
    let mut file = File::create(projects.join("session.jsonl")).expect("session");

    for (timestamp, uuid) in [
        ("2026-08-05T14:51:09.702Z", "record-1"),
        ("2026-08-05T14:51:09.710Z", "record-2"),
        ("2026-08-05T14:51:11.102Z", "record-3"),
    ] {
        writeln!(
            file,
            r#"{{"timestamp":"{timestamp}","sessionId":"session-1","uuid":"{uuid}","requestId":"request-1","message":{{"id":"message-1","model":"claude-opus-5","usage":{{"input_tokens":2,"cache_creation_input_tokens":746016,"cache_read_input_tokens":16038,"output_tokens":1479}}}}}}"#
        )
        .expect("repeated request");
    }
    writeln!(
        file,
        r#"{{"timestamp":"2026-08-05T14:51:14.209Z","sessionId":"session-1","uuid":"record-4","requestId":"request-2","message":{{"id":"message-1","model":"claude-opus-5","usage":{{"input_tokens":2,"cache_creation_input_tokens":746016,"cache_read_input_tokens":16038,"output_tokens":1479}}}}}}"#
    )
    .expect("distinct request");

    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );

    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");

    assert_eq!(scan.events.len(), 2);
    assert_eq!(scan.diagnostics.duplicate_events, 2);
    assert_eq!(
        scan.events
            .iter()
            .map(|event| event.usage.computed_total())
            .sum::<u64>(),
        1_527_070
    );
}

#[test]
fn claude_streaming_snapshots_keep_the_final_usage_for_one_request() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects");
    std::fs::create_dir_all(&projects).expect("projects");
    let mut file = File::create(projects.join("session.jsonl")).expect("session");

    for (timestamp, uuid, output) in [
        ("2026-08-05T14:51:09.702Z", "record-1", 100),
        ("2026-08-05T14:51:09.710Z", "record-2", 180),
        ("2026-08-05T14:51:11.102Z", "record-3", 240),
    ] {
        writeln!(
            file,
            r#"{{"timestamp":"{timestamp}","sessionId":"session-1","uuid":"{uuid}","requestId":"request-1","message":{{"id":"message-1","model":"claude-opus-5","usage":{{"input_tokens":2,"cache_creation_input_tokens":1000,"cache_read_input_tokens":8000,"output_tokens":{output}}}}}}}"#
        )
        .expect("streaming snapshot");
    }
    writeln!(
        file,
        r#"{{"timestamp":"2026-08-05T14:51:14.209Z","sessionId":"session-1","uuid":"record-4","requestId":"request-2","message":{{"id":"message-1","model":"claude-opus-5","usage":{{"input_tokens":2,"cache_creation_input_tokens":1000,"cache_read_input_tokens":8000,"output_tokens":90}}}}}}"#
    )
    .expect("distinct request");

    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );

    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");

    assert_eq!(scan.events.len(), 2);
    assert_eq!(scan.diagnostics.duplicate_events, 2);

    let streamed = &scan.events[0];
    assert_eq!(streamed.usage.input_tokens, Some(2));
    assert_eq!(streamed.usage.cache_creation_tokens, Some(1000));
    assert_eq!(streamed.usage.cache_read_tokens, Some(8000));
    assert_eq!(streamed.usage.output_tokens, Some(240));
    assert_eq!(streamed.usage.computed_total(), 9242);
    assert_eq!(
        streamed
            .parse_evidence
            .as_ref()
            .and_then(|evidence| evidence.source_line_number),
        Some(3)
    );
    let expected_cost = statsai_pricing::estimate_cost_at(
        CLAUDE_CODE_PROVIDER,
        streamed.model.as_ref(),
        &streamed.usage,
        &streamed.created_at,
    );
    assert_eq!(
        streamed.cost.estimated_api_equivalent_micro_usd,
        expected_cost.estimated_api_equivalent_micro_usd
    );
    assert!(streamed
        .cost
        .estimated_api_equivalent_micro_usd
        .is_some_and(|micro_usd| micro_usd > 0));
    assert_eq!(
        streamed.cost.estimated_api_equivalent_usd,
        expected_cost.estimated_api_equivalent_usd
    );

    let distinct_request = &scan.events[1];
    assert_ne!(distinct_request.event_id, streamed.event_id);
    assert_eq!(distinct_request.usage.output_tokens, Some(90));
    assert_eq!(
        scan.events
            .iter()
            .map(|event| event.usage.computed_total())
            .sum::<u64>(),
        9242 + 9092
    );
}

#[test]
fn claude_user_counts_stay_on_the_kept_streaming_snapshot() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects");
    std::fs::create_dir_all(&projects).expect("projects");
    let mut file = File::create(projects.join("session.jsonl")).expect("session");
    writeln!(
        file,
        r#"{{"type":"user","timestamp":"2026-08-05T14:51:09.000Z","sessionId":"session-1","message":{{"role":"user","content":"hello"}}}}"#
    )
    .expect("user");
    for (timestamp, uuid, output) in [
        ("2026-08-05T14:51:09.702Z", "record-1", 10),
        ("2026-08-05T14:51:11.102Z", "record-2", 40),
    ] {
        writeln!(
            file,
            r#"{{"timestamp":"{timestamp}","sessionId":"session-1","uuid":"{uuid}","requestId":"request-1","message":{{"id":"message-1","role":"assistant","model":"claude-opus-5","usage":{{"input_tokens":2,"output_tokens":{output}}}}}}}"#
        )
        .expect("snapshot");
    }
    writeln!(
        file,
        r#"{{"type":"user","timestamp":"2026-08-05T14:51:12.000Z","sessionId":"session-1","message":{{"role":"user","content":"again"}}}}"#
    )
    .expect("second user");
    writeln!(
        file,
        r#"{{"timestamp":"2026-08-05T14:51:14.209Z","sessionId":"session-1","uuid":"record-3","requestId":"request-2","message":{{"id":"message-2","role":"assistant","model":"claude-opus-5","usage":{{"input_tokens":3,"output_tokens":5}}}}}}"#
    )
    .expect("second request");

    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );
    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");

    assert_eq!(scan.events.len(), 2);
    let first = scan.events[0].runtime.as_ref().expect("first runtime");
    assert_eq!(first.user_messages, Some(1));
    assert_eq!(first.assistant_messages, Some(1));
    assert_eq!(scan.events[0].usage.output_tokens, Some(40));
    let second = scan.events[1].runtime.as_ref().expect("second runtime");
    assert_eq!(second.user_messages, Some(1));
    assert_eq!(second.assistant_messages, Some(1));
}

#[test]
fn claude_user_counts_skip_tool_results_meta_lines_and_compaction_summaries() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects");
    std::fs::create_dir_all(&projects).expect("projects");
    let mut file = File::create(projects.join("session.jsonl")).expect("session");
    for line in [
        r#"{"type":"user","timestamp":"2026-08-05T14:51:00.000Z","sessionId":"session-1","isMeta":true,"message":{"role":"user","content":"<local-command-caveat>Caveat</local-command-caveat>"}}"#,
        r#"{"type":"user","timestamp":"2026-08-05T14:51:01.000Z","sessionId":"session-1","isCompactSummary":true,"message":{"role":"user","content":"This session is being continued"}}"#,
        r#"{"type":"user","timestamp":"2026-08-05T14:51:02.000Z","sessionId":"session-1","message":{"role":"user","content":"fix the parser"}}"#,
        r#"{"timestamp":"2026-08-05T14:51:03.000Z","sessionId":"session-1","uuid":"record-1","requestId":"request-1","message":{"id":"message-1","role":"assistant","model":"claude-opus-5","usage":{"input_tokens":2,"output_tokens":10}}}"#,
        r#"{"type":"user","timestamp":"2026-08-05T14:51:04.000Z","sessionId":"session-1","toolUseResult":{"stdout":"ok"},"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"tool-1","content":"ok"}]}}"#,
        r#"{"type":"user","timestamp":"2026-08-05T14:51:05.000Z","sessionId":"session-1","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"tool-2","content":"ok"}]}}"#,
        r#"{"timestamp":"2026-08-05T14:51:06.000Z","sessionId":"session-1","uuid":"record-2","requestId":"request-2","message":{"id":"message-2","role":"assistant","model":"claude-opus-5","usage":{"input_tokens":3,"output_tokens":5}}}"#,
    ] {
        writeln!(file, "{line}").expect("line");
    }

    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );
    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");

    // One typed prompt, followed by two tool results that are not prompts.
    let user_messages = scan
        .events
        .iter()
        .map(|event| {
            event
                .runtime
                .as_ref()
                .and_then(|runtime| runtime.user_messages)
                .unwrap_or(0)
        })
        .sum::<u64>();
    assert_eq!(scan.events.len(), 2);
    assert_eq!(user_messages, 1);
}

#[test]
fn claude_streaming_snapshots_with_equal_timestamps_resolve_by_source_line() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects");
    std::fs::create_dir_all(&projects).expect("projects");
    let mut file = File::create(projects.join("session.jsonl")).expect("session");

    for (uuid, output) in [("record-1", 100), ("record-2", 180), ("record-3", 240)] {
        writeln!(
            file,
            r#"{{"timestamp":"2026-08-05T14:51:09.702Z","sessionId":"session-1","uuid":"{uuid}","requestId":"request-1","message":{{"id":"message-1","model":"claude-opus-5","usage":{{"input_tokens":2,"cache_creation_input_tokens":1000,"cache_read_input_tokens":8000,"output_tokens":{output}}}}}}}"#
        )
        .expect("streaming snapshot");
    }

    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );

    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");

    assert_eq!(scan.events.len(), 1);
    assert_eq!(scan.diagnostics.duplicate_events, 2);
    assert_eq!(scan.events[0].usage.output_tokens, Some(240));
    assert_eq!(
        scan.events[0]
            .parse_evidence
            .as_ref()
            .and_then(|evidence| evidence.source_line_number),
        Some(3)
    );
}

#[test]
fn claude_stats_cache_is_parsed_as_summary_not_events() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(dir.path().join("projects")).expect("projects");
    let mut file = File::create(dir.path().join("stats-cache.json")).expect("stats cache");
    writeln!(
        file,
        r#"{{
          "version": 2,
          "lastComputedDate": "2026-05-13",
          "firstSessionDate": "2026-01-21T17:21:43.119Z",
          "totalSessions": 61,
          "totalMessages": 15679,
          "modelUsage": {{
            "claude-opus-4-5-thinking": {{
              "inputTokens": 113622256,
              "outputTokens": 387,
              "cacheReadInputTokens": 282480618,
              "cacheCreationInputTokens": 10,
              "costUSD": 12.5
            }},
            "unknown/zero-usage-empty": {{
              "inputTokens": 0,
              "outputTokens": 0,
              "cacheReadInputTokens": 0,
              "cacheCreationInputTokens": 0
            }}
          }}
        }}"#
    )
    .expect("write");
    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );

    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");

    assert!(scan.events.is_empty());
    assert_eq!(scan.summaries.len(), 1);
    assert_eq!(scan.diagnostics.skipped_zero_events, 1);
    assert_eq!(
        scan.summaries[0]
            .model
            .as_ref()
            .and_then(|model| model.name.as_deref()),
        Some("claude-opus-4-5-thinking")
    );
    assert_eq!(scan.summaries[0].usage.input_tokens, Some(113622256));
    assert_eq!(scan.summaries[0].usage.cache_read_tokens, Some(282480618));
    assert_eq!(scan.summaries[0].usage.cache_creation_tokens, Some(10));
    assert_eq!(scan.summaries[0].usage.output_tokens, Some(387));
    assert_eq!(scan.summaries[0].cost.provider_reported_usd, Some(1250));
    assert_eq!(scan.summaries[0].metadata.total_sessions, Some(61));
    assert_eq!(scan.summaries[0].metadata.total_messages, Some(15679));
}

#[test]
fn claude_stats_cache_zero_cost_family_alias_still_estimates() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(dir.path().join("projects")).expect("projects");
    let mut file = File::create(dir.path().join("stats-cache.json")).expect("stats cache");
    writeln!(
        file,
        r#"{{
          "version": 2,
          "lastComputedDate": "2026-05-13",
          "firstSessionDate": "2026-01-21T17:21:43.119Z",
          "totalSessions": 1,
          "totalMessages": 10,
          "modelUsage": {{
            "claude-opus-4-6-thinking": {{
              "inputTokens": 1000000,
              "outputTokens": 1000000,
              "cacheReadInputTokens": 1000000,
              "cacheCreationInputTokens": 0,
              "costUSD": 0
            }}
          }}
        }}"#
    )
    .expect("write");
    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );

    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");

    assert!(scan.events.is_empty());
    assert_eq!(scan.summaries.len(), 1);
    assert_eq!(
        scan.summaries[0]
            .model
            .as_ref()
            .and_then(|model| model.normalized_name.as_deref()),
        Some("claude-opus-4-6")
    );
    assert_eq!(scan.summaries[0].cost.provider_reported_usd, None);
    assert_eq!(
        scan.summaries[0].cost.estimated_api_equivalent_usd,
        Some(3050)
    );
}

#[test]
fn claude_stats_cache_does_not_estimate_aggregate_across_pricing_boundary() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(dir.path().join("projects")).expect("projects");
    std::fs::write(
        dir.path().join("stats-cache.json"),
        r#"{
          "version": 2,
          "lastComputedDate": "2026-10-07",
          "firstSessionDate": "2026-10-06T00:00:00Z",
          "totalSessions": 2,
          "totalMessages": 4,
          "modelUsage": {
            "claude-sonnet-5-5": {
              "inputTokens": 1000000,
              "outputTokens": 1000000,
              "cacheReadInputTokens": 0,
              "cacheCreationInputTokens": 0
            }
          }
        }"#,
    )
    .expect("stats cache");
    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );

    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");

    assert_eq!(scan.summaries.len(), 1);
    assert_eq!(
        scan.summaries[0].cost.estimated_api_equivalent_micro_usd,
        None
    );
    assert_eq!(scan.summaries[0].cost.estimated_api_equivalent_usd, None);
    assert_eq!(
        scan.summaries[0].cost.pricing_source.as_deref(),
        Some("unknown")
    );
}

#[test]
fn claude_stats_cache_totals_never_take_a_per_request_context_tier() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(dir.path().join("projects")).expect("projects");
    std::fs::write(
        dir.path().join("stats-cache.json"),
        r#"{
          "version": 2,
          "lastComputedDate": "2026-10-08",
          "firstSessionDate": "2026-10-07T00:00:00Z",
          "totalSessions": 2,
          "totalMessages": 4,
          "modelUsage": {
            "claude-haiku-5-5": {
              "inputTokens": 120000,
              "outputTokens": 20000,
              "cacheReadInputTokens": 0,
              "cacheCreationInputTokens": 0
            }
          }
        }"#,
    )
    .expect("stats cache");
    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );

    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");

    assert_eq!(scan.summaries.len(), 1);
    assert_eq!(scan.summaries[0].usage.requests, None);
    // 120k input and 20k output at the up-to-100k rates; the aggregate cannot
    // show that any one request crossed the threshold.
    assert_eq!(
        scan.summaries[0].cost.estimated_api_equivalent_micro_usd,
        Some(22_000)
    );
}

#[test]
fn claude_scan_respects_selected_cache_keys() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects");
    std::fs::create_dir_all(&projects).expect("projects");

    let first = projects.join("a.jsonl");
    let second = projects.join("b.jsonl");
    std::fs::write(
        &first,
        "{\"timestamp\":\"2026-05-01T00:00:00Z\",\"message\":{\"usage\":{\"input_tokens\":1,\"output_tokens\":2}}}\n",
    )
    .expect("first");
    std::fs::write(
        &second,
        "{\"timestamp\":\"2026-05-01T00:01:00Z\",\"message\":{\"usage\":{\"input_tokens\":3,\"output_tokens\":4}}}\n",
    )
    .expect("second");

    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );
    let selected = [canonical_display(&first)].into_iter().collect();
    let scan = scan_claude_source(
        &ClaudeCodeAdapter,
        &source,
        &ScanOptions {
            device_id: "device".to_string(),
            collect_tasks: true,
            selected_cache_keys: Some(selected),
            activity_scan_cursor: None,
            activity_full_reconcile: false,
        },
    )
    .expect("scan");

    assert_eq!(scan.events.len(), 1);
    assert_eq!(scan.diagnostics.files_scanned, 1);
    assert_eq!(scan.diagnostics.files_skipped_unchanged, 1);
    assert_eq!(scan.events[0].usage.computed_total(), 3);
}

#[test]
fn claude_scan_candidates_change_when_sessions_index_changes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects");
    let project_store = projects.join("example-workspace");
    std::fs::create_dir_all(&project_store).expect("project store");
    let session_path = project_store.join("session.jsonl");
    std::fs::write(
        &session_path,
        "{\"timestamp\":\"2026-05-01T00:00:00Z\",\"usage\":{\"input_tokens\":1,\"output_tokens\":2}}\n",
    )
    .expect("session");
    let sessions_index = project_store.join("sessions-index.json");
    std::fs::write(
        &sessions_index,
        format!(
            "{{\"version\":1,\"entries\":[{{\"sessionId\":\"session-1\",\"fullPath\":\"{}\",\"projectPath\":\"/tmp/workspace-a\"}}]}}",
            session_path.display()
        ),
    )
    .expect("session index");

    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );

    let first = claude_scan_candidates(&source, "test-adapter").expect("first candidates");
    std::thread::sleep(std::time::Duration::from_millis(5));
    std::fs::write(
        &sessions_index,
        format!(
            "{{\"version\":1,\"entries\":[{{\"sessionId\":\"session-1\",\"fullPath\":\"{}\",\"projectPath\":\"/tmp/workspace-b\"}}]}}",
            session_path.display()
        ),
    )
    .expect("updated session index");

    let second = claude_scan_candidates(&source, "test-adapter").expect("second candidates");

    assert_eq!(first.len(), 1);
    assert_eq!(second.len(), 1);
    assert_eq!(first[0].cache_key, canonical_display(&session_path));
    assert_eq!(second[0].cache_key, canonical_display(&session_path));
    assert_ne!(first[0].cache_signature, second[0].cache_signature);
}

#[test]
fn claude_scan_candidates_invalidate_legacy_cache_namespace() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects");
    let project_store = projects.join("example-workspace");
    std::fs::create_dir_all(&project_store).expect("project store");
    let session_path = project_store.join("session.jsonl");
    std::fs::write(
        &session_path,
        "{\"timestamp\":\"2026-05-01T00:00:00Z\",\"usage\":{\"input_tokens\":1,\"output_tokens\":2}}\n",
    )
    .expect("session");

    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );

    let legacy_namespace = {
        let adapter_id = source.adapter_id.as_deref().unwrap_or("");
        let path_hash = source.path_hash.as_deref().unwrap_or("");
        hash_text(&format!(
            "{SCAN_CACHE_SIGNATURE_VERSION}:{}:{:?}:{adapter_id}:{}:{path_hash}:{}",
            source.provider, source.source_kind, "test-adapter", "project-context.v1"
        ))
    };
    let legacy_namespaces = ScanCacheNamespaces {
        current: legacy_namespace,
        compatible: Vec::new(),
    };
    let legacy_candidate = scan_candidate(session_path.clone(), None, &legacy_namespaces);
    let current = claude_scan_candidates(&source, "test-adapter").expect("current candidates");

    assert_eq!(current.len(), 1);
    assert_eq!(current[0].cache_key, canonical_display(&session_path));
    assert_ne!(legacy_candidate.cache_signature, current[0].cache_signature);
}

#[test]
fn claude_archive_candidates_use_a_scoped_parser_revision() {
    let dir = tempfile::tempdir().expect("tempdir");
    let project_store = dir.path().join("projects").join("example-workspace");
    std::fs::create_dir_all(&project_store).expect("project store");
    let session_path = project_store.join("session.jsonl");
    std::fs::write(
        &session_path,
        "{\"sessionId\":\"session-1\",\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"hello\"}}\n",
    )
    .expect("session");
    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );
    let adapter = ClaudeCodeAdapter;

    let usage = adapter.scan_candidates(&source).expect("usage candidates");
    let archive = adapter
        .archive_scan_candidates(&source)
        .expect("archive candidates");

    assert_eq!(usage.len(), 1);
    assert_eq!(archive.len(), 1);
    assert_eq!(archive[0].cache_key, usage[0].cache_key);
    assert_ne!(archive[0].cache_signature, usage[0].cache_signature);
    assert!(archive[0].compatible_cache_signatures.is_empty());
}

#[test]
fn usage_counts_support_common_shapes() {
    let value: Value = serde_json::json!({
        "inputTokens": 10,
        "outputTokens": 20,
        "cacheCreationInputTokens": 2,
        "cacheReadInputTokens": 3
    });
    let usage = claude_usage_counts_from_value(&value);
    assert_eq!(usage.input_tokens, Some(10));
    assert_eq!(usage.output_tokens, Some(20));
    assert_eq!(usage.cache_creation_tokens, Some(2));
    assert_eq!(usage.cache_read_tokens, Some(3));
    assert_eq!(usage.computed_total(), 35);
}

#[test]
fn claude_usage_counts_preserve_cache_creation_lifetimes() {
    let value: Value = serde_json::json!({
        "input_tokens": 10,
        "output_tokens": 20,
        "cache_creation_input_tokens": 248,
        "cache_creation": {
            "ephemeral_5m_input_tokens": 148,
            "ephemeral_1h_input_tokens": 100
        }
    });

    let usage = claude_usage_counts_from_value(&value);

    assert_eq!(usage.cache_creation_tokens, Some(248));
    assert_eq!(usage.cache_creation_5m_tokens, Some(148));
    assert_eq!(usage.cache_creation_1h_tokens, Some(100));
    assert_eq!(usage.computed_total(), 278);
}

#[test]
fn claude_usage_counts_derive_combined_cache_creation_tokens() {
    let value: Value = serde_json::json!({
        "cache_creation": {
            "ephemeral_5m_input_tokens": 8,
            "ephemeral_1h_input_tokens": 5
        }
    });

    let usage = claude_usage_counts_from_value(&value);

    assert_eq!(usage.cache_creation_tokens, Some(13));
    assert_eq!(usage.cache_creation_5m_tokens, Some(8));
    assert_eq!(usage.cache_creation_1h_tokens, Some(5));
}

#[test]
fn claude_adapter_does_not_infer_reasoning_level_from_thinking_model_name() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects/workspace");
    std::fs::create_dir_all(&projects).expect("projects");
    std::fs::write(
        projects.join("session.jsonl"),
        serde_json::json!({
            "timestamp": "2026-05-01T00:00:00Z",
            "sessionId": "session-thinking",
            "model": "claude-opus-4-5-thinking",
            "usage": {
                "input_tokens": 100,
                "output_tokens": 20
            }
        })
        .to_string()
            + "\n",
    )
    .expect("write session");
    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );

    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");

    assert_eq!(scan.events.len(), 1);
    let model = scan.events[0].model.as_ref().expect("model");
    assert_eq!(model.name.as_deref(), Some("claude-opus-4-5-thinking"));
    assert_eq!(model.reasoning_level, None);
    assert_eq!(model.reasoning_level_raw, None);
}

#[test]
fn claude_collects_effort_and_effective_speed_but_ignores_service_tier() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects/workspace");
    std::fs::create_dir_all(&projects).expect("projects");
    std::fs::write(
        projects.join("session.jsonl"),
        serde_json::json!({
            "timestamp": "2026-08-01T00:00:00Z",
            "sessionId": "session-fast",
            "type": "assistant",
            "effort": "medium",
            "message": {
                "role": "assistant",
                "model": "claude-opus-5",
                "usage": {
                    "input_tokens": 100,
                    "output_tokens": 20,
                    "speed": "fast",
                    "service_tier": "priority"
                }
            }
        })
        .to_string()
            + "\n",
    )
    .expect("write session");
    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );

    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");

    assert_eq!(scan.events.len(), 1);
    let model = scan.events[0].model.as_ref().expect("model");
    assert_eq!(model.speed.as_deref(), Some("fast"));
    assert_eq!(model.reasoning_level, Some(ReasoningLevel::Medium));
    assert_eq!(model.reasoning_level_raw.as_deref(), Some("medium"));
    assert_eq!(
        scan.events[0].cost.estimated_api_equivalent_micro_usd,
        Some(2_000)
    );
    assert_eq!(
        scan.events[0].cost.pricing_source.as_deref(),
        Some("claude_code_api_pricing:claude-opus-5:fast")
    );
    assert!(!serde_json::to_value(model)
        .expect("serialize model")
        .to_string()
        .contains("service_tier"));
    let runtime = scan.events[0].runtime.as_ref().expect("message counts");
    assert_eq!(runtime.assistant_messages, Some(1));
    assert!(runtime.latency_ms.is_none());
}

#[test]
fn claude_carries_max_thinking_tokens_forward_as_raw_reasoning_metadata() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects/workspace");
    std::fs::create_dir_all(&projects).expect("projects");
    std::fs::write(
        projects.join("session.jsonl"),
        [
            serde_json::json!({
                "timestamp": "2026-05-01T00:00:00Z",
                "sessionId": "session-thinking-budget",
                "type": "user",
                "thinkingMetadata": {
                    "maxThinkingTokens": 31999
                },
                "message": {
                    "role": "user",
                    "content": "hello"
                }
            })
            .to_string(),
            serde_json::json!({
                "timestamp": "2026-05-01T00:00:02Z",
                "sessionId": "session-thinking-budget",
                "type": "assistant",
                "message": {
                    "role": "assistant",
                    "model": "claude-opus-4-5-thinking",
                    "usage": {
                        "input_tokens": 100,
                        "output_tokens": 20
                    }
                }
            })
            .to_string(),
        ]
        .join("\n")
            + "\n",
    )
    .expect("write session");
    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );

    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");

    assert_eq!(scan.events.len(), 1);
    let model = scan.events[0].model.as_ref().expect("model");
    assert_eq!(model.name.as_deref(), Some("claude-opus-4-5-thinking"));
    assert_eq!(model.reasoning_level, None);
    assert_eq!(model.reasoning_level_raw.as_deref(), Some("31999"));
}

#[test]
fn claude_scan_separates_oversized_rows_from_malformed_ones() {
    // The Codex fixture cannot cover this half: Codex classifies a line by its
    // header before parsing, so a truncated row is skipped as an unrecognised
    // kind. Claude parses every line, so both counters can be observed at once.
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    let project_store = root.join("projects").join("example-workspace");
    std::fs::create_dir_all(&project_store).expect("project store");

    let mut file =
        std::fs::File::create(project_store.join("session.jsonl")).expect("transcript fixture");
    writeln!(
        file,
        "{{\"timestamp\":\"2026-05-01T00:00:00Z\",\"sessionId\":\"session-a\",\"message\":{{\"usage\":{{\"input_tokens\":1,\"output_tokens\":2}}}}}}"
    )
    .expect("write usage row");
    writeln!(
        file,
        "{{\"timestamp\":\"2026-05-01T00:00:01Z\",\"payload\":\"{}\"}}",
        "x".repeat(crate::json::MAX_JSONL_RECORD_BYTES + 1)
    )
    .expect("write oversized row");
    writeln!(file, "{{\"timestamp\":\"2026-05-01T00:00:02Z\",").expect("write malformed row");

    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        root,
        LocationOrigin::Configured,
    );
    let scan = scan_claude_source(
        &ClaudeCodeAdapter,
        &source,
        &ScanOptions {
            device_id: "device".to_string(),
            collect_tasks: false,
            selected_cache_keys: None,
            activity_scan_cursor: None,
            activity_full_reconcile: false,
        },
    )
    .expect("scan");

    assert_eq!(
        scan.diagnostics.oversized_rows, 1,
        "a row over the reader's cap is too large, not broken"
    );
    assert_eq!(
        scan.diagnostics.invalid_rows, 1,
        "a truncated row is still malformed"
    );
    assert_eq!(scan.events.len(), 1, "the usable row is still collected");
}

#[test]
fn claude_session_titles_name_every_event_in_the_session() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects");
    std::fs::create_dir_all(&projects).expect("projects");
    let mut file = File::create(projects.join("session.jsonl")).expect("session file");
    for line in [
        r#"{"type":"ai-title","aiTitle":"Generated name","sessionId":"titled"}"#,
        r#"{"timestamp":"2026-05-01T00:00:00Z","sessionId":"titled","message":{"id":"m1","usage":{"input_tokens":1,"output_tokens":2}}}"#,
        r#"{"timestamp":"2026-05-01T00:01:00Z","sessionId":"untitled","message":{"id":"m2","usage":{"input_tokens":1,"output_tokens":2}}}"#,
        // A custom title outranks the generated one even though it comes later.
        r#"{"type":"custom-title","customTitle":"Repair the session indexer","sessionId":"titled"}"#,
        r#"{"type":"ai-title","aiTitle":"Later generated name","sessionId":"titled"}"#,
    ] {
        writeln!(file, "{line}").expect("write line");
    }

    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );
    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");

    assert_eq!(scan.events.len(), 2);
    let title_for = |session_raw: &str| {
        let hash = statsai_core::hash_text(session_raw);
        scan.events
            .iter()
            .find(|event| event.session.local_session_id_hash.as_deref() == Some(hash.as_str()))
            .expect("event")
            .session
            .title
            .clone()
    };
    assert_eq!(
        title_for("titled").as_deref(),
        Some("Repair the session indexer")
    );
    assert_eq!(title_for("untitled"), None);
}

#[test]
fn claude_session_titles_reach_events_read_from_other_transcripts() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects");
    std::fs::create_dir_all(&projects).expect("projects");
    // A resumed session's copied messages dedupe onto the transcript that
    // first held them, while the title is written to the resumed transcript.
    let mut original = File::create(projects.join("original.jsonl")).expect("original");
    writeln!(
        original,
        r#"{{"timestamp":"2026-05-01T00:00:00Z","sessionId":"resumed","message":{{"id":"m1","usage":{{"input_tokens":1,"output_tokens":2}}}}}}"#
    )
    .expect("write original");
    let mut resumed = File::create(projects.join("resumed.jsonl")).expect("resumed");
    writeln!(
        resumed,
        r#"{{"type":"custom-title","customTitle":"Design tool/plugin","sessionId":"resumed"}}"#
    )
    .expect("write resumed");

    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );
    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");

    assert_eq!(scan.events.len(), 1);
    assert_eq!(
        scan.events[0].session.title.as_deref(),
        Some("Design tool/plugin")
    );
}

#[test]
fn claude_events_carry_the_prompt_that_started_their_turn() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects");
    std::fs::create_dir_all(&projects).expect("projects");
    let mut file = File::create(projects.join("session.jsonl")).expect("session file");
    for line in [
        r#"{"type":"user","timestamp":"2026-05-01T10:00:00Z","sessionId":"turns","message":{"role":"user","content":"Fix the parser"}}"#,
        r#"{"type":"assistant","timestamp":"2026-05-01T10:01:00Z","sessionId":"turns","message":{"id":"m1","usage":{"input_tokens":1,"output_tokens":2}}}"#,
        r#"{"type":"user","timestamp":"2026-05-01T10:02:00Z","sessionId":"turns","toolUseResult":{},"message":{"role":"user","content":[{"type":"tool_result","content":"ok"}]}}"#,
        r#"{"type":"assistant","timestamp":"2026-05-01T10:03:00Z","sessionId":"turns","message":{"id":"m2","usage":{"input_tokens":1,"output_tokens":2}}}"#,
        r#"{"type":"user","timestamp":"2026-05-01T15:00:00Z","sessionId":"turns","message":{"role":"user","content":[{"type":"text","text":"Now the tests"}]}}"#,
        r#"{"type":"assistant","timestamp":"2026-05-01T15:04:00Z","sessionId":"turns","message":{"id":"m3","usage":{"input_tokens":1,"output_tokens":2}}}"#,
    ] {
        writeln!(file, "{line}").expect("write line");
    }

    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );
    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");
    let mut turns = scan
        .events
        .iter()
        .map(|event| {
            (
                event.session.started_at.to_rfc3339(),
                event.session.turn_started_at.map(|at| at.to_rfc3339()),
            )
        })
        .collect::<Vec<_>>();
    turns.sort();
    let prompt = |hour: &str| Some(format!("2026-05-01T{hour}:00:00+00:00"));
    assert_eq!(
        turns,
        vec![
            ("2026-05-01T10:01:00+00:00".to_string(), prompt("10")),
            ("2026-05-01T10:03:00+00:00".to_string(), prompt("10")),
            ("2026-05-01T15:04:00+00:00".to_string(), prompt("15")),
        ]
    );
}

#[test]
fn claude_title_only_transcripts_report_session_names() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects");
    std::fs::create_dir_all(&projects).expect("projects");
    // A resumed transcript holding only the rename; the usage lives elsewhere.
    let mut file = File::create(projects.join("resumed.jsonl")).expect("resumed");
    writeln!(
        file,
        r#"{{"type":"custom-title","customTitle":"Renamed session","sessionId":"renamed"}}"#
    )
    .expect("write title");

    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );
    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");
    assert!(scan.events.is_empty());
    assert_eq!(
        scan.session_names,
        vec![statsai_core::SessionName {
            local_session_id_hash: statsai_core::hash_text("renamed"),
            title: "Renamed session".to_string(),
            parent_local_session_id_hash: None,
        }]
    );
}

#[test]
fn claude_events_record_request_starts_sub_agents_and_compaction() {
    let dir = tempfile::tempdir().expect("tempdir");
    let project = dir.path().join("projects").join("example");
    let agents = project.join("session-1").join("subagents");
    std::fs::create_dir_all(&agents).expect("projects");
    let assistant = |timestamp: &str, message: &str, request: &str, extra: &str| {
        format!(
            r#"{{"timestamp":"{timestamp}","sessionId":"session-1"{extra},"type":"assistant","requestId":"{request}","message":{{"id":"{message}","role":"assistant","model":"claude-opus-5","usage":{{"input_tokens":2,"cache_creation_input_tokens":100,"cache_read_input_tokens":9000,"output_tokens":5}}}}}}"#
        )
    };
    let main = [
        r#"{"timestamp":"2026-08-05T10:00:00Z","sessionId":"session-1","type":"user","message":{"role":"user","content":"hello"}}"#.to_string(),
        assistant("2026-08-05T10:00:05Z", "m1", "r1", ""),
        assistant("2026-08-05T10:00:07Z", "m1", "r1", ""),
        r#"{"timestamp":"2026-08-05T10:00:20Z","sessionId":"session-1","type":"user","toolUseResult":{},"message":{"role":"user","content":[{"type":"tool_result","content":"ok"}]}}"#.to_string(),
        r#"{"timestamp":"2026-08-05T10:00:30Z","sessionId":"session-1","type":"system","subtype":"compact_boundary"}"#.to_string(),
        r#"{"timestamp":"2026-08-05T10:00:31Z","sessionId":"session-1","type":"user","isCompactSummary":true,"message":{"role":"user","content":"summary"}}"#.to_string(),
        assistant("2026-08-05T10:00:40Z", "m2", "r2", ""),
        assistant("2026-08-05T10:00:50Z", "m4", "r4", ""),
    ];
    std::fs::write(project.join("session-1.jsonl"), main.join("\n") + "\n").expect("main");
    let agent = [
        r#"{"timestamp":"2026-08-05T10:00:08Z","sessionId":"session-1","agentId":"a1","isSidechain":true,"type":"user","message":{"role":"user","content":"task"}}"#.to_string(),
        assistant(
            "2026-08-05T10:00:12Z",
            "m3",
            "r3",
            r#","agentId":"a1","isSidechain":true"#,
        ),
    ];
    std::fs::write(agents.join("agent-a1.jsonl"), agent.join("\n") + "\n").expect("agent");

    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );
    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");
    let event_at = |timestamp: &str| {
        let at = timestamp
            .parse::<chrono::DateTime<Utc>>()
            .expect("timestamp");
        scan.events
            .iter()
            .find(|event| event.created_at == at)
            .unwrap_or_else(|| panic!("event at {timestamp}"))
    };
    let at = |timestamp: &str| Some(timestamp.parse::<chrono::DateTime<Utc>>().expect("time"));

    assert_eq!(scan.events.len(), 4, "streamed snapshots are one call");
    let first = event_at("2026-08-05T10:00:07Z")
        .context
        .as_ref()
        .expect("context");
    assert_eq!(first.requested_at, at("2026-08-05T10:00:00Z"));
    assert!(!first.after_compaction);
    assert_eq!(first.agent_hash, None);

    let compacted = event_at("2026-08-05T10:00:40Z")
        .context
        .as_ref()
        .expect("context");
    assert_eq!(compacted.requested_at, at("2026-08-05T10:00:31Z"));
    assert!(compacted.after_compaction);

    // No input since the previous response: no request start, and the
    // compaction marked only the call after it.
    assert_eq!(event_at("2026-08-05T10:00:50Z").context, None);

    let sub_agent = event_at("2026-08-05T10:00:12Z")
        .context
        .as_ref()
        .expect("context");
    assert!(sub_agent.agent_hash.is_some());
    assert_eq!(sub_agent.requested_at, at("2026-08-05T10:00:08Z"));
}

#[test]
fn claude_compaction_copies_do_not_shift_request_starts_or_the_boundary() {
    let dir = tempfile::tempdir().expect("tempdir");
    let project = dir.path().join("projects").join("example");
    std::fs::create_dir_all(&project).expect("projects");
    let user = |timestamp: &str| {
        format!(
            r#"{{"timestamp":"{timestamp}","sessionId":"session-1","type":"user","message":{{"role":"user","content":"go"}}}}"#
        )
    };
    let assistant = |timestamp: &str, message: &str| {
        format!(
            r#"{{"timestamp":"{timestamp}","sessionId":"session-1","type":"assistant","requestId":"r-{message}","message":{{"id":"{message}","role":"assistant","model":"claude-opus-5","usage":{{"input_tokens":2,"cache_read_input_tokens":9000,"output_tokens":5}}}}}}"#
        )
    };
    let lines = [
        user("2026-08-05T10:00:00Z"),
        assistant("2026-08-05T10:00:05Z", "m1"),
        user("2026-08-05T11:00:00Z"),
        assistant("2026-08-05T11:00:05Z", "m2"),
        r#"{"timestamp":"2026-08-05T11:30:00Z","sessionId":"session-1","type":"system","subtype":"compact_boundary"}"#.to_string(),
        // The preserved segment, rewritten with its original timestamps.
        user("2026-08-05T10:00:00Z"),
        assistant("2026-08-05T10:00:05Z", "m1"),
        user("2026-08-05T11:31:00Z"),
        assistant("2026-08-05T11:31:05Z", "m3"),
    ];
    std::fs::write(project.join("session-1.jsonl"), lines.join("\n") + "\n").expect("transcript");
    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );
    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");
    let context = |timestamp: &str| {
        let at = timestamp
            .parse::<chrono::DateTime<Utc>>()
            .expect("timestamp");
        scan.events
            .iter()
            .find(|event| event.created_at == at)
            .and_then(|event| event.context.clone())
            .unwrap_or_default()
    };

    assert_eq!(scan.events.len(), 3);
    assert!(
        !context("2026-08-05T10:00:05Z").after_compaction,
        "a copy is not the next call"
    );
    let next = context("2026-08-05T11:31:05Z");
    assert!(next.after_compaction);
    assert_eq!(
        next.requested_at,
        Some("2026-08-05T11:31:00Z".parse().expect("timestamp"))
    );
}

#[test]
fn claude_compaction_copies_keep_the_marks_of_the_call_they_copy() {
    let dir = tempfile::tempdir().expect("tempdir");
    let project = dir.path().join("projects").join("example");
    std::fs::create_dir_all(&project).expect("projects");
    let user = |timestamp: &str| {
        format!(
            r#"{{"timestamp":"{timestamp}","sessionId":"session-1","type":"user","message":{{"role":"user","content":"go"}}}}"#
        )
    };
    let assistant = |timestamp: &str, message: &str| {
        format!(
            r#"{{"timestamp":"{timestamp}","sessionId":"session-1","type":"assistant","requestId":"r-{message}","message":{{"id":"{message}","role":"assistant","model":"claude-opus-5","usage":{{"input_tokens":2,"cache_read_input_tokens":9000,"output_tokens":5}}}}}}"#
        )
    };
    let boundary = |timestamp: &str| {
        format!(
            r#"{{"timestamp":"{timestamp}","sessionId":"session-1","type":"system","subtype":"compact_boundary"}}"#
        )
    };
    let lines = [
        user("2026-08-05T10:00:00Z"),
        assistant("2026-08-05T10:00:05Z", "m1"),
        boundary("2026-08-05T10:30:00Z"),
        user("2026-08-05T10:31:00Z"),
        assistant("2026-08-05T10:31:05Z", "m2"),
        boundary("2026-08-05T11:30:00Z"),
        // A second compaction keeps the call that followed the first one.
        user("2026-08-05T10:31:00Z"),
        assistant("2026-08-05T10:31:05Z", "m2"),
    ];
    std::fs::write(project.join("session-1.jsonl"), lines.join("\n") + "\n").expect("transcript");
    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        dir.path(),
        LocationOrigin::Configured,
    );
    let scan = scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan");
    let at = "2026-08-05T10:31:05Z"
        .parse::<chrono::DateTime<Utc>>()
        .expect("timestamp");
    let copied = scan
        .events
        .iter()
        .filter(|event| event.created_at == at)
        .collect::<Vec<_>>();

    assert_eq!(copied.len(), 1);
    let context = copied[0].context.clone().unwrap_or_default();
    assert!(
        context.after_compaction,
        "the copy keeps its compaction mark"
    );
    assert_eq!(
        context.requested_at,
        Some("2026-08-05T10:31:00Z".parse().expect("timestamp"))
    );
}

fn scan_projects(root: &Path) -> AdapterScan {
    let source = SourceLocation::local_adapter(
        CLAUDE_CODE_PROVIDER,
        "test",
        "0",
        root,
        LocationOrigin::Configured,
    );
    scan_claude_source(&ClaudeCodeAdapter, &source, &options()).expect("scan")
}

fn source_file_hash(path: &Path) -> String {
    statsai_core::hash_text(&statsai_core::canonical_display(path))
}

fn session_hash(raw: &str) -> String {
    statsai_core::hash_text(raw)
}

fn agent_hash(agent_id: &str) -> String {
    statsai_core::hash_text(&format!("claude_agent:{agent_id}"))[..24].to_string()
}

#[test]
fn claude_resumed_copies_dedupe_onto_the_first_transcript_until_a_later_snapshot() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects");
    std::fs::create_dir_all(&projects).expect("projects");
    let original = projects.join("a.jsonl");
    let resumed = projects.join("b.jsonl");
    let usage = |session: &str, request: &str, message: &str, timestamp: &str, output: u64| {
        format!(
            r#"{{"timestamp":"{timestamp}","sessionId":"{session}","requestId":"{request}","message":{{"id":"{message}","usage":{{"input_tokens":1,"output_tokens":{output}}}}}}}"#
        )
    };
    // Scan order is path order. An identical copy stays on the transcript
    // accepted first, even when the copy sits on a later line. A later
    // timestamp replaces the call even when its usage is smaller, so the
    // timestamp is what wins, not the total. The same timestamp with a larger
    // snapshot replaces it too, including when that snapshot is on an earlier
    // line of another file: line numbers from two files are not an order.
    std::fs::write(
        &original,
        [
            usage("copied", "r-copy", "m-copy", "2026-05-01T00:00:00Z", 10),
            usage("grown", "r-grow", "m-grow", "2026-05-01T00:00:00Z", 10),
            usage("heavier", "r-heavy", "m-heavy", "2026-05-01T00:00:00Z", 5),
        ]
        .join("\n")
            + "\n",
    )
    .expect("original transcript");
    std::fs::write(
        &resumed,
        [
            usage("heavier", "r-heavy", "m-heavy", "2026-05-01T00:00:00Z", 15),
            usage("grown", "r-grow", "m-grow", "2026-05-01T00:00:05Z", 4),
            usage("copied", "r-copy", "m-copy", "2026-05-01T00:00:00Z", 10),
        ]
        .join("\n")
            + "\n",
    )
    .expect("resumed transcript");

    let scan = scan_projects(dir.path());
    assert_eq!(scan.events.len(), 3, "each provider record is one call");
    assert_eq!(scan.diagnostics.duplicate_events, 3);

    let event_for = |output: u64| {
        scan.events
            .iter()
            .find(|event| event.usage.output_tokens == Some(output))
            .unwrap_or_else(|| panic!("event with {output} output tokens"))
    };
    let file_of = |output: u64| {
        event_for(output)
            .parse_evidence
            .as_ref()
            .and_then(|evidence| evidence.source_file_path_hash.clone())
    };
    let line_of = |output: u64| {
        event_for(output)
            .parse_evidence
            .as_ref()
            .and_then(|evidence| evidence.source_line_number)
    };
    assert_eq!(
        file_of(10).as_deref(),
        Some(source_file_hash(&original).as_str())
    );
    assert_eq!(line_of(10), Some(1));
    assert_eq!(
        file_of(4).as_deref(),
        Some(source_file_hash(&resumed).as_str())
    );
    assert_eq!(line_of(4), Some(2));
    assert_eq!(
        file_of(15).as_deref(),
        Some(source_file_hash(&resumed).as_str())
    );
    assert_eq!(line_of(15), Some(1));
}

#[test]
fn claude_blank_record_ids_do_not_merge_usage_snapshots() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects");
    std::fs::create_dir_all(&projects).expect("projects");
    let mut file = File::create(projects.join("session.jsonl")).expect("session");
    // Empty and whitespace-only ids are not a provider-record identity, so
    // each snapshot stays. A real id on the other half does not repair that.
    let rows = [
        ("2026-05-01T00:00:00Z", "m-empty-req", "", 10),
        ("2026-05-01T00:00:01Z", "m-empty-req", "", 40),
        ("2026-05-01T00:00:02Z", "m-blank-req", "   ", 7),
        ("2026-05-01T00:00:03Z", "m-blank-req", "   ", 9),
        ("2026-05-01T00:00:04Z", "", "r-empty-msg", 3),
        ("2026-05-01T00:00:05Z", "", "r-empty-msg", 8),
        ("2026-05-01T00:00:06Z", "   ", "r-blank-msg", 4),
        ("2026-05-01T00:00:07Z", "   ", "r-blank-msg", 6),
    ];
    for (timestamp, message, request, output) in rows {
        writeln!(
            file,
            r#"{{"timestamp":"{timestamp}","sessionId":"session-1","requestId":"{request}","message":{{"id":"{message}","usage":{{"input_tokens":1,"output_tokens":{output}}}}}}}"#
        )
        .expect("snapshot");
    }

    let scan = scan_projects(dir.path());
    let outputs = scan
        .events
        .iter()
        .map(|event| event.usage.output_tokens)
        .collect::<Vec<_>>();
    assert_eq!(
        outputs,
        vec![
            Some(10),
            Some(40),
            Some(7),
            Some(9),
            Some(3),
            Some(8),
            Some(4),
            Some(6),
        ]
    );
    assert_eq!(scan.diagnostics.duplicate_events, 0);
}

#[test]
fn claude_snake_case_request_id_joins_the_same_provider_record() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects");
    std::fs::create_dir_all(&projects).expect("projects");
    let mut file = File::create(projects.join("session.jsonl")).expect("session");
    writeln!(
        file,
        r#"{{"timestamp":"2026-05-01T00:00:00Z","sessionId":"session-1","requestId":"same","message":{{"id":"m1","usage":{{"input_tokens":1,"output_tokens":10}}}}}}"#
    )
    .expect("camel case request");
    writeln!(
        file,
        r#"{{"timestamp":"2026-05-01T00:00:05Z","sessionId":"session-1","request_id":"same","message":{{"id":"m1","usage":{{"input_tokens":1,"output_tokens":30}}}}}}"#
    )
    .expect("snake case request");

    let scan = scan_projects(dir.path());
    assert_eq!(scan.events.len(), 1);
    assert_eq!(scan.diagnostics.duplicate_events, 1);
    assert_eq!(scan.events[0].usage.output_tokens, Some(30));
    assert_eq!(
        scan.events[0]
            .parse_evidence
            .as_ref()
            .and_then(|evidence| evidence.source_line_number),
        Some(2)
    );
}

#[test]
fn claude_session_identity_prefers_session_id_then_snake_case_then_file_stem() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects");
    std::fs::create_dir_all(&projects).expect("projects");
    std::fs::write(
        projects.join("prefer.jsonl"),
        "{\"timestamp\":\"2026-05-01T00:00:00Z\",\"sessionId\":\"keep-me\",\"session_id\":\"lose-me\",\"message\":{\"usage\":{\"input_tokens\":1,\"output_tokens\":2}}}\n",
    )
    .expect("both ids");
    std::fs::write(
        projects.join("alias-only.jsonl"),
        "{\"timestamp\":\"2026-05-01T00:00:01Z\",\"session_id\":\"from-alias\",\"message\":{\"usage\":{\"input_tokens\":1,\"output_tokens\":2}}}\n",
    )
    .expect("snake case id");
    std::fs::write(
        projects.join("stem-name.jsonl"),
        "{\"timestamp\":\"2026-05-01T00:00:02Z\",\"message\":{\"usage\":{\"input_tokens\":1,\"output_tokens\":2}}}\n",
    )
    .expect("no session id");

    let scan = scan_projects(dir.path());
    let session_for = |file: &str| {
        let file_hash = source_file_hash(&projects.join(file));
        scan.events
            .iter()
            .find(|event| {
                event
                    .parse_evidence
                    .as_ref()
                    .and_then(|evidence| evidence.source_file_path_hash.as_deref())
                    == Some(file_hash.as_str())
            })
            .and_then(|event| event.session.local_session_id_hash.clone())
    };
    assert_eq!(
        session_for("prefer.jsonl").as_deref(),
        Some(session_hash("keep-me").as_str())
    );
    assert_eq!(
        session_for("alias-only.jsonl").as_deref(),
        Some(session_hash("from-alias").as_str())
    );
    assert_eq!(
        session_for("stem-name.jsonl").as_deref(),
        Some(session_hash("stem-name").as_str())
    );
}

#[test]
fn claude_blank_lines_are_not_rows() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects");
    std::fs::create_dir_all(&projects).expect("projects");
    std::fs::write(
        projects.join("session.jsonl"),
        concat!(
            "{\"timestamp\":\"2026-05-01T00:00:00Z\",\"sessionId\":\"s\",\"message\":{\"usage\":{\"input_tokens\":1,\"output_tokens\":2}}}\n",
            "\n",
            "   \n",
            "\r\n",
            "{\"timestamp\":\"2026-05-01T00:00:01Z\",\"sessionId\":\"s\",\"message\":{\"usage\":{\"input_tokens\":1,\"output_tokens\":3}}}\n",
        ),
    )
    .expect("transcript");

    let scan = scan_projects(dir.path());
    assert_eq!(scan.diagnostics.raw_rows, 2);
    assert_eq!(scan.diagnostics.invalid_rows, 0);
    assert_eq!(scan.events.len(), 2);
    assert_eq!(
        scan.events[1]
            .parse_evidence
            .as_ref()
            .and_then(|evidence| evidence.source_line_number),
        Some(5),
        "a blank line still occupies a source line"
    );
}

#[test]
fn claude_invalid_utf8_lines_count_as_invalid_rows() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects");
    std::fs::create_dir_all(&projects).expect("projects");
    let mut bytes = Vec::new();
    bytes.extend(
        br#"{"timestamp":"2026-05-01T00:00:00Z","sessionId":"s","message":{"usage":{"input_tokens":1,"output_tokens":2}}}"#,
    );
    bytes.push(b'\n');
    bytes.extend([0xff, 0xfe]);
    bytes.push(b'\n');
    bytes.extend(
        br#"{"timestamp":"2026-05-01T00:00:02Z","sessionId":"s","message":{"usage":{"input_tokens":1,"output_tokens":4}}}"#,
    );
    bytes.push(b'\n');
    std::fs::write(projects.join("session.jsonl"), bytes).expect("transcript");

    let scan = scan_projects(dir.path());
    assert_eq!(scan.events.len(), 2);
    assert_eq!(scan.diagnostics.invalid_rows, 1);
    assert_eq!(scan.diagnostics.raw_rows, 3);
}

#[test]
fn claude_subagent_file_without_an_agent_id_shares_the_sidechain_hash() {
    let dir = tempfile::tempdir().expect("tempdir");
    let agents = dir
        .path()
        .join("projects")
        .join("example")
        .join("session-1")
        .join("subagents");
    std::fs::create_dir_all(&agents).expect("subagents");
    let mut file = File::create(agents.join("agent-a.jsonl")).expect("subagent file");
    let rows = [
        (1, "m-side", r#","isSidechain":true"#),
        (2, "m-blank", r#","isSidechain":true,"agentId":"  ""#),
        (3, "m-named", r#","isSidechain":false,"agentId":"worker-1""#),
        (4, "m-off", r#","isSidechain":false"#),
        (5, "m-plain", ""),
    ];
    for (output, message, extra) in rows {
        writeln!(
            file,
            r#"{{"timestamp":"2026-05-01T00:00:0{output}Z","sessionId":"session-1","requestId":"r-{message}","message":{{"id":"{message}","usage":{{"input_tokens":1,"output_tokens":{output}}}}}{extra}}}"#
        )
        .expect("usage");
    }

    let scan = scan_projects(dir.path());
    let hash_for = |output: u64| {
        scan.events
            .iter()
            .find(|event| event.usage.output_tokens == Some(output))
            .and_then(|event| event.context.as_ref())
            .and_then(|context| context.agent_hash.clone())
    };
    assert_eq!(scan.events.len(), 5);
    assert!(scan.events.iter().all(|event| {
        event.session.local_session_id_hash.as_deref() == Some(session_hash("session-1").as_str())
    }));
    assert_eq!(
        hash_for(1).as_deref(),
        Some(agent_hash("sidechain").as_str())
    );
    assert_eq!(
        hash_for(2).as_deref(),
        Some(agent_hash("sidechain").as_str())
    );
    assert_eq!(
        hash_for(3).as_deref(),
        Some(agent_hash("worker-1").as_str())
    );
    assert_eq!(hash_for(4), None);
    assert_eq!(hash_for(5), None);
}

#[test]
fn claude_reads_top_level_usage_and_prefers_message_usage() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects");
    std::fs::create_dir_all(&projects).expect("projects");
    std::fs::write(
        projects.join("session.jsonl"),
        concat!(
            // Older transcripts put usage on the record, not under message.
            "{\"timestamp\":\"2026-05-01T00:00:00Z\",\"sessionId\":\"s\",\"usage\":{\"input_tokens\":3,\"output_tokens\":4}}\n",
            // When both are present, the nested message usage is the one kept.
            "{\"timestamp\":\"2026-05-01T00:00:01Z\",\"sessionId\":\"s\",\"usage\":{\"input_tokens\":90,\"output_tokens\":90},\"message\":{\"usage\":{\"input_tokens\":1,\"output_tokens\":2}}}\n",
        ),
    )
    .expect("transcript");

    let scan = scan_projects(dir.path());
    assert_eq!(scan.events.len(), 2);
    assert_eq!(scan.events[0].usage.computed_total(), 7);
    assert_eq!(scan.events[1].usage.computed_total(), 3);
}

#[test]
fn claude_zero_token_usage_rows_are_skipped() {
    let dir = tempfile::tempdir().expect("tempdir");
    let projects = dir.path().join("projects");
    std::fs::create_dir_all(&projects).expect("projects");
    std::fs::write(
        projects.join("session.jsonl"),
        concat!(
            "{\"timestamp\":\"2026-05-01T00:00:00Z\",\"sessionId\":\"s\",\"message\":{\"usage\":{\"input_tokens\":0,\"output_tokens\":0}}}\n",
            "{\"timestamp\":\"2026-05-01T00:00:01Z\",\"sessionId\":\"s\",\"message\":{\"usage\":{\"input_tokens\":1,\"output_tokens\":2}}}\n",
        ),
    )
    .expect("transcript");

    let scan = scan_projects(dir.path());
    assert_eq!(scan.diagnostics.skipped_zero_events, 1);
    assert_eq!(scan.events.len(), 1);
    assert_eq!(scan.events[0].usage.computed_total(), 3);
}
