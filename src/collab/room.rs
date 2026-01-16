use std::collections::HashMap;
use tokio::sync::mpsc;
use yrs::updates::decoder::Decode;
use yrs::updates::encoder::Encode;
use yrs::{Doc, ReadTxn, Transact, Update, WriteTxn};

use crate::collab::protocol::ServerMessage;

pub struct Client {
    pub id: String,
    pub name: String,
    pub sender: mpsc::UnboundedSender<ServerMessage>,
}

pub struct Room {
    pub id: String,
    pub doc: Doc,
    pub clients: HashMap<String, Client>,
}

impl Room {
    pub fn new(id: String) -> Self {
        let doc = Doc::new();

        // Initialize the shared types
        {
            let mut txn = doc.transact_mut();
            txn.get_or_insert_text("content");
            txn.get_or_insert_array("drawings");
        }

        Room {
            id,
            doc,
            clients: HashMap::new(),
        }
    }

    pub fn encode_state_vector(&self) -> Vec<u8> {
        let txn = self.doc.transact();
        txn.state_vector().encode_v1()
    }

    pub fn encode_state_as_update(&self, state_vector: &[u8]) -> Vec<u8> {
        let txn = self.doc.transact();
        if state_vector.is_empty() {
            txn.encode_state_as_update_v1(&yrs::StateVector::default())
        } else {
            match yrs::StateVector::decode_v1(state_vector) {
                Ok(sv) => txn.encode_state_as_update_v1(&sv),
                Err(_) => txn.encode_state_as_update_v1(&yrs::StateVector::default()),
            }
        }
    }

    pub fn apply_update(&self, update: &[u8]) -> Result<(), String> {
        let mut txn = self.doc.transact_mut();
        Update::decode_v1(update)
            .map_err(|e| format!("Failed to decode update: {}", e))
            .map(|u| {
                txn.apply_update(u);
            })
    }

    pub fn broadcast(&self, msg: ServerMessage, exclude_client: Option<&str>) {
        for (client_id, client) in &self.clients {
            if exclude_client.map_or(true, |excluded| client_id != excluded) {
                // Clone is required to send to multiple clients
                let _ = client.sender.send(msg.clone());
            }
        }
    }
}
