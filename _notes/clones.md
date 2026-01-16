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
- **Line 148-154**: `pubsub.clone()`, `collab.clone()` - Cloning handles to share between main and app state/collab state. Required for sharing across router states.

## src/collab/server.rs

- **Line 64**: `room_id.clone()` - Cloning room_id for HashMap entry API and Room::new(). Required because entry() takes ownership.
- **Line 73**: `id.clone()`, `c.name.clone()` - Cloning client info when collecting existing clients list.
- **Line 78-79**: `client_id.clone()`, `client_name.clone()` - Cloning for ServerMessage::ClientJoined broadcast before inserting into HashMap.
- **Line 139**: `update.clone()` - Cloning update bytes for broadcast to other clients after applying to server doc.
- **Line 168**: `handle.clone()` - Cloning GenServerHandle for CollabHandle. Required for implementing Clone trait.

## src/collab/handlers.rs

- **Lines 41-44**: `room_id.clone()`, `client_id.clone()`, `client_name.clone()` - Cloning for join_room call as values are needed after.
- **Lines 57-59**: `client_id.clone()`, `room_id.clone()` - Cloning for ServerMessage::Joined and cleanup task.
- **Line 61**: `state.collab.clone()` - Cloning CollabHandle for spawned cleanup task.
- **Lines 103-104**: `room_id.clone()`, `client_id.clone()` - Cloning inside recv_task loop for each message handling.

## src/collab/room.rs

- **Line 60**: `msg.clone()` - Cloning ServerMessage for broadcast to each client. Required to send same message to multiple subscribers.

## src/db/mod.rs

- **Line 25**: `Arc::new(Mutex::new(conn))` - Wrapping Connection in Arc<Mutex<>> for thread-safe sharing. Not a direct .clone() but creates shareable reference.

## src/auth/service.rs

- **Line 35**: `db: DbPool` - AuthService holds cloned DbPool (Arc<Mutex<Connection>>). Arc clone is cheap.
- **Line 37**: `Self { db }` - DbPool is moved, not cloned directly here but the Arc is shared.

## src/auth/handlers.rs

- **Line 86**: `form.email` - Email string cloned implicitly when used in template after being moved to auth_service call.
- **Line 133**: `urlencoding::encode(&form.email)` - String borrowed for encoding, no clone needed.
- **Line 174**: `strategy.clone()` - AuthStrategy enum cloned for use after checking strategy type.
- **Line 350-351**: `form.email.clone()` - Email cloned for error template after being moved to other operations.

Note: Most auth operations involve owned strings that are moved into database operations, with clones only needed when the value must be used again after being consumed. The DbPool (Arc<Mutex<Connection>>) is the main shared resource and uses Arc's efficient reference counting.
