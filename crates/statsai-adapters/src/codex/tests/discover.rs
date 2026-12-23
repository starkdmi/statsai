use super::*;
use crate::tests::discovery_env_lock;
use std::ffi::{OsStr, OsString};
use std::path::Path;

struct SavedVar {
    key: &'static str,
    previous: Option<OsString>,
}

struct DiscoveryEnv {
    saved: Vec<SavedVar>,
}

impl DiscoveryEnv {
    fn apply(home: Option<&Path>, codex_home: Option<&str>) -> Self {
        let saved = ["HOME", "USERPROFILE", "CODEX_HOME"]
            .into_iter()
            .map(|key| SavedVar {
                key,
                previous: std::env::var_os(key),
            })
            .collect();
        // `home_dir` prefers HOME and then USERPROFILE. Drop the latter so a
        // leftover value cannot point discovery at the real profile.
        set_or_remove("HOME", home.map(Path::as_os_str));
        std::env::remove_var("USERPROFILE");
        match codex_home {
            Some(value) => std::env::set_var("CODEX_HOME", value),
            None => std::env::remove_var("CODEX_HOME"),
        }
        Self { saved }
    }
}

impl Drop for DiscoveryEnv {
    fn drop(&mut self) {
        for saved in &self.saved {
            set_or_remove(saved.key, saved.previous.as_deref());
        }
    }
}

fn set_or_remove(key: &str, value: Option<&OsStr>) {
    match value {
        Some(value) => std::env::set_var(key, value),
        None => std::env::remove_var(key),
    }
}

fn label(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn discovered(home: Option<&Path>, codex_home: Option<&str>) -> Vec<(String, LocationOrigin)> {
    let _lock = discovery_env_lock().lock().expect("discovery env lock");
    let _env = DiscoveryEnv::apply(home, codex_home);
    CodexAdapter
        .discover()
        .into_iter()
        .map(|source| {
            (
                source.path_label.expect("discovered source has a path"),
                source.location_origin,
            )
        })
        .collect()
}

#[test]
fn codex_home_is_the_only_discovery_source() {
    let listed = tempfile::tempdir().expect("listed");
    let second = tempfile::tempdir().expect("second");
    let home = tempfile::tempdir().expect("home");
    std::fs::create_dir_all(home.path().join(".codex")).expect("default home");

    // Spaces, an empty segment, and a repeat. The default `~/.codex` stays
    // invisible while the variable is set.
    let config = format!(
        " {listed} , , {second} , {listed} ",
        listed = listed.path().display(),
        second = second.path().display(),
    );
    assert_eq!(
        discovered(Some(home.path()), Some(&config)),
        vec![
            (label(listed.path()), LocationOrigin::Env),
            (label(second.path()), LocationOrigin::Env),
        ]
    );
}

#[test]
fn codex_home_lists_a_missing_directory() {
    // Current behaviour, not a settled choice: a `CODEX_HOME` entry is listed
    // even when the directory does not exist. The default `~/.codex` branch
    // skips a missing root, and `CLAUDE_CONFIG_DIR` skips a root without
    // `projects`.
    let listed = tempfile::tempdir().expect("listed");
    let missing = listed.path().join("missing-home");
    let home = tempfile::tempdir().expect("home");
    std::fs::create_dir_all(home.path().join(".codex")).expect("default home");

    let config = format!("{},{}", missing.display(), listed.path().display());
    assert_eq!(
        discovered(Some(home.path()), Some(&config)),
        vec![
            (label(&missing), LocationOrigin::Env),
            (label(listed.path()), LocationOrigin::Env),
        ]
    );
}

#[test]
fn codex_home_expands_a_bare_tilde() {
    // `display_path` expands `~/…` on its own, so a `~/cfg` label would still
    // look right if `split_paths` left the tilde in place. A bare `~` is only
    // expanded by `expand_home_path`.
    let home = tempfile::tempdir().expect("home");
    std::fs::create_dir_all(home.path().join(".codex")).expect("default home");

    assert_eq!(
        discovered(Some(home.path()), Some("~")),
        vec![(label(home.path()), LocationOrigin::Env)]
    );
}

#[test]
fn codex_discovery_without_codex_home_reads_the_default_home() {
    let home = tempfile::tempdir().expect("home");
    let default_home = home.path().join(".codex");
    std::fs::create_dir_all(&default_home).expect("default home");

    assert_eq!(
        discovered(Some(home.path()), None),
        vec![(label(&default_home), LocationOrigin::Default)]
    );

    let empty_home = tempfile::tempdir().expect("empty home");
    assert!(
        discovered(Some(empty_home.path()), None).is_empty(),
        "a home without `.codex` is not a source"
    );
}

#[cfg(unix)]
#[test]
fn codex_home_lists_one_source_when_paths_canonicalize_together() {
    let root = tempfile::tempdir().expect("tempdir");
    let real = root.path().join("real");
    std::fs::create_dir_all(&real).expect("real");
    let link = root.path().join("link");
    std::os::unix::fs::symlink(&real, &link).expect("symlink");

    let home = tempfile::tempdir().expect("home");
    let config = format!("{},{}", link.display(), real.display());
    assert_eq!(
        discovered(Some(home.path()), Some(&config)),
        vec![(label(&link), LocationOrigin::Env)]
    );
}
