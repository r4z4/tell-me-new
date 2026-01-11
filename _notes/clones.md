# Clone Operations Tracking

This file tracks all clone operations in the codebase for potential optimization review.

## src/genserver.rs

- **Line 30**: `self.sender.clone()` - Cloning the mpsc::Sender for GenServerHandle. This is necessary because mpsc::Sender is designed to be cloned for multi-producer scenarios.

## src/pubsub.rs

- **Line 62**: `event.clone()` - Cloning events before sending to each subscriber. This is required because we need to send the same event to multiple subscribers.
- **Line 105**: `handle: self.handle.clone()` - Cloning GenServerHandle for PubSubHandle. Required for implementing Clone trait on PubSubHandle wrapper.

## src/main.rs

- **Line 67**: `topic.clone()` - Cloning topic string for use in response message after state.pubsub.publish() consumes the topic.
- **Line 97**: `topic.clone()` - Cloning topic string before spawning async task that needs to own it.
- **Line 124**: `pubsub.clone()` - Cloning PubSubHandle to share between main and app state. Required for the app state to have its own handle.
