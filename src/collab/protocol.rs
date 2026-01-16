use serde::{Deserialize, Serialize};

/// Messages from client to server
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ClientMessage {
    /// Yrs update (ongoing edits)
    Update { update: Vec<u8> },
    /// Awareness update (cursor, presence)
    Awareness { state: Vec<u8> },
}

/// Messages from server to client
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ServerMessage {
    /// Confirm join with client ID
    Joined { client_id: String, room_id: String },
    /// Initial sync - full document state
    SyncStep2 { update: Vec<u8> },
    /// Broadcast update to all clients
    Update { update: Vec<u8> },
    /// Awareness broadcast
    Awareness { client_id: String, state: Vec<u8> },
    /// Client joined notification
    ClientJoined { client_id: String, client_name: String },
    /// Client left notification
    ClientLeft { client_id: String },
    /// Error message
    Error { message: String },
}
