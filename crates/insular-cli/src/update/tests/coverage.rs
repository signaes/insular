use super::super::all::{
    git_ref_or_sha_changed, needs_update, run_update_all, update_all, update_all_with,
};
use super::super::execute::{Operation, execute_update, merge_dependents, replace_dependent_key};
use super::super::one::update_one_with;
use super::super::plan::{PlanEntry, confirm_plan_with, is_confirmation, print_plan};
use super::super::target::{resolve_name, resolve_target_version};
use super::super::verify::{read_root_name, read_root_version, verify_no_local_modifications};
use super::*;
use crate::add::{ResolvedSource, Source};
use crate::error::CliError;
use crate::git::GitRef;

fn write_at(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, content).unwrap();
}

struct FailWrite;

impl std::io::Write for FailWrite {
    fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("write failed"))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct FailFlush;

impl std::io::Write for FailFlush {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Err(std::io::Error::other("flush failed"))
    }
}

struct FailAfter {
    remaining: usize,
}

impl std::io::Write for FailAfter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if buf.len() > self.remaining {
            return Err(std::io::Error::other("write failed"));
        }
        self.remaining -= buf.len();
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct FailRead;

impl std::io::Read for FailRead {
    fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("read failed"))
    }
}

impl std::io::BufRead for FailRead {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        Err(std::io::Error::other("read failed"))
    }

    fn consume(&mut self, _amt: usize) {}
}

fn plan() -> PlanEntry {
    PlanEntry {
        name: "button".to_string(),
        current_version: "1.0.0".to_string(),
        target_version: "2.0.0".to_string(),
        source: "./registry".to_string(),
    }
}

#[test]
fn confirm_plan_covers_inputs_and_io_errors() {
    let plans = vec![plan()];
    let mut out = Vec::new();
    assert!(
        confirm_plan_with(
            &plans,
            Kind::Update,
            &mut std::io::Cursor::new(b"Y\n"),
            &mut out,
        )
        .is_ok()
    );
    assert!(String::from_utf8(out).unwrap().contains("Will update:"));

    let mut out = Vec::new();
    assert!(
        confirm_plan_with(
            &plans,
            Kind::Downgrade,
            &mut std::io::Cursor::new(b"yes\n"),
            &mut out,
        )
        .is_ok()
    );

    let err = confirm_plan_with(
        &plans,
        Kind::Update,
        &mut std::io::Cursor::new(b"no\n"),
        &mut Vec::new(),
    )
    .unwrap_err();
    assert!(err.to_string().contains("cancelled"));

    let err = confirm_plan_with(
        &plans,
        Kind::Update,
        &mut std::io::Cursor::new(b"y\n"),
        &mut FailWrite,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot write confirmation"));

    let first_line = "Will update:\n".len();
    let plan_line = format!(
        "  {}  {} → {}  ({})\n",
        plan().name,
        plan().current_version,
        plan().target_version,
        plan().source
    )
    .len();
    let err = confirm_plan_with(
        &plans,
        Kind::Update,
        &mut std::io::Cursor::new(b"y\n"),
        &mut FailAfter {
            remaining: first_line,
        },
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot write confirmation"));

    let err = confirm_plan_with(
        &plans,
        Kind::Update,
        &mut std::io::Cursor::new(b"y\n"),
        &mut FailAfter {
            remaining: first_line + plan_line,
        },
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot write confirmation"));

    let err = confirm_plan_with(
        &plans,
        Kind::Update,
        &mut std::io::Cursor::new(b"y\n"),
        &mut FailFlush,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot flush confirmation"));

    let err = confirm_plan_with(&plans, Kind::Update, &mut FailRead, &mut Vec::new()).unwrap_err();
    assert!(err.to_string().contains("cannot read confirmation"));

    assert!(is_confirmation("y"));
    assert!(is_confirmation("yes"));
    assert!(!is_confirmation("n"));

    print_plan(&plans, Kind::Update, Output::Text);
    print_plan(&plans, Kind::Downgrade, Output::Json);
}

#[test]
fn resolve_name_and_target_cover_error_paths() {
    let dir = temp_dir();
    assert!(
        resolve_name("missing", &dir)
            .unwrap_err()
            .to_string()
            .contains("not found")
    );

    let nested = dir.join("button");
    std::fs::create_dir_all(&nested).unwrap();
    assert_eq!(
        resolve_name(&nested.to_string_lossy(), &dir).unwrap(),
        "button"
    );

    let root = Path::new("/");
    let err = resolve_name(&root.to_string_lossy(), &dir).unwrap_err();
    assert!(err.to_string().contains("invalid component path"));

    let source: ResolvedSource = Source::parse("./button").unwrap().resolve().unwrap();
    assert_eq!(
        resolve_target_version(&source, Some("2.0.0"), "1.0.0", Kind::Update).unwrap(),
        "2.0.0"
    );
    assert_eq!(
        resolve_target_version(&source, Some("0.9.0"), "1.0.0", Kind::Downgrade).unwrap(),
        "0.9.0"
    );
    assert!(
        resolve_target_version(&source, Some("1.0.0"), "1.0.0", Kind::Downgrade)
            .unwrap_err()
            .to_string()
            .contains("must be lower")
    );
    assert_eq!(
        resolve_target_version(&source, Some("1.0"), "1.0.0", Kind::Downgrade).unwrap(),
        "1.0"
    );
    assert!(
        resolve_target_version(&source, Some("1.1"), "1.0.0", Kind::Downgrade)
            .unwrap_err()
            .to_string()
            .contains("must be lower")
    );
}

#[test]
fn run_update_and_downgrade_wrappers_cover_outcomes() {
    let registry = temp_dir();
    let components_dir = temp_dir();
    add_button(&components_dir, &registry, "1.0.0");
    package_component(&registry, "2.0.0");

    assert_eq!(
        run_update(
            Some("button"),
            true,
            &components_dir,
            None,
            &options(false, true, false),
            Output::Text,
        ),
        ExitCode::FAILURE
    );
    assert_eq!(
        run_update(
            None,
            false,
            &components_dir,
            None,
            &options(false, true, false),
            Output::Text,
        ),
        ExitCode::FAILURE
    );
    assert_eq!(
        run_update(
            Some("button"),
            false,
            &components_dir,
            Some("2.0.0"),
            &options(false, true, false),
            Output::Text,
        ),
        ExitCode::SUCCESS
    );
    assert_eq!(
        run_update(
            Some("button"),
            false,
            &components_dir,
            Some("2.0.0"),
            &options(false, true, false),
            Output::Text,
        ),
        ExitCode::SUCCESS
    );
    assert_eq!(
        run_downgrade(
            "button",
            &components_dir,
            "1.0.0",
            &options(false, true, false),
            Output::Text,
        ),
        ExitCode::SUCCESS
    );
    assert_eq!(
        run_downgrade(
            "button",
            &components_dir,
            "1.0.0",
            &options(false, true, false),
            Output::Text,
        ),
        ExitCode::FAILURE
    );
    assert_eq!(
        run_downgrade(
            "missing",
            &components_dir,
            "1.0.0",
            &options(false, true, false),
            Output::Text,
        ),
        ExitCode::FAILURE
    );
}

#[test]
fn update_one_covers_untracked_git_ref_and_json_errors() {
    let registry = temp_dir();
    let components_dir = temp_dir();
    add_button(&components_dir, &registry, "1.0.0");
    package_component(&registry, "2.0.0");

    let git_ref_options = Options {
        git_ref: Some(GitRef::Tag("v1".to_string())),
        force: false,
        yes: true,
        dry_run: true,
    };
    update_one(
        "button",
        &components_dir,
        Some("2.0.0"),
        &git_ref_options,
        Kind::Update,
        Output::Text,
    )
    .unwrap();

    let git_ref_apply = Options {
        git_ref: Some(GitRef::Tag("v1".to_string())),
        force: false,
        yes: true,
        dry_run: false,
    };
    update_one(
        "button",
        &components_dir,
        Some("2.0.0"),
        &git_ref_apply,
        Kind::Update,
        Output::Text,
    )
    .unwrap();

    let fresh_registry = temp_dir();
    let fresh_components = temp_dir();
    add_button(&fresh_components, &fresh_registry, "1.0.0");
    package_component(&fresh_registry, "2.0.0");
    let err = update_one(
        "button",
        &fresh_components,
        Some("2.0.0"),
        &options(false, false, false),
        Kind::Update,
        Output::Json,
    )
    .unwrap_err();
    assert!(err.to_string().contains("JSON mode requires"));

    let untracked = temp_dir();
    write_at(
        &untracked.join("button/manifest.json"),
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    let err = update_one(
        "button",
        &untracked,
        Some("2.0.0"),
        &options(false, true, false),
        Kind::Update,
        Output::Text,
    )
    .unwrap_err();
    assert!(err.to_string().contains("not tracked"));
}

#[test]
fn update_all_covers_dry_run_json_skips_and_duplicate_plans() {
    let registry = temp_dir();
    let components_dir = temp_dir();
    add_button(&components_dir, &registry, "1.0.0");
    package_component(&registry, "2.0.0");

    update_all(
        &components_dir,
        None,
        &options(false, true, true),
        Output::Text,
    )
    .unwrap();
    let err = update_all(
        &components_dir,
        None,
        &options(false, false, false),
        Output::Json,
    )
    .unwrap_err();
    assert!(err.to_string().contains("JSON mode requires"));

    let git_ref_options = Options {
        git_ref: Some(GitRef::Tag("v1".to_string())),
        force: false,
        yes: true,
        dry_run: true,
    };
    update_all(&components_dir, None, &git_ref_options, Output::Text).unwrap();

    let empty = temp_dir();
    update_all(&empty, None, &options(false, true, false), Output::Text).unwrap();

    let lock_path = LockFile::path_in(&components_dir);
    let mut lock = LockFile::load(&lock_path).unwrap();
    let entry = lock.components.get("button@1.0.0").unwrap().clone();
    lock.components.insert("button@0.9.0".to_string(), entry);
    lock.save(&lock_path).unwrap();
    update_all(
        &components_dir,
        Some("2.0.0"),
        &options(false, true, false),
        Output::Text,
    )
    .unwrap();

    let fresh_registry = temp_dir();
    let fresh_components = temp_dir();
    add_button(&fresh_components, &fresh_registry, "1.0.0");
    package_component(&fresh_registry, "2.0.0");
    assert_eq!(
        run_update_all(
            &fresh_components,
            None,
            &options(false, false, false),
            Output::Json,
        ),
        ExitCode::FAILURE
    );

    let stale_components = temp_dir();
    add_button(&stale_components, &fresh_registry, "1.0.0");
    write_at(
        &stale_components.join("button/dist/v2.0.0/button.html"),
        "<button>stale</button>",
    );
    let stale_hash = hash_of("<button>stale</button>");
    let stale_component = component_hash(&[("button.html".to_string(), stale_hash.clone())]);
    write_at(
        &stale_components.join("button/dist/v2.0.0/manifest.json"),
        &format!(
            r#"{{"name":"button","version":"2.0.0","hash":"{stale_component}","files":{{"button.html":"{stale_hash}"}}}}"#
        ),
    );
    let err = update_all(
        &stale_components,
        Some("2.0.0"),
        &options(false, true, false),
        Output::Text,
    )
    .unwrap_err();
    assert!(err.to_string().contains("different hash"));

    let ghost_dir = temp_dir();
    let ghost_lock = LockFile::path_in(&ghost_dir);
    let mut lock = LockFile::empty();
    lock.add_component(
        crate::lock::LockEntry {
            name: "ghost".to_string(),
            version: "1.0.0".to_string(),
            source: "./missing".to_string(),
            revision: None,
            hash: "h".to_string(),
            dependents: Vec::new(),
        },
        &[],
    );
    lock.save(&ghost_lock).unwrap();
    update_all(&ghost_dir, None, &options(false, true, false), Output::Text).unwrap();
}

#[test]
fn update_all_helpers_cover_git_change_logic() {
    let entry = crate::lock::LockEntry {
        name: "button".to_string(),
        version: "1.0.0".to_string(),
        source: "git+https://example.com/ui.git".to_string(),
        revision: None,
        hash: "h".to_string(),
        dependents: Vec::new(),
    };
    assert!(git_ref_or_sha_changed(
        &options(false, true, false),
        &entry,
        "abc"
    ));
    let mut entry = entry;
    entry.revision = Some("abc".to_string());
    assert!(!git_ref_or_sha_changed(
        &options(false, true, false),
        &entry,
        "abc"
    ));
    assert!(git_ref_or_sha_changed(
        &options(false, true, false),
        &entry,
        "def"
    ));
    let mut with_ref = options(false, true, false);
    with_ref.git_ref = Some(GitRef::Tag("v1".to_string()));
    assert!(git_ref_or_sha_changed(&with_ref, &entry, "abc"));
    assert!(needs_update("1.0.0", "2.0.0", false));
    assert!(needs_update("1.0.0", "1.0.0", true));
    assert!(!needs_update("1.0.0", "1.0.0", false));
}

fn accept_plan(_plans: &[PlanEntry], _kind: Kind) -> Result<(), CliError> {
    Ok(())
}

fn reject_plan(_plans: &[PlanEntry], _kind: Kind) -> Result<(), CliError> {
    Err(CliError::message("cancelled"))
}

#[test]
fn confirmation_paths_cover_accept_and_reject() {
    let registry = temp_dir();
    let components_dir = temp_dir();
    add_button(&components_dir, &registry, "1.0.0");
    package_component(&registry, "2.0.0");
    update_one_with(
        "button",
        &components_dir,
        Some("2.0.0"),
        &options(false, false, false),
        Kind::Update,
        Output::Text,
        accept_plan,
    )
    .unwrap();
    let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
    assert!(lock.components.contains_key("button@2.0.0"));

    update_all(
        &components_dir,
        None,
        &options(false, true, false),
        Output::Text,
    )
    .unwrap();

    let fresh_registry = temp_dir();
    let fresh_components = temp_dir();
    add_button(&fresh_components, &fresh_registry, "1.0.0");
    package_component(&fresh_registry, "2.0.0");
    let err = update_one_with(
        "button",
        &fresh_components,
        Some("2.0.0"),
        &options(false, false, false),
        Kind::Update,
        Output::Text,
        reject_plan,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cancelled"));

    update_all_with(
        &fresh_components,
        None,
        &options(false, false, false),
        Output::Text,
        accept_plan,
    )
    .unwrap();
    let lock = LockFile::load(&LockFile::path_in(&fresh_components)).unwrap();
    assert!(lock.components.contains_key("button@2.0.0"));

    let reject_registry = temp_dir();
    let reject_components = temp_dir();
    add_button(&reject_components, &reject_registry, "1.0.0");
    package_component(&reject_registry, "2.0.0");
    let err = update_all_with(
        &reject_components,
        None,
        &options(false, false, false),
        Output::Text,
        reject_plan,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cancelled"));
}

#[test]
fn update_one_and_update_all_cover_io_and_source_errors() {
    let components_dir = temp_dir();
    write_at(&components_dir.join("insular.lock.json"), "not json");
    let err = update_one(
        "button",
        &components_dir,
        Some("2.0.0"),
        &options(false, true, false),
        Kind::Update,
        Output::Text,
    )
    .unwrap_err();
    assert!(!err.to_string().is_empty());

    let missing_manifest = temp_dir();
    std::fs::create_dir_all(missing_manifest.join("button")).unwrap();
    let err = update_one(
        "button",
        &missing_manifest,
        Some("2.0.0"),
        &options(false, true, false),
        Kind::Update,
        Output::Text,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot read"));

    let empty_hash = component_hash(&[]);
    let bad_source = temp_dir();
    write_at(
        &bad_source.join("button/manifest.json"),
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_at(
        &bad_source.join("button/dist/v1.0.0/manifest.json"),
        &format!(r#"{{"name":"button","version":"1.0.0","hash":"{empty_hash}","files":{{}}}}"#),
    );
    let mut lock = LockFile::empty();
    lock.add_component(
        crate::lock::LockEntry {
            name: "button".to_string(),
            version: "1.0.0".to_string(),
            source: "git+".to_string(),
            revision: None,
            hash: empty_hash.clone(),
            dependents: Vec::new(),
        },
        &[],
    );
    lock.save(&LockFile::path_in(&bad_source)).unwrap();
    let err = update_one(
        "button",
        &bad_source,
        Some("2.0.0"),
        &options(false, true, false),
        Kind::Update,
        Output::Text,
    )
    .unwrap_err();
    assert!(err.to_string().contains("empty"));

    let missing_source = temp_dir();
    write_at(
        &missing_source.join("button/manifest.json"),
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_at(
        &missing_source.join("button/dist/v1.0.0/manifest.json"),
        &format!(r#"{{"name":"button","version":"1.0.0","hash":"{empty_hash}","files":{{}}}}"#),
    );
    let mut lock = LockFile::empty();
    lock.add_component(
        crate::lock::LockEntry {
            name: "button".to_string(),
            version: "1.0.0".to_string(),
            source: "git+/definitely/missing/repo".to_string(),
            revision: None,
            hash: empty_hash,
            dependents: Vec::new(),
        },
        &[],
    );
    lock.save(&LockFile::path_in(&missing_source)).unwrap();
    let err = update_one(
        "button",
        &missing_source,
        Some("2.0.0"),
        &options(false, true, false),
        Kind::Update,
        Output::Text,
    )
    .unwrap_err();
    assert!(err.to_string().contains("failed"));

    let all_bad_lock = temp_dir();
    write_at(&all_bad_lock.join("insular.lock.json"), "not json");
    assert!(
        update_all(
            &all_bad_lock,
            None,
            &options(false, true, false),
            Output::Text
        )
        .is_err()
    );

    let all_bad_source = temp_dir();
    let mut lock = LockFile::empty();
    lock.add_component(
        crate::lock::LockEntry {
            name: "button".to_string(),
            version: "1.0.0".to_string(),
            source: "git+".to_string(),
            revision: None,
            hash: "h".to_string(),
            dependents: Vec::new(),
        },
        &[],
    );
    lock.save(&LockFile::path_in(&all_bad_source)).unwrap();
    write_at(
        &all_bad_source.join("button/manifest.json"),
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    assert!(
        update_all(
            &all_bad_source,
            None,
            &options(false, true, false),
            Output::Text
        )
        .is_err()
    );

    let all_bad_target = temp_dir();
    write_at(
        &all_bad_target.join("button/manifest.json"),
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    let mut lock = LockFile::empty();
    lock.add_component(
        crate::lock::LockEntry {
            name: "button".to_string(),
            version: "1.0.0".to_string(),
            source: "./missing-source".to_string(),
            revision: None,
            hash: "h".to_string(),
            dependents: Vec::new(),
        },
        &[],
    );
    lock.save(&LockFile::path_in(&all_bad_target)).unwrap();
    assert!(
        update_all(
            &all_bad_target,
            None,
            &options(false, true, false),
            Output::Text
        )
        .is_err()
    );

    let all_resolve_error = temp_dir();
    write_at(
        &all_resolve_error.join("button/manifest.json"),
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    let mut lock = LockFile::empty();
    lock.add_component(
        crate::lock::LockEntry {
            name: "button".to_string(),
            version: "1.0.0".to_string(),
            source: "git+/definitely/missing/repo".to_string(),
            revision: None,
            hash: "h".to_string(),
            dependents: Vec::new(),
        },
        &[],
    );
    lock.save(&LockFile::path_in(&all_resolve_error)).unwrap();
    assert!(
        update_all(
            &all_resolve_error,
            None,
            &options(false, true, false),
            Output::Text
        )
        .is_err()
    );
}

#[test]
fn execute_update_reports_git_install_error() {
    let components_dir = temp_dir();
    let component_dir = components_dir.join("button");
    write_at(
        &component_dir.join("manifest.json"),
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    let old_entry = crate::lock::LockEntry {
        name: "button".to_string(),
        version: "1.0.0".to_string(),
        source: "git+/definitely/missing/repo".to_string(),
        revision: None,
        hash: "h".to_string(),
        dependents: Vec::new(),
    };
    let mut lock = LockFile::empty();
    let operation = Operation {
        name: "button",
        component_dir: &component_dir,
        old_entry: &old_entry,
        target_version: "1.0.0",
        kind: Kind::Update,
        options: &options(false, true, false),
    };
    let err = execute_update(&operation, &mut lock, &components_dir, Output::Text).unwrap_err();
    assert!(err.to_string().contains("failed"));
}

#[test]
fn execute_helpers_cover_dependent_merging_and_replacement() {
    let mut entry = crate::lock::LockEntry {
        name: "button".to_string(),
        version: "2.0.0".to_string(),
        source: "src".to_string(),
        revision: None,
        hash: "h".to_string(),
        dependents: vec!["card@1.0.0".to_string()],
    };
    merge_dependents(
        &mut entry,
        &["card@1.0.0".to_string(), "form@1.0.0".to_string()],
    );
    assert_eq!(
        entry.dependents,
        vec!["card@1.0.0".to_string(), "form@1.0.0".to_string()]
    );

    let mut lock = LockFile::empty();
    lock.graph
        .insert("card@1.0.0".to_string(), vec!["button@1.0.0".to_string()]);
    replace_dependent_key(&mut lock, "missing@1.0.0", "button@1.0.0", "button@2.0.0");
    replace_dependent_key(&mut lock, "card@1.0.0", "other@1.0.0", "button@2.0.0");
    replace_dependent_key(&mut lock, "card@1.0.0", "button@1.0.0", "button@2.0.0");
    assert_eq!(lock.graph["card@1.0.0"], vec!["button@2.0.0".to_string()]);
}

#[test]
fn execute_update_covers_dependents_and_identity_change() {
    let registry = temp_dir();
    let components_dir = temp_dir();
    add_button(&components_dir, &registry, "1.0.0");
    package_component(&registry, "2.0.0");

    let lock_path = LockFile::path_in(&components_dir);
    let mut lock = LockFile::load(&lock_path).unwrap();
    lock.components
        .get_mut("button@1.0.0")
        .unwrap()
        .dependents
        .push("card@1.0.0".to_string());
    lock.graph
        .insert("card@1.0.0".to_string(), vec!["button@1.0.0".to_string()]);
    lock.save(&lock_path).unwrap();

    update_one(
        "button",
        &components_dir,
        Some("2.0.0"),
        &options(false, true, false),
        Kind::Update,
        Output::Text,
    )
    .unwrap();
    let lock = LockFile::load(&lock_path).unwrap();
    assert!(
        lock.components["button@2.0.0"]
            .dependents
            .contains(&"card@1.0.0".to_string())
    );
    assert_eq!(lock.graph["card@1.0.0"], vec!["button@2.0.0".to_string()]);

    let rename_registry = temp_dir();
    let rename_components = temp_dir();
    let source_dir = rename_registry.join("button");
    write_file(
        &source_dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    let files_hash = hash_of("<button>Hi</button>");
    let hash = component_hash(&[("button.html".to_string(), files_hash.clone())]);
    write_file(
        &source_dir,
        "dist/v1.0.0/manifest.json",
        &format!(
            r#"{{"name":"button","version":"1.0.0","hash":"{hash}","files":{{"button.html":"{files_hash}"}}}}"#
        ),
    );
    write_file(
        &source_dir.join("dist/v1.0.0"),
        "button.html",
        "<button>Hi</button>",
    );
    crate::add::run(
        &source_dir.to_string_lossy(),
        &rename_components,
        Some("shadcn-button"),
        false,
        Output::Text,
    );
    write_file(
        &source_dir,
        "manifest.json",
        r#"{"name":"renamed","version":"2.0.0"}"#,
    );
    write_file(
        &source_dir,
        "dist/v2.0.0/manifest.json",
        &format!(
            r#"{{"name":"renamed","version":"2.0.0","hash":"{hash}","files":{{"button.html":"{files_hash}"}}}}"#
        ),
    );
    write_file(
        &source_dir.join("dist/v2.0.0"),
        "button.html",
        "<button>Hi</button>",
    );
    let err = update_one(
        "shadcn-button",
        &rename_components,
        Some("2.0.0"),
        &options(false, true, false),
        Kind::Update,
        Output::Text,
    )
    .unwrap_err();
    assert!(err.to_string().contains("identity changed"));
}

#[test]
fn verify_helpers_cover_read_errors_and_hash_mismatch() {
    let dir = temp_dir();
    assert!(
        read_root_version(&dir)
            .unwrap_err()
            .to_string()
            .contains("cannot read")
    );
    assert!(
        read_root_name(&dir)
            .unwrap_err()
            .to_string()
            .contains("cannot read")
    );

    write_at(
        &dir.join("manifest.json"),
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    assert_eq!(read_root_version(&dir).unwrap(), "1.0.0");
    assert_eq!(read_root_name(&dir).unwrap(), "button");

    let files_hash = hash_of("<button></button>");
    let hash = component_hash(&[("button.html".to_string(), files_hash.clone())]);
    write_at(
        &dir.join("dist/v1.0.0/manifest.json"),
        &format!(
            r#"{{"name":"button","version":"1.0.0","hash":"{hash}","files":{{"button.html":"{files_hash}"}}}}"#
        ),
    );
    write_at(&dir.join("dist/v1.0.0/button.html"), "<button></button>");
    assert!(verify_no_local_modifications(&dir, "1.0.0", &hash, "button").is_ok());
    let err = verify_no_local_modifications(&dir, "1.0.0", "wrong", "button").unwrap_err();
    assert!(err.to_string().contains("local modifications"));

    write_at(&dir.join("dist/v1.0.0/button.html"), "changed");
    let err = verify_no_local_modifications(&dir, "1.0.0", &hash, "button").unwrap_err();
    assert!(err.to_string().contains("local modifications"));

    let missing_file = temp_dir();
    write_at(
        &missing_file.join("manifest.json"),
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_at(
        &missing_file.join("dist/v1.0.0/manifest.json"),
        &format!(
            r#"{{"name":"button","version":"1.0.0","hash":"{hash}","files":{{"button.html":"{files_hash}"}}}}"#
        ),
    );
    let err = verify_no_local_modifications(&missing_file, "1.0.0", &hash, "button").unwrap_err();
    assert!(err.to_string().contains("local modifications"));

    let missing_manifest = temp_dir();
    write_at(
        &missing_manifest.join("manifest.json"),
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    let err =
        verify_no_local_modifications(&missing_manifest, "1.0.0", &hash, "button").unwrap_err();
    assert!(err.to_string().contains("local modifications"));

    let source = Source::parse("./button").unwrap();
    assert_eq!(source.base(), "./button");
}
