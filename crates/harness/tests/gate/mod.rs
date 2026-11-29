use crate::repository_root;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, ExitStatus};
use std::time::{SystemTime, UNIX_EPOCH};

const DATABASE: &str = "advisory db";
const HASH: &str = "0123456789abcdef0123456789abcdef01234567";

struct GateRun {
    status: ExitStatus,
    stdout: String,
    calls: String,
}

fn write_stub(path: &Path, script: &str) {
    fs::write(path, script).expect("write stub");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("make stub executable");
}

fn run_gate(case: &str, age_days: Option<u64>, audit_status: u8) -> GateRun {
    let root = std::env::temp_dir().join(format!("typegpu-gate-{case}-{}", std::process::id()));
    fs::create_dir(&root).expect("create temporary repository");
    let tools = root.join("tools");
    fs::create_dir(&tools).expect("create tools directory");
    fs::create_dir(root.join(DATABASE)).expect("create advisory database directory");
    fs::copy(
        repository_root().join("tools/gate.sh"),
        tools.join("gate.sh"),
    )
    .expect("copy gate");
    write_stub(
        &tools.join("cargo"),
        r#"#!/bin/sh
printf '%s\n' "$*" >> calls
if [ "$2" = audit ]; then
    [ "$#" = 6 ] && [ "$6" = "$ADVISORY_DB" ] || exit 2
    if [ "$AUDIT_STATUS" = 0 ]; then
        echo "audit stub ran"
    else
        echo "vulnerability: RUSTSEC-0000-0001"
    fi
    exit "$AUDIT_STATUS"
fi
"#,
    );
    write_stub(
        &tools.join("git"),
        r#"#!/bin/sh
[ "$#" = 5 ] && [ "$1" = -C ] && [ "$2" = "$ADVISORY_DB" ] || exit 1
[ "$3" = log ] && [ "$4" = -1 ] && [ -n "$COMMIT_TIME" ] || exit 1
case "$5" in
    --format=%ct) echo "$COMMIT_TIME" ;;
    --format=%H) echo "$COMMIT_HASH" ;;
    *) exit 1 ;;
esac
"#,
    );
    write_stub(
        &tools.join("hygiene.sh"),
        "#!/bin/sh\necho hygiene >> calls\n",
    );
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let commit_time = age_days.map(|days| (now - days * 86_400).to_string());
    let output = Command::new("sh")
        .arg("tools/gate.sh")
        .current_dir(&root)
        .env("CARGO", "tools/cargo")
        .env("GIT", "tools/git")
        .env("ADVISORY_DB", DATABASE)
        .env("COMMIT_TIME", commit_time.unwrap_or_default())
        .env("COMMIT_HASH", HASH)
        .env("AUDIT_STATUS", audit_status.to_string())
        .output()
        .expect("run gate fixture");
    let calls = fs::read_to_string(root.join("calls")).expect("read command log");
    fs::remove_dir_all(root).expect("remove temporary repository");
    GateRun {
        status: output.status,
        stdout: String::from_utf8(output.stdout).expect("read gate output"),
        calls,
    }
}

/// The gate audits a fresh database after hygiene and prints its final status.
#[test]
fn fresh_database_passes() {
    let run = run_gate("fresh", Some(1), 0);
    assert!(run.status.success(), "{}", run.stdout);
    assert!(
        run.calls.ends_with(&format!(
            "hygiene\n--offline audit --no-fetch --no-yanked --db {DATABASE}\n"
        )),
        "{}",
        run.calls
    );
    assert!(
        run.stdout.contains(&format!(
            "advisory-db: {DATABASE} commit {HASH} age-days 1\naudit stub ran\n"
        )),
        "{}",
        run.stdout
    );
    assert_eq!(run.stdout.lines().last(), Some("gate: green"));
}

/// A vulnerability ends the gate after the audit prints the advisory.
#[test]
fn vulnerability_fails() {
    let run = run_gate("vulnerability", Some(1), 1);
    assert!(!run.status.success(), "{}", run.stdout);
    assert!(run
        .stdout
        .lines()
        .any(|line| line == "vulnerability: RUSTSEC-0000-0001"));
    assert!(!run.stdout.lines().any(|line| line.starts_with("gate:")));
}

/// The gate reports the age of a stale database and still runs the audit.
#[test]
fn stale_database_fails() {
    let run = run_gate("stale", Some(91), 0);
    assert!(!run.status.success(), "{}", run.stdout);
    assert!(
        run.stdout.contains(&format!(
            "advisory-db: {DATABASE} commit {HASH} age-days 91\n\
         gate-audit-stale: the advisory database is 91 days old; the limit is 90\naudit stub ran\n"
        )),
        "{}",
        run.stdout
    );
    assert!(!run.stdout.lines().any(|line| line.starts_with("gate:")));
}

/// The gate reports an unreadable database and still runs the audit.
#[test]
fn unreadable_database_fails() {
    let run = run_gate("unreadable", None, 0);
    assert!(!run.status.success(), "{}", run.stdout);
    assert!(
        run.stdout.contains(&format!(
            "advisory-db: {DATABASE} unreadable\naudit stub ran\n"
        )),
        "{}",
        run.stdout
    );
    assert!(!run.stdout.lines().any(|line| line.starts_with("gate:")));
}
