use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use tempfile::tempdir;

fn run(root: &Path, command: &str, input: &str, force: bool) -> Output {
    let mut command = {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_dbdm"));
        cmd.arg(command).current_dir(root);
        cmd
    };
    if force {
        command.arg("--force");
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    output
}

fn config(root: &Path, target: &str) {
    fs::write(
        root.join("dbdm.conf"),
        format!("copy = !here/source {target}\n"),
    )
    .unwrap();
}

#[test]
fn copies_to_directory_and_remains_independent() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join("source"), "original\n").unwrap();
    fs::create_dir(root.join("dest")).unwrap();
    config(root, "!here/dest/");
    run(root, "sync", "", false);
    let target = root.join("dest/source");
    assert!(fs::symlink_metadata(&target).unwrap().is_file());
    assert_eq!(fs::read_to_string(&target).unwrap(), "original\n");
    let check = run(root, "check", "", false);
    assert!(String::from_utf8_lossy(&check.stdout).contains("\x1b[32m"));
    let repeated = run(root, "sync", "", false);
    assert!(String::from_utf8_lossy(&repeated.stdout).contains("ignored:"));
    fs::write(root.join("source"), "new\n").unwrap();
    assert_eq!(fs::read_to_string(&target).unwrap(), "original\n");
    let check = run(root, "check", "", false);
    assert!(String::from_utf8_lossy(&check.stdout).contains("\x1b[31m"));
}

#[test]
fn conflicts_show_diff_and_allow_skip_or_replace() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join("source"), "new\n").unwrap();
    fs::write(root.join("target"), "old\n").unwrap();
    config(root, "!here/target");
    let output = run(root, "sync", "s\ny\n", false);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Conflict at:"));
    assert!(text.contains("-new\n"));
    assert!(text.contains("+old\n"));
    assert_eq!(fs::read_to_string(root.join("target")).unwrap(), "old\n");
    run(root, "sync", "r\ny\n", false);
    assert_eq!(fs::read_to_string(root.join("target")).unwrap(), "new\n");
    assert!(fs::symlink_metadata(root.join("target")).unwrap().is_file());
}

#[test]
fn empty_targets_still_prompt_and_eof_is_safe() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join("source"), "new").unwrap();
    fs::write(root.join("target"), "").unwrap();
    config(root, "!here/target");
    let output = run(root, "sync", "", false);
    assert!(String::from_utf8_lossy(&output.stdout).contains("Conflict at:"));
    assert_eq!(fs::read(root.join("target")).unwrap(), b"");
    run(root, "sync", "", true);
    assert_eq!(fs::read(root.join("target")).unwrap(), b"new");
}

#[test]
fn replaces_symlinks_without_modifying_their_referents() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join("source"), "new").unwrap();
    fs::write(root.join("other"), "old").unwrap();
    config(root, "!here/target");
    for referent in ["other", "source", "missing"] {
        std::os::unix::fs::symlink(root.join(referent), root.join("target")).unwrap();
        run(root, "sync", "", true);
        assert!(fs::symlink_metadata(root.join("target")).unwrap().is_file());
        assert_eq!(fs::read(root.join("target")).unwrap(), b"new");
        assert_eq!(fs::read(root.join("other")).unwrap(), b"old");
        assert_eq!(fs::read(root.join("source")).unwrap(), b"new");
        fs::remove_file(root.join("target")).unwrap();
    }
}

#[test]
fn copy_validation_and_mixed_configs() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join("source"), "new").unwrap();
    fs::create_dir(root.join("dir")).unwrap();
    let path = root.join("dbdm.conf");
    for entry in [
        format!(
            "copy = {} {}",
            root.join("missing").display(),
            root.join("target").display()
        ),
        format!(
            "copy = {} {}",
            root.join("dir").display(),
            root.join("target").display()
        ),
        format!(
            "copy = {} {}/",
            root.join("source").display(),
            root.join("missing").display()
        ),
    ] {
        fs::write(&path, entry).unwrap();
        assert!(dbdm::config_parser::read_config(&path).is_err());
    }
    fs::write(
        &path,
        format!(
            "copy = {0}/source {0}/target\nlink = {0}/source {0}/linked\n",
            root.display()
        ),
    )
    .unwrap();
    let parsed = dbdm::config_parser::read_config(&path).unwrap();
    assert_eq!(parsed.copies.len(), 1);
    assert_eq!(parsed.links.len(), 1);
    run(root, "sync", "", false);
    assert!(fs::symlink_metadata(root.join("target")).unwrap().is_file());
    assert!(
        fs::symlink_metadata(root.join("linked"))
            .unwrap()
            .file_type()
            .is_symlink()
    );
}

#[test]
fn failed_copy_preserves_existing_destination() {
    let tmp = tempdir().unwrap();
    let source = tmp.path().join("missing");
    let target = tmp.path().join("target");
    fs::write(&target, "keep").unwrap();
    assert!(dbdm::replace_copy(&source, &target).is_err());
    assert_eq!(fs::read(&target).unwrap(), b"keep");
    fs::create_dir(tmp.path().join("source")).unwrap();
    assert!(dbdm::replace_copy(&tmp.path().join("source"), &target).is_err());
    assert_eq!(fs::read(&target).unwrap(), b"keep");
}
