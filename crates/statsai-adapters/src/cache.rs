use crate::{
    ScanCandidateFile, ANTIGRAVITY_PROVIDER, CLAUDE_CODE_PROVIDER, CODEX_PROVIDER,
    GROK_BUILD_PROVIDER, OPENCODE_PROVIDER,
};
use statsai_core::{canonical_display, hash_text, SourceLocation};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub(crate) const SCAN_CACHE_SIGNATURE_VERSION: &str = "scan-cache.v1";
// Invalidate unchanged-file scan cache entries whenever provider parsing semantics change,
// so historical sessions get rescanned for runtime, pricing, and project context updates.
// activity-invocations.v34: Codex usage skips repeated token_count totals and
// counts token_usage_record lines, including compaction, instead of the
// token_count each one pairs with.
// session-metadata.v35: Codex events carry thread names, sub-agents their
// parent's name, and turns without a reported duration end at their last work.
// session-metadata.v36: sub-agents report the parent they borrow a name from,
// so the name is joined when the session is built.
// call-context.v38: turn events list their model calls, with request starts,
// compaction boundaries, and each call's model, for the prompt-cache report.
// branch-label.v39: turn_context lines keep the branch session_meta recorded
// instead of taking the checkout's HEAD at scan time.
// quota-status.v40: quota observations keep the limit type Codex writes as
// `rate_limit_reached_type`.
pub(crate) const CODEX_SCAN_CACHE_PARSER_REVISION: &str = "quota-status.v40";
// session-metadata.v30: Claude user-message counts include only typed prompts,
// not tool results, meta lines, or compaction summaries. (v29: events carry the
// session's custom or AI title and the prompt that started their turn.)
// call-context.v31: events record their request start, sub-agent, and
// compaction boundary for the prompt-cache report.
// branch-label.v32: lines without a gitBranch leave the branch unset instead of
// taking the checkout's HEAD at scan time, and archived conversations carry the
// branch their lines record.
pub(crate) const CLAUDE_SCAN_CACHE_PARSER_REVISION: &str = "branch-label.v32";
// session-metadata.v21: events carry each session's user and assistant message
// counts. (v20: session rows report their message count as requests and are
// priced per message, so long-context tiers stop being decided session-wide.)
// branch-label.v22: OpenCode records no branch, so sessions leave it unset
// instead of taking the checkout's HEAD at scan time.
pub(crate) const OPENCODE_SCAN_CACHE_PARSER_REVISION: &str = "branch-label.v22";
// Revisit Grok sessions whose Fast request was left unpriced because modelsUsed
// also retained a selected standard model that made no inference.
// branch-label.v24: sessions without a head_branch leave the branch unset
// instead of taking the checkout's HEAD at scan time, and archived
// conversations carry the branch and remote their summary records.
pub(crate) const GROK_BUILD_SCAN_CACHE_PARSER_REVISION: &str = "branch-label.v24";
pub(crate) const ANTIGRAVITY_SCAN_CACHE_PARSER_REVISION: &str = "conversation-sqlite.v1";

pub(crate) fn scan_candidate(
    path: PathBuf,
    dependency_signature: Option<&str>,
    cache_namespaces: &ScanCacheNamespaces,
) -> ScanCandidateFile {
    scan_candidate_with_compatible_dependencies(path, dependency_signature, &[], cache_namespaces)
}

pub(crate) fn scan_candidate_with_compatible_dependencies(
    path: PathBuf,
    dependency_signature: Option<&str>,
    compatible_dependency_signatures: &[String],
    cache_namespaces: &ScanCacheNamespaces,
) -> ScanCandidateFile {
    let cache_key = canonical_display(&path);
    // A compressed `.jsonl` is signed by the file that holds its lines, so
    // compressing it reads as a change to the same file.
    let file_signature = file_metadata_signature(&crate::compressed::readable_jsonl_path(&path));
    let cache_signature = build_scan_cache_signature(
        &cache_namespaces.current,
        &file_signature,
        dependency_signature,
    );
    let mut compatible_cache_signatures = Vec::new();
    for dependency in compatible_dependency_signatures {
        push_compatible_cache_signature(
            &mut compatible_cache_signatures,
            &cache_signature,
            build_scan_cache_signature(
                &cache_namespaces.current,
                &file_signature,
                Some(dependency.as_str()),
            ),
        );
    }
    for namespace in &cache_namespaces.compatible {
        push_compatible_cache_signature(
            &mut compatible_cache_signatures,
            &cache_signature,
            build_scan_cache_signature(namespace, &file_signature, dependency_signature),
        );
        for dependency in compatible_dependency_signatures {
            push_compatible_cache_signature(
                &mut compatible_cache_signatures,
                &cache_signature,
                build_scan_cache_signature(namespace, &file_signature, Some(dependency.as_str())),
            );
        }
    }
    ScanCandidateFile {
        path,
        cache_key,
        cache_signature,
        compatible_cache_signatures,
    }
}

pub(crate) fn push_compatible_cache_signature(
    compatible: &mut Vec<String>,
    current: &str,
    candidate: String,
) {
    if candidate != current && !compatible.contains(&candidate) {
        compatible.push(candidate);
    }
}

pub(crate) fn build_scan_cache_signature(
    cache_namespace: &str,
    file_signature: &str,
    dependency_signature: Option<&str>,
) -> String {
    dependency_signature
        .map(|dependency| hash_text(&format!("{cache_namespace}:{file_signature}:{dependency}")))
        .unwrap_or_else(|| hash_text(&format!("{cache_namespace}:{file_signature}")))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ScanCacheNamespaces {
    pub(crate) current: String,
    pub(crate) compatible: Vec<String>,
}

pub(crate) fn scan_cache_namespaces(
    source: &SourceLocation,
    adapter_version: &str,
) -> ScanCacheNamespaces {
    let adapter_id = source.adapter_id.as_deref().unwrap_or("");
    let path_hash = source.path_hash.as_deref().unwrap_or("");
    let parser_revision = scan_cache_parser_revision(source);
    let current = hash_text(&format!(
        "{SCAN_CACHE_SIGNATURE_VERSION}:{}:{:?}:{adapter_id}:{path_hash}:{parser_revision}",
        source.provider, source.source_kind,
    ));
    let versioned = hash_text(&format!(
        "{SCAN_CACHE_SIGNATURE_VERSION}:{}:{:?}:{adapter_id}:{adapter_version}:{path_hash}:{parser_revision}",
        source.provider, source.source_kind,
    ));
    ScanCacheNamespaces {
        current,
        compatible: vec![versioned],
    }
}

pub(crate) fn scan_cache_parser_revision(source: &SourceLocation) -> &'static str {
    match source.provider.as_str() {
        CODEX_PROVIDER => CODEX_SCAN_CACHE_PARSER_REVISION,
        CLAUDE_CODE_PROVIDER => CLAUDE_SCAN_CACHE_PARSER_REVISION,
        OPENCODE_PROVIDER => OPENCODE_SCAN_CACHE_PARSER_REVISION,
        GROK_BUILD_PROVIDER => GROK_BUILD_SCAN_CACHE_PARSER_REVISION,
        ANTIGRAVITY_PROVIDER => ANTIGRAVITY_SCAN_CACHE_PARSER_REVISION,
        _ => "default",
    }
}

pub(crate) fn file_metadata_signature(path: &Path) -> String {
    let Ok(metadata) = std::fs::metadata(path) else {
        return "missing".to_string();
    };
    let modified = metadata
        .modified()
        .ok()
        .and_then(|value| value.duration_since(UNIX_EPOCH).ok());
    let (seconds, nanos) = modified
        .map(|value| (value.as_secs(), value.subsec_nanos()))
        .unwrap_or((0, 0));
    let created = metadata
        .created()
        .ok()
        .and_then(|value| value.duration_since(UNIX_EPOCH).ok());
    let (created_seconds, created_nanos) = created
        .map(|value| (value.as_secs(), value.subsec_nanos()))
        .unwrap_or((0, 0));
    hash_text(&format!(
        "meta.v2:{}:{}:{}:{}:{}",
        metadata.len(),
        seconds,
        nanos,
        created_seconds,
        created_nanos
    ))
}
