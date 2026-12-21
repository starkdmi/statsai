use super::*;
use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

/// `discover` reads the process environment. Hold this for the whole read so
/// these tests do not observe each other's variables.
fn discovery_env_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

struct SavedVar {
    key: &'static str,
    previous: Option<OsString>,
}

struct DiscoveryEnv {
    saved: Vec<SavedVar>,
}

impl DiscoveryEnv {
    fn apply(home: Option<&Path>, xdg: Option<&Path>, config_dir: Option<&str>) -> Self {
        let saved = [
            "HOME",
            "USERPROFILE",
            "XDG_CONFIG_HOME",
            "CLAUDE_CONFIG_DIR",
        ]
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
        set_or_remove("XDG_CONFIG_HOME", xdg.map(Path::as_os_str));
        match config_dir {
            Some(value) => std::env::set_var("CLAUDE_CONFIG_DIR", value),
            None => std::env::remove_var("CLAUDE_CONFIG_DIR"),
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

fn project_root(root: &Path) {
    std::fs::create_dir_all(root.join("projects")).expect("projects");
}

fn label(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn discovered(
    home: Option<&Path>,
    xdg: Option<&Path>,
    config_dir: Option<&str>,
) -> Vec<(String, LocationOrigin)> {
    let _lock = discovery_env_lock().lock().expect("discovery env lock");
    let _env = DiscoveryEnv::apply(home, xdg, config_dir);
    ClaudeCodeAdapter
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
fn claude_config_dir_is_the_only_discovery_source() {
    let root = tempfile::tempdir().expect("tempdir");
    let listed = root.path().join("listed");
    let empty = root.path().join("no-projects");
    let second = root.path().join("second");
    project_root(&listed);
    std::fs::create_dir_all(&empty).expect("empty root");
    project_root(&second);

    let home = tempfile::tempdir().expect("home");
    let xdg = tempfile::tempdir().expect("xdg");
    project_root(&home.path().join(".claude"));
    project_root(&xdg.path().join("claude"));

    // Spaces, an empty segment, a root with no projects directory, a repeat,
    // and a `projects` child that names its parent. Defaults stay invisible.
    let config = format!(
        " {listed_projects} , , {empty} , {second} , {second_projects} , {second} ",
        listed_projects = listed.join("projects").display(),
        empty = empty.display(),
        second = second.display(),
        second_projects = second.join("projects").display(),
    );
    assert_eq!(
        discovered(Some(home.path()), Some(xdg.path()), Some(&config)),
        vec![
            (label(&listed), LocationOrigin::Env),
            (label(&second), LocationOrigin::Env),
        ]
    );
}

#[test]
fn claude_config_dir_set_but_unusable_does_not_fall_back() {
    let home = tempfile::tempdir().expect("home");
    let xdg = tempfile::tempdir().expect("xdg");
    project_root(&home.path().join(".claude"));
    project_root(&xdg.path().join("claude"));

    let missing = tempfile::tempdir().expect("config without projects");
    for config in ["", "   ", missing.path().to_str().expect("utf-8 path")] {
        assert!(
            discovered(Some(home.path()), Some(xdg.path()), Some(config)).is_empty(),
            "CLAUDE_CONFIG_DIR={config:?} still replaces default discovery"
        );
    }
}

#[test]
fn claude_config_dir_expands_a_tilde() {
    let home = tempfile::tempdir().expect("home");
    let config = home.path().join("cfg");
    project_root(&config);
    project_root(&home.path().join(".claude"));

    assert_eq!(
        discovered(Some(home.path()), None, Some("~/cfg")),
        vec![(label(&config), LocationOrigin::Env)]
    );
}

#[test]
fn claude_discovery_without_config_dir_reads_xdg_then_home() {
    let home = tempfile::tempdir().expect("home");
    let xdg = tempfile::tempdir().expect("xdg");
    let dot_claude = home.path().join(".claude");
    let xdg_claude = xdg.path().join("claude");
    project_root(&dot_claude);
    project_root(&xdg_claude);

    assert_eq!(
        discovered(Some(home.path()), Some(xdg.path()), None),
        vec![
            (label(&xdg_claude), LocationOrigin::Default),
            (label(&dot_claude), LocationOrigin::Default),
        ]
    );

    let xdg_without_claude = tempfile::tempdir().expect("xdg without claude");
    assert_eq!(
        discovered(Some(home.path()), Some(xdg_without_claude.path()), None),
        vec![(label(&dot_claude), LocationOrigin::Default)]
    );

    let config_claude = home.path().join(".config").join("claude");
    project_root(&config_claude);
    assert_eq!(
        discovered(Some(home.path()), None, None),
        vec![
            (label(&config_claude), LocationOrigin::Default),
            (label(&dot_claude), LocationOrigin::Default),
        ]
    );

    let empty_home = tempfile::tempdir().expect("empty home");
    let empty_xdg = tempfile::tempdir().expect("empty xdg");
    assert!(
        discovered(Some(empty_home.path()), Some(empty_xdg.path()), None).is_empty(),
        "directories without a projects child are not sources"
    );
}

#[cfg(unix)]
#[test]
fn claude_config_dir_lists_one_source_when_paths_canonicalize_together() {
    let root = tempfile::tempdir().expect("tempdir");
    let real = root.path().join("real");
    project_root(&real);
    let link = root.path().join("link");
    std::os::unix::fs::symlink(&real, &link).expect("symlink");

    let home = tempfile::tempdir().expect("home");
    let config = format!("{},{}", link.display(), real.display());
    assert_eq!(
        discovered(Some(home.path()), None, Some(&config)),
        vec![(label(&link), LocationOrigin::Env)]
    );
}
