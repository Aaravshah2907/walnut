use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::Connection;
use walnut_core::repo::Repository;
use walnut_sqlite::SqliteRepo;

fn temp_path(label: &str) -> std::path::PathBuf {
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("walnut-{label}-{id}.sqlite"))
}

#[test]
fn cli_detects_cashew_sqlite_and_imports_into_fresh_database_without_demo_data() {
    let source_path = temp_path("cashew-source");
    let target_path = temp_path("cashew-target");
    let home = temp_path("cashew-home");
    std::fs::create_dir_all(&home).unwrap();

    let source = Connection::open(&source_path).unwrap();
    source.execute_batch(
        "CREATE TABLE wallets(wallet_pk TEXT PRIMARY KEY,name TEXT,currency TEXT,archived INTEGER,\"order\" INTEGER);
         CREATE TABLE categories(category_pk TEXT PRIMARY KEY,name TEXT,main_category_pk TEXT,income INTEGER,archived INTEGER,emoji_icon_name TEXT,colour TEXT,\"order\" INTEGER);
         CREATE TABLE objectives(objective_pk TEXT PRIMARY KEY,name TEXT,type INTEGER,amount REAL,end_date INTEGER,archived INTEGER,wallet_fk TEXT,\"order\" INTEGER);
         CREATE TABLE transactions(transaction_pk TEXT PRIMARY KEY,wallet_fk TEXT,sub_category_fk TEXT,category_fk TEXT,name TEXT,note TEXT,amount REAL,original_date_due INTEGER,income INTEGER,reoccurrence INTEGER,period_length INTEGER,end_date INTEGER,paid INTEGER,type INTEGER,objective_fk TEXT,objective_loan_fk TEXT,paired_transaction_fk TEXT,budget_fks_exclude TEXT);
         CREATE TABLE budgets(budget_pk TEXT PRIMARY KEY,name TEXT,amount REAL,start_date INTEGER,end_date INTEGER,category_fks TEXT,income INTEGER,added_transactions_only INTEGER,period_length INTEGER,reoccurrence INTEGER,category_fks_exclude TEXT,budget_transaction_filters TEXT,archived INTEGER,wallet_fk TEXT,\"order\" INTEGER);
         INSERT INTO wallets VALUES('wallet-1','Imported wallet','INR',0,0);
         INSERT INTO categories VALUES('category-1','Imported category',NULL,0,0,'','',0);
         INSERT INTO transactions VALUES('tx-1','wallet-1',NULL,'category-1','Imported purchase','',-25.0,1736942400,0,NULL,NULL,NULL,1,NULL,NULL,NULL,NULL,NULL);",
    )
    .unwrap();
    drop(source);

    let preview = Command::new(env!("CARGO_BIN_EXE_walnut"))
        .arg("--db")
        .arg(&target_path)
        .arg("import")
        .arg("--dry-run")
        .arg(&source_path)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .output()
        .unwrap();
    assert!(
        preview.status.success(),
        "CLI preview failed: {}",
        String::from_utf8_lossy(&preview.stderr)
    );
    assert!(String::from_utf8_lossy(&preview.stdout).contains("preview (no changes)"));
    assert!(!target_path.exists(), "dry run created the target database");

    let output = Command::new(env!("CARGO_BIN_EXE_walnut"))
        .arg("--db")
        .arg(&target_path)
        .arg("import")
        .arg(&source_path)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "CLI import failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("1 transaction(s) added"));

    let target = SqliteRepo::open(&target_path).unwrap();
    assert_eq!(
        target.accounts().unwrap().len(),
        1,
        "demo accounts were seeded"
    );
    assert_eq!(
        target.categories().unwrap().len(),
        1,
        "demo categories were seeded"
    );
    let transactions = target.transactions(&Default::default()).unwrap();
    assert_eq!(transactions.len(), 1, "demo transactions were seeded");
    assert_eq!(transactions[0].title, "Imported purchase");

    drop(target);
    let _ = std::fs::remove_file(source_path);
    let _ = std::fs::remove_file(&target_path);
    let _ = std::fs::remove_file(target_path.with_extension("sqlite-wal"));
    let _ = std::fs::remove_file(target_path.with_extension("sqlite-shm"));
    let _ = std::fs::remove_dir_all(home);
}
