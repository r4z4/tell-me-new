use bcrypt::{hash, DEFAULT_COST};
use rusqlite::{Connection, Result as SqliteResult, params};
use std::path::Path;
use std::sync::{Arc, Mutex};

pub type DbPool = Arc<Mutex<Connection>>;

pub fn init_db(db_path: &str) -> SqliteResult<DbPool> {
    let path = Path::new(db_path);

    // Create parent directories if they don't exist
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok();
    }

    let conn = Connection::open(db_path)?;

    // Enable foreign keys
    conn.execute("PRAGMA foreign_keys = ON;", [])?;

    // Run migrations
    run_migrations(&conn)?;

    // Seed default data
    seed_default_data(&conn)?;

    Ok(Arc::new(Mutex::new(conn)))
}

fn run_migrations(conn: &Connection) -> SqliteResult<()> {
    // Create accounts table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS accounts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        )",
        [],
    )?;

    // Create users table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS users (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            account_id INTEGER NOT NULL,
            email TEXT NOT NULL UNIQUE,
            password_hash TEXT,
            auth_strategy TEXT NOT NULL DEFAULT 'password',
            email_verified INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now')),
            FOREIGN KEY (account_id) REFERENCES accounts(id)
        )",
        [],
    )?;

    // Create sessions table for session management
    conn.execute(
        "CREATE TABLE IF NOT EXISTS sessions (
            id TEXT PRIMARY KEY,
            user_id INTEGER NOT NULL,
            expires_at TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
        )",
        [],
    )?;

    // Create email_codes table for email-based authentication
    conn.execute(
        "CREATE TABLE IF NOT EXISTS email_codes (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id INTEGER NOT NULL,
            code TEXT NOT NULL,
            purpose TEXT NOT NULL,
            expires_at TEXT NOT NULL,
            used INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
        )",
        [],
    )?;

    // Create password_reset_tokens table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS password_reset_tokens (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id INTEGER NOT NULL,
            token TEXT NOT NULL UNIQUE,
            expires_at TEXT NOT NULL,
            used INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
        )",
        [],
    )?;

    // Create indices for performance
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_users_email ON users(email)",
        [],
    )?;
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_users_account_id ON users(account_id)",
        [],
    )?;
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_sessions_user_id ON sessions(user_id)",
        [],
    )?;
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_email_codes_user_id ON email_codes(user_id)",
        [],
    )?;

    Ok(())
}

fn seed_default_data(conn: &Connection) -> SqliteResult<()> {
    // Create default admin account if it doesn't exist
    conn.execute(
        "INSERT OR IGNORE INTO accounts (name) VALUES ('admin')",
        [],
    )?;

    // Seed test user 'aaron@tellme.com' with password 'password'
    let user_exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM users WHERE email = 'aaron@tellme.com')",
        [],
        |row| row.get(0),
    )?;

    if !user_exists {
        let password_hash = hash("password", DEFAULT_COST)
            .expect("Failed to hash password");

        conn.execute(
            "INSERT INTO users (account_id, email, password_hash, auth_strategy, email_verified)
             VALUES ((SELECT id FROM accounts WHERE name = 'admin'), 'aaron@tellme.com', ?, 'password', 1)",
            params![password_hash],
        )?;

        println!("Seeded test user: aaron@tellme.com / password");
    }

    Ok(())
}
