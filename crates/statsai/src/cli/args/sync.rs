use super::*;

#[derive(Debug, Args)]
pub(crate) struct SyncCommand {
    #[arg(
        long,
        default_value = "stdout",
        help = "Sync sink (stdout, file, http)"
    )]
    pub(crate) sink: String,
    #[arg(long, help = "Output path for file sink")]
    pub(crate) output: Option<PathBuf>,
    #[arg(
        long,
        help = "HTTP endpoint for the http sink (defaults to STATSAI_API_URL/api/sync/batches)"
    )]
    pub(crate) endpoint: Option<String>,
    #[arg(
        long,
        help = "Bearer token override for the http sink. Prefer STATSAI_SYNC_TOKEN: other local users can see command-line arguments"
    )]
    pub(crate) auth_token: Option<String>,
    #[arg(
        long,
        help = "Rebuild local daily rollups from events and force all rollups dirty before sync"
    )]
    pub(crate) rebuild_rollups: bool,
    #[arg(
        long,
        help = "Force a full HTTP rollup sync even when this target was synced before"
    )]
    pub(crate) full: bool,
    #[arg(
        long,
        help = "Send only records after this sink target's last successful sync"
    )]
    pub(crate) since_last: bool,
    #[arg(long, help = "Show recorded sync state instead of sending")]
    pub(crate) status: bool,
    #[arg(
        long,
        help = "Inspect the resolved Cloudflare sync target and verify remote device access"
    )]
    pub(crate) verify: bool,
    #[arg(
        long,
        help = "Delete mirrored hosted sync data for this paired device and clear local sync tracking (http only)"
    )]
    pub(crate) reset_remote: bool,
    #[arg(long, help = "Confirm destructive sync reset actions")]
    pub(crate) yes: bool,
    #[arg(long, help = "Build the sync batch without writing")]
    pub(crate) dry_run: bool,
    #[arg(
        long,
        help = "Enable project metadata sync for this device and future syncs. Sends project name, repo owner/repo, branch names, and folder path (home shown as ~)"
    )]
    pub(crate) include_projects: bool,
    #[arg(
        long,
        conflicts_with_all = ["include_projects", "include_tasks", "include_sessions"],
        help = "Disable project metadata sync for this device and future syncs; hosted sessions are retired"
    )]
    pub(crate) exclude_projects: bool,
    #[arg(
        long,
        conflicts_with_all = ["exclude_tasks", "exclude_projects"],
        help = "Enable hosted task sync for this device and future syncs (implies --include-projects). Sends task titles, short prompt previews, and todo excerpts"
    )]
    pub(crate) include_tasks: bool,
    #[arg(
        long,
        conflicts_with = "include_tasks",
        help = "Disable hosted task sync for this device and future syncs"
    )]
    pub(crate) exclude_tasks: bool,
    #[arg(
        long,
        conflicts_with = "exclude_activity",
        help = "Enable hosted agent activity sync for this device and future syncs. Sends tool, MCP, plugin, skill, and command names with call counts"
    )]
    pub(crate) include_activity: bool,
    #[arg(
        long,
        conflicts_with = "include_activity",
        help = "Disable hosted agent activity sync and prune names on the next successful HTTP sync"
    )]
    pub(crate) exclude_activity: bool,
    #[arg(
        long,
        conflicts_with_all = ["exclude_sessions", "exclude_projects"],
        help = "Enable hosted session sync for this device and future syncs (implies --include-projects). Sends per-session stats and a session title, which may be derived from the first prompt"
    )]
    pub(crate) include_sessions: bool,
    #[arg(
        long,
        conflicts_with = "include_sessions",
        help = "Disable hosted session sync for this device and future syncs"
    )]
    pub(crate) exclude_sessions: bool,
}
