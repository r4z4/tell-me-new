use tokio::sync::{mpsc, oneshot};

/// Represents a message that can be sent to a GenServer
pub enum Message<Call, Cast> {
    Call(Call, oneshot::Sender<CallResponse>),
    Cast(Cast),
    Stop,
}

/// Response type for synchronous calls
pub type CallResponse = Result<Box<dyn std::any::Any + Send>, String>;

/// Trait that defines the behavior of a GenServer
pub trait GenServer: Send + Sized + 'static {
    type CallMsg: Send + 'static;
    type CastMsg: Send + 'static;

    /// Initialize the GenServer state
    fn init() -> Self;

    /// Handle synchronous calls (returns a response)
    fn handle_call(&mut self, msg: Self::CallMsg) -> CallResponse;

    /// Handle asynchronous casts (no response)
    fn handle_cast(&mut self, msg: Self::CastMsg);

    /// Called when the GenServer is stopping
    fn terminate(&mut self) {
        // Default implementation does nothing
    }
}

/// Handle to interact with a running GenServer
pub struct GenServerHandle<Call, Cast> {
    sender: mpsc::Sender<Message<Call, Cast>>,
}

impl<Call, Cast> Clone for GenServerHandle<Call, Cast> {
    fn clone(&self) -> Self {
        Self {
            sender: self.sender.clone(),
        }
    }
}

impl<Call, Cast> GenServerHandle<Call, Cast>
where
    Call: Send + 'static,
    Cast: Send + 'static,
{
    /// Send a synchronous call to the GenServer and wait for a response
    pub async fn call<T: 'static>(&self, msg: Call) -> Result<T, String> {
        let (tx, rx) = oneshot::channel();
        self.sender
            .send(Message::Call(msg, tx))
            .await
            .map_err(|_| "GenServer has stopped".to_string())?;

        let response = rx.await.map_err(|_| "GenServer dropped the response".to_string())?;
        response.and_then(|any| {
            any.downcast::<T>()
                .map(|boxed| *boxed)
                .map_err(|_| "Response type mismatch".to_string())
        })
    }

    /// Send an asynchronous cast to the GenServer (fire and forget)
    pub async fn cast(&self, msg: Cast) -> Result<(), String> {
        self.sender
            .send(Message::Cast(msg))
            .await
            .map_err(|_| "GenServer has stopped".to_string())
    }

    /// Stop the GenServer
    pub async fn stop(&self) -> Result<(), String> {
        self.sender
            .send(Message::Stop)
            .await
            .map_err(|_| "GenServer has stopped".to_string())
    }
}

/// Start a GenServer and return a handle to interact with it
pub fn start<G>() -> GenServerHandle<G::CallMsg, G::CastMsg>
where
    G: GenServer,
{
    let (tx, mut rx) = mpsc::channel::<Message<G::CallMsg, G::CastMsg>>(100);

    tokio::spawn(async move {
        let mut server = G::init();

        while let Some(msg) = rx.recv().await {
            match msg {
                Message::Call(call_msg, response_tx) => {
                    let response = server.handle_call(call_msg);
                    let _ = response_tx.send(response);
                }
                Message::Cast(cast_msg) => {
                    server.handle_cast(cast_msg);
                }
                Message::Stop => {
                    server.terminate();
                    break;
                }
            }
        }
    });

    GenServerHandle { sender: tx }
}
