use askama::Template;
use axum::{
    extract::{Path, Query, State},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
    Extension, Form, Router,
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use serde::Deserialize;
use time::Duration;

use super::{
    middleware::SESSION_COOKIE_NAME,
    models::{AuthStrategy, EmailCodePurpose},
    service::{AuthError, AuthService},
    User,
};

// Templates
#[derive(Template)]
#[template(path = "auth/login.html")]
struct LoginTemplate {
    error: Option<String>,
    success: Option<String>,
    email: Option<String>,
}

#[derive(Template)]
#[template(path = "auth/register.html")]
struct RegisterTemplate {
    error: Option<String>,
}

#[derive(Template)]
#[template(path = "auth/forgot_password.html")]
struct ForgotPasswordTemplate {
    error: Option<String>,
    success: Option<String>,
}

#[derive(Template)]
#[template(path = "auth/reset_password.html")]
struct ResetPasswordTemplate {
    token: String,
    error: Option<String>,
}

#[derive(Template)]
#[template(path = "auth/email_code.html")]
struct EmailCodeTemplate {
    email: String,
    error: Option<String>,
    purpose: String,
}

#[derive(Template)]
#[template(path = "auth/profile.html")]
struct ProfileTemplate {
    user: User,
    success: Option<String>,
    error: Option<String>,
}

// Form structs
#[derive(Deserialize)]
pub struct LoginForm {
    email: String,
    password: Option<String>,
}

#[derive(Deserialize)]
pub struct RegisterForm {
    email: String,
    password: Option<String>,
    confirm_password: Option<String>,
    auth_strategy: Option<String>,
}

#[derive(Deserialize)]
pub struct ForgotPasswordForm {
    email: String,
}

#[derive(Deserialize)]
pub struct ResetPasswordForm {
    token: String,
    password: String,
    confirm_password: String,
}

#[derive(Deserialize)]
pub struct EmailCodeForm {
    email: String,
    code: String,
    purpose: String,
}

#[derive(Deserialize)]
pub struct RequestEmailCodeForm {
    email: String,
}

#[derive(Deserialize)]
pub struct UpdateStrategyForm {
    strategy: String,
    password: Option<String>,
    confirm_password: Option<String>,
}

#[derive(Deserialize)]
pub struct QueryParams {
    success: Option<String>,
    error: Option<String>,
    email: Option<String>,
}

// =============================================================================
// PUBLIC ROUTES - Accessible to all users (no authentication required)
// =============================================================================
pub fn public_auth_routes() -> Router<AuthService> {
    Router::new()
        .route("/login", get(login_page).post(login_submit))
        .route("/register", get(register_page).post(register_submit))
        .route("/logout", get(logout))
        .route("/forgot-password", get(forgot_password_page).post(forgot_password_submit))
        .route("/reset-password/{token}", get(reset_password_page).post(reset_password_submit))
        .route("/email-code", get(email_code_page).post(verify_email_code))
        .route("/request-email-code", post(request_email_code))
}

// =============================================================================
// PROTECTED ROUTES - Require authentication (user must be logged in)
// =============================================================================
pub fn protected_auth_routes() -> Router<AuthService> {
    Router::new()
        .route("/profile", get(profile_page).post(update_profile))
}

// Login handlers
async fn login_page(Query(params): Query<QueryParams>) -> impl IntoResponse {
    let template = LoginTemplate {
        error: params.error,
        success: params.success,
        email: params.email,
    };
    Html(template.render().unwrap())
}

async fn login_submit(
    State(auth_service): State<AuthService>,
    jar: CookieJar,
    Form(form): Form<LoginForm>,
) -> Response {
    // First, check if user exists and what their strategy is
    let user = match auth_service.get_user_by_email(&form.email) {
        Ok(user) => user,
        Err(_) => {
            let template = LoginTemplate {
                error: Some("Invalid email or password".to_string()),
                success: None,
                email: Some(form.email),
            };
            return Html(template.render().unwrap()).into_response();
        }
    };

    // Handle based on auth strategy
    match user.auth_strategy {
        AuthStrategy::Password => {
            let password = match form.password {
                Some(p) if !p.is_empty() => p,
                _ => {
                    let template = LoginTemplate {
                        error: Some("Password is required".to_string()),
                        success: None,
                        email: Some(form.email),
                    };
                    return Html(template.render().unwrap()).into_response();
                }
            };

            match auth_service.authenticate_password(&form.email, &password) {
                Ok(user) => {
                    match auth_service.create_session(user.id) {
                        Ok(session) => {
                            let cookie = Cookie::build((SESSION_COOKIE_NAME, session.id))
                                .path("/")
                                .http_only(true)
                                .same_site(SameSite::Lax)
                                .max_age(Duration::days(7))
                                .build();
                            (jar.add(cookie), Redirect::to("/")).into_response()
                        }
                        Err(_) => {
                            let template = LoginTemplate {
                                error: Some("Failed to create session".to_string()),
                                success: None,
                                email: Some(form.email),
                            };
                            Html(template.render().unwrap()).into_response()
                        }
                    }
                }
                Err(AuthError::InvalidPassword) => {
                    let template = LoginTemplate {
                        error: Some("Invalid email or password".to_string()),
                        success: None,
                        email: Some(form.email),
                    };
                    Html(template.render().unwrap()).into_response()
                }
                Err(e) => {
                    let template = LoginTemplate {
                        error: Some(format!("Login failed: {}", e)),
                        success: None,
                        email: Some(form.email),
                    };
                    Html(template.render().unwrap()).into_response()
                }
            }
        }
        AuthStrategy::EmailCode => {
            // Generate and "send" email code, redirect to verification page
            match auth_service.generate_email_code(user.id, EmailCodePurpose::Login) {
                Ok(code) => {
                    // In production, you would send this via email
                    // For now, we'll show it in the console (development mode)
                    println!("Login code for {}: {}", form.email, code);

                    let redirect_url = format!(
                        "/email-code?email={}&purpose=login",
                        urlencoding::encode(&form.email)
                    );
                    Redirect::to(&redirect_url).into_response()
                }
                Err(e) => {
                    let template = LoginTemplate {
                        error: Some(format!("Failed to send login code: {}", e)),
                        success: None,
                        email: Some(form.email),
                    };
                    Html(template.render().unwrap()).into_response()
                }
            }
        }
    }
}

// Register handlers
async fn register_page() -> impl IntoResponse {
    let template = RegisterTemplate { error: None };
    Html(template.render().unwrap())
}

async fn register_submit(
    State(auth_service): State<AuthService>,
    jar: CookieJar,
    Form(form): Form<RegisterForm>,
) -> Response {
    // Validate email
    if form.email.is_empty() || !form.email.contains('@') {
        let template = RegisterTemplate {
            error: Some("Please enter a valid email address".to_string()),
        };
        return Html(template.render().unwrap()).into_response();
    }

    let strategy = form
        .auth_strategy
        .as_ref()
        .and_then(|s| AuthStrategy::from_str(s))
        .unwrap_or_default();

    // For password strategy, validate password
    if strategy == AuthStrategy::Password {
        let password = match &form.password {
            Some(p) if !p.is_empty() => p,
            _ => {
                let template = RegisterTemplate {
                    error: Some("Password is required".to_string()),
                };
                return Html(template.render().unwrap()).into_response();
            }
        };

        if password.len() < 8 {
            let template = RegisterTemplate {
                error: Some("Password must be at least 8 characters".to_string()),
            };
            return Html(template.render().unwrap()).into_response();
        }

        if form.confirm_password.as_ref() != Some(password) {
            let template = RegisterTemplate {
                error: Some("Passwords do not match".to_string()),
            };
            return Html(template.render().unwrap()).into_response();
        }
    }

    // Create user
    match auth_service.create_user(&form.email, form.password.as_deref(), strategy.clone()) {
        Ok(user) => {
            // For email code strategy, send verification code
            if strategy == AuthStrategy::EmailCode {
                if let Ok(code) = auth_service.generate_email_code(user.id, EmailCodePurpose::Verification) {
                    println!("Verification code for {}: {}", form.email, code);
                }
                let redirect_url = format!(
                    "/email-code?email={}&purpose=verification",
                    urlencoding::encode(&form.email)
                );
                return Redirect::to(&redirect_url).into_response();
            }

            // For password strategy, create session and log in
            match auth_service.create_session(user.id) {
                Ok(session) => {
                    let cookie = Cookie::build((SESSION_COOKIE_NAME, session.id))
                        .path("/")
                        .http_only(true)
                        .same_site(SameSite::Lax)
                        .max_age(Duration::days(7))
                        .build();
                    (jar.add(cookie), Redirect::to("/")).into_response()
                }
                Err(_) => {
                    Redirect::to("/login?success=Account+created.+Please+log+in.").into_response()
                }
            }
        }
        Err(AuthError::EmailExists) => {
            let template = RegisterTemplate {
                error: Some("An account with this email already exists".to_string()),
            };
            Html(template.render().unwrap()).into_response()
        }
        Err(e) => {
            let template = RegisterTemplate {
                error: Some(format!("Registration failed: {}", e)),
            };
            Html(template.render().unwrap()).into_response()
        }
    }
}

// Logout handler
async fn logout(State(auth_service): State<AuthService>, jar: CookieJar) -> Response {
    if let Some(session_cookie) = jar.get(SESSION_COOKIE_NAME) {
        let _ = auth_service.delete_session(session_cookie.value());
    }

    let cookie = Cookie::build((SESSION_COOKIE_NAME, ""))
        .path("/")
        .max_age(Duration::seconds(0))
        .build();

    (jar.remove(cookie), Redirect::to("/login")).into_response()
}

// Forgot password handlers
async fn forgot_password_page(Query(params): Query<QueryParams>) -> impl IntoResponse {
    let template = ForgotPasswordTemplate {
        error: params.error,
        success: params.success,
    };
    Html(template.render().unwrap())
}

async fn forgot_password_submit(
    State(auth_service): State<AuthService>,
    Form(form): Form<ForgotPasswordForm>,
) -> Response {
    // Always show success message to prevent email enumeration
    match auth_service.generate_password_reset_token(&form.email) {
        Ok(token) => {
            // In production, send this via email
            println!("Password reset link: /reset-password/{}", token);
        }
        Err(_) => {
            // Don't reveal if email exists or not
        }
    }

    let template = ForgotPasswordTemplate {
        error: None,
        success: Some("If an account exists with that email, you will receive a password reset link.".to_string()),
    };
    Html(template.render().unwrap()).into_response()
}

// Reset password handlers
async fn reset_password_page(Path(token): Path<String>) -> impl IntoResponse {
    let template = ResetPasswordTemplate { token, error: None };
    Html(template.render().unwrap())
}

async fn reset_password_submit(
    State(auth_service): State<AuthService>,
    Form(form): Form<ResetPasswordForm>,
) -> Response {
    if form.password.len() < 8 {
        let template = ResetPasswordTemplate {
            token: form.token,
            error: Some("Password must be at least 8 characters".to_string()),
        };
        return Html(template.render().unwrap()).into_response();
    }

    if form.password != form.confirm_password {
        let template = ResetPasswordTemplate {
            token: form.token,
            error: Some("Passwords do not match".to_string()),
        };
        return Html(template.render().unwrap()).into_response();
    }

    match auth_service.reset_password(&form.token, &form.password) {
        Ok(_) => {
            Redirect::to("/login?success=Password+reset+successfully.+Please+log+in.").into_response()
        }
        Err(AuthError::InvalidToken) => {
            let template = ResetPasswordTemplate {
                token: form.token,
                error: Some("Invalid or expired reset link. Please request a new one.".to_string()),
            };
            Html(template.render().unwrap()).into_response()
        }
        Err(e) => {
            let template = ResetPasswordTemplate {
                token: form.token,
                error: Some(format!("Failed to reset password: {}", e)),
            };
            Html(template.render().unwrap()).into_response()
        }
    }
}

// Email code handlers
#[derive(Deserialize)]
struct EmailCodeQueryParams {
    email: String,
    purpose: String,
    error: Option<String>,
}

async fn email_code_page(Query(params): Query<EmailCodeQueryParams>) -> impl IntoResponse {
    let template = EmailCodeTemplate {
        email: params.email,
        error: params.error,
        purpose: params.purpose,
    };
    Html(template.render().unwrap())
}

async fn verify_email_code(
    State(auth_service): State<AuthService>,
    jar: CookieJar,
    Form(form): Form<EmailCodeForm>,
) -> Response {
    let purpose = match form.purpose.as_str() {
        "login" => EmailCodePurpose::Login,
        "verification" => EmailCodePurpose::Verification,
        _ => {
            let template = EmailCodeTemplate {
                email: form.email,
                error: Some("Invalid purpose".to_string()),
                purpose: form.purpose,
            };
            return Html(template.render().unwrap()).into_response();
        }
    };

    match auth_service.verify_email_code(&form.email, &form.code, purpose.clone()) {
        Ok(user) => {
            // Create session and log in
            match auth_service.create_session(user.id) {
                Ok(session) => {
                    let cookie = Cookie::build((SESSION_COOKIE_NAME, session.id))
                        .path("/")
                        .http_only(true)
                        .same_site(SameSite::Lax)
                        .max_age(Duration::days(7))
                        .build();
                    (jar.add(cookie), Redirect::to("/")).into_response()
                }
                Err(_) => {
                    Redirect::to("/login?success=Email+verified.+Please+log+in.").into_response()
                }
            }
        }
        Err(AuthError::InvalidCode) => {
            let template = EmailCodeTemplate {
                email: form.email,
                error: Some("Invalid or expired code. Please try again.".to_string()),
                purpose: form.purpose,
            };
            Html(template.render().unwrap()).into_response()
        }
        Err(e) => {
            let template = EmailCodeTemplate {
                email: form.email,
                error: Some(format!("Verification failed: {}", e)),
                purpose: form.purpose,
            };
            Html(template.render().unwrap()).into_response()
        }
    }
}

async fn request_email_code(
    State(auth_service): State<AuthService>,
    Form(form): Form<RequestEmailCodeForm>,
) -> Response {
    match auth_service.get_user_by_email(&form.email) {
        Ok(user) => {
            match auth_service.generate_email_code(user.id, EmailCodePurpose::Login) {
                Ok(code) => {
                    println!("Login code for {}: {}", form.email, code);
                    let redirect_url = format!(
                        "/email-code?email={}&purpose=login",
                        urlencoding::encode(&form.email)
                    );
                    Redirect::to(&redirect_url).into_response()
                }
                Err(e) => {
                    let redirect_url = format!(
                        "/login?error={}&email={}",
                        urlencoding::encode(&format!("Failed to send code: {}", e)),
                        urlencoding::encode(&form.email)
                    );
                    Redirect::to(&redirect_url).into_response()
                }
            }
        }
        Err(_) => {
            // Don't reveal if user exists
            let redirect_url = format!(
                "/email-code?email={}&purpose=login",
                urlencoding::encode(&form.email)
            );
            Redirect::to(&redirect_url).into_response()
        }
    }
}

// =============================================================================
// PROTECTED ROUTE HANDLERS - These require authentication via middleware
// The user is injected via Extension<User> by require_auth_middleware
// =============================================================================

async fn profile_page(
    Extension(user): Extension<User>,
    Query(params): Query<QueryParams>,
) -> Response {
    let template = ProfileTemplate {
        user,
        success: params.success,
        error: params.error,
    };
    Html(template.render().unwrap()).into_response()
}

async fn update_profile(
    State(auth_service): State<AuthService>,
    Extension(user): Extension<User>,
    Form(form): Form<UpdateStrategyForm>,
) -> Response {
    let strategy = match AuthStrategy::from_str(&form.strategy) {
        Some(s) => s,
        None => {
            return Redirect::to("/profile?error=Invalid+auth+strategy").into_response();
        }
    };

    // Validate password for password strategy
    if strategy == AuthStrategy::Password {
        let password = match &form.password {
            Some(p) if !p.is_empty() => p,
            _ => {
                return Redirect::to("/profile?error=Password+is+required").into_response();
            }
        };

        if password.len() < 8 {
            return Redirect::to("/profile?error=Password+must+be+at+least+8+characters").into_response();
        }

        if form.confirm_password.as_ref() != Some(password) {
            return Redirect::to("/profile?error=Passwords+do+not+match").into_response();
        }
    }

    match auth_service.update_auth_strategy(user.id, strategy, form.password.as_deref()) {
        Ok(_) => Redirect::to("/profile?success=Auth+strategy+updated+successfully").into_response(),
        Err(e) => {
            let error_str = format!("Failed to update: {}", e);
            let error_msg = urlencoding::encode(&error_str);
            Redirect::to(&format!("/profile?error={}", error_msg)).into_response()
        }
    }
}
