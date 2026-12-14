//! Reusable CPU and jemalloc heap profiling endpoints for [Axum](https://docs.rs/axum) services.
//!
//! Merge [`routes`] into an existing Axum application, or retain the [`Server`]
//! returned by [`start`] for a dedicated listener. Cancel the supplied
//! [`CancellationToken`] (or drop [`Server`]) to interrupt pending CPU captures
//! when the process shuts down.
//!
//! # Endpoints
//!
//! - `GET /debug/pprof/cpu/flamegraph?seconds=10&frequency=99` — CPU flamegraph SVG (`cpu` + `flamegraph`)
//! - `GET /debug/pprof/cpu?seconds=10&frequency=99` — gzipped CPU pprof protobuf (`cpu` + `protobuf`)
//! - `GET /debug/pprof/heap/flamegraph` — jemalloc heap flamegraph SVG on Linux (`jemalloc` + `flamegraph`)
//! - `GET /debug/pprof/heap` — gzipped jemalloc heap pprof protobuf on Linux (`jemalloc` + `protobuf`)
//!
//! Endpoints whose feature is disabled or whose platform is unsupported respond
//! with `503 Service Unavailable`.
//!
//! # Linux Heap Profiling
//!
//! Enable the `jemalloc` feature and configure `tikv-jemallocator` as your
//! binary's `#[global_allocator]` with its `profiling` and
//! `unprefixed_malloc_on_supported_platforms` features enabled, then launch the
//! process with:
//!
//! ```sh
//! MALLOC_CONF=prof:true,prof_active:true,lg_prof_sample:19 your-binary
//! ```
//!
//! # Example
//!
//! ```rust,no_run
//! use axum::Router;
//!
//! # async fn example() -> std::io::Result<()> {
//! // Option 1: merge into an existing Axum app
//! let shutdown = axum_pprof::CancellationToken::new();
//! let _guard = shutdown.clone().drop_guard();
//! let app = Router::new().merge(axum_pprof::routes(shutdown));
//!
//! // Option 2: dedicated profiling listener
//! let server = axum_pprof::start("127.0.0.1:6060".parse().unwrap()).await?;
//! println!("Profiling listening on http://{}", server.address());
//! # drop(app);
//! # drop(server);
//! # Ok(())
//! # }
//! ```

mod config;
mod cpu;
mod heap;
mod response;
mod routes;
mod server;

pub use config::Config;
pub use routes::{routes, routes_with_config};
pub use server::{start, start_with_config, start_with_routes, Server};
pub use tokio_util::sync::CancellationToken;
