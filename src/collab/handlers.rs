use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, State,
    },
    response::IntoResponse,
};
use futures::{SinkExt, StreamExt};
use tokio::sync::mpsc;

use crate::auth::AuthService;
use crate::collab::protocol::{ClientMessage, ServerMessage};
use crate::collab::server::CollabHandle;

#[derive(Clone)]
pub struct CollabState {
    pub collab: CollabHandle,
    pub auth: AuthService,
}

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    Path(room_id): Path<String>,
    State(state): State<CollabState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, room_id, state))
}

async fn handle_socket(socket: WebSocket, room_id: String, state: CollabState) {
    let (mut ws_sender, mut ws_receiver) = socket.split();

    // Create channel for server -> client messages
    let (tx, mut rx) = mpsc::unbounded_channel::<ServerMessage>();

    // Generate unique client ID
    let client_id = uuid::Uuid::new_v4().to_string();
    let client_name = format!("User-{}", &client_id[..8]);

    // Join the room - clone values for later use
    let join_result = match state
        .collab
        .join_room(
            room_id.clone(),
            client_id.clone(),
            client_name.clone(),
            tx,
        )
        .await
    {
        Ok(result) => result,
        Err(e) => {
            eprintln!("Failed to join room: {}", e);
            return;
        }
    };

    // Prepare initial messages
    let joined_msg = ServerMessage::Joined {
        client_id: client_id.clone(),
        room_id: room_id.clone(),
    };
    let sync_msg = ServerMessage::SyncStep2 {
        update: join_result.full_update,
    };

    // Clone values for spawned tasks
    let room_id_send = room_id.clone();
    let client_id_send = client_id.clone();
    let collab_for_cleanup = state.collab.clone();

    // Task: Forward server messages to WebSocket
    let send_task = tokio::spawn(async move {
        // Send joined confirmation
        if let Ok(json) = serde_json::to_string(&joined_msg) {
            if ws_sender.send(Message::Text(json.into())).await.is_err() {
                return;
            }
        }

        // Send existing clients info
        for (id, name) in join_result.existing_clients {
            let client_msg = ServerMessage::ClientJoined {
                client_id: id,
                client_name: name,
            };
            if let Ok(json) = serde_json::to_string(&client_msg) {
                if ws_sender.send(Message::Text(json.into())).await.is_err() {
                    return;
                }
            }
        }

        // Send initial sync
        if let Ok(json) = serde_json::to_string(&sync_msg) {
            if ws_sender.send(Message::Text(json.into())).await.is_err() {
                return;
            }
        }

        // Forward messages from channel to WebSocket
        while let Some(msg) = rx.recv().await {
            if let Ok(json) = serde_json::to_string(&msg) {
                if ws_sender.send(Message::Text(json.into())).await.is_err() {
                    break;
                }
            }
        }
    });

    // Task: Receive client messages
    let collab = state.collab.clone();
    let recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = ws_receiver.next().await {
            match msg {
                Message::Text(text) => {
                    if let Ok(client_msg) = serde_json::from_str::<ClientMessage>(&text) {
                        let _ = collab
                            .handle_message(room_id.clone(), client_id.clone(), client_msg)
                            .await;
                    }
                }
                Message::Binary(data) => {
                    // Handle binary updates directly (more efficient)
                    let _ = collab
                        .handle_message(
                            room_id.clone(),
                            client_id.clone(),
                            ClientMessage::Update {
                                update: data.to_vec(),
                            },
                        )
                        .await;
                }
                Message::Close(_) => break,
                _ => {}
            }
        }
    });

    // Wait for either task to complete
    tokio::select! {
        _ = send_task => {}
        _ = recv_task => {}
    }

    // Client disconnected, leave room
    let _ = collab_for_cleanup
        .leave_room(room_id_send, client_id_send)
        .await;
}
