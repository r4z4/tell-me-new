use axum::{
    extract::{Request, State},
    middleware::Next,
    response::{IntoResponse, Redirect, Response},
};
use axum_extra::extract::CookieJar;

use super::{service::AuthService, User};

pub const SESSION_COOKIE_NAME: &str = "session_id";

#[derive(Clone)]
pub struct RequireAuth;

pub async fn auth_middleware(
    jar: CookieJar,
    State(auth_service): State<AuthService>,
    mut request: Request,
    next: Next,
) -> Response {
    let session_id = jar.get(SESSION_COOKIE_NAME).map(|c| c.value().to_string());

    if let Some(session_id) = session_id {
        if let Ok(user) = auth_service.validate_session(&session_id) {
            request.extensions_mut().insert(user);
        }
    }

    next.run(request).await
}

pub async fn require_auth_middleware(
    jar: CookieJar,
    State(auth_service): State<AuthService>,
    mut request: Request,
    next: Next,
) -> Response {
    let session_id = jar.get(SESSION_COOKIE_NAME).map(|c| c.value().to_string());

    match session_id {
        Some(session_id) => {
            match auth_service.validate_session(&session_id) {
                Ok(user) => {
                    request.extensions_mut().insert(user);
                    next.run(request).await
                }
                Err(_) => Redirect::to("/login").into_response(),
            }
        }
        None => Redirect::to("/login").into_response(),
    }
}

// Extractor for optional user
pub struct OptionalUser(pub Option<User>);

impl OptionalUser {
    pub fn user(&self) -> Option<&User> {
        self.0.as_ref()
    }
}

// Extractor for required user (use in protected routes)
#[derive(Clone)]
pub struct AuthUser(pub User);

impl std::ops::Deref for AuthUser {
    type Target = User;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
