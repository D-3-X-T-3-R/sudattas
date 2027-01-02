//! M60, M62: `start-server.*` installs and updates the shop on the production server.

use super::*;

const SERVER_ENV: &str = "DATABASE_URL=mysql://root:pw@127.0.0.1:3306/SUDATTAS
APP_ENV=production
DB_APP_USER=shop_app
DB_APP_PASSWORD=Secret123
NTFY_SITE_ADDRESS=https://alerts.example.com
";

pub(super) fn server(shell: Shell) -> Shop {
    let shop = Shop::new(shell);
    std::fs::write(shop.sandbox.0.join(".env"), SERVER_ENV).unwrap();
    shop
}

/// A server whose shop is already running.
fn running_server(shell: Shell) -> Shop {
    let shop = server(shell);
    shop.set("container", "named\n");
    shop.set("running", "");
    shop.set("named", TODAY);
    shop
}

pub(super) fn start(shop: &Shop, failing: &str) -> bool {
    shop.run("start-server", "", failing)
}

/// Where a docker command or a step comes in the run, if it was there at all.
fn position(shop: &Shop, text: &str) -> Option<usize> {
    shop.calls().iter().position(|call| call.contains(text))
}

#[test]
fn only_a_production_server_is_started() {
    for shell in shells() {
        for dot_env in [
            None,
            Some(LIVE_ENV.to_owned()),
            Some(format!("{LIVE_ENV}APP_ENV=development\n")),
        ] {
            let shop = running_server(shell);
            let file = shop.sandbox.0.join(".env");
            match &dot_env {
                Some(text) => std::fs::write(&file, text).unwrap(),
                None => std::fs::remove_file(&file).unwrap(),
            }
            assert!(!start(&shop, "NOTHING_FAILS"), "{shell:?} {dot_env:?}");
            assert_eq!(shop.calls(), Vec::<String>::new(), "{shell:?} {dot_env:?}");
        }
    }
}

#[test]
fn the_first_install_loads_the_schema_and_every_migration_before_the_site_starts() {
    for shell in shells() {
        let shop = server(shell);
        assert!(start(&shop, "NOTHING_FAILS"), "{shell:?}");
        assert_eq!(shop.database().as_deref(), Some("empty schema\n"));
        let steps = [
            "compose build mysql",
            "compose build core_operations",
            "compose build graphql",
            "--no-recreate mysql redis ntfy",
            "mysqldump",
            "migrate",
            "--wait-timeout 300 core_operations graphql",
            "--force-recreate caddy",
        ];
        let order: Vec<_> = steps
            .iter()
            .map(|step| position(&shop, step).unwrap_or_else(|| panic!("{shell:?}: no {step}")))
            .collect();
        assert!(order.is_sorted(), "{shell:?}: {:?}", shop.calls());
    }
}

/// Without --no-recreate, a new MySQL version would be started before the backup.
#[test]
fn an_update_backs_up_first_and_keeps_the_data() {
    for shell in shells() {
        let shop = running_server(shell);
        assert!(start(&shop, "NOTHING_FAILS"), "{shell:?}");
        assert_eq!(shop.database().as_deref(), Some(TODAY), "{shell:?}");
        let backup = std::fs::read_to_string(&shop.backups()[0]).unwrap();
        assert!(backup.starts_with(TODAY), "{shell:?}");
        let dump = position(&shop, "mysqldump").unwrap();
        for call in &shop.calls()[..dump] {
            assert!(
                !call.contains(" up ") || call.contains("--no-recreate"),
                "{shell:?} before the backup: {call}"
            );
        }
        assert!(shop.state("site").exists(), "{shell:?} site not started");
    }
}

#[test]
fn the_server_never_rebuilds_code_makes_a_test_copy_or_deletes_data() {
    for shell in shells() {
        let shop = running_server(shell);
        assert!(start(&shop, "NOTHING_FAILS"), "{shell:?}");
        for call in shop.calls() {
            for forbidden in ["generate", "SUDATTAS_CLONED", "volume rm", " down"] {
                assert!(!call.contains(forbidden), "{shell:?}: {call}");
            }
            assert!(
                !call.starts_with("rm "),
                "{shell:?} removed a container: {call}"
            );
        }
    }
}

/// M64: with MySQL's root account, a fault in the app could drop the whole database.
#[test]
fn the_site_gets_a_database_account_that_can_only_read_and_write_rows() {
    for shell in shells() {
        let shop = running_server(shell);
        assert!(start(&shop, "NOTHING_FAILS"), "{shell:?}");
        let calls = shop.calls();
        let account = position(&shop, "CREATE USER").unwrap_or_else(|| panic!("{shell:?}"));
        for part in [
            "ALTER USER shop_app IDENTIFIED BY 'Secret123' REQUIRE SSL;",
            "REVOKE ALL PRIVILEGES, GRANT OPTION FROM shop_app;",
            "GRANT SELECT, INSERT, UPDATE, DELETE ON SUDATTAS.* TO shop_app;",
        ] {
            assert!(
                calls[account].contains(part),
                "{shell:?}: {}",
                calls[account]
            );
        }
        let switch = position(&shop, "--wait-timeout 300 core_operations graphql").unwrap();
        assert!(
            account < switch,
            "{shell:?}: the site starts before its account exists"
        );
    }
}

/// M64, M66: each of these would leave the site open or unable to start.
#[test]
fn a_server_without_its_own_settings_is_not_started() {
    for shell in shells() {
        for (right, wrong) in [
            ("DB_APP_USER=shop_app", ""),
            ("DB_APP_USER=shop_app", "DB_APP_USER=root"),
            ("DB_APP_USER=shop_app", "DB_APP_USER=shop'app"),
            ("DB_APP_PASSWORD=Secret123", ""),
            ("DB_APP_PASSWORD=Secret123", "DB_APP_PASSWORD=se'cret"),
            ("DB_APP_PASSWORD=Secret123", "DB_APP_PASSWORD=p@ss"),
            ("NTFY_SITE_ADDRESS=https://alerts.example.com", ""),
            (
                "NTFY_SITE_ADDRESS=https://alerts.example.com",
                "NTFY_SITE_ADDRESS=http://alerts.example.com",
            ),
        ] {
            let shop = running_server(shell);
            let text = SERVER_ENV.replace(right, wrong);
            assert_ne!(text, SERVER_ENV);
            std::fs::write(shop.sandbox.0.join(".env"), text).unwrap();
            let (started, output) = shop.run_and_read("start-server", "", "NOTHING_FAILS");
            assert!(!started, "{shell:?} started with {wrong:?}");
            let name = right.split('=').next().unwrap();
            assert!(output.contains(name), "{shell:?} {wrong:?}: {output}");
            assert_eq!(shop.calls(), Vec::<String>::new(), "{shell:?} {wrong:?}");
        }
    }
}

#[test]
fn a_failed_step_leaves_the_old_version_running() {
    for shell in shells() {
        for (failing, not_reached) in [
            ("FAIL_BUILD", " up "),
            ("FAIL_DUMP", "migrate"),
            ("WRONG_PASSWORD", "mysqldump"),
            ("FAIL_MIGRATION", "core_operations graphql"),
            ("FAIL_ACCOUNT", "core_operations graphql"),
        ] {
            let shop = running_server(shell);
            assert!(!start(&shop, failing), "{shell:?} {failing}");
            assert_eq!(
                position(&shop, not_reached),
                None,
                "{shell:?} {failing}: {:?}",
                shop.calls()
            );
            assert!(shop.state("running").exists(), "{shell:?} removed MySQL");
            assert_eq!(shop.database().as_deref(), Some(TODAY), "{shell:?}");
        }
    }
}

#[test]
fn a_new_version_that_is_not_healthy_is_reported() {
    for shell in shells() {
        let shop = running_server(shell);
        let (started, text) = shop.run_and_read("start-server", "", "FAIL_START");
        assert!(!started, "{shell:?}");
        assert!(text.contains("docker compose logs"), "{shell:?}: {text}");
    }
}

#[test]
fn a_lost_database_is_reported_instead_of_replaced_by_an_empty_shop() {
    for shell in shells() {
        let shop = server(shell);
        shop.add_old_backup();
        assert!(!start(&shop, "NOTHING_FAILS"), "{shell:?}");
        assert_eq!(shop.database(), None, "{shell:?}");
    }
}
