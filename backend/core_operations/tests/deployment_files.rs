//! Checks on the scripts and config that run the shop. Scripts are copied to a temporary
//! folder with a made-up `.env` and stand-ins for `cargo` and `docker`, so nothing real runs.

use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "deployment/helpers.rs"]
mod helpers;
#[path = "deployment/server.rs"]
mod server;
#[path = "deployment/settings.rs"]
mod settings;

fn backend_file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(name)
}

fn read(name: &str) -> String {
    std::fs::read_to_string(backend_file(name)).unwrap()
}

/// Git stores most scripts as not executable, which is how a Linux server gets them.
fn copy_without_executable_bit(from: &Path, to: &Path) {
    std::fs::write(to, std::fs::read(from).unwrap()).unwrap();
}

/// A temporary folder holding copies of `scripts`; deleted when dropped.
struct Sandbox(PathBuf);

impl Sandbox {
    fn new(scripts: &[&str], dot_env: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sudattas-{}", uuid::Uuid::new_v4()));
        for folder in ["bin", "scripts"] {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
        }
        for script in scripts {
            copy_without_executable_bit(&backend_file(script), &dir.join(script));
        }
        std::fs::write(dir.join(".env"), dot_env).unwrap();
        Self(dir)
    }

    /// Only the PowerShell test needs this.
    #[cfg(windows)]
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
    let sandbox = Sandbox::new(&["run_tests.sh", "scripts/test-env.sh"], TEST_ENV);
    std::fs::write(
        sandbox.0.join("bin/cargo"),
        "#!/bin/sh\necho \"secret=$INTERNAL_API_SECRET\"\necho \"db=$TEST_DATABASE_URL\"\n",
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
    let sandbox = Sandbox::new(&["run_tests.ps1", "scripts/test-env.ps1"], TEST_ENV);
    std::fs::write(
        sandbox.0.join("bin/cargo.cmd"),
        "@echo secret=%INTERNAL_API_SECRET%\r\n@echo db=%TEST_DATABASE_URL%\r\n",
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

#[test]
fn every_upstream_gets_the_visitors_real_address() {
    let caddyfile = read("Caddyfile");
    let upstreams: Vec<_> = caddyfile.split("\treverse_proxy ").skip(1).collect();
    assert_eq!(upstreams.len(), 4);
    for upstream in upstreams {
        let block = upstream.split("\n\t\t}").next().unwrap();
        assert!(
            block.contains("header_up X-Real-IP {client_ip}")
                // The alert server reads this one instead.
                || block.contains("header_up X-Forwarded-For {client_ip}"),
            "a visitor can send their own X-Real-IP to: {upstream}"
        );
    }
}

/// https://www.cloudflare.com/ips/
const CLOUDFLARE_RANGES: &[&str] = &[
    "173.245.48.0/20",
    "103.21.244.0/22",
    "103.22.200.0/22",
    "103.31.4.0/22",
    "141.101.64.0/18",
    "108.162.192.0/18",
    "190.93.240.0/20",
    "188.114.96.0/20",
    "197.234.240.0/22",
    "198.41.128.0/17",
    "162.158.0.0/15",
    "104.16.0.0/13",
    "104.24.0.0/14",
    "172.64.0.0/13",
    "131.0.72.0/22",
    "2400:cb00::/32",
    "2606:4700::/32",
    "2803:f800::/32",
    "2405:b500::/32",
    "2405:8100::/32",
    "2a06:98c0::/29",
    "2c0f:f248::/32",
];

#[test]
fn caddy_sees_visitors_behind_cloudflare() {
    let caddyfile = read("Caddyfile");
    let servers = caddyfile
        .split("servers {")
        .nth(1)
        .and_then(|rest| rest.split("\n\t}").next())
        .expect("servers block");
    let trusted: Vec<&str> = servers
        .split("trusted_proxies static")
        .nth(1)
        .expect("trusted proxies")
        .split_whitespace()
        .collect();
    assert!(
        trusted.contains(&"private_ranges"),
        "the dev tunnel needs it"
    );
    for range in CLOUDFLARE_RANGES {
        assert!(trusted.contains(range), "{range} is not trusted");
    }
    // Without this Caddy believes the first address in X-Forwarded-For, which the visitor chooses.
    assert!(trusted.contains(&"trusted_proxies_strict"));
}

#[test]
fn guest_sessions_cannot_fill_the_servers_memory() {
    let compose = read("docker-compose.yml").replace("\r\n", "\n");
    let redis = compose.split("\n  redis:\n").nth(1).unwrap();
    let redis = redis.split("\n\n").next().unwrap();
    assert!(
        redis.contains("--maxmemory 128mb --maxmemory-policy volatile-lru"),
        "{redis}"
    );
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
                "start-dev.sh",
                "start-dev.ps1",
                "start-server.sh",
                "start-server.ps1",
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
        let anonymise = "database/anonymise_test_copy.sql";
        if backend_file(anonymise).exists() {
            std::fs::copy(backend_file(anonymise), dir.join(anonymise)).unwrap();
        }
        for step in [
            "apply-db-migrations",
            "assert-required-schema",
            "core_db_entities/src/entity/generate",
        ] {
            // Each writes down that it ran.
            let name = match step {
                "apply-db-migrations" => "migrate",
                _ => step,
            };
            std::fs::write(
                dir.join(format!("{step}.sh")),
                format!("echo {name} >> \"$STATE/calls\"\n[ {name} != migrate ] || [ -z \"$FAIL_MIGRATION\" ]\n"),
            )
            .unwrap();
            std::fs::write(
                dir.join(format!("{step}.ps1")),
                format!(
                    "Add-Content \"$env:STATE/calls\" '{name}'\n\
                     if ('{name}' -eq 'migrate' -and $env:FAIL_MIGRATION) {{ exit 1 }}\nexit 0\n"
                ),
            )
            .unwrap();
        }
        std::fs::write(
            dir.join("bin/docker"),
            include_str!("fixtures/fake_docker.sh").replace('\r', ""),
        )
        .unwrap();
        std::fs::write(dir.join("bin/sleep"), "#!/bin/sh\n").unwrap();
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

    /// Everything asked of docker, and the steps that ran, in order.
    fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(self.state("calls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// What the database in the named volume holds, if there is one.
    fn database(&self) -> Option<String> {
        std::fs::read_to_string(self.state("named")).ok()
    }

    fn run(&self, script: &str, flag: &str, failing: &str) -> bool {
        self.run_and_read(script, flag, failing).0
    }

    /// Whether the script succeeded, and everything it printed.
    fn run_and_read(&self, script: &str, flag: &str, failing: &str) -> (bool, String) {
        let mut command = match self.shell {
            Shell::Bash => {
                let mut command = bash();
                command.args([
                    "-c",
                    &format!(
                        "chmod +x bin/*; export PATH=\"$PWD/bin:/usr/bin:/bin\"; bash ./{script}.sh {flag}"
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
                        "function global:docker {{ & '{bash}' '{fake}' @args }}; \
                         function global:Start-Sleep {{ }}; & ./{script}.ps1 {flag}; exit $LASTEXITCODE",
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
            .env_remove("APP_ENV")
            .env(failing, "1")
            .stdin(std::process::Stdio::null())
            .current_dir(&self.sandbox.0)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr);
        println!(
            "[{:?} {script} {flag}] {}\n{text}",
            self.shell, output.status
        );
        (output.status.success(), text)
    }

    fn start(&self, flag: &str) -> bool {
        self.run("start-dev", flag, "NOTHING_FAILS")
    }

    fn flag(&self, bash: &'static str, powershell: &'static str) -> &'static str {
        match self.shell {
            Shell::Bash => bash,
            Shell::PowerShell => powershell,
        }
    }
}

/// R4: on a server the second start failed with "Permission denied". Git Bash on Windows ignores
/// the executable bit, so running the scripts there cannot show this.
#[test]
fn scripts_start_each_other_through_bash() {
    for folder in ["", "scripts"] {
        for entry in std::fs::read_dir(backend_file(folder)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|extension| extension != "sh") {
                continue;
            }
            for line in std::fs::read_to_string(&path).unwrap().lines() {
                let command = line
                    .trim()
                    .trim_start_matches("if ")
                    .trim_start_matches("! ");
                let program = command.split_whitespace().next().unwrap_or("");
                let program = program.trim_end_matches(';').trim_matches('"');
                assert!(
                    program.contains('=') || !program.ends_with(".sh"),
                    "{} needs the executable bit: {line}",
                    path.display()
                );
            }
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
        assert!(!shop.run("start-dev", "", "FAIL_DUMP"), "{shell:?}");
        assert!(shop.state("running").exists(), "{shell:?} removed MySQL");
        assert_eq!(shop.backups(), Vec::<PathBuf>::new(), "{shell:?}");
    }
}

/// R17: MySQL keeps the password its data was created with, whatever `.env` says later.
#[test]
fn a_changed_password_is_reported_as_such_and_changes_nothing() {
    for shell in shells() {
        let shop = Shop::with_unnamed_volume(shell);
        let (started, text) = shop.run_and_read("start-dev", "", "WRONG_PASSWORD");
        assert!(!started, "{shell:?}");
        // PowerShell wraps long error lines.
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(text.contains("SECRETS_ROTATION.md"), "{shell:?}: {text}");
        assert!(!text.contains("did not become ready"), "{shell:?}: {text}");
        assert!(shop.state("running").exists(), "{shell:?} removed MySQL");
        assert_eq!(shop.backups(), Vec::<PathBuf>::new(), "{shell:?}");
    }
}

/// R19: the container's data used to replace the volume's, which had no backup.
#[test]
fn two_databases_are_reported_and_both_can_be_kept() {
    for shell in shells() {
        let shop = Shop::with_unnamed_volume(shell);
        shop.set("named", "newer shop\n");
        for flag in [
            "",
            shop.flag("--restore-latest", "-RestoreLatest"),
            shop.flag("--fresh", "-Fresh"),
        ] {
            assert!(!shop.start(flag), "{shell:?} {flag} should stop and ask");
            assert_eq!(shop.database().as_deref(), Some("newer shop\n"));
            assert!(shop.state("unnamed").exists(), "{shell:?} {flag}");
        }

        // The way out that the message describes.
        assert!(shop.run("backup-db", "", "NOTHING_FAILS"));
        // Backups are named by the second, and this test is faster than a person.
        let by_hand = shop.backups().remove(0);
        std::fs::rename(&by_hand, by_hand.with_file_name("db-backup-by-hand.sql")).unwrap();
        for lost_with_the_container in ["container", "running", "unnamed"] {
            std::fs::remove_file(shop.state(lost_with_the_container)).unwrap();
        }
        assert!(shop.start(shop.flag("--restore-latest", "-RestoreLatest")));
        assert_eq!(shop.database().as_deref(), Some(TODAY), "{shell:?}");
        let saved: String = shop
            .backups()
            .iter()
            .map(|path| std::fs::read_to_string(path).unwrap())
            .collect();
        assert!(saved.contains("newer shop") && saved.contains(TODAY));
    }
}

#[test]
fn a_failed_restore_is_finished_by_the_next_start() {
    for shell in shells() {
        let shop = Shop::with_unnamed_volume(shell);
        assert!(!shop.run("start-dev", "", "FAIL_RESTORE"), "{shell:?}");
        assert!(shop.start(""));
        assert_eq!(shop.database().as_deref(), Some(TODAY), "{shell:?}");

        // Once finished, later starts must not bring that dump back.
        shop.set("named", "tomorrow\n");
        assert!(shop.start(""));
        assert_eq!(shop.database().as_deref(), Some("tomorrow\n"), "{shell:?}");
    }
}

/// R18: the first try backs up the current data, which made that the newest file.
#[test]
fn retrying_a_restore_uses_the_same_backup_again() {
    for shell in shells() {
        let shop = Shop::new(shell);
        shop.add_old_backup();
        shop.set("named", TODAY);
        let flag = shop.flag("--restore-latest", "-RestoreLatest");
        assert!(!shop.run("start-dev", flag, "FAIL_RESTORE"));
        assert!(shop.start(flag));
        assert_eq!(
            shop.database().as_deref(),
            Some("last month\n"),
            "{shell:?}"
        );
        // The half restored database is not worth a backup.
        assert_eq!(shop.backups().len(), 2, "{shell:?}");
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

/// M59: the scripts only looked for some older tables.
#[test]
fn the_schema_check_names_a_migration_that_was_not_applied() {
    const TABLES: &str =
        "RefundAttempts\nReturnRequests\nReturnRequestItems\nOrderInventoryRestores\n\
        OrderInventoryRestoreItems\nInvoices\nschema_migrations\n";
    for shell in shells() {
        let shop = Shop::with_unnamed_volume(shell);
        let dir = &shop.sandbox.0;
        for extension in ["sh", "ps1"] {
            let script = format!("assert-required-schema.{extension}");
            copy_without_executable_bit(&backend_file(&script), &dir.join(&script));
        }
        std::fs::create_dir_all(dir.join("database/migrations")).unwrap();
        for name in ["2026-01-01_first.sql", "2026-02-01_second.sql"] {
            std::fs::write(dir.join("database/migrations").join(name), "").unwrap();
        }
        shop.set("tables", TABLES);
        shop.set("applied", "2026-01-01_first.sql\n");
        let (passed, text) = shop.run_and_read("assert-required-schema", "", "NOTHING_FAILS");
        assert!(!passed, "{shell:?}");
        // PowerShell wraps long error lines.
        let text = text.split_whitespace().collect::<String>();
        assert!(text.contains("2026-02-01_second.sql"), "{shell:?}: {text}");
        assert!(!text.contains("2026-01-01_first.sql"), "{shell:?}: {text}");

        // A migration from a newer version does no harm.
        shop.set(
            "applied",
            "2026-01-01_first.sql\n2026-02-01_second.sql\n2026-03-01_newer.sql\n",
        );
        assert!(shop.run("assert-required-schema", "", "NOTHING_FAILS"));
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

/// M62: without this, MySQL refuses every change while the dump is made, including new orders.
#[test]
fn a_backup_does_not_block_orders() {
    for shell in shells() {
        let shop = Shop::with_unnamed_volume(shell);
        assert!(shop.run("backup-db", "", "NOTHING_FAILS"));
        let calls = shop.calls();
        let dump = calls.iter().find(|call| call.contains("mysqldump"));
        assert!(
            dump.is_some_and(|call| call.contains("--single-transaction")),
            "{shell:?}: {calls:?}"
        );
    }
}

/// M63: a build used to pick up whatever MySQL, Rust or library version was newest that day.
#[test]
fn builds_use_fixed_versions() {
    let mut images: Vec<(String, String)> = Vec::new();
    for file in [
        "database/Dockerfile",
        "Dockerfile.core_ops",
        "Dockerfile.gq",
    ] {
        for line in read(file).lines() {
            if let Some(image) = line.strip_prefix("FROM ") {
                let image = image.split_whitespace().next().unwrap().to_owned();
                images.push((file.to_owned(), image));
            }
        }
    }
    for file in ["docker-compose.yml", "../.github/workflows/backend-ci.yml"] {
        for line in read(file).lines() {
            if let Some(image) = line.trim().strip_prefix("image: ") {
                if !image.starts_with("sudattas-") {
                    images.push((file.to_owned(), image.to_owned()));
                }
            }
        }
    }
    assert!(images.len() > 10, "{images:?}");
    for (file, image) in &images {
        let version = image.split_once(':').map_or("", |(_, tag)| tag);
        let exact = version.matches('.').count() >= 2
            || version
                .split('-')
                .any(|part| part.len() == 8 && part.parse::<u32>().is_ok());
        assert!(exact, "{file} uses {image}, which changes by itself");
    }
    for name in ["mysql:", "redis:"] {
        let mut used: Vec<_> = images
            .iter()
            .map(|(_, image)| image)
            .filter(|image| image.starts_with(name))
            .collect();
        assert!(used.len() > 1, "{name}");
        used.dedup();
        assert_eq!(used.len(), 1, "CI must test with the version the shop runs");
    }

    for file in ["Dockerfile.core_ops", "Dockerfile.gq"] {
        let docker = read(file);
        assert!(docker.contains("Cargo.lock"), "{file} ignores Cargo.lock");
        for line in docker.lines().filter(|l| l.starts_with("RUN cargo build")) {
            assert!(line.contains(" --locked"), "{file}: {line}");
        }
    }
    let toolchain = read("rust-toolchain.toml");
    let rust = images.iter().find(|(_, image)| image.starts_with("rust:"));
    let rust = rust.unwrap().1["rust:".len()..].split('-').next().unwrap();
    assert!(
        toolchain.contains(&format!("channel = \"{rust}\"")),
        "Docker builds with Rust {rust}"
    );
}

/// A shop holding every real table, with the rehearsal scripts next to it.
fn shop_for_rehearsal(shell: Shell) -> (Shop, String) {
    let shop = Shop::with_unnamed_volume(shell);
    let dir = &shop.sandbox.0;
    std::fs::create_dir_all(dir.join("boxbin")).unwrap();
    for entry in std::fs::read_dir(backend_file("scripts")).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name.starts_with("rehears") {
            copy_without_executable_bit(&path, &dir.join("scripts").join(name));
        }
    }
    std::fs::write(
        dir.join("boxbin/mysql"),
        include_str!("fixtures/fake_mysql.sh").replace('\r', ""),
    )
    .unwrap();
    let schema = read("database/sql_dump/01_schema.sql");
    std::fs::write(dir.join("database/sql_dump/01_schema.sql"), &schema).unwrap();
    let live = schema + TODAY;
    shop.set("unnamed", &live);
    (shop, live)
}

fn rehearse(shop: &Shop, extra: &str) -> bool {
    let apply = shop.flag("--apply-schema", "-ApplySchema");
    shop.run(
        "scripts/rehearse-migration-rollback",
        &format!("{apply} {extra}"),
        "NOTHING_FAILS",
    )
}

/// H26: the rehearsal used to run against the shop's own MySQL container.
#[test]
fn rehearsing_a_migration_leaves_the_live_database_alone() {
    for shell in shells() {
        let (shop, live) = shop_for_rehearsal(shell);
        let passed = rehearse(&shop, "");
        let now = std::fs::read_to_string(shop.state("unnamed")).unwrap();
        assert!(now == live, "{shell:?} changed the live database");
        assert!(passed, "{shell:?} rehearsal should pass");
        assert!(!shop.state("box").exists(), "{shell:?} left its container");
    }
}

#[test]
fn a_broken_migration_fails_the_rehearsal_and_cleans_up() {
    for shell in shells() {
        let (shop, live) = shop_for_rehearsal(shell);
        std::fs::write(shop.sandbox.0.join("next.sql"), "ALTER BROKEN;\n").unwrap();
        let file = shop.flag("--schema-file next.sql", "-SchemaFile next.sql");
        assert!(!rehearse(&shop, file), "{shell:?} should report failure");
        let now = std::fs::read_to_string(shop.state("unnamed")).unwrap();
        assert!(now == live, "{shell:?} changed the live database");
        assert!(!shop.state("box").exists(), "{shell:?} left its container");
    }
}

#[test]
fn a_working_migration_is_applied_to_the_copy_and_rolled_back() {
    for shell in shells() {
        let (shop, _) = shop_for_rehearsal(shell);
        std::fs::write(shop.sandbox.0.join("next.sql"), "ALTER TABLE `Users`;\n").unwrap();
        let file = shop.flag("--schema-file next.sql", "-SchemaFile next.sql");
        assert!(rehearse(&shop, file), "{shell:?} rehearsal should pass");
    }
}

/// H27: loading the schema into a test database used to delete the shop's database.
#[test]
fn the_schema_file_never_drops_a_database() {
    let schema = read("database/sql_dump/01_schema.sql").to_uppercase();
    assert!(!schema.contains("DROP DATABASE"));
    assert!(!schema.contains("DROP TABLE"));
}

#[test]
fn the_testing_guide_loads_the_schema_into_the_test_database_only() {
    let guide = read("TESTING.md").replace('\r', "");
    let commands = guide
        .split("```")
        .find(|block| block.starts_with("bash\n") && block.contains("01_schema.sql"))
        .and_then(|block| block.strip_prefix("bash\n"))
        .expect("schema loading commands");
    let sandbox = Sandbox::new(&[], "");
    let dump = sandbox.0.join("backend/database/sql_dump");
    std::fs::create_dir_all(&dump).unwrap();
    std::fs::copy(
        backend_file("database/sql_dump/01_schema.sql"),
        dump.join("01_schema.sql"),
    )
    .unwrap();
    std::fs::write(
        sandbox.0.join("bin/mysql"),
        "#!/bin/sh\necho \"$*\" >> args.txt\ncase \"$*\" in *\" -e \"*) ;; *) cat > loaded.sql ;; esac\n",
    )
    .unwrap();
    let status = bash()
        .args([
            "-c",
            &format!("chmod +x bin/mysql; export PATH=\"$PWD/bin:$PATH\"; {commands}"),
        ])
        .current_dir(&sandbox.0)
        .stdin(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(status.success());

    let args = std::fs::read_to_string(sandbox.0.join("args.txt")).unwrap();
    assert!(args.trim_end().ends_with(" sudattas_test"), "{args}");
    let loaded = std::fs::read_to_string(sandbox.0.join("loaded.sql")).unwrap();
    assert!(loaded.contains("CREATE TABLE `Orders`"));
    for line in loaded.lines() {
        assert!(
            !line.contains("DATABASE") && !line.starts_with("USE "),
            "leaves the test database: {line}"
        );
    }
}

/// The jobs main.rs runs in the background, by the setting that turns each one off.
fn worker_off_switches() -> Vec<String> {
    let mut names: Vec<String> = read("core_operations/src/main.rs")
        .split('"')
        .filter(|text| text.ends_with("_DISABLE_WORKER") && !text.contains(' '))
        .map(str::to_owned)
        .collect();
    names.sort();
    names.dedup();
    names
}

const TEST_SCRIPTS: [&str; 3] = ["run_tests", "run_e2e_local", "scripts/run-all-tests"];

/// Runs a test script with a `cargo` that writes down its settings and fails, which ends the
/// script. Returns whether the script succeeded and what cargo was given, if it was called.
fn settings_given_to_cargo(shell: Shell, script: &str, dot_env: &str) -> (bool, Option<String>) {
    let sandbox = Sandbox::new(&[], dot_env);
    let dir = &sandbox.0;
    for name in ["run_tests", "run_e2e_local"] {
        for extension in ["sh", "ps1"] {
            let name = format!("{name}.{extension}");
            copy_without_executable_bit(&backend_file(&name), &dir.join(&name));
        }
    }
    for entry in std::fs::read_dir(backend_file("scripts")).unwrap() {
        let path = entry.unwrap().path();
        copy_without_executable_bit(&path, &dir.join("scripts").join(path.file_name().unwrap()));
    }
    std::fs::write(dir.join("scripts/wait_for_http_ready.sh"), "exit 0\n").unwrap();
    let mut names: Vec<String> = [
        "TEST_DATABASE_URL",
        "DATABASE_URL",
        "GRAPHQL_URL",
        "GRPC_URL",
        "EMAIL_PROVIDER",
        "NTFY_URL",
        "SHIPROCKET_API_BASE",
        "RAZORPAY_API_BASE",
        "CARGO_BUILD_JOBS",
        "REDIS_URL",
        "TEST_REDIS_URL",
        "RUN_LIVE_LOGISTICS_TESTS",
        "RUN_RAZORPAY_SANDBOX",
        "COMMERCE_TEST_ISOLATED_STORAGE",
        "COMMERCE_TEST_ISOLATED_REDIS",
    ]
    .map(str::to_owned)
    .into();
    names.extend(worker_off_switches());
    std::fs::write(
        dir.join("bin/cargo"),
        format!(
            "#!/bin/sh\n{{ for n in {}; do eval \"echo \\\"$n=\\$$n\\\"\"; done; echo \"ARGS=$*\"; }} > \"$SEEN\"\nexit 1\n",
            names.join(" ")
        ),
    )
    .unwrap();
    let mut command = match shell {
        Shell::Bash => {
            let mut command = bash();
            command.args([
                "-c",
                &format!("chmod +x bin/cargo; export PATH=\"$PWD/bin:$PATH\"; bash ./{script}.sh"),
            ]);
            command
        }
        Shell::PowerShell => {
            let mut command = Command::new("powershell");
            command.args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &format!(
                    "function global:cargo {{ & '{bash}' '{fake}' @args }}; \
                     function global:Invoke-WebRequest {{ @{{ StatusCode = 200 }} }}; \
                     & ./{script}.ps1; exit $LASTEXITCODE",
                    bash = bash().get_program().to_string_lossy(),
                    fake = dir.join("bin/cargo").display()
                ),
            ]);
            command
        }
    };
    for name in &names {
        command.env_remove(name);
    }
    let output = command
        .env("SEEN", dir.join("seen.txt"))
        .stdin(std::process::Stdio::null())
        .current_dir(dir)
        .output()
        .unwrap();
    println!(
        "[{shell:?} {script}] {}\n{}{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let seen = std::fs::read_to_string(dir.join("seen.txt")).ok();
    (output.status.success(), seen)
}

const LIVE_SECRET: &str = "INTERNAL_API_SECRET=x\nEMAIL_PROVIDER=resend\nNTFY_TOPIC=shop\n";

/// H28: these scripts used to fall back to the shop's own database.
#[test]
fn test_scripts_refuse_the_live_database() {
    for shell in shells() {
        for script in TEST_SCRIPTS {
            for test_url in [
                "",
                "TEST_DATABASE_URL=mysql://a:b@127.0.0.1:3306/SUDATTAS\n",
            ] {
                let dot_env = format!("{LIVE_ENV}{LIVE_SECRET}{test_url}");
                let (passed, seen) = settings_given_to_cargo(shell, script, &dot_env);
                assert_eq!(seen, None, "{shell:?} {script} ran with {test_url:?}");
                assert!(!passed, "{shell:?} {script} should report the problem");
            }
        }
    }
}

/// R31: `REQUIRED` refuses to connect without encryption; leaving it out would silently allow that.
#[test]
fn the_shop_encrypts_its_mysql_connection() {
    let compose = read("docker-compose.yml");
    let urls: Vec<_> = compose
        .lines()
        .filter(|line| line.trim_start().starts_with("DATABASE_URL:"))
        .collect();
    assert!(!urls.is_empty(), "no DATABASE_URL in docker-compose.yml");
    for url in urls {
        assert!(url.contains("?ssl-mode=REQUIRED"), "{}", url.trim());
    }
}

#[test]
fn test_scripts_use_the_test_database() {
    const URL: &str = "mysql://a:b@127.0.0.1:3306/SUDATTAS_CLONED";
    for shell in shells() {
        for script in TEST_SCRIPTS {
            let dot_env = format!("{LIVE_ENV}{LIVE_SECRET}TEST_DATABASE_URL={URL}\n");
            let (_, seen) = settings_given_to_cargo(shell, script, &dot_env);
            let seen = seen.unwrap_or_else(|| panic!("{shell:?} {script} should run cargo"));
            assert!(
                seen.starts_with(&format!("TEST_DATABASE_URL={URL}")),
                "{seen}"
            );
            // H29: .env selects the real email provider and push server.
            assert!(seen.contains("\nEMAIL_PROVIDER=log"), "{seen}");
            assert!(seen.contains("\nNTFY_URL=http://127.0.0.1:9"), "{seen}");
            if script == "run_e2e_local" {
                // R31: encrypted, like the shop's own connection.
                let url = format!("\nDATABASE_URL={URL}?ssl-mode=REQUIRED\n");
                assert!(seen.contains(&url), "{seen}");
                // The running shop owns 8080 and 50051.
                assert!(
                    !seen.contains(":8080") && !seen.contains(":50051"),
                    "{seen}"
                );
            }
        }
    }
}

/// R21: some tests insist that the live and the test database differ, the shop's own servers
/// listen on 50051 and in Redis database 0, and one failing suite used to hide the rest.
#[test]
fn run_tests_gives_every_suite_what_it_needs_and_leaves_the_shop_alone() {
    const URL: &str = "mysql://a:b@127.0.0.1:3306/SUDATTAS_CLONED";
    for shell in shells() {
        let dot_env = format!("{LIVE_ENV}{LIVE_SECRET}TEST_DATABASE_URL={URL}\n");
        let (_, seen) = settings_given_to_cargo(shell, "run_tests", &dot_env);
        let seen = seen.expect("should run cargo");
        for setting in [
            "DATABASE_URL=mysql://unused:unused@127.0.0.1:9/UNUSED",
            "GRPC_URL=http://127.0.0.1:9",
            "REDIS_URL=redis://127.0.0.1:6379/15",
            "TEST_REDIS_URL=redis://127.0.0.1:6379/15",
            "RUN_LIVE_LOGISTICS_TESTS=0",
            "RUN_RAZORPAY_SANDBOX=0",
            "COMMERCE_TEST_ISOLATED_STORAGE=1",
            "COMMERCE_TEST_ISOLATED_REDIS=1",
        ] {
            assert!(
                seen.lines().any(|line| line == setting),
                "{shell:?} does not set {setting}: {seen}"
            );
        }
        let args = seen.lines().last().unwrap();
        for arg in ["--no-fail-fast", "--skip e2e_", "--skip razorpay_sandbox"] {
            assert!(args.contains(arg), "{shell:?} lacks {arg}: {args}");
        }
    }
}

/// R5: `.env` holds the real Shiprocket and Razorpay accounts, and core reads it by itself.
#[test]
fn test_scripts_cannot_reach_the_courier_or_the_payment_provider() {
    for shell in shells() {
        for script in TEST_SCRIPTS {
            let dot_env = format!(
                "{LIVE_ENV}{LIVE_SECRET}TEST_DATABASE_URL=mysql://a:b@127.0.0.1:3306/SUDATTAS_CLONED\n\
                 SHIPROCKET_API_BASE=https://courier.example\nRAZORPAY_API_BASE=https://pay.example\n"
            );
            let (_, seen) = settings_given_to_cargo(shell, script, &dot_env);
            let seen = seen.unwrap_or_else(|| panic!("{shell:?} {script} should run cargo"));
            for provider in ["SHIPROCKET", "RAZORPAY"] {
                assert!(
                    seen.contains(&format!("\n{provider}_API_BASE=http://127.0.0.1:9")),
                    "{shell:?} {script}: {seen}"
                );
            }
        }
    }
}

/// R5: the jobs would book, cancel and refund the orders copied from the shop.
#[test]
fn local_end_to_end_tests_run_without_the_background_jobs() {
    let switches = worker_off_switches();
    assert_eq!(switches.len(), 6, "{switches:?}");
    for shell in shells() {
        let dot_env = format!(
            "{LIVE_ENV}{LIVE_SECRET}TEST_DATABASE_URL=mysql://a:b@127.0.0.1:3306/SUDATTAS_CLONED\n"
        );
        let (_, seen) = settings_given_to_cargo(shell, "run_e2e_local", &dot_env);
        let seen = seen.expect("should run cargo");
        for switch in &switches {
            assert!(
                seen.lines().any(|line| line == format!("{switch}=1")),
                "{shell:?} leaves {switch} unset: {seen}"
            );
        }
    }
}

/// The compiler ran out of memory building every test program at once.
#[test]
fn local_end_to_end_tests_build_only_what_they_run() {
    for shell in shells() {
        let dot_env = format!(
            "{LIVE_ENV}{LIVE_SECRET}TEST_DATABASE_URL=mysql://a:b@127.0.0.1:3306/SUDATTAS_CLONED\n"
        );
        let (_, seen) = settings_given_to_cargo(shell, "run_e2e_local", &dot_env);
        let seen = seen.expect("should run cargo");
        let args = seen.lines().last().unwrap();
        for test in [
            "e2e_tests",
            "e2e_all_graphql_operations",
            "e2e_business_flows",
        ] {
            assert!(
                args.contains(&format!("--test {test}")),
                "{shell:?}: {args}"
            );
        }
        assert!(args.contains("--bins"), "{shell:?}: {args}");
        assert!(!args.contains("--tests"), "{shell:?}: {args}");
        assert!(seen.contains("\nCARGO_BUILD_JOBS=4\n"), "{shell:?}: {seen}");
    }
}

/// Cargo leaves the old file behind when the code in a test program's name changes.
#[test]
fn local_end_to_end_tests_never_run_an_older_build() {
    const PROGRAMS: [&str; 3] = [
        "e2e_tests",
        "e2e_all_graphql_operations",
        "e2e_business_flows",
    ];
    for shell in shells() {
        let (script, helper) = match shell {
            Shell::Bash => ("run_e2e_local.sh", "scripts/test-env.sh"),
            Shell::PowerShell => ("run_e2e_local.ps1", "scripts/test-env.ps1"),
        };
        let sandbox = Sandbox::new(&[script, helper], &format!("{TEST_ENV}{LIVE_SECRET}"));
        let dir = &sandbox.0;
        let deps = dir.join("target/debug/deps");
        std::fs::create_dir_all(&deps).unwrap();
        let mut built = String::new();
        for name in PROGRAMS {
            let (old, new, program) = match shell {
                Shell::Bash => ("", "", "#!/bin/sh\necho RAN $(basename \"$0\") \"$@\"\n"),
                Shell::PowerShell => (".exe", ".cmd", "@echo RAN %~n0 %*\r\n"),
            };
            std::fs::write(deps.join(format!("{name}-00old{old}")), program).unwrap();
            let new = deps.join(format!("{name}-99new{new}"));
            std::fs::write(&new, program).unwrap();
            let target = serde_json::json!({"kind": ["test"], "name": name});
            built += &serde_json::json!({"reason": "compiler-artifact", "target": target,
                                         "executable": new, "fresh": true})
            .to_string();
            built += "\n";
        }
        built += "{\"reason\":\"build-finished\",\"success\":true}\n";
        std::fs::write(dir.join("built.json"), built).unwrap();
        std::fs::write(dir.join("bin/cargo"), "#!/bin/sh\ncat built.json\n").unwrap();
        for quiet in ["sleep", "curl", "redis-cli"] {
            std::fs::write(dir.join("bin").join(quiet), "#!/bin/sh\nexit 0\n").unwrap();
        }
        let output = match shell {
            Shell::Bash => bash()
                .args([
                    "-c",
                    "chmod +x bin/* target/debug/deps/*; export PATH=\"$PWD/bin:$PATH\"; \
                     bash ./run_e2e_local.sh",
                ])
                .current_dir(dir)
                .env_remove("TEST_DATABASE_URL")
                .output(),
            Shell::PowerShell => Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-Command",
                    "function global:cargo { Get-Content built.json; $global:LASTEXITCODE = 0 }; \
                     function global:redis-cli { }; function global:Start-Sleep { }; \
                     function global:Start-Process { @{ Id = 0 } }; \
                     function global:Stop-Process { }; function global:Invoke-WebRequest { }; \
                     & ./run_e2e_local.ps1; exit $LASTEXITCODE",
                ])
                .current_dir(dir)
                .env_remove("TEST_DATABASE_URL")
                .output(),
        }
        .unwrap();
        let text = String::from_utf8_lossy(&output.stdout).replace('\r', "");
        let ran: Vec<&str> = text.lines().filter(|l| l.starts_with("RAN ")).collect();
        let expected = PROGRAMS.map(|name| format!("RAN {name}-99new --ignored"));
        assert_eq!(
            ran,
            expected,
            "{shell:?}: {text}{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.status.success(), "{shell:?}: {text}");
    }
}

/// H29: the copy used to keep real customers and their unsent emails.
#[test]
fn the_test_copy_of_the_database_is_anonymised() {
    for shell in shells() {
        let shop = Shop::with_unnamed_volume(shell);
        assert!(shop.start(""));
        let copy = std::fs::read_to_string(shop.state("clone")).unwrap();
        assert_eq!(copy, "anonymised\n", "{shell:?}");
    }
}

#[test]
fn a_test_copy_that_could_not_be_anonymised_is_removed() {
    for shell in shells() {
        let shop = Shop::with_unnamed_volume(shell);
        shop.run("start-dev", "", "FAIL_ANONYMISE");
        assert!(!shop.state("clone").exists(), "{shell:?}");
        assert_eq!(shop.database().as_deref(), Some(TODAY), "{shell:?}");
    }
}

/// R20: on Linux a failed copy, for example on a full disk, kept the shop offline.
#[test]
fn a_failed_test_copy_is_removed_and_does_not_stop_the_shop() {
    for shell in shells() {
        let shop = Shop::with_unnamed_volume(shell);
        assert!(shop.run("start-dev", "", "FAIL_COPY"), "{shell:?}");
        assert!(shop.state("site").exists(), "{shell:?} site not started");
        assert!(
            !shop.state("clone").exists(),
            "{shell:?} kept a partial copy"
        );
    }
}

#[test]
fn a_production_server_gets_no_test_copy() {
    for shell in shells() {
        let shop = Shop::with_unnamed_volume(shell);
        let dot_env = format!("{LIVE_ENV}APP_ENV=\"production\"\n");
        std::fs::write(shop.sandbox.0.join(".env"), dot_env).unwrap();
        assert!(shop.start(""));
        assert!(shop.state("site").exists(), "{shell:?} site not started");
        assert!(!shop.state("clone").exists(), "{shell:?} made a copy");
    }
}

/// Each service in docker-compose.yml with its settings.
fn compose_services() -> Vec<(String, String)> {
    let compose = read("docker-compose.yml").replace('\r', "");
    let services = compose
        .split("\nservices:\n")
        .nth(1)
        .and_then(|rest| rest.split("\nvolumes:\n").next())
        .expect("services");
    let mut found: Vec<(String, String)> = Vec::new();
    for line in services.lines() {
        if line.starts_with("  ") && !line[2..].starts_with([' ', '#']) {
            found.push((line.trim().trim_end_matches(':').to_owned(), String::new()));
        } else if let Some((_, settings)) = found.last_mut() {
            settings.push_str(line);
            settings.push('\n');
        }
    }
    found
}

/// H30: after a crash or reboot the shop stayed offline until someone started it.
#[test]
fn every_service_restarts_and_reports_its_health() {
    let services = compose_services();
    assert_eq!(services.len(), 6, "{services:?}");
    for (name, settings) in &services {
        assert!(
            settings.contains("    restart: unless-stopped\n"),
            "{name} does not restart"
        );
        assert!(
            settings.contains("    healthcheck:\n"),
            "{name} has no healthcheck"
        );
        assert!(
            !settings.contains("condition: service_started"),
            "{name} does not wait until the services it needs are healthy"
        );
    }
    let caddy = &services.iter().find(|(name, _)| name == "caddy").unwrap().1;
    assert!(caddy.contains("graphql:\n        condition: service_healthy"));
}

/// Runs the gateway's healthcheck command against a server that gives one fixed answer.
fn gateway_healthcheck_passes(answer: &'static str) -> bool {
    use std::io::{Read, Write};

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        let mut byte = [0];
        while !request.ends_with(b"\r\n\r\n") && client.read(&mut byte).unwrap() == 1 {
            request.push(byte[0]);
        }
        client.write_all(answer.as_bytes()).unwrap();
        String::from_utf8(request).unwrap()
    });
    let services = compose_services();
    let settings = &services.iter().find(|(n, _)| n == "graphql").unwrap().1;
    let command = settings
        .split("- >-\n")
        .nth(1)
        .and_then(|rest| rest.lines().next())
        .expect("healthcheck command")
        .trim()
        .replace("127.0.0.1/8080", &format!("127.0.0.1/{port}"));
    let status = bash().args(["-c", &command]).status().unwrap();
    assert!(server.join().unwrap().starts_with("GET /ready "));
    status.success()
}

#[test]
fn the_gateway_healthcheck_follows_the_ready_page() {
    assert!(gateway_healthcheck_passes("HTTP/1.0 200 OK\r\n\r\nOK"));
    assert!(!gateway_healthcheck_passes(
        "HTTP/1.0 503 Service Unavailable\r\n\r\n200"
    ));
}
