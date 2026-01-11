pub mod genserver;
pub mod pubsub;

use askama::Template;
use axum::{
    extract::{Path, State},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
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
    // Start the PubSub GenServer
    let pubsub = PubSubHandle::start();

    let state = AppState {
        pubsub: pubsub.clone(),
    };

    let app = Router::new()
        .route("/", get(home))
        .route("/about", get(about))
        .route("/contact", get(contact))
        // PubSub API endpoints
        .route("/api/pubsub/:topic/publish", post(publish_event))
        .route("/api/pubsub/:topic/count", get(get_subscriber_count))
        .route("/api/pubsub/:topic/subscribe", post(subscribe_example))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
        .await
        .unwrap();

    println!("Server running on http://127.0.0.1:3000");
    println!("PubSub API:");
    println!("  POST /api/pubsub/:topic/publish - Publish an event");
    println!("  GET  /api/pubsub/:topic/count - Get subscriber count");
    println!("  POST /api/pubsub/:topic/subscribe - Subscribe to a topic");

    axum::serve(listener, app).await.unwrap();
}
