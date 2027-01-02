//! M10, L46: the settings the scripts and containers pass on.

use super::*;
use std::collections::BTreeSet;

/// What `docker compose` was told about where it runs.
fn app_env(shop: &Shop) -> Vec<String> {
    let text = std::fs::read_to_string(shop.state("app_env")).unwrap_or_default();
    let mut names: Vec<_> = text.lines().map(str::to_owned).collect();
    names.dedup();
    names
}

/// Without APP_ENV the services run every production check, and a development PC would not start.
#[test]
fn the_start_scripts_say_where_the_shop_runs() {
    for shell in shells() {
        let shop = Shop::with_unnamed_volume(shell);
        assert!(shop.start(""), "{shell:?}");
        assert_eq!(app_env(&shop), ["development"], "{shell:?} start-dev");

        // A value in .env is left to docker compose.
        let shop = Shop::with_unnamed_volume(shell);
        let file = shop.sandbox.0.join(".env");
        std::fs::write(file, format!("{LIVE_ENV}APP_ENV=test\n")).unwrap();
        assert!(shop.start(""), "{shell:?}");
        assert_eq!(app_env(&shop), ["not set"], "{shell:?} start-dev");

        let shop = server::server(shell);
        assert!(server::start(&shop, "NOTHING_FAILS"), "{shell:?}");
        assert_eq!(app_env(&shop), ["production"], "{shell:?} start-server");
    }
}

/// `docker compose` prefers a variable of the shell to the one in .env. run_e2e_local.ps1 leaves its
/// port and secrets in the PowerShell window, and the gateway then started with those.
#[test]
fn a_setting_left_in_the_window_does_not_replace_the_one_in_env() {
    for shell in shells() {
        // One the gateway gets by name only, and one inside another value.
        for name in ["GRAPHQL_LISTEN_ADDR", "INTERNAL_API_SECRET", "DB_APP_USER"] {
            for (shop, script) in [
                (Shop::with_unnamed_volume(shell), "start-dev"),
                (server::server(shell), "start-server"),
            ] {
                assert!(shop.run(script, "", name), "{shell:?} {script}");
                let seen = std::fs::read_to_string(shop.state("env")).unwrap();
                assert!(seen.contains("STATE="), "{shell:?} {script}");
                assert!(
                    !seen.lines().any(|l| l.starts_with(&format!("{name}="))),
                    "{shell:?} {script}: docker compose got {name} from the window"
                );
            }
        }
    }
}

#[test]
fn containers_count_as_production_unless_told_otherwise() {
    for (name, text) in compose_services() {
        if ["core_operations", "graphql"].contains(&name.as_str()) {
            assert!(
                text.contains(r#"APP_ENV: "${APP_ENV:-production}""#),
                "{name}"
            );
        }
    }
}

/// Read under a name that is put together while the program runs, or from a list of names.
const NOT_VISIBLE: [&str; 9] = [
    "APP_ENV",
    "RUST_LOG",
    "SELLER_ADDRESS_LINE1",
    "SELLER_ADDRESS_LINE2",
    "SELLER_ADDRESS_LINE3",
    "SHIPROCKET_API_BASE",
    "SHIPROCKET_EMAIL",
    "SHIPROCKET_ESTIMATED_UNIT_WEIGHT_KG",
    "SHIPROCKET_PASSWORD",
];

fn rust_files(folder: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(rust_files(&path));
        } else if path.extension().is_some_and(|ending| ending == "rs") {
            files.push(path);
        }
    }
    files
}

fn is_name(text: &str) -> bool {
    text.len() > 3
        && text
            .bytes()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_')
}

/// The settings a program reads: every name in capitals given to a function that reads one.
fn settings_read_by(program: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for file in rust_files(&backend_file(program).join("src")) {
        let text = std::fs::read_to_string(&file).unwrap();
        for (position, _) in text.match_indices('(') {
            let Some(argument) = text[position + 1..].trim_start().strip_prefix('"') else {
                continue;
            };
            let name = argument.split('"').next().unwrap();
            let function = text[..position]
                .rsplit(|c: char| !c.is_alphanumeric() && c != '_')
                .next()
                .unwrap();
            let reads = ["var", "var_os", "setting", "number", "string", "integer"]
                .contains(&function)
                || function.contains("env")
                || function.starts_with("parse_")
                || function.starts_with("require_");
            if reads && is_name(name) {
                names.insert(name.to_owned());
            }
        }
    }
    names
}

/// The names in .env.example, including those behind a "#".
fn example_settings() -> BTreeSet<String> {
    read(".env.example")
        .lines()
        .filter_map(|line| line.trim_start_matches(['#', ' ']).split_once('='))
        .map(|(name, _)| name.to_owned())
        .filter(|name| is_name(name))
        .collect()
}

#[test]
fn the_example_file_lists_every_setting_the_programs_read() {
    let mut read: BTreeSet<String> = NOT_VISIBLE.map(str::to_owned).into();
    for program in ["core_operations", "graphql", "core_db_entities", "protos"] {
        read.extend(settings_read_by(program));
    }
    assert!(read.len() > 90, "the search finds only {}", read.len());
    let example = example_settings();
    let missing: Vec<_> = read.difference(&example).collect();
    assert!(missing.is_empty(), "not in .env.example: {missing:?}");

    // Notes for the owner that no program reads.
    let notes = ["NTFY_ADMIN_PASSWORD", "NTFY_BACKEND_PASSWORD"];
    let mut users = String::new();
    for folder in ["core_operations/tests", "graphql/tests"] {
        for file in rust_files(&backend_file(folder)) {
            users += &std::fs::read_to_string(file).unwrap();
        }
    }
    users += &super::read("docker-compose.yml");
    let unused: Vec<_> = example
        .difference(&read)
        .filter(|name| !notes.contains(&name.as_str()) && !users.contains(name.as_str()))
        .collect();
    assert!(unused.is_empty(), "nothing reads: {unused:?}");
}

/// The public gateway used to receive every secret in .env.
#[test]
fn m64_each_container_gets_only_the_settings_it_needs() {
    let services = compose_services();
    let text = |name: &str| &services.iter().find(|(n, _)| n == name).unwrap().1;

    let gateway = text("graphql");
    assert!(
        !gateway.contains("env_file"),
        "the gateway gets all of .env"
    );
    let environment = gateway.split("    environment:\n").nth(1).unwrap();
    let listed: BTreeSet<String> = environment
        .lines()
        .take_while(|line| line.starts_with("      "))
        .filter_map(|line| line.trim().split_once(':'))
        .map(|(name, _)| name.to_owned())
        .filter(|name| is_name(name))
        .collect();
    let mut needed = settings_read_by("graphql");
    needed.extend(["APP_ENV", "RUST_LOG"].map(str::to_owned));
    // Makes a customer an admin in the end-to-end tests, so it never reaches the container.
    needed.remove("E2E_ALLOW_INTERNAL_CUSTOMER_ADMIN");
    assert_eq!(listed, needed);

    let core = text("core_operations");
    for name in ["DB_ROOT_PASSWORD", "TEST_DATABASE_URL", "TWILIO_AUTH_TOKEN"] {
        assert!(
            core.contains(&format!("      {name}: \"\"\n")),
            "core gets {name}"
        );
    }
}

#[test]
fn m64_the_programs_do_not_run_as_root() {
    for file in ["Dockerfile.core_ops", "Dockerfile.gq"] {
        let text = read(file).replace('\r', "");
        let last_image = text.rsplit("\nFROM ").next().unwrap();
        let user = last_image.find("\nUSER 10001:10001\n").expect(file);
        assert!(user < last_image.find("\nCMD ").unwrap(), "{file}");
    }
}

/// M66: the login of the alert app and every order alert travelled unencrypted.
#[test]
fn m66_the_alert_server_is_only_reached_over_https_on_the_server() {
    let caddyfile = read("Caddyfile").replace('\r', "");
    let site = caddyfile
        .split("\n{$NTFY_SITE_ADDRESS:http://ntfy.invalid} {\n")
        .nth(1)
        .expect("no site for the alert server");
    assert!(site
        .split("\n}")
        .next()
        .unwrap()
        .contains("reverse_proxy ntfy:80 {"));

    let services = compose_services();
    let text = |name: &str| &services.iter().find(|(n, _)| n == name).unwrap().1;
    for line in [
        // Without NTFY_SITE_ADDRESS, as on a development PC, the port stays open to the phone.
        r#"- "${NTFY_SITE_ADDRESS:+127.0.0.1:}8090:80""#,
        r#"NTFY_BASE_URL: "${NTFY_SITE_ADDRESS:-${NTFY_BASE_URL:-http://localhost:8090}}""#,
        r#"NTFY_BEHIND_PROXY: "${NTFY_SITE_ADDRESS:+true}""#,
    ] {
        assert!(text("ntfy").contains(line), "{line}");
    }
    assert!(
        text("caddy").contains(r#"NTFY_SITE_ADDRESS: "${NTFY_SITE_ADDRESS:-http://ntfy.invalid}""#)
    );
}

/// L44. The storefront sends some of these itself; the gateway sends none. In one `header` block, a
/// header that is already there would leave out the others too.
#[test]
fn l44_every_answer_has_the_security_headers_and_large_requests_are_refused() {
    let caddyfile = read("Caddyfile").replace('\r', "");
    let site = caddyfile.split("\n{$SITE_ADDRESS::80} {\n").nth(1).unwrap();
    let site = site.split("\n}").next().unwrap();
    for line in [
        "\theader ?Strict-Transport-Security \"max-age=31536000\"",
        "\theader ?X-Content-Type-Options nosniff",
        "\theader ?X-Frame-Options SAMEORIGIN",
        "\theader ?Referrer-Policy strict-origin-when-cross-origin",
        "max_size 10MB",
    ] {
        assert!(site.contains(line), "{line}");
    }
}
