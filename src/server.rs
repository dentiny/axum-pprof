use std::{io, net::SocketAddr};

use axum::{routing::get, Router};
use tokio::{net::TcpListener, task::JoinHandle};
use tokio_util::sync::CancellationToken;

use crate::{routes::routes_with_config, Config};

/// A dedicated profiling listener. Dropping it stops serving and cancels pending captures.
#[must_use = "retain the server handle to keep profiling available"]
pub struct Server {
    address: SocketAddr,
    shutdown: CancellationToken,
    task: JoinHandle<()>,
}

impl Server {
    /// The bound address, including the assigned port when binding port zero.
    #[must_use]
    pub const fn address(&self) -> SocketAddr {
        self.address
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // Process shutdown must not wait for keep-alive connections or a CPU
        // capture's sampling window. Blocking captures observe this token too.
        self.shutdown.cancel();
        self.task.abort();
    }
}

/// Start a dedicated HTTP server with profiling routes and `/healthz`.
///
/// Retain the returned handle for as long as profiling should be available.
///
/// # Errors
///
/// Returns an error if the listener cannot bind or its address cannot be read.
pub async fn start(address: SocketAddr) -> io::Result<Server> {
    start_with_config(address, Config::default(), Router::new()).await
}

/// Start the profiling server with additional application routes.
///
/// # Errors
///
/// Returns an error if the listener cannot bind or its address cannot be read.
pub async fn start_with_routes(
    address: SocketAddr,
    additional_routes: Router,
) -> io::Result<Server> {
    start_with_config(address, Config::default(), additional_routes).await
}

/// Start the profiling server with custom [`Config`] and additional application routes.
///
/// # Errors
///
/// Returns an error if the listener cannot bind or its address cannot be read.
pub async fn start_with_config(
    address: SocketAddr,
    config: Config,
    additional_routes: Router,
) -> io::Result<Server> {
    let listener = TcpListener::bind(address).await?;
    let address = listener.local_addr()?;
    let shutdown = CancellationToken::new();
    let app = routes_with_config(shutdown.clone(), config)
        .route("/healthz", get(|| async { "ok" }))
        .merge(additional_routes);
    let task = tokio::spawn(async move {
        if let Err(error) = axum::serve(listener, app).await {
            eprintln!("axum-pprof server failed: {error}");
        }
    });
    Ok(Server {
        address,
        shutdown,
        task,
    })
}
