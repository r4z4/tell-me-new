/// Example demonstrating the GenServer PubSub system usage
///
/// Run with: cargo run --example pubsub_usage

use tell_me_new::pubsub::PubSubHandle;
use tokio::time::{sleep, Duration};

#[tokio::main]
async fn main() {
    println!("Starting PubSub GenServer Example\n");

    // Start the PubSub GenServer
    let pubsub = PubSubHandle::start();

    // Create a subscriber for "news" topic
    let (subscriber_id, mut news_rx) = pubsub
        .subscribe("news".to_string())
        .await
        .expect("Failed to subscribe to news");

    println!("Subscribed to 'news' topic with ID: {}", subscriber_id);

    // Spawn a task to listen for news events
    tokio::spawn(async move {
        println!("News subscriber task started\n");
        while let Some(event) = news_rx.recv().await {
            println!("📰 [NEWS] Received: {}", event.data);
        }
    });

    // Create a subscriber for "alerts" topic
    let (alert_id, mut alert_rx) = pubsub
        .subscribe("alerts".to_string())
        .await
        .expect("Failed to subscribe to alerts");

    println!("Subscribed to 'alerts' topic with ID: {}\n", alert_id);

    // Spawn a task to listen for alert events
    tokio::spawn(async move {
        println!("Alert subscriber task started\n");
        while let Some(event) = alert_rx.recv().await {
            println!("🚨 [ALERT] Received: {}", event.data);
        }
    });

    // Give subscribers time to start
    sleep(Duration::from_millis(100)).await;

    // Publish some events
    println!("Publishing events...\n");

    pubsub
        .publish("news".to_string(), "Breaking: Rust 2.0 released!".to_string())
        .await
        .expect("Failed to publish");

    sleep(Duration::from_millis(100)).await;

    pubsub
        .publish("alerts".to_string(), "System maintenance scheduled".to_string())
        .await
        .expect("Failed to publish");

    sleep(Duration::from_millis(100)).await;

    pubsub
        .publish("news".to_string(), "GenServer pattern now available in Rust!".to_string())
        .await
        .expect("Failed to publish");

    sleep(Duration::from_millis(100)).await;

    // Check subscriber counts
    let news_count = pubsub
        .subscriber_count("news".to_string())
        .await
        .expect("Failed to get count");

    let alerts_count = pubsub
        .subscriber_count("alerts".to_string())
        .await
        .expect("Failed to get count");

    println!("\nSubscriber counts:");
    println!("  News topic: {} subscribers", news_count);
    println!("  Alerts topic: {} subscribers", alerts_count);

    // Keep the program running for a bit to see all outputs
    sleep(Duration::from_secs(1)).await;

    println!("\nExample completed successfully!");
}
