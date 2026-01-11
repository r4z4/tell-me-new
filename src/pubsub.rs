use crate::genserver::{start, CallResponse, GenServer, GenServerHandle};
use std::collections::HashMap;
use tokio::sync::mpsc;

/// Events that can be published to subscribers
#[derive(Clone, Debug)]
pub struct Event {
    pub topic: String,
    pub data: String,
}

/// Messages for synchronous calls to PubSub
pub enum PubSubCall {
    Subscribe {
        topic: String,
        subscriber: mpsc::Sender<Event>,
    },
    Unsubscribe {
        topic: String,
        subscriber_id: usize,
    },
    GetSubscriberCount {
        topic: String,
    },
}

/// Messages for asynchronous casts to PubSub
pub enum PubSubCast {
    Publish(Event),
}

/// PubSub server state
pub struct PubSub {
    subscriptions: HashMap<String, Vec<(usize, mpsc::Sender<Event>)>>,
    next_id: usize,
}

impl GenServer for PubSub {
    type CallMsg = PubSubCall;
    type CastMsg = PubSubCast;

    fn init() -> Self {
        PubSub {
            subscriptions: HashMap::new(),
            next_id: 0,
        }
    }

    fn handle_call(&mut self, msg: Self::CallMsg) -> CallResponse {
        match msg {
            PubSubCall::Subscribe { topic, subscriber } => {
                let id = self.next_id;
                self.next_id += 1;

                self.subscriptions
                    .entry(topic)
                    .or_insert_with(Vec::new)
                    .push((id, subscriber));

                Ok(Box::new(id))
            }
            PubSubCall::Unsubscribe { topic, subscriber_id } => {
                if let Some(subscribers) = self.subscriptions.get_mut(&topic) {
                    subscribers.retain(|(id, _)| *id != subscriber_id);
                    if subscribers.is_empty() {
                        self.subscriptions.remove(&topic);
                    }
                    Ok(Box::new(true))
                } else {
                    Ok(Box::new(false))
                }
            }
            PubSubCall::GetSubscriberCount { topic } => {
                let count = self
                    .subscriptions
                    .get(&topic)
                    .map(|subs| subs.len())
                    .unwrap_or(0);
                Ok(Box::new(count))
            }
        }
    }

    fn handle_cast(&mut self, msg: Self::CastMsg) {
        match msg {
            PubSubCast::Publish(event) => {
                if let Some(subscribers) = self.subscriptions.get(&event.topic) {
                    // Clone the event for each subscriber
                    for (_, subscriber) in subscribers {
                        let event_clone = event.clone();
                        // Non-blocking send - if a subscriber is slow, we don't wait
                        let _ = subscriber.try_send(event_clone);
                    }
                }
            }
        }
    }

    fn terminate(&mut self) {
        println!("PubSub server shutting down");
    }
}

/// Convenience wrapper for the PubSub GenServer handle
pub struct PubSubHandle {
    handle: GenServerHandle<PubSubCall, PubSubCast>,
}

impl Clone for PubSubHandle {
    fn clone(&self) -> Self {
        Self {
            handle: self.handle.clone(),
        }
    }
}

impl PubSubHandle {
    /// Start a new PubSub GenServer
    pub fn start() -> Self {
        Self {
            handle: start::<PubSub>(),
        }
    }

    /// Subscribe to a topic and receive events
    pub async fn subscribe(&self, topic: String) -> Result<(usize, mpsc::Receiver<Event>), String> {
        let (tx, rx) = mpsc::channel(100);
        let id: usize = self
            .handle
            .call(PubSubCall::Subscribe {
                topic,
                subscriber: tx,
            })
            .await?;
        Ok((id, rx))
    }

    /// Unsubscribe from a topic
    pub async fn unsubscribe(&self, topic: String, subscriber_id: usize) -> Result<bool, String> {
        self.handle
            .call(PubSubCall::Unsubscribe {
                topic,
                subscriber_id,
            })
            .await
    }

    /// Publish an event to a topic
    pub async fn publish(&self, topic: String, data: String) -> Result<(), String> {
        self.handle.cast(PubSubCast::Publish(Event { topic, data })).await
    }

    /// Get the number of subscribers for a topic
    pub async fn subscriber_count(&self, topic: String) -> Result<usize, String> {
        self.handle
            .call(PubSubCall::GetSubscriberCount { topic })
            .await
    }

    /// Stop the PubSub server
    pub async fn stop(&self) -> Result<(), String> {
        self.handle.stop().await
    }
}
