use std::sync::Arc;

use axum::{routing::get, Router};
use tokio_util::sync::CancellationToken;

use crate::{cpu, heap, Config};

#[derive(Clone)]
pub(crate) struct ProfilerState {
    #[cfg_attr(
        not(all(
            unix,
            feature = "cpu",
            any(feature = "flamegraph", feature = "protobuf")
        )),
        allow(dead_code)
    )]
    pub(crate) shutdown: CancellationToken,
    #[cfg_attr(
        not(all(
            unix,
            feature = "cpu",
            any(feature = "flamegraph", feature = "protobuf")
        )),
        allow(dead_code)
    )]
    pub(crate) config: Arc<Config>,
}

/// Build profiling routes with default [`Config`] for merging into an existing Axum application.
///
/// Captures are process-wide. Cancel `shutdown` to interrupt CPU sampling.
pub fn routes(shutdown: CancellationToken) -> Router {
    routes_with_config(shutdown, Config::default())
}

/// Build profiling routes with custom [`Config`] for merging into an existing Axum application.
///
/// Captures are process-wide. Cancel `shutdown` to interrupt CPU sampling.
pub fn routes_with_config(shutdown: CancellationToken, config: Config) -> Router {
    let state = ProfilerState {
        shutdown,
        config: Arc::new(config),
    };
    Router::new()
        .route("/debug/pprof/cpu/flamegraph", get(cpu::flamegraph))
        .route("/debug/pprof/cpu", get(cpu::pprof))
        .route("/debug/pprof/heap/flamegraph", get(heap::flamegraph))
        .route("/debug/pprof/heap", get(heap::pprof))
        .with_state(state)
}
