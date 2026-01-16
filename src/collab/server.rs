use crate::collab::protocol::{ClientMessage, ServerMessage};
use crate::collab::room::{Client, Room};
use crate::genserver::{start, CallResponse, GenServer, GenServerHandle};
use std::collections::HashMap;
use tokio::sync::mpsc;

/// Result returned when joining a room
pub struct JoinResult {
    pub state_vector: Vec<u8>,
    pub full_update: Vec<u8>,
    pub existing_clients: Vec<(String, String)>,
}

/// Messages for synchronous calls to CollabServer
pub enum CollabCall {
    JoinRoom {
        room_id: String,
        client_id: String,
        client_name: String,
        sender: mpsc::UnboundedSender<ServerMessage>,
    },
    LeaveRoom {
        room_id: String,
        client_id: String,
    },
    GetClientCount {
        room_id: String,
    },
}

/// Messages for asynchronous casts to CollabServer
pub enum CollabCast {
    HandleClientMessage {
        room_id: String,
        client_id: String,
        message: ClientMessage,
    },
}

/// CollabServer state
pub struct CollabServer {
    rooms: HashMap<String, Room>,
}

impl GenServer for CollabServer {
    type CallMsg = CollabCall;
    type CastMsg = CollabCast;

    fn init() -> Self {
        CollabServer {
            rooms: HashMap::new(),
        }
    }

    fn handle_call(&mut self, msg: Self::CallMsg) -> CallResponse {
        match msg {
            CollabCall::JoinRoom {
                room_id,
                client_id,
                client_name,
                sender,
            } => {
                // Get or create room - clone room_id for entry API
                let room = self
                    .rooms
                    .entry(room_id.clone())
                    .or_insert_with(|| Room::new(room_id.clone()));

                // Collect existing clients before adding new one
                let existing_clients: Vec<_> = room
                    .clients
                    .iter()
                    .map(|(id, c)| (id.clone(), c.name.clone()))
                    .collect();

                // Notify existing clients about new user
                room.broadcast(
                    ServerMessage::ClientJoined {
                        client_id: client_id.clone(),
                        client_name: client_name.clone(),
                    },
                    None,
                );

                // Add client to room - clone client_id for use after insert
                room.clients.insert(
                    client_id.clone(),
                    Client {
                        id: client_id,
                        name: client_name,
                        sender,
                    },
                );

                // Prepare sync data
                let state_vector = room.encode_state_vector();
                let full_update = room.encode_state_as_update(&[]);

                Ok(Box::new(JoinResult {
                    state_vector,
                    full_update,
                    existing_clients,
                }))
            }

            CollabCall::LeaveRoom { room_id, client_id } => {
                if let Some(room) = self.rooms.get_mut(&room_id) {
                    room.clients.remove(&client_id);

                    // Notify remaining clients
                    room.broadcast(
                        ServerMessage::ClientLeft {
                            client_id: client_id.clone(),
                        },
                        None,
                    );

                    // Remove empty rooms
                    if room.clients.is_empty() {
                        self.rooms.remove(&room_id);
                    }

                    Ok(Box::new(true))
                } else {
                    Ok(Box::new(false))
                }
            }

            CollabCall::GetClientCount { room_id } => {
                let count = self.rooms.get(&room_id).map(|r| r.clients.len()).unwrap_or(0);
                Ok(Box::new(count))
            }
        }
    }

    fn handle_cast(&mut self, msg: Self::CastMsg) {
        match msg {
            CollabCast::HandleClientMessage {
                room_id,
                client_id,
                message,
            } => {
                if let Some(room) = self.rooms.get_mut(&room_id) {
                    match message {
                        ClientMessage::Update { update } => {
                            // Apply update to server doc
                            if let Err(e) = room.apply_update(&update) {
                                eprintln!("Failed to apply update: {}", e);
                                return;
                            }

                            // Broadcast to other clients - clone update for broadcast
                            room.broadcast(
                                ServerMessage::Update {
                                    update: update.clone(),
                                },
                                Some(&client_id),
                            );
                        }
                        ClientMessage::Awareness { state } => {
                            room.broadcast(
                                ServerMessage::Awareness {
                                    client_id: client_id.clone(),
                                    state,
                                },
                                Some(&client_id),
                            );
                        }
                    }
                }
            }
        }
    }

    fn terminate(&mut self) {
        println!("CollabServer shutting down");
    }
}

/// Convenience wrapper for the CollabServer GenServer handle
pub struct CollabHandle {
    handle: GenServerHandle<CollabCall, CollabCast>,
}

impl Clone for CollabHandle {
    fn clone(&self) -> Self {
        Self {
            handle: self.handle.clone(),
        }
    }
}

impl CollabHandle {
    /// Start a new CollabServer GenServer
    pub fn start() -> Self {
        Self {
            handle: start::<CollabServer>(),
        }
    }

    /// Join a room and get initial state
    pub async fn join_room(
        &self,
        room_id: String,
        client_id: String,
        client_name: String,
        sender: mpsc::UnboundedSender<ServerMessage>,
    ) -> Result<JoinResult, String> {
        self.handle
            .call(CollabCall::JoinRoom {
                room_id,
                client_id,
                client_name,
                sender,
            })
            .await
    }

    /// Leave a room
    pub async fn leave_room(&self, room_id: String, client_id: String) -> Result<bool, String> {
        self.handle
            .call(CollabCall::LeaveRoom { room_id, client_id })
            .await
    }

    /// Handle a message from a client
    pub async fn handle_message(
        &self,
        room_id: String,
        client_id: String,
        message: ClientMessage,
    ) -> Result<(), String> {
        self.handle
            .cast(CollabCast::HandleClientMessage {
                room_id,
                client_id,
                message,
            })
            .await
    }

    /// Get the number of clients in a room
    pub async fn get_client_count(&self, room_id: String) -> Result<usize, String> {
        self.handle.call(CollabCall::GetClientCount { room_id }).await
    }

    /// Stop the CollabServer
    pub async fn stop(&self) -> Result<(), String> {
        self.handle.stop().await
    }
}
