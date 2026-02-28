//! Lazy AMQP connection with auto-reconnect. Shared state is a Mutex-guarded Option<Channel>;
//! we keep Connection in a separate Option so the channel stays valid.

use lapin::{
    options::BasicPublishOptions,
    types::FieldTable,
    BasicProperties, Channel, Connection, ConnectionProperties,
};
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{info, warn};

/// Shared AMQP state: (Connection, Channel) or None. Connection must live for Channel to be valid.
pub type AmqpState = Arc<Mutex<Option<(Connection, Channel)>>>;

/// Create empty AMQP state (no connection yet).
pub fn new_amqp_state() -> AmqpState {
    Arc::new(Mutex::new(None))
}

/// Connect to RabbitMQ and store connection + channel in state. Returns Ok(()) on success.
pub async fn ensure_connected(state: AmqpState, amqp_url: &str) -> Result<(), lapin::Error> {
    let guard = state.lock().await;
    if guard.is_some() {
        return Ok(());
    }
    drop(guard);

    info!("Connecting to AMQP at {}...", amqp_url);
    let connection = Connection::connect(amqp_url, ConnectionProperties::default()).await?;
    info!("AMQP connected");
    let channel = connection.create_channel().await?;

    let mut guard = state.lock().await;
    *guard = Some((connection, channel));
    Ok(())
}

/// Clear the stored connection (e.g. after error). Next request will reconnect.
pub async fn disconnect(state: AmqpState) {
    let mut guard = state.lock().await;
    if guard.take().is_some() {
        warn!("AMQP disconnected; will reconnect on next request");
    }
}

/// Check if we currently have a valid connection (best-effort: we only check if we hold a channel).
pub async fn is_connected(state: &AmqpState) -> bool {
    state.lock().await.is_some()
}

/// Publish to an exchange with routing key. Returns Ok(()) on success.
/// On connection/channel error, disconnects and returns Err.
pub async fn publish(
    state: AmqpState,
    amqp_url: &str,
    exchange: &str,
    routing_key: &str,
    payload: &[u8],
    persistent: bool,
    headers: Option<FieldTable>,
) -> Result<(), lapin::Error> {
    try_with_reconnect(state, amqp_url, |channel| {
        let h = headers.clone();
        async move {
            let mut props = BasicProperties::default();
            if persistent {
                props = props.with_delivery_mode(2);
            }
            if let Some(header_table) = h {
                props = props.with_headers(header_table);
            }

            let opts = BasicPublishOptions::default();
            channel
                .basic_publish(exchange, routing_key, opts, payload, props)
                .await?
                .await?;
            Ok(())
        }
    })
    .await
}

/// Publish directly to a queue (default exchange, routing key = queue name).
pub async fn publish_to_queue(
    state: AmqpState,
    amqp_url: &str,
    queue: &str,
    payload: &[u8],
    persistent: bool,
) -> Result<(), lapin::Error> {
    // Default exchange "" with routing_key = queue name delivers to that queue
    publish(state, amqp_url, "", queue, payload, persistent, None).await
}

/// Run an operation with the channel. If no channel, connect first. On error, disconnect so next request reconnects.
async fn try_with_reconnect<F, Fut>(
    state: AmqpState,
    amqp_url: &str,
    f: F,
) -> Result<(), lapin::Error>
where
    F: Fn(Channel) -> Fut,
    Fut: std::future::Future<Output = Result<(), lapin::Error>>,
{
    let channel = {
        let guard = state.lock().await;
        guard.as_ref().map(|(_, ch)| ch.clone())
    };

    let channel = match channel {
        Some(ch) => ch,
        None => {
            ensure_connected(state.clone(), amqp_url).await?;
            state
                .lock()
                .await
                .as_ref()
                .map(|(_, ch)| ch.clone())
                .expect("channel just set")
        }
    };

    match f(channel).await {
        Ok(()) => Ok(()),
        Err(e) => {
            disconnect(state.clone()).await;
            Err(e)
        }
    }
}
