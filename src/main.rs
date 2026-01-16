pub mod auth;
pub mod collab;
pub mod db;
pub mod genserver;
pub mod pubsub;

use askama::Template;
use auth::{public_auth_routes, protected_auth_routes, require_auth_middleware, AuthService};
use axum::{
    extract::{Path, State},
    middleware,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use collab::{ws_handler, CollabHandle};
use db::init_db;
use pubsub::PubSubHandle;
use serde::{Deserialize, Serialize};

#[derive(Template)]
#[template(path = "home.html")]
struct HomeTemplate;

#[derive(Template)]
#[template(path = "about.html")]
struct AboutTemplate;

#[derive(Template)]
#[template(path = "contact.html")]
struct ContactTemplate;

#[derive(Template)]
#[template(path = "rooms.html")]
struct RoomsTemplate;

#[derive(Template)]
#[template(path = "editor.html")]
struct EditorTemplate {
    room_id: String,
}

#[derive(Clone)]
struct AppState {
    pubsub: PubSubHandle,
}

#[derive(Deserialize)]
struct PublishRequest {
    data: String,
}

#[derive(Serialize)]
struct PublishResponse {
    success: bool,
    message: String,
}

#[derive(Serialize)]
struct SubscriberCountResponse {
    topic: String,
    count: usize,
}

async fn home() -> HomeTemplate {
    HomeTemplate
}

async fn about() -> AboutTemplate {
    AboutTemplate
}

async fn contact() -> ContactTemplate {
    ContactTemplate
}

async fn rooms() -> RoomsTemplate {
    RoomsTemplate
}

async fn editor(Path(room_id): Path<String>) -> EditorTemplate {
    EditorTemplate { room_id }
}

// Publish an event to a topic
async fn publish_event(
    State(state): State<AppState>,
    Path(topic): Path<String>,
    Json(payload): Json<PublishRequest>,
) -> impl IntoResponse {
    match state.pubsub.publish(topic.clone(), payload.data).await {
        Ok(_) => Json(PublishResponse {
            success: true,
            message: format!("Event published to topic: {}", topic),
        }),
        Err(e) => Json(PublishResponse {
            success: false,
            message: format!("Failed to publish: {}", e),
        }),
    }
}

// Get subscriber count for a topic
async fn get_subscriber_count(
    State(state): State<AppState>,
    Path(topic): Path<String>,
) -> impl IntoResponse {
    match state.pubsub.subscriber_count(topic.clone()).await {
        Ok(count) => Json(SubscriberCountResponse { topic, count }),
        Err(_) => Json(SubscriberCountResponse {
            topic,
            count: 0,
        }),
    }
}

// Example: Subscribe to a topic and print events
async fn subscribe_example(State(state): State<AppState>, Path(topic): Path<String>) -> impl IntoResponse {
    match state.pubsub.subscribe(topic.clone()).await {
        Ok((id, mut rx)) => {
            let topic_clone = topic.clone();
            tokio::spawn(async move {
                println!("Subscriber {} listening to topic: {}", id, topic_clone);
                while let Some(event) = rx.recv().await {
                    println!("Received event on {}: {}", event.topic, event.data);
                }
            });

            Json(serde_json::json!({
                "success": true,
                "message": format!("Subscribed to topic: {}", topic),
                "subscriber_id": id
            }))
        }
        Err(e) => Json(serde_json::json!({
            "success": false,
            "message": format!("Failed to subscribe: {}", e)
        })),
    }
}

#[tokio::main]
async fn main() {
    // Initialize database
    let db = init_db("data/tell_me_new.db").expect("Failed to initialize database");
    println!("Database initialized at data/tell_me_new.db");

    // Create auth service
    let auth_service = AuthService::new(db);

    // Start the PubSub GenServer
    let pubsub = PubSubHandle::start();

    // Start the CollabServer GenServer
    let collab = CollabHandle::start();

    let state = AppState {
        pubsub: pubsub.clone(),
    };

    // Create a separate state for collab routes (includes auth for protected routes)
    let collab_state = collab::handlers::CollabState {
        collab: collab.clone(),
        auth: auth_service.clone(),
    };

    // =========================================================================
    // PUBLIC AUTH ROUTES - No authentication required
    // Includes: /login, /register, /logout, /forgot-password, /reset-password,
    //           /email-code, /request-email-code
    // =========================================================================
    let public_auth_router = public_auth_routes().with_state(auth_service.clone());

    // =========================================================================
    // PROTECTED AUTH ROUTES - Authentication required (redirects to /login if not logged in)
    // Includes: /profile
    // =========================================================================
    let protected_auth_router = protected_auth_routes()
        .layer(middleware::from_fn_with_state(
            auth_service.clone(),
            require_auth_middleware,
        ))
        .with_state(auth_service.clone());

    // =========================================================================
    // PROTECTED COLLAB ROUTES - Authentication required (redirects to /login if not logged in)
    // Includes: /rooms, /editor/:room_id, /ws/:room_id
    // =========================================================================
    let protected_collab_router = Router::new()
        .route("/rooms", get(rooms))
        .route("/editor/:room_id", get(editor))
        .route("/ws/:room_id", get(ws_handler))
        .layer(middleware::from_fn_with_state(
            auth_service.clone(),
            require_auth_middleware,
        ))
        .with_state(collab_state);

    // =========================================================================
    // PUBLIC ROUTES - Accessible to all users (no authentication required)
    // =========================================================================
    let app = Router::new()
        .route("/", get(home))
        .route("/about", get(about))
        .route("/contact", get(contact))
        // PubSub API endpoints
        .route("/api/pubsub/:topic/publish", post(publish_event))
        .route("/api/pubsub/:topic/count", get(get_subscriber_count))
        .route("/api/pubsub/:topic/subscribe", post(subscribe_example))
        .with_state(state)
        // Merge auth routes
        .merge(public_auth_router)
        .merge(protected_auth_router)
        // Merge protected collab routes
        .merge(protected_collab_router);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
        .await
        .unwrap();

    println!("Server running on http://127.0.0.1:3000");
    println!("Authentication:");
    println!("  GET  /login - Login page");
    println!("  GET  /register - Registration page");
    println!("  GET  /profile - User profile (requires auth)");
    println!("  GET  /forgot-password - Password reset request");
    println!("PubSub API:");
    println!("  POST /api/pubsub/:topic/publish - Publish an event");
    println!("  GET  /api/pubsub/:topic/count - Get subscriber count");
    println!("  POST /api/pubsub/:topic/subscribe - Subscribe to a topic");
    println!("Collaboration (requires auth):");
    println!("  GET  /rooms - View and create collaboration rooms");
    println!("  GET  /editor/:room_id - Join a collaboration room");
    println!("  WS   /ws/:room_id - WebSocket connection for collaboration");

    axum::serve(listener, app).await.unwrap();
}
