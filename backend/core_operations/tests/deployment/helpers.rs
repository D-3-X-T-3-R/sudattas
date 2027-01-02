//! M61, L47, M65: the small helper scripts around the start scripts.

use super::*;

fn collect(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            // Build output, and dumps that are not in git.
            if !["target", "node_modules", "db-backups", ".git"].contains(&name.as_str()) {
                collect(&path, files);
            }
        } else if name.starts_with("Dockerfile")
            || [".sh", ".ps1", ".bat", ".md", ".mdc"]
                .iter()
                .any(|ending| name.ends_with(ending))
        {
            files.push(path);
        }
    }
}

#[test]
fn no_script_or_guide_holds_the_old_root_password_or_opens_mysql_to_the_network() {
    let mut files = Vec::new();
    collect(&backend_file(""), &mut files);
    for folder in ["../docs", "../.cursor/rules"] {
        collect(&backend_file(folder), &mut files);
    }
    assert!(files.len() > 40, "{}", files.len());
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        for forbidden in [
            "root:12345678@",
            "-p12345678",
            "PASSWORD=12345678",
            "-p 3306:3306",
        ] {
            assert!(
                !text.contains(forbidden),
                "{} has {forbidden}",
                file.display()
            );
        }
    }
}

/// It used to start a second MySQL with a known password, open to the network, without the
/// shop's data.
#[cfg(windows)]
#[test]
fn start_db_starts_the_shops_own_database_and_rebuilds_the_entities() {
    let shop = Shop::with_unnamed_volume(Shell::PowerShell);
    copy_without_executable_bit(
        &backend_file("start-db.ps1"),
        &shop.sandbox.0.join("start-db.ps1"),
    );
    assert!(shop.run("start-db", "", "NOTHING_FAILS"));
    assert_eq!(shop.database().as_deref(), Some(TODAY));
    assert!(shop.calls().iter().any(|call| call.contains("generate")));
    assert!(!shop.state("site").exists(), "started the app as well");
}

/// Rebuilding deletes the entity files first, so without a database they would just be gone.
#[test]
fn entities_are_only_rebuilt_while_mysql_runs() {
    for shell in shells() {
        for running in [false, true] {
            let shop = Shop::new(shell);
            if running {
                shop.set("container", "named\n");
                shop.set("running", "");
                shop.set("named", TODAY);
            }
            for ending in ["sh", "ps1"] {
                let script = format!("core_db_entities/regenerate_entities.{ending}");
                copy_without_executable_bit(&backend_file(&script), &shop.sandbox.0.join(&script));
            }
            let done = shop.run("core_db_entities/regenerate_entities", "", "NOTHING_FAILS");
            let generated = shop.calls().iter().any(|call| call.contains("generate"));
            assert_eq!((done, generated), (running, running), "{shell:?}");
        }
    }
}
