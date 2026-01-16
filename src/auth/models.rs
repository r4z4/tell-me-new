use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum AuthStrategy {
    Password,
    EmailCode,
}

impl AuthStrategy {
    pub fn as_str(&self) -> &'static str {
        match self {
            AuthStrategy::Password => "password",
            AuthStrategy::EmailCode => "email_code",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "password" => Some(AuthStrategy::Password),
            "email_code" => Some(AuthStrategy::EmailCode),
            _ => None,
        }
    }
}

impl Default for AuthStrategy {
    fn default() -> Self {
        AuthStrategy::Password
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: i64,
    pub name: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: i64,
    pub account_id: i64,
    pub email: String,
    pub password_hash: Option<String>,
    pub auth_strategy: AuthStrategy,
    pub email_verified: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub user_id: i64,
    pub expires_at: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailCode {
    pub id: i64,
    pub user_id: i64,
    pub code: String,
    pub purpose: EmailCodePurpose,
    pub expires_at: String,
    pub used: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum EmailCodePurpose {
    Login,
    Verification,
    PasswordReset,
}

impl EmailCodePurpose {
    pub fn as_str(&self) -> &'static str {
        match self {
            EmailCodePurpose::Login => "login",
            EmailCodePurpose::Verification => "verification",
            EmailCodePurpose::PasswordReset => "password_reset",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "login" => Some(EmailCodePurpose::Login),
            "verification" => Some(EmailCodePurpose::Verification),
            "password_reset" => Some(EmailCodePurpose::PasswordReset),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordResetToken {
    pub id: i64,
    pub user_id: i64,
    pub token: String,
    pub expires_at: String,
    pub used: bool,
    pub created_at: String,
}

// Request/Response types for auth handlers
#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub email: String,
    pub password: Option<String>,
    pub auth_strategy: Option<AuthStrategy>,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct EmailCodeLoginRequest {
    pub email: String,
}

#[derive(Debug, Deserialize)]
pub struct VerifyEmailCodeRequest {
    pub email: String,
    pub code: String,
}

#[derive(Debug, Deserialize)]
pub struct RequestPasswordResetRequest {
    pub email: String,
}

#[derive(Debug, Deserialize)]
pub struct ResetPasswordRequest {
    pub token: String,
    pub new_password: String,
}

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub success: bool,
    pub message: String,
    pub user: Option<UserResponse>,
}

#[derive(Debug, Serialize)]
pub struct UserResponse {
    pub id: i64,
    pub email: String,
    pub auth_strategy: AuthStrategy,
    pub email_verified: bool,
}

impl From<User> for UserResponse {
    fn from(user: User) -> Self {
        UserResponse {
            id: user.id,
            email: user.email,
            auth_strategy: user.auth_strategy,
            email_verified: user.email_verified,
        }
    }
}
