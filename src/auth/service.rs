use crate::db::DbPool;
use bcrypt::{hash, verify, DEFAULT_COST};
use chrono::{Duration, Utc};
use rand::Rng;
use rusqlite::params;
use thiserror::Error;
use uuid::Uuid;

use super::models::{Account, AuthStrategy, EmailCodePurpose, Session, User};

#[derive(Error, Debug)]
pub enum AuthError {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("User not found")]
    UserNotFound,
    #[error("Invalid password")]
    InvalidPassword,
    #[error("Invalid or expired code")]
    InvalidCode,
    #[error("Invalid or expired token")]
    InvalidToken,
    #[error("Email already exists")]
    EmailExists,
    #[error("Password required for password auth strategy")]
    PasswordRequired,
    #[error("Hash error: {0}")]
    HashError(#[from] bcrypt::BcryptError),
    #[error("Session not found or expired")]
    SessionInvalid,
    #[error("Lock error")]
    LockError,
}

#[derive(Clone)]
pub struct AuthService {
    db: DbPool,
}

impl AuthService {
    pub fn new(db: DbPool) -> Self {
        Self { db }
    }

    // Account operations
    pub fn get_admin_account(&self) -> Result<Account, AuthError> {
        let conn = self.db.lock().map_err(|_| AuthError::LockError)?;
        let account = conn.query_row(
            "SELECT id, name, created_at, updated_at FROM accounts WHERE name = 'admin'",
            [],
            |row| {
                Ok(Account {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    created_at: row.get(2)?,
                    updated_at: row.get(3)?,
                })
            },
        )?;
        Ok(account)
    }

    // User operations
    pub fn create_user(
        &self,
        email: &str,
        password: Option<&str>,
        strategy: AuthStrategy,
    ) -> Result<User, AuthError> {
        let admin_account = self.get_admin_account()?;

        // For password strategy, password is required
        let password_hash = match strategy {
            AuthStrategy::Password => {
                let pwd = password.ok_or(AuthError::PasswordRequired)?;
                Some(hash(pwd, DEFAULT_COST)?)
            }
            AuthStrategy::EmailCode => None,
        };

        let conn = self.db.lock().map_err(|_| AuthError::LockError)?;

        // Check if email already exists
        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM users WHERE email = ?)",
            [email],
            |row| row.get(0),
        )?;

        if exists {
            return Err(AuthError::EmailExists);
        }

        conn.execute(
            "INSERT INTO users (account_id, email, password_hash, auth_strategy, email_verified) VALUES (?, ?, ?, ?, 0)",
            params![admin_account.id, email, password_hash, strategy.as_str()],
        )?;

        let user_id = conn.last_insert_rowid();
        drop(conn);

        self.get_user_by_id(user_id)
    }

    pub fn get_user_by_id(&self, id: i64) -> Result<User, AuthError> {
        let conn = self.db.lock().map_err(|_| AuthError::LockError)?;
        let user = conn.query_row(
            "SELECT id, account_id, email, password_hash, auth_strategy, email_verified, created_at, updated_at
             FROM users WHERE id = ?",
            [id],
            |row| {
                let strategy_str: String = row.get(4)?;
                Ok(User {
                    id: row.get(0)?,
                    account_id: row.get(1)?,
                    email: row.get(2)?,
                    password_hash: row.get(3)?,
                    auth_strategy: AuthStrategy::from_str(&strategy_str).unwrap_or_default(),
                    email_verified: row.get::<_, i32>(5)? != 0,
                    created_at: row.get(6)?,
                    updated_at: row.get(7)?,
                })
            },
        ).map_err(|_| AuthError::UserNotFound)?;
        Ok(user)
    }

    pub fn get_user_by_email(&self, email: &str) -> Result<User, AuthError> {
        let conn = self.db.lock().map_err(|_| AuthError::LockError)?;
        let user = conn.query_row(
            "SELECT id, account_id, email, password_hash, auth_strategy, email_verified, created_at, updated_at
             FROM users WHERE email = ?",
            [email],
            |row| {
                let strategy_str: String = row.get(4)?;
                Ok(User {
                    id: row.get(0)?,
                    account_id: row.get(1)?,
                    email: row.get(2)?,
                    password_hash: row.get(3)?,
                    auth_strategy: AuthStrategy::from_str(&strategy_str).unwrap_or_default(),
                    email_verified: row.get::<_, i32>(5)? != 0,
                    created_at: row.get(6)?,
                    updated_at: row.get(7)?,
                })
            },
        ).map_err(|_| AuthError::UserNotFound)?;
        Ok(user)
    }

    // Password authentication
    pub fn authenticate_password(&self, email: &str, password: &str) -> Result<User, AuthError> {
        let user = self.get_user_by_email(email)?;

        let password_hash = user.password_hash.as_ref().ok_or(AuthError::InvalidPassword)?;

        if !verify(password, password_hash)? {
            return Err(AuthError::InvalidPassword);
        }

        Ok(user)
    }

    // Email code authentication
    pub fn generate_email_code(&self, user_id: i64, purpose: EmailCodePurpose) -> Result<String, AuthError> {
        let code: String = rand::thread_rng()
            .gen_range(100000..999999)
            .to_string();

        let expires_at = (Utc::now() + Duration::minutes(15)).to_rfc3339();

        let conn = self.db.lock().map_err(|_| AuthError::LockError)?;
        conn.execute(
            "INSERT INTO email_codes (user_id, code, purpose, expires_at) VALUES (?, ?, ?, ?)",
            params![user_id, code, purpose.as_str(), expires_at],
        )?;

        Ok(code)
    }

    pub fn verify_email_code(&self, email: &str, code: &str, purpose: EmailCodePurpose) -> Result<User, AuthError> {
        let user = self.get_user_by_email(email)?;
        let now = Utc::now().to_rfc3339();

        let conn = self.db.lock().map_err(|_| AuthError::LockError)?;

        // Find and validate the code
        let code_id: Result<i64, _> = conn.query_row(
            "SELECT id FROM email_codes
             WHERE user_id = ? AND code = ? AND purpose = ? AND used = 0 AND expires_at > ?
             ORDER BY created_at DESC LIMIT 1",
            params![user.id, code, purpose.as_str(), now],
            |row| row.get(0),
        );

        let code_id = code_id.map_err(|_| AuthError::InvalidCode)?;

        // Mark code as used
        conn.execute(
            "UPDATE email_codes SET used = 1 WHERE id = ?",
            [code_id],
        )?;

        // If this was a verification code, mark email as verified
        if purpose == EmailCodePurpose::Verification {
            conn.execute(
                "UPDATE users SET email_verified = 1, updated_at = datetime('now') WHERE id = ?",
                [user.id],
            )?;
        }

        drop(conn);

        // Return updated user
        self.get_user_by_id(user.id)
    }

    // Password reset
    pub fn generate_password_reset_token(&self, email: &str) -> Result<String, AuthError> {
        let user = self.get_user_by_email(email)?;
        let token = Uuid::new_v4().to_string();
        let expires_at = (Utc::now() + Duration::hours(1)).to_rfc3339();

        let conn = self.db.lock().map_err(|_| AuthError::LockError)?;
        conn.execute(
            "INSERT INTO password_reset_tokens (user_id, token, expires_at) VALUES (?, ?, ?)",
            params![user.id, token, expires_at],
        )?;

        Ok(token)
    }

    pub fn reset_password(&self, token: &str, new_password: &str) -> Result<User, AuthError> {
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock().map_err(|_| AuthError::LockError)?;

        // Find and validate the token
        let result: Result<(i64, i64), _> = conn.query_row(
            "SELECT id, user_id FROM password_reset_tokens
             WHERE token = ? AND used = 0 AND expires_at > ?",
            params![token, now],
            |row| Ok((row.get(0)?, row.get(1)?)),
        );

        let (token_id, user_id) = result.map_err(|_| AuthError::InvalidToken)?;

        // Hash new password
        let password_hash = hash(new_password, DEFAULT_COST)?;

        // Update password
        conn.execute(
            "UPDATE users SET password_hash = ?, auth_strategy = 'password', updated_at = datetime('now') WHERE id = ?",
            params![password_hash, user_id],
        )?;

        // Mark token as used
        conn.execute(
            "UPDATE password_reset_tokens SET used = 1 WHERE id = ?",
            [token_id],
        )?;

        drop(conn);

        self.get_user_by_id(user_id)
    }

    // Session management
    pub fn create_session(&self, user_id: i64) -> Result<Session, AuthError> {
        let session_id = Uuid::new_v4().to_string();
        let expires_at = (Utc::now() + Duration::days(7)).to_rfc3339();

        let conn = self.db.lock().map_err(|_| AuthError::LockError)?;
        conn.execute(
            "INSERT INTO sessions (id, user_id, expires_at) VALUES (?, ?, ?)",
            params![session_id, user_id, expires_at],
        )?;

        let session = Session {
            id: session_id,
            user_id,
            expires_at,
            created_at: Utc::now().to_rfc3339(),
        };

        Ok(session)
    }

    pub fn validate_session(&self, session_id: &str) -> Result<User, AuthError> {
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock().map_err(|_| AuthError::LockError)?;

        let user_id: Result<i64, _> = conn.query_row(
            "SELECT user_id FROM sessions WHERE id = ? AND expires_at > ?",
            params![session_id, now],
            |row| row.get(0),
        );

        let user_id = user_id.map_err(|_| AuthError::SessionInvalid)?;
        drop(conn);

        self.get_user_by_id(user_id)
    }

    pub fn delete_session(&self, session_id: &str) -> Result<(), AuthError> {
        let conn = self.db.lock().map_err(|_| AuthError::LockError)?;
        conn.execute("DELETE FROM sessions WHERE id = ?", [session_id])?;
        Ok(())
    }

    // Update user auth strategy
    pub fn update_auth_strategy(&self, user_id: i64, strategy: AuthStrategy, password: Option<&str>) -> Result<User, AuthError> {
        let conn = self.db.lock().map_err(|_| AuthError::LockError)?;

        match strategy {
            AuthStrategy::Password => {
                let pwd = password.ok_or(AuthError::PasswordRequired)?;
                let password_hash = hash(pwd, DEFAULT_COST)?;
                conn.execute(
                    "UPDATE users SET auth_strategy = ?, password_hash = ?, updated_at = datetime('now') WHERE id = ?",
                    params![strategy.as_str(), password_hash, user_id],
                )?;
            }
            AuthStrategy::EmailCode => {
                conn.execute(
                    "UPDATE users SET auth_strategy = ?, updated_at = datetime('now') WHERE id = ?",
                    params![strategy.as_str(), user_id],
                )?;
            }
        }

        drop(conn);
        self.get_user_by_id(user_id)
    }
}
