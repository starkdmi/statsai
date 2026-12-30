use super::support::*;
use super::*;
use crate::sync_payload::{
    sanitize_session_rollup_for_sync, sanitize_session_rollup_for_sync_with_projects,
    summary_for_sync,
};

fn project() -> ProjectInfo {
    ProjectInfo {
        project_id: "project-payload".to_string(),
        project_label: Some("payload".to_string()),
        repo_remote_hash: Some("repo-hash".to_string()),
        repo_label: Some("owner/payload".to_string()),
        branch_hash: None,
        branch_label: None,
        path_hash: Some("path-hash".to_string()),
        path_label: Some("/tmp/payload".to_string()),
    }
}

/// A store with one titled session in a project, so it has a daily rollup and
/// a session rollup that both carry the project.
fn store_with_project_usage() -> Store {
    let store = Store::in_memory().expect("store");
    let source = statsai_core::SourceLocation::local_adapter(
        "codex",
        "test",
        "0",
        Path::new("/tmp/codex-sync-payload"),
        LocationOrigin::Configured,
    );
    store.upsert_source(&source).expect("source");
    let at = Utc
        .with_ymd_and_hms(2026, 7, 1, 9, 0, 0)
        .single()
        .expect("time");
    let mut event = test_store_event(&source, at, "payload-record");
    event.session.title = Some("Sync payload session".to_string());
    event.project = Some(project());
    store.insert_event(&event).expect("event");
    store
}

#[test]
fn summary_for_sync_drops_the_project_unless_included_and_record_ids_always() {
    let store = store_with_project_usage();
    let summaries = store.all_sync_rollup_summaries().expect("rollups");
    assert_eq!(summaries.len(), 1);
    let mut stored = summaries[0].clone();
    assert!(stored.project.is_some());
    stored.source.source_record_id = Some("payload-record".to_string());
    stored.parse_evidence = Some(ParseEvidence {
        event_key_version: "test.v1".to_string(),
        source_file_path_hash: Some("file-hash".to_string()),
        source_line_number: Some(7),
        source_record_id: Some("payload-record".to_string()),
        model_inferred: false,
        timestamp_inferred: false,
        account_identity_source: statsai_core::IdentitySource::UserConfigured,
    });

    for include_projects in [false, true] {
        for accepts_cache_health in [false, true] {
            let sent = summary_for_sync(stored.clone(), include_projects, accepts_cache_health);
            assert_eq!(
                sent,
                summary_for_sync_target(
                    sanitize_summary_for_sync_with_projects(stored.clone(), include_projects),
                    accepts_cache_health,
                )
            );
            assert_eq!(sent.project.is_some(), include_projects);
            assert_eq!(sent.source.source_record_id, None);
            let evidence = sent.parse_evidence.as_ref().expect("parse evidence");
            assert_eq!(evidence.source_record_id, None);
            assert_eq!(evidence.source_line_number, None);
            assert_eq!(evidence.source_file_path_hash.as_deref(), Some("file-hash"));
        }
    }
}

#[test]
fn session_rollups_lose_their_project_unless_projects_are_included() {
    let store = store_with_project_usage();
    let rollups = store.all_session_rollups().expect("session rollups");
    assert_eq!(rollups.len(), 1);
    let stored = rollups[0].clone();
    assert!(stored.project.is_some());

    let included = sanitize_session_rollup_for_sync_with_projects(stored.clone(), true);
    assert_eq!(included, sanitize_session_rollup_for_sync(stored.clone()));
    assert!(included.project.is_some());

    let excluded = sanitize_session_rollup_for_sync_with_projects(stored, false);
    assert_eq!(excluded.project, None);
    assert_eq!(
        excluded,
        statsai_core::SessionRollupV1 {
            project: None,
            ..included
        }
    );
}

fn daily_report(
    source: &statsai_core::SourceLocation,
    start: chrono::DateTime<Utc>,
    end: chrono::DateTime<Utc>,
    record_id: &str,
) -> UsageSummary {
    let mut summary = test_store_summary(source, end, 70);
    summary.summary_id = summary_id(&source.provider, &source.source_id, record_id);
    summary.source.source_kind = SourceKind::Manual;
    summary.metadata.summary_format = "manual_daily".to_string();
    summary.period_start = Some(start);
    summary.period_end = Some(end);
    summary
}

#[test]
fn daily_report_passthrough_holds_at_25_hours_and_stops_one_second_later() {
    let source = statsai_core::SourceLocation::local_adapter(
        "claude_code",
        "test",
        "0",
        Path::new("/tmp/claude-25h-passthrough"),
        LocationOrigin::Configured,
    );
    let start = Utc
        .with_ymd_and_hms(2026, 11, 1, 7, 0, 0)
        .single()
        .expect("start");
    let at_limit = start + chrono::Duration::hours(25);
    let over_limit = at_limit + chrono::Duration::seconds(1);

    assert!(
        crate::sync_payload::is_http_rollup_passthrough_summary(&daily_report(
            &source,
            start,
            at_limit,
            "daily-25h"
        )),
        "a daily report of exactly 25 hours still covers one report day"
    );
    assert!(
        !crate::sync_payload::is_http_rollup_passthrough_summary(&daily_report(
            &source,
            start,
            over_limit,
            "daily-25h-plus-1s"
        )),
        "one second past 25 hours is no longer a single daily report"
    );
}

#[test]
fn dst_spring_forward_daily_report_stays_within_the_25_hour_passthrough() {
    let source = statsai_core::SourceLocation::local_adapter(
        "claude_code",
        "test",
        "0",
        Path::new("/tmp/claude-dst-spring-passthrough"),
        LocationOrigin::Configured,
    );
    // US spring-forward 2026-03-08: local midnight to next local midnight is 23h.
    let start = Utc
        .with_ymd_and_hms(2026, 3, 8, 8, 0, 0)
        .single()
        .expect("start");
    let end = Utc
        .with_ymd_and_hms(2026, 3, 9, 6, 59, 59)
        .single()
        .expect("end");
    assert_eq!(
        end - start,
        chrono::Duration::hours(23) - chrono::Duration::seconds(1)
    );

    assert!(
        crate::sync_payload::is_http_rollup_passthrough_summary(&daily_report(
            &source,
            start,
            end,
            "daily-dst-spring"
        )),
        "a 23-hour DST day still fits the one-day passthrough window"
    );
}
