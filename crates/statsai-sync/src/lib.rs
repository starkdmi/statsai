//! Sync sink interfaces for `statsai`.

use anyhow::{bail, Context, Result};
use statsai_core::{
    SyncAck, SyncBatch, SYNC_ACK_V1_SCHEMA_VERSION, SYNC_ACK_V2_SCHEMA_VERSION,
    SYNC_ACK_V3_SCHEMA_VERSION, SYNC_ACK_V4_SCHEMA_VERSION, SYNC_ACK_V5_SCHEMA_VERSION,
    SYNC_ACK_V6_SCHEMA_VERSION, SYNC_BATCH_V1_SCHEMA_VERSION, SYNC_BATCH_V2_SCHEMA_VERSION,
    SYNC_BATCH_V3_SCHEMA_VERSION, SYNC_BATCH_V4_SCHEMA_VERSION, SYNC_BATCH_V5_SCHEMA_VERSION,
    SYNC_BATCH_V6_SCHEMA_VERSION,
};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub trait SyncSink {
    fn name(&self) -> &'static str;
    fn send(&self, batch: &SyncBatch) -> Result<()>;
}

pub struct StdoutSink;

impl SyncSink for StdoutSink {
    fn name(&self) -> &'static str {
        "stdout"
    }

    fn send(&self, batch: &SyncBatch) -> Result<()> {
        let stdout = std::io::stdout();
        let mut lock = stdout.lock();
        serde_json::to_writer_pretty(&mut lock, batch)?;
        writeln!(lock)?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct HttpSink {
    endpoint: String,
    bearer_token: Option<String>,
    timeout: Duration,
}

impl HttpSink {
    /// Creates an HTTP sync sink.
    ///
    /// # Errors
    ///
    /// Returns an error when `endpoint` is not an `http://` or `https://` URL,
    /// or when a bearer token would be sent over remote plaintext HTTP.
    pub fn new(endpoint: impl AsRef<str>, bearer_token: Option<String>) -> Result<Self> {
        let endpoint = endpoint.as_ref().trim();
        let parsed = parse_http_endpoint(endpoint)?;
        if bearer_token
            .as_deref()
            .is_some_and(|token| !token.is_empty())
            && !url_has_secure_credential_transport(&parsed)
        {
            bail!("authenticated HTTP sync requires HTTPS or an explicit loopback IP address");
        }
        Ok(Self {
            endpoint: endpoint.to_string(),
            bearer_token,
            timeout: Duration::from_secs(30),
        })
    }

    /// Sends a batch and returns the server acknowledgement.
    ///
    /// # Errors
    ///
    /// Returns an error if the endpoint rejects the batch, the connection fails,
    /// or the response is not a supported sync acknowledgement.
    pub fn send_with_ack(&self, batch: &SyncBatch) -> Result<SyncAck> {
        let request = ureq::post(&self.endpoint)
            .timeout(self.timeout)
            .set(
                "User-Agent",
                &format!("statsai/{}", env!("CARGO_PKG_VERSION")),
            )
            .set("Content-Type", "application/json")
            .set("Accept", "application/json");
        let request = if let Some(token) = self
            .bearer_token
            .as_deref()
            .filter(|token| !token.is_empty())
        {
            request.set("Authorization", &format!("Bearer {token}"))
        } else {
            request
        };
        let response = request.send_json(serde_json::to_value(batch)?);
        let response = match response {
            Ok(response) => response,
            Err(ureq::Error::Status(code, response)) => {
                let retry_after = response
                    .header("retry-after")
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(str::to_string);
                let body = statsai_core::read_http_error_body(response.into_reader());
                if let Some(detail) = unrecognized_field_detail(&body) {
                    bail!(
                        "sync endpoint returned HTTP {code}: {}",
                        statsai_core::terminal_safe(&detail)
                    );
                }
                let truncated = body.trim().chars().take(200).collect::<String>();
                bail!(
                    "sync endpoint returned HTTP {code}: {}",
                    terminal_safe_detail(&http_sync_error_detail(
                        &truncated,
                        retry_after.as_deref()
                    ))
                );
            }
            Err(error) => bail!("sync endpoint request failed: {}", error),
        };
        let encoding = response.header("Content-Encoding").map(str::to_owned);
        let ack: SyncAck = statsai_core::read_encoded_json_limited(
            response.into_reader(),
            encoding.as_deref(),
            statsai_core::JSON_RESPONSE_LIMIT_DEFAULT,
        )
        .context("parse sync ack")?;
        validate_sync_ack(batch, &ack)?;
        Ok(ack)
    }
}

/// Validates that bearer credentials can be sent to an HTTP endpoint safely.
///
/// # Errors
///
/// Returns an error unless the endpoint uses HTTPS or a numeric loopback IP
/// address over HTTP.
pub fn validate_authenticated_http_endpoint(endpoint: &str) -> Result<()> {
    let parsed = parse_http_endpoint(endpoint.trim())?;
    if !url_has_secure_credential_transport(&parsed) {
        bail!("authenticated HTTP sync requires HTTPS or an explicit loopback IP address");
    }
    Ok(())
}

fn parse_http_endpoint(endpoint: &str) -> Result<url::Url> {
    let parsed = url::Url::parse(endpoint).context("parse HTTP sync endpoint")?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        bail!("http sink supports http:// and https:// endpoints only");
    }
    Ok(parsed)
}

fn url_has_secure_credential_transport(url: &url::Url) -> bool {
    url.scheme() == "https"
        || (url.scheme() == "http"
            && url.host().is_some_and(|host| match host {
                url::Host::Ipv4(address) => address.is_loopback(),
                url::Host::Ipv6(address) => address.is_loopback(),
                url::Host::Domain(_) => false,
            }))
}

impl SyncSink for HttpSink {
    fn name(&self) -> &'static str {
        "http"
    }

    fn send(&self, batch: &SyncBatch) -> Result<()> {
        self.send_with_ack(batch)?;
        Ok(())
    }
}

/// Surfaces `Retry-After` on non-JSON 429s without rewriting a JSON body.
///
/// JSON rate-limit replies already carry `retryAfterSeconds`, and appending
/// after that body would break `parse_http_sync_error`. A plain-text 429 from
/// the infrastructure in front of the worker has no such field, so the header
/// is echoed where the retry reader can find it.
fn http_sync_error_detail(body: &str, retry_after: Option<&str>) -> String {
    if serde_json::from_str::<serde_json::Value>(body).is_ok() {
        return body.to_string();
    }
    let Some(retry_after) = retry_after else {
        return body.to_string();
    };
    if body.to_ascii_lowercase().contains("retry-after:") {
        return body.to_string();
    }
    if body.is_empty() {
        format!("(Retry-After: {retry_after})")
    } else {
        format!("{body} (Retry-After: {retry_after})")
    }
}

/// Escapes an error detail for display without breaking a JSON body that
/// `parse_http_sync_error` reads back for the 413 and 429 retry paths.
fn terminal_safe_detail(detail: &str) -> std::borrow::Cow<'_, str> {
    if serde_json::from_str::<serde_json::Value>(detail).is_ok() {
        statsai_core::terminal_safe_json(detail)
    } else {
        statsai_core::terminal_safe(detail)
    }
}

/// Renders a refused batch field into an actionable message.
///
/// The endpoint refuses any record carrying a field it does not recognize. That
/// happens for two reasons worth telling apart: a collector sending data the
/// contract excludes, and a collector newer than the deployment it syncs to.
/// Only the field name crosses the wire, never its value.
fn unrecognized_field_detail(body: &str) -> Option<String> {
    let parsed = serde_json::from_str::<serde_json::Value>(body).ok()?;
    let first = parsed.get("rejected")?.as_array()?.first()?;
    let field = first
        .get("reason")?
        .as_str()?
        .strip_prefix("unknown_field:")?;
    let kind = first
        .get("kind")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("record");
    Some(format!(
        "endpoint does not recognize `{field}` on {kind}. \
         Deploy the API before upgrading collectors, or stop sending the field."
    ))
}

fn validate_sync_ack(batch: &SyncBatch, ack: &SyncAck) -> Result<()> {
    let expected_ack_schema = match batch.schema_version.as_str() {
        SYNC_BATCH_V1_SCHEMA_VERSION => SYNC_ACK_V1_SCHEMA_VERSION,
        SYNC_BATCH_V2_SCHEMA_VERSION => SYNC_ACK_V2_SCHEMA_VERSION,
        SYNC_BATCH_V3_SCHEMA_VERSION => SYNC_ACK_V3_SCHEMA_VERSION,
        SYNC_BATCH_V4_SCHEMA_VERSION => SYNC_ACK_V4_SCHEMA_VERSION,
        SYNC_BATCH_V5_SCHEMA_VERSION => SYNC_ACK_V5_SCHEMA_VERSION,
        SYNC_BATCH_V6_SCHEMA_VERSION => SYNC_ACK_V6_SCHEMA_VERSION,
        other => bail!("unsupported sync batch schema {other}"),
    };
    if ack.schema_version != expected_ack_schema {
        bail!(
            "sync ack schema mismatch: batch {} requires {}, got {}",
            batch.schema_version,
            expected_ack_schema,
            statsai_core::terminal_safe(&ack.schema_version)
        );
    }
    if ack.batch_id != batch.batch_id {
        bail!(
            "sync ack batch_id mismatch: expected {}, got {}",
            batch.batch_id,
            statsai_core::terminal_safe(&ack.batch_id)
        );
    }
    if !ack.rejected.is_empty() {
        let rejected = &ack.rejected[0];
        bail!(
            "sync ack rejected {} record(s); first rejection kind={} id={} reason={}",
            ack.rejected.len(),
            statsai_core::terminal_safe(&rejected.kind),
            statsai_core::terminal_safe(rejected.id.as_deref().unwrap_or("unknown")),
            statsai_core::terminal_safe(&rejected.reason)
        );
    }

    validate_sync_ack_counts(
        "sources",
        batch.sources.len() as u64,
        ack.accepted.sources,
        ack.duplicates.sources,
    )?;
    validate_sync_ack_counts(
        "accounts",
        batch.accounts.len() as u64,
        ack.accepted.accounts,
        ack.duplicates.accounts,
    )?;
    validate_sync_ack_counts(
        "source_account_assignments",
        batch.source_account_assignments.len() as u64,
        ack.accepted.source_account_assignments,
        ack.duplicates.source_account_assignments,
    )?;
    validate_sync_ack_counts(
        "subscriptions",
        batch.subscriptions.len() as u64,
        ack.accepted.subscriptions,
        ack.duplicates.subscriptions,
    )?;
    validate_sync_ack_counts(
        "account_plan_observations",
        batch.account_plan_observations.len() as u64,
        ack.accepted.account_plan_observations,
        ack.duplicates.account_plan_observations,
    )?;
    validate_sync_ack_counts(
        "account_evidence_summaries",
        batch.account_evidence_summaries.len() as u64,
        ack.accepted.account_evidence_summaries,
        ack.duplicates.account_evidence_summaries,
    )?;
    validate_sync_ack_counts(
        "quota_cycle_contributions",
        batch.quota_cycle_contributions.len() as u64,
        ack.accepted.quota_cycle_contributions,
        ack.duplicates.quota_cycle_contributions,
    )?;
    validate_sync_ack_counts(
        "events",
        batch.events.len() as u64,
        ack.accepted.events,
        ack.duplicates.events,
    )?;
    validate_sync_ack_counts(
        "summaries",
        batch.summaries.len() as u64,
        ack.accepted.summaries,
        ack.duplicates.summaries,
    )?;
    validate_sync_ack_counts(
        "task_buckets",
        batch.task_buckets.len() as u64,
        ack.accepted.task_buckets,
        ack.duplicates.task_buckets,
    )?;
    validate_sync_ack_counts(
        "task_verifications",
        batch.task_verifications.len() as u64,
        ack.accepted.task_verifications,
        ack.duplicates.task_verifications,
    )?;
    validate_sync_ack_counts(
        "code_change_metrics",
        batch.code_change_metrics.len() as u64,
        ack.accepted.code_change_metrics,
        ack.duplicates.code_change_metrics,
    )?;
    validate_sync_ack_counts(
        "quota_cycle_contributions",
        batch.quota_cycle_contributions.len() as u64,
        ack.accepted.quota_cycle_contributions,
        ack.duplicates.quota_cycle_contributions,
    )?;
    validate_sync_ack_counts(
        "account_plan_observations",
        batch.account_plan_observations.len() as u64,
        ack.accepted.account_plan_observations,
        ack.duplicates.account_plan_observations,
    )?;
    validate_sync_ack_counts(
        "account_evidence_summaries",
        batch.account_evidence_summaries.len() as u64,
        ack.accepted.account_evidence_summaries,
        ack.duplicates.account_evidence_summaries,
    )?;
    validate_sync_ack_counts(
        "activity_rollups",
        batch.activity_rollups.len() as u64,
        ack.accepted.activity_rollups,
        ack.duplicates.activity_rollups,
    )?;
    validate_sync_ack_counts(
        "activity_coverage",
        batch.activity_coverage.len() as u64,
        ack.accepted.activity_coverage,
        ack.duplicates.activity_coverage,
    )?;
    validate_sync_ack_counts(
        "sessions",
        batch.sessions.len() as u64,
        ack.accepted.sessions,
        ack.duplicates.sessions,
    )?;
    Ok(())
}

fn validate_sync_ack_counts(
    label: &str,
    submitted: u64,
    accepted: u64,
    duplicates: u64,
) -> Result<()> {
    let total = accepted
        .checked_add(duplicates)
        .context("sync ack count overflow")?;
    if total != submitted {
        bail!(
            "sync ack {} count mismatch: submitted {}, accepted {}, duplicates {}",
            label,
            submitted,
            accepted,
            duplicates
        );
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct FileSink {
    path: PathBuf,
}

impl FileSink {
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl SyncSink for FileSink {
    fn name(&self) -> &'static str {
        "file"
    }

    fn send(&self, batch: &SyncBatch) -> Result<()> {
        write_json_atomically(&self.path, batch)
    }
}

fn write_json_atomically(path: &Path, value: &impl serde::Serialize) -> Result<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;

    let mut temp = tempfile::Builder::new()
        .prefix(".statsai-sync-")
        .tempfile_in(parent)
        .with_context(|| format!("create temporary sync file in {}", parent.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        temp.as_file()
            .set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    serde_json::to_writer_pretty(temp.as_file_mut(), value)
        .with_context(|| format!("serialize {}", path.display()))?;
    temp.as_file_mut().flush()?;
    temp.as_file().sync_all()?;
    temp.persist(path)
        .map_err(|error| error.error)
        .with_context(|| format!("replace {}", path.display()))?;

    #[cfg(unix)]
    std::fs::File::open(parent)?.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use statsai_core::{SyncBatch, SYNC_ACK_SCHEMA_VERSION, SYNC_BATCH_SCHEMA_VERSION};
    use std::io::Write;
    use std::sync::mpsc;
    use tiny_http::{Header, Method, Response, Server};

    #[test]
    fn unrecognized_field_refusals_name_the_field_and_the_remedy() {
        let detail = unrecognized_field_detail(
            r#"{"error":"invalid_sync_batch","rejected":[{"kind":"quota_cycle_contributions","id":"quota_cycle_aaaa","reason":"unknown_field:has_schedule_overlap"}]}"#,
        )
        .expect("refusal detail");
        assert!(detail.contains("has_schedule_overlap"));
        assert!(detail.contains("quota_cycle_contributions"));
        assert!(detail.contains("Deploy the API before upgrading collectors"));

        let nested = unrecognized_field_detail(
            r#"{"error":"invalid_sync_batch","rejected":[{"kind":"quota_cycle_contributions","id":null,"reason":"unknown_field:boundary_slices.working_directory"}]}"#,
        )
        .expect("nested refusal detail");
        assert!(nested.contains("boundary_slices.working_directory"));

        // Anything that is not a field refusal falls back to the raw body.
        assert!(unrecognized_field_detail(r#"{"error":"invalid_sync_batch"}"#).is_none());
        assert!(unrecognized_field_detail(
            r#"{"rejected":[{"kind":"events","id":null,"reason":"raw_event_cloud_sync_disabled"}]}"#
        )
        .is_none());
        assert!(unrecognized_field_detail("upstream timeout").is_none());
    }

    fn empty_batch() -> SyncBatch {
        SyncBatch {
            schema_version: SYNC_BATCH_SCHEMA_VERSION.to_string(),
            batch_id: "batch_1".to_string(),
            device_id: "device".to_string(),
            sources: Vec::new(),
            accounts: Vec::new(),
            source_account_assignments: Vec::new(),
            subscriptions: Vec::new(),
            account_plan_observations: Vec::new(),
            account_evidence_summaries: Vec::new(),
            activity_rollups: Vec::new(),
            activity_coverage: Vec::new(),
            sessions: Vec::new(),
            events: Vec::new(),
            summaries: Vec::new(),
            task_buckets: Vec::new(),
            task_verifications: Vec::new(),
            code_change_metrics: Vec::new(),
            quota_cycle_contributions: Vec::new(),
            authoritative_snapshot: None,
            created_at: Utc::now(),
        }
    }

    #[test]
    fn file_sink_atomically_replaces_json() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("batch.json");
        std::fs::write(&path, "stale partial data").expect("seed destination");
        let sink = FileSink::new(path.clone());
        sink.send(&empty_batch()).expect("write");

        let content = std::fs::read_to_string(&path).expect("read");
        assert!(content.contains("batch_1"));
        assert!(content.contains("device"));
        assert!(!content.contains("stale partial data"));
        assert_eq!(
            std::fs::read_dir(dir.path())
                .expect("read output directory")
                .count(),
            1
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path)
                    .expect("sync file metadata")
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }
    }

    #[test]
    fn atomic_json_write_preserves_destination_when_serialization_fails() {
        struct FailingSerialize;

        impl serde::Serialize for FailingSerialize {
            fn serialize<S>(&self, _serializer: S) -> std::result::Result<S::Ok, S::Error>
            where
                S: serde::Serializer,
            {
                Err(serde::ser::Error::custom("forced serialization failure"))
            }
        }

        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("batch.json");
        std::fs::write(&path, "complete previous batch").expect("seed destination");

        write_json_atomically(&path, &FailingSerialize).expect_err("serialization should fail");

        assert_eq!(
            std::fs::read_to_string(&path).expect("read destination"),
            "complete previous batch"
        );
        assert_eq!(
            std::fs::read_dir(dir.path())
                .expect("read output directory")
                .count(),
            1
        );
    }

    #[test]
    fn http_sink_posts_sync_batch_with_bearer_token() {
        let server = Server::http("127.0.0.1:0").expect("server");
        let endpoint = format!("http://{}/v1/sync/batches", server.server_addr());
        let (tx, rx) = mpsc::channel();
        let handle = std::thread::spawn(move || {
            let mut request = server.recv().expect("request");
            assert_eq!(request.method(), &Method::Post);
            assert_eq!(request.url(), "/v1/sync/batches");
            let auth = request
                .headers()
                .iter()
                .find(|header| header.field.equiv("Authorization"))
                .map(|header| header.value.as_str().to_string());
            let content_type = request
                .headers()
                .iter()
                .find(|header| header.field.equiv("Content-Type"))
                .map(|header| header.value.as_str().to_string());
            let mut body = String::new();
            request.as_reader().read_to_string(&mut body).expect("body");
            tx.send((auth, content_type, body)).expect("send body");
            let response = Response::from_string(test_ack_json("batch_1", 0, 0, Vec::new()))
                .with_header(Header::from_bytes("content-type", "application/json").unwrap());
            request.respond(response).expect("respond");
        });

        let sink = HttpSink::new(endpoint, Some("token_123".to_string())).expect("sink");
        sink.send(&empty_batch()).expect("send");
        handle.join().expect("server thread");
        let (auth, content_type, body) = rx.recv().expect("request body");
        assert_eq!(auth.as_deref(), Some("Bearer token_123"));
        assert_eq!(content_type.as_deref(), Some("application/json"));
        assert!(body.contains("\"schema_version\":\"sync_batch.v6\""));
        assert!(body.contains("\"batch_id\":\"batch_1\""));
    }

    #[test]
    fn http_sink_rejects_non_success_status() {
        let server = Server::http("127.0.0.1:0").expect("server");
        let endpoint = format!("http://{}/v1/sync/batches", server.server_addr());
        let handle = std::thread::spawn(move || {
            let request = server.recv().expect("request");
            request
                .respond(Response::from_string("nope").with_status_code(500))
                .expect("respond");
        });

        let sink = HttpSink::new(endpoint, None).expect("sink");
        let error = sink.send(&empty_batch()).expect_err("500 should fail");
        handle.join().expect("server thread");
        assert!(error.to_string().contains("HTTP 500"));
    }

    #[test]
    fn http_sink_escapes_terminal_controls_in_an_error_body() {
        let server = Server::http("127.0.0.1:0").expect("server");
        let endpoint = format!("http://{}/v1/sync/batches", server.server_addr());
        let handle = std::thread::spawn(move || {
            let request = server.recv().expect("request");
            request
                .respond(Response::from_string("bad\u{1b}[2Jgateway\rok").with_status_code(502))
                .expect("respond");
        });

        let sink = HttpSink::new(endpoint, None).expect("sink");
        let error = sink.send(&empty_batch()).expect_err("502 should fail");
        handle.join().expect("server thread");
        let message = error.to_string();
        assert!(
            message.ends_with("HTTP 502: bad\\u{1b}[2Jgateway\\u{d}ok"),
            "{message}"
        );
    }

    #[test]
    fn http_sink_keeps_an_escaped_json_error_body_parseable() {
        let server = Server::http("127.0.0.1:0").expect("server");
        let endpoint = format!("http://{}/v1/sync/batches", server.server_addr());
        let body = "{\"error\":\"payload too large\u{85}\",\"retryAfterSeconds\":5}";
        let handle = std::thread::spawn(move || {
            let request = server.recv().expect("request");
            request
                .respond(Response::from_string(body).with_status_code(413))
                .expect("respond");
        });

        let sink = HttpSink::new(endpoint, None).expect("sink");
        let error = sink.send(&empty_batch()).expect_err("413 should fail");
        handle.join().expect("server thread");
        let message = error.to_string();
        let detail = message
            .strip_prefix("sync endpoint returned HTTP 413:")
            .expect("status prefix");
        assert!(!detail.contains('\u{85}'), "{message}");
        let parsed: serde_json::Value = serde_json::from_str(detail.trim()).expect("JSON body");
        assert_eq!(parsed["error"], "payload too large\u{85}");
        assert_eq!(parsed["retryAfterSeconds"], 5);
    }

    #[test]
    fn http_sink_preserves_json_rate_limit_body() {
        let server = Server::http("127.0.0.1:0").expect("server");
        let endpoint = format!("http://{}/v1/sync/batches", server.server_addr());
        let handle = std::thread::spawn(move || {
            let request = server.recv().expect("request");
            let response =
                Response::from_string(r#"{"error":"rate_limited","retryAfterSeconds":60}"#)
                    .with_status_code(429)
                    .with_header(Header::from_bytes("retry-after", "60").unwrap());
            request.respond(response).expect("respond");
        });

        let sink = HttpSink::new(endpoint, None).expect("sink");
        let error = sink.send(&empty_batch()).expect_err("429 should fail");
        handle.join().expect("server thread");
        let message = error.to_string();
        assert!(message.contains("HTTP 429"));
        assert!(message.contains(r#""retryAfterSeconds":60"#));
        assert!(
            !message.to_ascii_lowercase().contains("retry-after:"),
            "JSON bodies must stay parseable: {message}"
        );
    }

    #[test]
    fn http_sink_echoes_retry_after_on_plain_429() {
        let server = Server::http("127.0.0.1:0").expect("server");
        let endpoint = format!("http://{}/v1/sync/batches", server.server_addr());
        let handle = std::thread::spawn(move || {
            let request = server.recv().expect("request");
            let response = Response::from_string("Too Many Requests")
                .with_status_code(429)
                .with_header(Header::from_bytes("retry-after", "45").unwrap());
            request.respond(response).expect("respond");
        });

        let sink = HttpSink::new(endpoint, None).expect("sink");
        let error = sink.send(&empty_batch()).expect_err("429 should fail");
        handle.join().expect("server thread");
        let message = error.to_string();
        assert!(message.contains("HTTP 429"));
        assert!(message.contains("Retry-After: 45"));
    }

    #[test]
    fn http_sync_error_detail_leaves_json_alone() {
        assert_eq!(
            http_sync_error_detail(
                r#"{"error":"rate_limited","retryAfterSeconds":60}"#,
                Some("60")
            ),
            r#"{"error":"rate_limited","retryAfterSeconds":60}"#
        );
        assert_eq!(
            http_sync_error_detail("Too Many Requests", Some("45")),
            "Too Many Requests (Retry-After: 45)"
        );
        assert_eq!(http_sync_error_detail("", Some("30")), "(Retry-After: 30)");
    }

    #[test]
    fn http_sink_rejects_ack_with_wrong_batch_id() {
        let server = Server::http("127.0.0.1:0").expect("server");
        let endpoint = format!("http://{}/v1/sync/batches", server.server_addr());
        let handle = std::thread::spawn(move || {
            let request = server.recv().expect("request");
            let response = Response::from_string(test_ack_json("batch_other", 0, 0, Vec::new()))
                .with_header(Header::from_bytes("content-type", "application/json").unwrap());
            request.respond(response).expect("respond");
        });

        let sink = HttpSink::new(endpoint, None).expect("sink");
        let error = sink
            .send(&empty_batch())
            .expect_err("ack mismatch should fail");
        handle.join().expect("server thread");
        assert!(error.to_string().contains("batch_id mismatch"));
    }

    #[test]
    fn http_sink_rejects_ack_with_rejected_records() {
        let server = Server::http("127.0.0.1:0").expect("server");
        let endpoint = format!("http://{}/v1/sync/batches", server.server_addr());
        let handle = std::thread::spawn(move || {
            let request = server.recv().expect("request");
            let response = Response::from_string(test_ack_json(
                "batch_1",
                0,
                0,
                vec![r#"{"kind":"event","id":"event-1","reason":"invalid"}"#.to_string()],
            ))
            .with_header(Header::from_bytes("content-type", "application/json").unwrap());
            request.respond(response).expect("respond");
        });

        let sink = HttpSink::new(endpoint, None).expect("sink");
        let error = sink
            .send(&empty_batch())
            .expect_err("rejected ack should fail");
        handle.join().expect("server thread");
        assert!(error.to_string().contains("rejected 1 record"));
    }

    #[test]
    fn http_sink_rejects_ack_with_incomplete_counts() {
        let server = Server::http("127.0.0.1:0").expect("server");
        let endpoint = format!("http://{}/v1/sync/batches", server.server_addr());
        let handle = std::thread::spawn(move || {
            let request = server.recv().expect("request");
            let response = Response::from_string(test_ack_json("batch_1", 0, 0, Vec::new()))
                .with_header(Header::from_bytes("content-type", "application/json").unwrap());
            request.respond(response).expect("respond");
        });

        let sink = HttpSink::new(endpoint, None).expect("sink");
        let batch = SyncBatch {
            events: vec![empty_batch_event()],
            ..empty_batch()
        };
        let error = sink
            .send(&batch)
            .expect_err("incomplete counts should fail");
        handle.join().expect("server thread");
        assert!(error.to_string().contains("events count mismatch"));
    }

    #[test]
    fn sync_ack_schema_must_match_batch_schema() {
        let mut batch = empty_batch();
        let mut ack: SyncAck = serde_json::from_str(&test_ack_json_with_schema(
            SYNC_ACK_V1_SCHEMA_VERSION,
            "batch_1",
            0,
            0,
            Vec::new(),
        ))
        .expect("v1 ack");

        let error = validate_sync_ack(&batch, &ack).expect_err("v6 batch with v1 ack");
        assert!(error.to_string().contains("requires sync_ack.v6"));

        batch.schema_version = SYNC_BATCH_V1_SCHEMA_VERSION.to_string();
        ack.schema_version = SYNC_ACK_V2_SCHEMA_VERSION.to_string();
        let error = validate_sync_ack(&batch, &ack).expect_err("v1 batch with v2 ack");
        assert!(error.to_string().contains("requires sync_ack.v1"));

        ack.schema_version = SYNC_ACK_V1_SCHEMA_VERSION.to_string();
        validate_sync_ack(&batch, &ack).expect("matching v1 schemas");

        batch.schema_version = SYNC_BATCH_V3_SCHEMA_VERSION.to_string();
        ack.schema_version = SYNC_ACK_V3_SCHEMA_VERSION.to_string();
        validate_sync_ack(&batch, &ack).expect("matching v3 schemas");

        batch.schema_version = SYNC_BATCH_V4_SCHEMA_VERSION.to_string();
        ack.schema_version = SYNC_ACK_V4_SCHEMA_VERSION.to_string();
        validate_sync_ack(&batch, &ack).expect("matching v4 schemas");

        batch.schema_version = SYNC_BATCH_V5_SCHEMA_VERSION.to_string();
        ack.schema_version = SYNC_ACK_V5_SCHEMA_VERSION.to_string();
        validate_sync_ack(&batch, &ack).expect("matching v5 schemas");

        batch.schema_version = SYNC_BATCH_V6_SCHEMA_VERSION.to_string();
        ack.schema_version = SYNC_ACK_V6_SCHEMA_VERSION.to_string();
        validate_sync_ack(&batch, &ack).expect("matching v6 schemas");
    }

    #[test]
    fn sync_ack_errors_escape_terminal_controls_from_the_endpoint() {
        let batch = empty_batch();
        let mut ack: SyncAck =
            serde_json::from_str(&test_ack_json("batch_1", 0, 0, Vec::new())).expect("ack");

        ack.schema_version = "sync_ack.v9\u{1b}[2J".to_string();
        let error = validate_sync_ack(&batch, &ack).expect_err("wrong schema");
        assert!(
            error.to_string().ends_with("got sync_ack.v9\\u{1b}[2J"),
            "{error}"
        );

        ack.schema_version = SYNC_ACK_SCHEMA_VERSION.to_string();
        ack.batch_id = "other\u{9b}31m".to_string();
        let error = validate_sync_ack(&batch, &ack).expect_err("wrong batch");
        assert!(
            error.to_string().ends_with("got other\\u{9b}31m"),
            "{error}"
        );

        ack.batch_id = "batch_1".to_string();
        ack.rejected = vec![statsai_core::SyncRejectedRecord {
            kind: "events\u{202e}".to_string(),
            id: Some("id\r".to_string()),
            reason: "bad\u{1b}]8;;x\u{7}".to_string(),
        }];
        let error = validate_sync_ack(&batch, &ack).expect_err("rejected record");
        let message = error.to_string();
        assert!(
            message.ends_with("kind=events\\u{202e} id=id\\u{d} reason=bad\\u{1b}]8;;x\\u{7}"),
            "{message}"
        );
        assert!(!message.chars().any(char::is_control), "{message}");
    }

    #[test]
    fn sync_ack_must_account_for_activity_collections() {
        let batch = SyncBatch {
            activity_coverage: vec![statsai_core::ActivityCoverageV1 {
                schema_version: statsai_core::ACTIVITY_COVERAGE_SCHEMA_VERSION.to_string(),
                coverage_id: "activity-coverage-1".to_string(),
                device_id: "device".to_string(),
                source_id: statsai_core::SourceId("source_1".to_string()),
                provider: "codex".to_string(),
                day: "2026-06-20".to_string(),
                day_end: "2026-06-20".to_string(),
                kind: statsai_core::ActivityKind::Tool,
                level: statsai_core::ActivityCoverageLevel::Complete,
                evidence: "codex-native-items".to_string(),
                parser_revision: statsai_core::ACTIVITY_PARSER_REVISION.to_string(),
            }],
            ..empty_batch()
        };
        let mut ack: SyncAck =
            serde_json::from_str(&test_ack_json("batch_1", 0, 0, Vec::new())).expect("ack");

        let error = validate_sync_ack(&batch, &ack).expect_err("coverage missing from the ack");
        assert!(
            error
                .to_string()
                .contains("activity_coverage count mismatch"),
            "{error}"
        );

        ack.accepted.activity_coverage = 1;
        validate_sync_ack(&batch, &ack).expect("coverage accounted for");

        ack.accepted.activity_rollups = 1;
        let error = validate_sync_ack(&batch, &ack).expect_err("rollups the batch did not carry");
        assert!(
            error
                .to_string()
                .contains("activity_rollups count mismatch"),
            "{error}"
        );
    }

    #[test]
    fn http_sink_rejects_non_http_url() {
        let error =
            HttpSink::new("ftp://example.com/v1/sync/batches", None).expect_err("bad scheme");
        assert!(error.to_string().contains("http://"));
    }

    #[test]
    fn authenticated_http_sink_allows_only_explicit_loopback_plaintext() {
        for endpoint in [
            "http://127.0.0.1:8787/v1/sync/batches",
            "http://127.42.0.1/v1/sync/batches",
            "http://[::1]:8787/v1/sync/batches",
        ] {
            HttpSink::new(endpoint, Some("token".to_string())).expect("loopback HTTP");
        }

        for endpoint in [
            "http://example.com/v1/sync/batches",
            "http://localhost:8787/v1/sync/batches",
            "http://127.0.0.1.attacker.example/v1/sync/batches",
            "http://127.0.0.1@attacker.example/v1/sync/batches",
        ] {
            let error = HttpSink::new(endpoint, Some("token".to_string()))
                .expect_err("remote plaintext must fail");
            assert!(error.to_string().contains("requires HTTPS"));
        }

        HttpSink::new("http://example.com/v1/sync/batches", None)
            .expect("unauthenticated remote HTTP remains supported");
        HttpSink::new(
            "https://example.com/v1/sync/batches",
            Some("token".to_string()),
        )
        .expect("authenticated HTTPS");

        validate_authenticated_http_endpoint("https://example.com/api/sync/batches")
            .expect("HTTPS endpoint");
        validate_authenticated_http_endpoint("http://[::1]:8787/api/sync/batches")
            .expect("loopback endpoint");
        validate_authenticated_http_endpoint("http://example.com/api/sync/batches")
            .expect_err("remote plaintext endpoint");
    }

    fn empty_batch_event() -> statsai_core::UsageEvent {
        statsai_core::UsageEvent {
            schema_version: statsai_core::USAGE_EVENT_SCHEMA_VERSION.to_string(),
            event_id: statsai_core::EventId("event_1".to_string()),
            device_id: "device".to_string(),
            provider: "codex".to_string(),
            source_id: statsai_core::SourceId("source_1".to_string()),
            provider_account_id: None,
            subscription_id: None,
            source: statsai_core::EventSource {
                adapter_id: "test".to_string(),
                adapter_version: "0".to_string(),
                source_kind: statsai_core::SourceKind::LocalAdapter,
                location_origin: Some(statsai_core::LocationOrigin::Configured),
                source_type: "jsonl".to_string(),
                source_path_hash: None,
                source_record_id: Some("record_1".to_string()),
                parse_confidence: statsai_core::Confidence::High,
            },
            session: statsai_core::SessionInfo {
                session_id: "session_1".to_string(),
                local_session_id_hash: None,
                title: None,
                started_at: Utc::now(),
                ended_at: None,
                duration_seconds: None,
                turn_started_at: None,
            },
            model: None,
            usage: statsai_core::UsageCounts::default(),
            runtime: None,
            cost: statsai_core::CostInfo {
                currency: "USD".to_string(),
                estimated_api_equivalent_usd: None,
                provider_reported_usd: None,
                estimated_api_equivalent_micro_usd: None,
                provider_reported_micro_usd: None,
                pricing_source: None,
                pricing_version: None,
                confidence: statsai_core::Confidence::Low,
            },
            parse_evidence: None,
            project: None,
            git: None,
            privacy: statsai_core::PrivacyInfo {
                mode: statsai_core::PrivacyMode::MetadataOnly,
                contains_prompt_text: false,
                contains_response_text: false,
                contains_file_paths: false,
            },
            created_at: Utc::now(),
            imported_at: Utc::now(),
            context: None,
        }
    }

    fn test_ack_json(
        batch_id: &str,
        accepted_events: u64,
        duplicate_events: u64,
        rejected: Vec<String>,
    ) -> String {
        test_ack_json_with_schema(
            SYNC_ACK_SCHEMA_VERSION,
            batch_id,
            accepted_events,
            duplicate_events,
            rejected,
        )
    }

    #[test]
    fn http_sink_rejects_an_oversized_ack_before_it_can_be_applied() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let address = listener.local_addr().expect("addr");
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            read_http_request(&mut stream);
            let length = statsai_core::JSON_RESPONSE_LIMIT_DEFAULT + 1;
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
            );
            if stream.write_all(header.as_bytes()).is_err() {
                return;
            }
            let chunk = vec![b'x'; 64 * 1024];
            let mut sent = 0_usize;
            while sent < length {
                let count = (length - sent).min(chunk.len());
                if stream.write_all(&chunk[..count]).is_err() {
                    return;
                }
                sent += count;
            }
        });
        let sink = HttpSink::new(format!("http://{address}/v1/sync/batches"), None).expect("sink");
        let error = sink
            .send_with_ack(&empty_batch())
            .expect_err("oversized ack");
        let message = format!("{error:#}");
        assert!(message.contains("byte limit"), "{message}");
    }

    #[test]
    fn http_sink_rejects_malformed_json_without_accepting_the_batch() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let address = listener.local_addr().expect("addr");
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            read_http_request(&mut stream);
            let _ = stream.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 1\r\nConnection: close\r\n\r\n{",
            );
        });
        let sink = HttpSink::new(format!("http://{address}/v1/sync/batches"), None).expect("sink");
        let error = sink
            .send_with_ack(&empty_batch())
            .expect_err("malformed ack");
        assert!(format!("{error:#}").contains("parse sync ack"), "{error:#}");
    }

    fn read_http_request(stream: &mut std::net::TcpStream) {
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

    fn test_ack_json_with_schema(
        schema_version: &str,
        batch_id: &str,
        accepted_events: u64,
        duplicate_events: u64,
        rejected: Vec<String>,
    ) -> String {
        let rejected = if rejected.is_empty() {
            "[]".to_string()
        } else {
            format!("[{}]", rejected.join(","))
        };
        format!(
            r#"{{
              "schema_version":"{schema_version}",
              "batch_id":"{batch_id}",
              "accepted":{{"sources":0,"accounts":0,"source_account_assignments":0,"subscriptions":0,"events":{accepted_events},"summaries":0}},
              "duplicates":{{"sources":0,"accounts":0,"source_account_assignments":0,"subscriptions":0,"events":{duplicate_events},"summaries":0}},
              "rejected":{rejected}
            }}"#
        )
    }
}
