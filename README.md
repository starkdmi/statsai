<p align="center">
  <img src="./logo.png" alt="StatsAI logo" width="128" />
</p>

<h1 align="center">StatsAI</h1>

<p align="center">
  <strong>Know what your AI coding tools actually cost.</strong>
</p>

<p align="center">
  Local-first analytics for AI-assisted development. Bring usage from Claude Code,
  Codex, OpenCode, Grok Build, and Antigravity into one private, consistent view.
</p>

<p align="center">
  <a href="https://statsai.dev">Website</a> ·
  <a href="https://statsai.dev/docs/">Documentation</a> ·
  <a href="https://statsai.dev/download/">Mac app</a> ·
  <a href="https://github.com/starkdmi/statsai/releases">Releases</a>
</p>

<p align="center">
  <a href="https://github.com/starkdmi/statsai/releases"><img alt="GitHub release" src="https://img.shields.io/github/v/release/starkdmi/statsai"></a>
  <a href="https://crates.io/crates/statsai"><img alt="Crates.io" src="https://img.shields.io/crates/v/statsai"></a>
  <a href="./LICENSE"><img alt="License: Apache 2.0" src="https://img.shields.io/badge/license-Apache--2.0-blue"></a>
</p>

---

AI coding tools make it easy to spend tokens across different providers,
accounts, projects, and machines—and surprisingly hard to understand the total.
StatsAI reads the logs those tools already keep, normalizes them locally, and
turns them into useful answers:

- Which tools, models, projects, and devices use the most tokens?
- What would that usage cost at API-equivalent prices?
- Is a subscription delivering more value than its monthly price?
- What work did those sessions contribute to?
- How is usage changing over time?

No provider API keys. No request proxy. Your raw logs stay on your machine.

> [!NOTE]
> StatsAI is under active development. The CLI is usable today, but its public
> API and data model may still change before 1.0.

## What you get

| | Capability | Value |
|---|---|---|
| 📊 | **One usage model** | Compare providers, models, accounts, projects, and devices without reconciling incompatible reports. |
| 💸 | **Cost and subscription context** | Estimate API-equivalent cost and compare it with time-bounded subscription periods. |
| 🔒 | **Local-first collection** | Parse, normalize, store, and report on usage locally in SQLite. |
| 🧭 | **Work and conversation history** | Rebuild task spans and preserve a provider-independent, searchable local conversation archive. |
| ☁️ | **Optional private dashboard** | Sync sanitized rollups from multiple machines to [statsai.dev](https://statsai.dev). |
| 🧩 | **CLI, SDK, and daemon** | Use StatsAI interactively, embed it in Rust, or power local widgets through a loopback API. |

## How it works

```mermaid
flowchart LR
    A["Local AI tool logs"] --> B["StatsAI collector"]
    B --> C["Normalized local SQLite store"]
    C --> D["CLI reports"]
    C --> E["Task and conversation archive"]
    C --> F["Optional sanitized sync"]
    F --> G["Private StatsAI dashboard"]
```

StatsAI discovers supported local sources, converts their records into a common
schema, and writes them idempotently. Repeated scans use a lightweight file
signature cache, so unchanged history is skipped while active logs stay current.

## Quick start

### 1. Install

On macOS with Homebrew:

```sh
brew install starkdmi/tap/statsai
```

Or use the release installer:

```sh
curl -LsSf https://github.com/starkdmi/statsai/releases/latest/download/statsai-installer.sh | sh
```

You can also install the published Rust crate:

```sh
cargo install statsai
# or
cargo binstall statsai
```

GitHub Releases include a universal macOS CLI archive and the menu bar app,
`StatsAIMenuBar.app`. Releases up to 0.7.2 named it `StatsAI.app`; on its first
launch the renamed app moves that copy to the Trash and points its login item at
itself.

Prefer an app? [StatsAI for Mac](https://statsai.dev/download/) shows the usage
on your Mac in the dashboard, offline and with no account, and bundles this CLI.
Download it from the site, or install it with Homebrew:

```sh
brew install --cask starkdmi/tap/statsai-desktop
```

### 2. Preview your local usage

Preview reads the default provider locations without writing to SQLite:

```sh
statsai scan --preview
```

Limit the scan to one provider when needed:

```sh
statsai scan --provider codex --preview
```

You will see a normalized summary similar to:

```text
codex account=work path=~/.codex-work usage_events=123 input=1,000,000 cached=800,000 output=20,000 total=1,030,000 est_cost=$1.23
```

### 3. Save and report

```sh
statsai scan
statsai report weekly
statsai report monthly
statsai report all-time
statsai report range --from 2026-01-01 --to 2026-03-31
```

Scans are idempotent: running the same scan again refreshes improved metadata
without duplicating usage events.

### 4. Optionally connect the dashboard

```sh
statsai auth login
statsai sync --sink http --since-last
```

Normal login opens [statsai.dev](https://statsai.dev) to approve the device.
Once approved, the CLI shows the account it was linked to and, at a terminal,
asks before it saves the login. For a remote or headless machine:

```sh
statsai auth login --headless --device-name "Build server"
```

## Privacy by design

StatsAI separates local evidence from the smaller dataset needed for a hosted
dashboard.

| Stays local | Can be included in hosted sync |
|---|---|
| Complete prompts, model responses, and archived conversations | Daily token and request rollups |
| Raw provider log lines | Provider, model, and account metadata |
| Parse evidence and local source paths | Project labels and repository anchors |
| Source text, diffs, file paths, and commit messages | Privacy-safe numeric code-change metrics |
| — | Opt-in private task snapshots and verifications, including bounded task titles, summary previews, and todo excerpts |
| Session prompts, raw session ids, and message text | Opt-in session rollups: totals, duration, message counts, and a bounded title |

Each opt-in sync flag adds a specific set of fields to the hosted dataset:

- `--include-projects`: project name, repository owner/repo, branch names, and
  the project folder path, with the home directory shown as `~`.
- `--include-tasks`: task titles, short prompt previews, and todo excerpts.
- `--include-sessions`: per-session stats and a session title, which may be
  derived from the first prompt.
- `--include-activity`: tool, MCP, plugin, skill, and command names with call
  counts.

Raw usage events and complete archived conversation records stay local and are
never included in hosted sync. StatsAI does not upload full prompts, full
responses, or raw provider logs. When hosted task sync is explicitly enabled
with `statsai sync --include-tasks`, the current `sync_batch.v5` payload may
include bounded conversation-derived task titles, summary previews, and todo
excerpts. Hosted session sync is separate and off by default.
`statsai sync --include-sessions` adds `sessions` rows to `sync_batch.v6`:
hashed session ids, token and request totals, active time and wall-clock span,
message counts, and a bounded title. Active time is the union of the agent's
turns, each from the prompt until its last message; idle time between turns is
not counted. Titles come from the provider's own session name (Codex thread
names, Claude Code and OpenCode session titles) or a local task title. Cursor's
usage export names no session, so its local rows are not sessions, and a session
with neither a project nor a title is not kept.
`--exclude-sessions` stops sending them and leaves sessions already hosted in
place. You can inspect the exact sync contract in
[`docs/sync-contract.md`](docs/sync-contract.md) and verify the resolved sync
target with:

```sh
statsai sync --sink http --verify
```

StatsAI can also create a separate, local pseudonymized dataset from archived
conversations. This is an explicit operation—not part of normal scanning or
sync:

```sh
statsai privacy setup --help
statsai privacy filter
statsai privacy status
```

Privacy setup requires paths to the MLX server, MLX model, and Kingfisher
helper. Run `statsai privacy setup --help` for the current asset options before
filtering.

Statistical detectors can miss sensitive content, so filtered data should be
treated as pseudonymized rather than anonymous.

## Supported local sources

| Provider | Default locations |
|---|---|
| Claude Code | `~/.config/claude`, `~/.claude` |
| Codex | `~/.codex` |
| OpenCode | `~/.local/share/opencode` |
| Grok Build | `~/.grok` |
| Antigravity | `~/.gemini/antigravity` |

Add non-default locations explicitly:

```sh
statsai source add --provider codex --path "$HOME/.codex-work"
statsai source list
```

OpenCode, Grok Build, and Antigravity also support `OPENCODE_DATA_DIRS`,
`GROK_DATA_DIRS`, `GROK_HOME`, and `ANTIGRAVITY_DATA_DIRS` for automation.

Antigravity is read from its local conversation databases, offline, with no
Google sign-in. Older conversations are encrypted `.pb` files that cannot be
read; a scan that finds them prints
`scan warning: unreadable_history provider=antigravity files=<n>`, and their
usage is missing. Copies under `~/.gemini/antigravity-ide` and
`~/.gemini/antigravity-backup` are not read, so nothing is counted twice. The
`agy` CLI's `~/.gemini/antigravity-cli` is read when it exists. Gemini and
GPT-OSS requests are counted without a cost until their prices are added.

### Cursor: manual CSV import

Cursor keeps no local usage detail, so it is imported from the dashboard's CSV
export instead of being scanned. Pick a date range on
[the usage page](https://cursor.com/dashboard/usage), click Export, then:

```sh
statsai import cursor --path ~/Downloads/usage-events-2026-09-05.csv
```

`--path` is repeatable and accepts a directory of exports. Re-importing is
safe in any order: overlapping ranges converge rather than double-counting, so
a 30-day export and a 7-day one can be imported either way round.

Choose the widest range the dashboard offers rather than a single day. Cursor
anchors each row to the moment a session first used a model, so a narrow window
omits sessions that started earlier and were still running.

Two things to know about the numbers:

- **Days are attributed to the session that started them.** A session opening
  at 23:50 and running until 04:00 lands entirely on the earlier day. Nothing
  in the export allows splitting it, so Cursor daily figures are not directly
  comparable to the per-request daily figures from other providers.
- **Costs are API-equivalent estimates**, not charges, except on usage-based
  rows where Cursor reports a real amount. Cursor-internal models
  (`grok-bot-*`, `github_bugbot`, `auto`) have no published price, so their
  tokens are counted with no cost attached. `--verbose` lists them.

Estimates are also a floor rather than a midpoint: a Cursor row accumulates a
whole session, so its prompt size is unknowable, and the large-prompt rates
that xAI and OpenAI charge above their context thresholds are never applied.

## Go beyond token totals

### Connect accounts and subscriptions

Map a source to the account that was active during a specific period:

```sh
statsai source connect \
  --path "$HOME/.codex-work" \
  --email work@example.com \
  --label work \
  --started-at 2026-05-01
```

Then register subscription periods to add value context to reports:

```sh
statsai subscription add \
  --provider codex \
  --email work@example.com \
  --plan Pro \
  --price 20 \
  --started-at 2026-05-01 \
  --paid-at 2026-05-01

statsai report monthly --subscriptions
```

Canonical accounts are created when an identity such as `--email`,
`--provider-user-id`, or `--provider-account-id` is first used. Labels such as
`work` and `personal` are display metadata, not account identity.

For Claude Code sources in `auto` verification mode, StatsAI reads only
`oauthAccount.accountUuid`, `oauthAccount.emailAddress`,
`oauthAccount.profileFetchedAt`, `oauthAccount.organizationType`, and
`oauthAccount.organizationRateLimitTier` from the local `.claude.json` profile.
It does not invoke the Claude CLI or contact a service. This is reported as an
`inferred` identity because Claude transcripts do not record per-session
credential provenance. Durable API-key, token, cloud-provider, gateway, and
credential-helper settings in managed, user, and project scopes suppress the
inference. Missing session indexes are recovered from bounded transcript
metadata when possible; otherwise attribution fails closed. A project settings
file in a folder that macOS privacy settings protect, which fails to open with
`EPERM`, is left out with a warning instead of suppressing the inference for the
whole source. That project's sessions are then attributed like the rest of the
source even if the file selects another credential, and a scan that can read the
file may disagree with one that can't; let StatsAI read the folder, or use
`manual_only`. After the first such file, the scan skips the rest of that
protected folder, and `scan` prints a `scan warning: project_settings_denied`
line naming the folder after its summary. Project settings are read only by a
scan that has files of the source to read: a scan with nothing new keeps the
source's last verified state, and a settings change is seen by the next scan
with activity, before it attributes that activity. The search for a project's
repository root stops at the home directory, or at a volume's root under
`/Volumes`. One-shot environment overrides cannot be reconstructed by
file-only collection, so `auto` is a best-effort source-wide policy. Use
`manual_only` plus explicit source connections for mixed-credential history.

The same cached profile also reports the Claude subscription plan — Pro, Max,
Team, or Enterprise, with Max 5x and Max 20x named when the cached rate-limit
tier is recognized — under `statsai account plans`. This is medium-confidence,
point-in-time metadata dated by `profileFetchedAt`, not live billing
verification, and the settings above suppress it exactly as they suppress
identity. A profile that does not name a recognized plan reports nothing: Free,
seat type, billing status, prices, and renewal dates are never inferred.

Detected plans never create or modify a subscription record. `statsai
subscription add` remains authoritative for status, price, and period.

### Understand the work behind the usage

Ask a scan to extract local task spans and rebuild derived work items:

```sh
statsai scan --include-tasks
statsai task list
statsai task show work_123 --include-evidence
statsai task verify accept work_123
statsai task benchmark
```

The benchmark becomes a meaningful quality gate after you record verified
ground truth. See [`docs/task-collection.md`](docs/task-collection.md) and
[`docs/task-benchmarking.md`](docs/task-benchmarking.md).

### See how well the prompt cache is working

```sh
statsai report cache
statsai report cache --from 2026-06-01 --to 2026-06-07 --provider claude_code
statsai report cache --all --provider codex
statsai report cache --session session_1a2b --details
statsai report cache --timeline --json
```

The cache report shows how much logical input (ordinary input, cache writes,
and cache reads) was served from the prompt cache, how much context each model
call processed, and when reuse dropped. For Claude Code and Codex it also walks
each agent's calls in order: a call whose cached reads fall at least half, and
at least 4,096 tokens, below what the previous call left reusable is a
suspected cache loss. Losses are grouped by the gap since the previous call, so
drops after a pause read apart from drops during active use. It is a heuristic
over recorded token counts, not a provider-confirmed miss, and calls that
cannot be ordered or split are reported as unclassifiable rather than as
healthy. `--timeline` adds local 10-minute buckets and `--details` lists every
call with its evidence; per-call details never leave the device.

### Keep a durable conversation archive

Collect complete conversations into the local SQLite store, then search or
export them independently of the original provider format:

```sh
statsai conversation collect --provider codex
statsai conversation search "database AND migration"
statsai conversation show conv_123
statsai conversation export conv_123 --format json
statsai conversation stats
```

Collection is additive and incremental. StatsAI retains visible messages,
readable reasoning, and referenced artifacts within documented size limits.
Opaque encrypted reasoning is ignored. See
[`docs/conversation-archive.md`](docs/conversation-archive.md) for retention and
completeness guarantees.

### Fill gaps without double-counting

When raw history is missing, import aggregate usage as reported evidence:

```sh
statsai import summary \
  --path ./reported_usage_summaries.json \
  --dry-run \
  --verbose
```

Imported summaries remain separate from trusted local events and appear as
“summary reports (not added to event totals).”

## CLI reference

<details>
<summary><strong>Source and account management</strong></summary>

```sh
statsai source list
statsai source add --provider codex --path "$HOME/.codex-work"
statsai source history --path "$HOME/.codex-work"
statsai source connect --path "$HOME/.codex-work" --email work@example.com --started-at 2026-05-01
statsai source disconnect --path "$HOME/.codex-work" --email work@example.com --ended-at 2026-06-01
statsai source disable --source-id src_123
statsai source enable --source-id src_123
statsai source remove --source-id src_123
statsai source remove --source-id src_123 --delete-data
statsai account list
```

`source remove` deletes only the configuration unless `--delete-data` is
provided. With that flag it also removes linked local events, summaries,
rollups, and scan-cache entries.

</details>

<details>
<summary><strong>Scanning and reporting</strong></summary>

```sh
statsai scan --preview
statsai scan --provider opencode --preview
statsai scan --provider grok-build --preview
statsai scan --no-cache
statsai scan --replace
statsai report weekly
statsai report monthly --subscriptions
statsai report all-time --json --verbose
statsai report range --from 2026-01-01 --to 2026-03-31
statsai report range --from 2026-05-01 --json
statsai report cache --from 2026-05-01 --details
```

Normal scans use a per-source file signature cache. `--no-cache` forces a
one-off reread; `--replace` performs a destructive source rebuild.

The store keeps usage after its log is gone: when a tool deletes, moves or
compresses a session file, a scan keeps what it recorded from that file, and
replaces it only with what it reads from the file's new place. Codex rollouts it
compresses in place (`rollout-….jsonl.zst`) are read as the same files. Only
`--replace`, and `source remove --delete-data`, delete the usage of files that
no longer exist.

`statsai scan`, `statsai sync` (other than `--status`, `--verify`, and
`--reset-remote --dry-run`), and each pass of `statsai daemon --watch` take
turns through `scan.lock` beside the database (`~/.statsai/scan.lock` by
default). While another of them holds it, `scan` and `sync` wait up to 5
seconds, then print `Another statsai scan is running (lock: …); skipping.` (for
`sync`, `…; skipping this sync. Nothing was sent.`) and exit successfully. A
skipped `sync` still saves its `--include-*`/`--exclude-*` preference flags.
`sync --reset-remote` fails instead, having deleted nothing. The daemon keeps changed files
queued until the lock is free. The lock is advisory: if its file cannot be
opened or locked, these commands warn and run without it. `statsai import`,
`conversation collect`, and `source remove --delete-data` do not take it yet.

JSONL input is streamed with a 16 MiB per-record ceiling. Invalid or oversized
records are counted and discarded through the next newline, after which parsing
continues.

</details>

<details>
<summary><strong>Subscriptions, tasks, and conversations</strong></summary>

```sh
statsai subscription add --provider claude --email personal@example.com --plan Pro --price 20 --started-at 2026-05-15 --paid-at 2026-05-15
statsai subscription change --provider codex --email work@example.com --plan Pro --price 200 --started-at 2026-06-01
statsai task list
statsai task show work_123 --include-evidence
statsai task verify accept work_123
statsai task benchmark
statsai task export --level span --format jsonl
statsai conversation collect --provider codex --verbose
statsai conversation list
statsai conversation search "database AND migration"
statsai conversation show conv_123
statsai conversation export conv_123 --format json
statsai conversation stats
```

</details>

<details>
<summary><strong>Authentication and sync</strong></summary>

```sh
statsai auth login
statsai auth login --no-open
statsai auth login --headless --device-name "Mini server"
statsai auth status
statsai auth logout
statsai auth logout --local-only
statsai sync --sink file --output ./statsai-sync-batch.json
statsai sync --sink http --since-last
statsai sync --sink http --verify
statsai sync --status
statsai schema sync-batch
statsai schema cache-report
```

HTTP sync to the configured API (the default, or `STATSAI_API_URL`) uses the
stored device session unless `--auth-token` or `STATSAI_SYNC_TOKEN` is
provided. The stored session is never sent to any other `--endpoint`; set
`STATSAI_SYNC_TOKEN` for those. Prefer it to `--auth-token`: other local users
can see command-line arguments. Access tokens are refreshed automatically.
`statsai auth logout` revokes this device's session on the server before
clearing local credentials; if the server cannot be reached it still logs out
locally, and the session expires within 30 days or can be revoked from the
dashboard's Devices page. `--local-only` skips the server call.

</details>

## Local integrations

### Loopback daemon

The daemon binds to loopback for local widgets and toolbar integrations.
`/health` is public; every other route requires the per-install bearer token
stored at `~/.statsai/daemon-token`.

```sh
curl -H @<(printf 'Authorization: Bearer %s\n' "$(cat ~/.statsai/daemon-token)") \
  http://127.0.0.1:8765/accounts
```

The header is passed as a file (bash or zsh process substitution) so the token
stays out of the process list, where other local users can read command lines.

`/reports/cache` returns the `statsai report cache --json` report and accepts
`from`, `to`, `all`, `provider`, `account`, `session`, and `timeline` query
parameters.

Browser-originated requests are rejected. Sync writes must use
`Content-Type: application/json` and stay below 8 MiB.

### Reading the store from another process

An application that reads `~/.statsai/statsai.sqlite` while the CLI or daemon
writes it should open it with `statsai_store::Store::open_read_only`. That opens
SQLite read-only (`mode=ro`, not `immutable`, so WAL commits stay visible),
never creates, migrates, backfills, reprices, or changes the permissions of the
file, and returns a `ReadStore` with only the read APIs: session, daily, and
cache reports, quota and list queries, `data_version`, and
`with_read_snapshot`. A missing store, or one whose schema is older or newer
than the binary's, is a typed `ReadOnlyOpenError` the caller can act on. Each
read checks the schema version again in its own snapshot, so a reader left open
while a newer `statsai` migrates the store gets that error (inside the
`anyhow::Error`) once the migration has recorded its version. A
process that collects into the store should hold the scan lock, via
`statsai::try_acquire_scan_lock` or `statsai::acquire_scan_lock_with_timeout`
with `statsai::default_scan_lock_path()`.

### Rust SDK

`crates/statsai-sdk` exposes a facade for embedding collection and reporting in
Rust applications. The backend-facing sync boundary begins at
`sync_batch.v1`; use `statsai schema sync-batch` to inspect it.

## Architecture

| Crate | Responsibility |
|---|---|
| `statsai-core` | Normalized types, stable IDs, schemas, and privacy metadata |
| `statsai-adapters` | Claude Code, Codex, OpenCode, Grok Build, and Antigravity adapters |
| `statsai-store` | Local SQLite persistence |
| `statsai-pricing` | Time-aware provider pricing and API-equivalent estimates |
| `statsai-privacy` | Local privacy filtering and pseudonymization |
| `statsai-sync` | Pluggable stdout, file, and HTTP sync sinks |
| `statsai-daemon` | Authenticated loopback API |
| `statsai-sdk` | Rust SDK facade |
| `statsai` | Command-line application |
| `statsai-dev` | Exact-SHA development build launcher; isolated APFS-cloned data outside the `prod` environment |
| `statsai-menubar` | macOS menu bar application |

Local paths are hashed in source identity fields. Source and parse-evidence path
labels are stripped from sync payloads, while project location labels can be
retained for owner-facing project linking.

Cost figures are API-equivalent estimates, not subscription invoices. StatsAI
selects published pricing by usage timestamp, preserves integer micro-USD
values, and leaves cost unknown when a source does not prove the billable model.

Prices live in a data file, `crates/statsai-pricing/pricing.json`, that every
binary embeds. `scan`, `sync`, and the watch daemon also check the copy on
`main` at most once a day, in a short background process (a thread in the
daemon) that a scan never waits for, and save a newer copy in the local store.
Every command prices with the newest copy it can read, embedded or stored. See
[Pricing file](docs/pricing.md) for the format, the editing rules, and how to
turn the refresh off (`statsai pricing auto-refresh off` or
`STATSAI_PRICING_REFRESH=off`). With the refresh off, StatsAI prices with the
embedded file, except that a store already priced with a newer stored copy
keeps that copy.

Pricing updates are version-driven and automatic. The selected `statsai` binary
reprices persisted normalized events when the pricing file it uses has a newer
`version` than the store's last applied one, before scan, report, sync,
snapshot, task, export, import, or daemon use price-derived data. Diagnostic
commands such as `status`, `doctor`, `quota`, `conversation`, and `account` do
not trigger that pass. A raw provider rescan (`--no-cache`) is not required,
except for estimates that adapters such as Grok Build and OpenCode sum from
per-request records, which only a rescan refreshes. Ordinary incremental
`statsai sync --sink http` then uploads the corrected dirty rollups;
`--rebuild-rollups` and `--full` are unnecessary just because prices changed.
When another process reprices the store while a scan, sync, import or watch
pass is writing, that command reprices the store again when it finishes, so
nothing it wrote keeps the older prices. A store whose applied pricing version
is newer than the binary's is used as it is, not repriced. When a scan, sync,
import or watch pass ends in such a store and cannot read a pricing file at the
store's version, it lowers that version to its own, and the next binary with a
newer file reprices every estimate, even ones priced with a newer version; see
[How clients refresh](docs/pricing.md#how-clients-refresh). A store whose
stored pricing file has a `format` the binary cannot read is refused with a
message to upgrade StatsAI.

Releases from before pricing files (0.7.3 and earlier) refuse a store priced
past their compiled ruleset version (5 in 0.7.3). Releases from 0.8.0 embed
version 7 or higher, so that happens the first time one of them reprices a
shared store, whether or not the refresh is on. Upgrade every binary that
shares the store (the CLI, the watch daemon, and StatsAI for Mac) together and
restart the daemon; see
[Releases before pricing files](docs/pricing.md#releases-before-pricing-files).

## Develop locally

This is a Rust workspace. Run the same checks used in CI:

```sh
./scripts/rust-ci.sh full
```

Install repository-local hooks for formatting and Clippy before commits and the
full suite before pushes:

```sh
./scripts/install-git-hooks.sh
```

For testing exact `main` or pull-request builds on Apple Silicon against an
isolated APFS clone rather than the production database, see the [`statsai-dev`
development workflow](docs/statsai-dev.md). Its `local` and `dev` environments
never touch production data; its `prod` environment deliberately does, so that
the same launcher can run a release build as the everyday CLI.

For an exceptional one-command bypass, set `STATSAI_SKIP_LOCAL_CI=1`.

### Hosted development

The hosted API and web UI live in independent Git repositories nested in this
workspace and deploy to Cloudflare. Follow their repository-specific runbooks:

- API Worker and D1 migrations: [`apps/api/DEPLOY.md`](apps/api/DEPLOY.md)
- Web UI on Cloudflare Pages: [`ui/DEPLOY.md`](ui/DEPLOY.md)
- Workspace overview and production URLs: [`DEPLOY.md`](DEPLOY.md)

To target a compatible local backend:

```sh
export STATSAI_API_URL="http://127.0.0.1:8787"
export STATSAI_WEB_URL="http://127.0.0.1:3000"
statsai auth login
statsai sync --sink http --endpoint http://127.0.0.1:8787/api/sync/batches
```

Credential-bearing requests require HTTPS except for explicit numeric loopback
hosts such as `127.0.0.1` and `[::1]`.

## License

StatsAI is open source under the [Apache License 2.0](LICENSE).
