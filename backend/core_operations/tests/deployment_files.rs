//! Checks on the scripts and config that run the shop. Scripts are copied to a temporary
//! folder with a made-up `.env` and stand-ins for `cargo` and `docker`, so nothing real runs.

use std::path::{Path, PathBuf};
use std::process::Command;

fn backend_file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(name)
}

fn read(name: &str) -> String {
    std::fs::read_to_string(backend_file(name)).unwrap()
}

/// A temporary folder holding copies of `scripts`; deleted when dropped.
struct Sandbox(PathBuf);

impl Sandbox {
    fn new(scripts: &[&str], dot_env: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sudattas-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        for script in scripts {
            std::fs::copy(backend_file(script), dir.join(script)).unwrap();
        }
        std::fs::write(dir.join(".env"), dot_env).unwrap();
        Self(dir)
    }

    fn path_with_stand_ins(&self) -> std::ffi::OsString {
        let mut paths = vec![self.0.join("bin")];
        paths.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
        std::env::join_paths(paths).unwrap()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Git Bash on Windows; plain `bash` there may be WSL, which cannot see these files.
fn bash() -> Command {
    let git_bash = Path::new(r"C:\Program Files\Git\bin\bash.exe");
    Command::new(if git_bash.exists() {
        git_bash.as_os_str().to_owned()
    } else {
        "bash".into()
    })
}

const TEST_ENV: &str = "DATABASE_URL=mysql://live/LIVE\n\
    TEST_DATABASE_URL=\"mysql://u:p@127.0.0.1/FROM_ENV_TEST\"\n\
    INTERNAL_API_SECRET=secret-from-dot-env\n";

fn assert_uses_dot_env(output: std::process::Output) {
    let text = String::from_utf8_lossy(&output.stdout).replace('\r', "")
        + &String::from_utf8_lossy(&output.stderr);
    assert!(
        text.contains("secret=secret-from-dot-env"),
        "script should take the secret from .env"
    );
    assert!(
        text.contains("db=mysql://u:p@127.0.0.1/FROM_ENV_TEST"),
        "script should run against TEST_DATABASE_URL from .env"
    );
}

#[test]
fn run_tests_sh_takes_the_secret_from_dot_env() {
    let sandbox = Sandbox::new(&["run_tests.sh"], TEST_ENV);
    std::fs::write(
        sandbox.0.join("bin/cargo"),
        "#!/bin/sh\necho \"secret=$INTERNAL_API_SECRET\"\necho \"db=$DATABASE_URL\"\n",
    )
    .unwrap();
    let output = bash()
        .args([
            "-c",
            "chmod +x bin/cargo; export PATH=\"$PWD/bin:$PATH\"; bash ./run_tests.sh",
        ])
        .env_remove("INTERNAL_API_SECRET")
        .env_remove("TEST_DATABASE_URL")
        .current_dir(&sandbox.0)
        .output()
        .unwrap();
    assert_uses_dot_env(output);
}

#[cfg(windows)]
#[test]
fn run_tests_ps1_takes_the_secret_from_dot_env() {
    let sandbox = Sandbox::new(&["run_tests.ps1"], TEST_ENV);
    std::fs::write(
        sandbox.0.join("bin/cargo.cmd"),
        "@echo secret=%INTERNAL_API_SECRET%\r\n@echo db=%DATABASE_URL%\r\n",
    )
    .unwrap();
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            "run_tests.ps1",
        ])
        .env("PATH", sandbox.path_with_stand_ins())
        .env_remove("INTERNAL_API_SECRET")
        .env_remove("TEST_DATABASE_URL")
        .current_dir(&sandbox.0)
        .output()
        .unwrap();
    assert_uses_dot_env(output);
}

#[test]
fn public_proxy_strips_internal_login_headers() {
    let caddyfile = read("Caddyfile");
    let backend_block = caddyfile
        .split("handle @backend {")
        .nth(1)
        .and_then(|rest| rest.split("\n\t}").next())
        .expect("backend block");
    for header in ["X-Internal-Auth", "X-Customer-User-Id"] {
        assert!(
            backend_block.contains(&format!("header_up -{header}")),
            "Caddy must not forward {header} from the public"
        );
    }
}

const LIVE_ENV: &str = "DATABASE_URL=mysql://root:pw@127.0.0.1:3306/SUDATTAS\n";
const TODAY: &str =
    "today: \u{20b9}5,000 for \u{09aa}\u{09cd}\u{09b0}\u{09bf}\u{09af}\u{09bc}\u{09be}\n";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shell {
    Bash,
    PowerShell,
}

fn shells() -> Vec<Shell> {
    if cfg!(windows) {
        vec![Shell::Bash, Shell::PowerShell]
    } else {
        vec![Shell::Bash]
    }
}

/// A copy of the database scripts wired to `fixtures/fake_docker.sh`.
struct Shop {
    sandbox: Sandbox,
    shell: Shell,
}

impl Shop {
    fn new(shell: Shell) -> Self {
        let sandbox = Sandbox::new(
            &[
                "docker-compose.yml",
                "start-services.sh",
                "start-services.ps1",
                "backup-db.sh",
                "backup-db.ps1",
                "restore-db.sh",
                "restore-db.ps1",
            ],
            LIVE_ENV,
        );
        let dir = &sandbox.0;
        for folder in [
            "state",
            "database/db-backups",
            "database/sql_dump",
            "core_db_entities/src/entity",
        ] {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
        }
        std::fs::write(dir.join("database/sql_dump/01_schema.sql"), "schema").unwrap();
        for step in [
            "apply-db-migrations",
            "assert-required-schema",
            "core_db_entities/src/entity/generate",
        ] {
            std::fs::write(dir.join(format!("{step}.sh")), "exit 0\n").unwrap();
            std::fs::write(dir.join(format!("{step}.ps1")), "exit 0\n").unwrap();
        }
        std::fs::write(
            dir.join("bin/docker"),
            include_str!("fixtures/fake_docker.sh").replace('\r', ""),
        )
        .unwrap();
        Self { sandbox, shell }
    }

    /// MySQL as it is today: data in an unnamed volume, lost when the container is removed.
    fn with_unnamed_volume(shell: Shell) -> Self {
        let shop = Self::new(shell);
        shop.set("container", "unnamed\n");
        shop.set("running", "");
        shop.set("unnamed", TODAY);
        shop
    }

    fn state(&self, name: &str) -> PathBuf {
        self.sandbox.0.join("state").join(name)
    }

    fn set(&self, name: &str, value: &str) {
        std::fs::write(self.state(name), value).unwrap();
    }

    fn add_old_backup(&self) {
        std::fs::write(
            self.sandbox
                .0
                .join("database/db-backups/db-backup-20200101-000000.sql"),
            "last month\n-- Dump completed on 2020-01-01\n",
        )
        .unwrap();
    }

    fn backups(&self) -> Vec<PathBuf> {
        std::fs::read_dir(self.sandbox.0.join("database/db-backups"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|e| e == "sql"))
            .collect()
    }

    /// What the database in the named volume holds, if there is one.
    fn database(&self) -> Option<String> {
        std::fs::read_to_string(self.state("named")).ok()
    }

    fn run(&self, script: &str, flag: &str, failing: &str) -> bool {
        let mut command = match self.shell {
            Shell::Bash => {
                let mut command = bash();
                command.args([
                    "-c",
                    &format!(
                        "chmod +x bin/docker *.sh; export PATH=\"$PWD/bin:/usr/bin:/bin\"; bash ./{script}.sh {flag}"
                    ),
                ]);
                command
            }
            Shell::PowerShell => {
                let bash = bash().get_program().to_string_lossy().into_owned();
                let mut command = Command::new("powershell");
                command.args([
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-Command",
                    &format!(
                        "function global:docker {{ & '{bash}' '{fake}' @args }}; & ./{script}.ps1 {flag}; exit $LASTEXITCODE",
                        fake = self.sandbox.0.join("bin/docker").display()
                    ),
                ]);
                command
            }
        };
        let output = command
            // Even if the stand-in were bypassed, a real docker could not reach a server.
            .env("DOCKER_HOST", "tcp://127.0.0.1:1")
            .env("STATE", self.sandbox.0.join("state"))
            .env(failing, "1")
            .stdin(std::process::Stdio::null())
            .current_dir(&self.sandbox.0)
            .output()
            .unwrap();
        println!(
            "[{:?} {script} {flag}] {}\n{}{}",
            self.shell,
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        output.status.success()
    }

    fn start(&self, flag: &str) -> bool {
        self.run("start-services", flag, "NOTHING_FAILS")
    }

    fn flag(&self, bash: &'static str, powershell: &'static str) -> &'static str {
        match self.shell {
            Shell::Bash => bash,
            Shell::PowerShell => powershell,
        }
    }
}

#[test]
fn first_start_moves_the_current_database_into_a_named_volume() {
    for shell in shells() {
        let shop = Shop::with_unnamed_volume(shell);
        shop.add_old_backup();
        assert!(shop.start(""));
        assert_eq!(shop.database().as_deref(), Some(TODAY), "{shell:?}");
    }
}

#[test]
fn first_start_after_a_reboot_still_uses_the_current_database() {
    for shell in shells() {
        let shop = Shop::with_unnamed_volume(shell);
        shop.add_old_backup();
        std::fs::remove_file(shop.state("running")).unwrap();
        assert!(shop.start(""));
        assert_eq!(shop.database().as_deref(), Some(TODAY), "{shell:?}");
    }
}

#[test]
fn restarting_after_compose_down_keeps_the_newest_data() {
    for shell in shells() {
        let shop = Shop::new(shell);
        shop.add_old_backup();
        shop.set("named", TODAY);
        assert!(shop.start(""));
        assert_eq!(shop.database().as_deref(), Some(TODAY), "{shell:?}");
    }
}

#[test]
fn a_missing_database_is_reported_instead_of_silently_replaced_by_an_old_backup() {
    for shell in shells() {
        let shop = Shop::new(shell);
        shop.add_old_backup();
        assert!(!shop.start(""), "{shell:?} should stop and ask");
        assert_eq!(shop.database(), None);

        assert!(shop.start(shop.flag("--restore-latest", "-RestoreLatest")));
        assert_eq!(
            shop.database().as_deref(),
            Some("last month\n"),
            "{shell:?}"
        );
    }
}

#[test]
fn a_failed_backup_stops_the_start_and_leaves_no_broken_dump() {
    for shell in shells() {
        let shop = Shop::with_unnamed_volume(shell);
        assert!(!shop.run("start-services", "", "FAIL_DUMP"), "{shell:?}");
        assert!(shop.state("running").exists(), "{shell:?} removed MySQL");
        assert_eq!(shop.backups(), Vec::<PathBuf>::new(), "{shell:?}");
    }
}

#[test]
fn a_failed_restore_is_finished_by_the_next_start() {
    for shell in shells() {
        let shop = Shop::with_unnamed_volume(shell);
        assert!(!shop.run("start-services", "", "FAIL_RESTORE"), "{shell:?}");
        assert!(shop.start(""));
        assert_eq!(shop.database().as_deref(), Some(TODAY), "{shell:?}");

        // Once finished, later starts must not bring that dump back.
        shop.set("named", "tomorrow\n");
        assert!(shop.start(""));
        assert_eq!(shop.database().as_deref(), Some("tomorrow\n"), "{shell:?}");
    }
}

#[test]
fn fresh_start_backs_up_first_and_then_begins_empty() {
    for shell in shells() {
        let shop = Shop::new(shell);
        shop.set("named", TODAY);
        assert!(shop.start(shop.flag("--fresh", "-Fresh")));
        assert_eq!(
            shop.database().as_deref(),
            Some("empty schema\n"),
            "{shell:?}"
        );
        let backup = std::fs::read_to_string(&shop.backups()[0]).unwrap();
        assert!(backup.starts_with(TODAY), "{shell:?}");
    }
}

#[test]
fn a_new_installation_starts_with_the_schema() {
    for shell in shells() {
        let shop = Shop::new(shell);
        assert!(shop.start(""));
        assert_eq!(
            shop.database().as_deref(),
            Some("empty schema\n"),
            "{shell:?}"
        );
    }
}

/// C9: the PowerShell backup used to decode the dump with the wrong code page.
#[test]
fn backups_keep_non_english_text_byte_for_byte() {
    for shell in shells() {
        let shop = Shop::with_unnamed_volume(shell);
        assert!(shop.run("backup-db", "", "NOTHING_FAILS"));
        assert_eq!(
            std::fs::read(&shop.backups()[0]).unwrap(),
            format!("{TODAY}-- Dump completed on 2026-12-31\n").into_bytes(),
            "{shell:?}"
        );
    }
}
