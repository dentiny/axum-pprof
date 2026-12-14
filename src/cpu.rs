use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::Response,
};
use serde::Deserialize;

use crate::{response, routes::ProfilerState};

#[cfg(all(
    unix,
    feature = "cpu",
    any(feature = "flamegraph", feature = "protobuf")
))]
use std::time::Duration;
#[cfg(all(
    unix,
    feature = "cpu",
    any(feature = "flamegraph", feature = "protobuf")
))]
use tokio::sync::Mutex;

#[cfg(all(
    unix,
    feature = "cpu",
    any(feature = "flamegraph", feature = "protobuf")
))]
static CPU_PROFILER: Mutex<()> = Mutex::const_new(());

#[derive(Debug, Deserialize)]
pub(crate) struct CpuProfileQuery {
    #[cfg_attr(
        not(all(
            unix,
            feature = "cpu",
            any(feature = "flamegraph", feature = "protobuf")
        )),
        allow(dead_code)
    )]
    seconds: Option<u64>,
    #[cfg_attr(
        not(all(
            unix,
            feature = "cpu",
            any(feature = "flamegraph", feature = "protobuf")
        )),
        allow(dead_code)
    )]
    frequency: Option<i32>,
}

#[cfg(all(
    unix,
    feature = "cpu",
    any(feature = "flamegraph", feature = "protobuf")
))]
enum CaptureError {
    Conflict(&'static str),
    Unavailable(String),
    Internal(String),
}

#[cfg(all(
    unix,
    feature = "cpu",
    any(feature = "flamegraph", feature = "protobuf")
))]
async fn capture<F>(
    state: ProfilerState,
    query: CpuProfileQuery,
    encode: F,
) -> Result<Vec<u8>, CaptureError>
where
    F: FnOnce(&pprof::Report) -> Result<Vec<u8>, String> + Send + 'static,
{
    let Ok(permit) = CPU_PROFILER.try_lock() else {
        return Err(CaptureError::Conflict(
            "another CPU profile is already running",
        ));
    };
    let seconds = state.config.resolve_seconds(query.seconds);
    let frequency = state.config.resolve_frequency(query.frequency);
    let shutdown = state.shutdown;
    let config = state.config;
    let runtime = tokio::runtime::Handle::current();

    let result = tokio::task::spawn_blocking(move || {
        // Retain the process-wide permit in this thread even if the HTTP
        // request is canceled before spawn_blocking finishes.
        let _permit = permit;
        let blocklist: Vec<&str> = config
            .blocklist_entries()
            .iter()
            .map(String::as_str)
            .collect();
        let guard = pprof::ProfilerGuardBuilder::default()
            .frequency(frequency)
            .blocklist(&blocklist)
            .build()
            .map_err(|error| error.to_string())?;
        let completed = runtime.block_on(async {
            tokio::select! {
                biased;
                () = shutdown.cancelled() => false,
                () = tokio::time::sleep(Duration::from_secs(seconds)) => true,
            }
        });
        if !completed {
            return Err("profiling server stopped during CPU capture".to_owned());
        }
        let report = guard.report().build().map_err(|error| error.to_string())?;
        encode(&report)
    })
    .await;

    match result {
        Ok(Ok(bytes)) => Ok(bytes),
        Ok(Err(error)) => Err(CaptureError::Unavailable(error)),
        Err(error) => Err(CaptureError::Internal(error.to_string())),
    }
}

#[cfg(all(
    unix,
    feature = "cpu",
    any(feature = "flamegraph", feature = "protobuf")
))]
fn error_response(error: CaptureError) -> Response {
    match error {
        CaptureError::Conflict(message) => response::error(StatusCode::CONFLICT, message),
        CaptureError::Unavailable(message) => {
            response::error(StatusCode::SERVICE_UNAVAILABLE, message)
        }
        CaptureError::Internal(message) => {
            response::error(StatusCode::INTERNAL_SERVER_ERROR, message)
        }
    }
}

#[cfg(all(unix, feature = "cpu", feature = "flamegraph"))]
pub(crate) async fn flamegraph(
    State(state): State<ProfilerState>,
    Query(query): Query<CpuProfileQuery>,
) -> Response {
    let result = capture(state, query, |report| {
        let mut svg = Vec::new();
        report
            .flamegraph(&mut svg)
            .map_err(|error| error.to_string())?;
        if svg.is_empty() {
            return Err(
                "no CPU samples collected; try a longer capture while the process is active"
                    .to_owned(),
            );
        }
        Ok(svg)
    })
    .await;
    match result {
        Ok(svg) => response::svg(svg, "cpu-flamegraph.svg"),
        Err(error) => error_response(error),
    }
}

#[cfg(not(all(unix, feature = "cpu", feature = "flamegraph")))]
pub(crate) async fn flamegraph(
    State(_state): State<ProfilerState>,
    Query(_query): Query<CpuProfileQuery>,
) -> Response {
    #[cfg(not(unix))]
    let message = "CPU profiling requires Unix";
    #[cfg(all(unix, not(feature = "cpu")))]
    let message = "CPU profiling is disabled; enable the `cpu` feature on `axum-pprof`";
    #[cfg(all(unix, feature = "cpu", not(feature = "flamegraph")))]
    let message = "flamegraph output is disabled; enable the `flamegraph` feature on `axum-pprof`";
    response::error(StatusCode::SERVICE_UNAVAILABLE, message)
}

#[cfg(all(unix, feature = "cpu", feature = "protobuf"))]
pub(crate) async fn pprof(
    State(state): State<ProfilerState>,
    Query(query): Query<CpuProfileQuery>,
) -> Response {
    use flate2::{write::GzEncoder, Compression};
    use pprof::protos::Message;
    use std::io::Write;

    let result = capture(state, query, |report| {
        let profile = report.pprof().map_err(|error| error.to_string())?;
        let mut raw = Vec::new();
        profile
            .write_to_vec(&mut raw)
            .map_err(|error| error.to_string())?;
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&raw).map_err(|error| error.to_string())?;
        encoder.finish().map_err(|error| error.to_string())
    })
    .await;
    match result {
        Ok(bytes) => response::pprof(bytes, "cpu.pb.gz"),
        Err(error) => error_response(error),
    }
}

#[cfg(not(all(unix, feature = "cpu", feature = "protobuf")))]
pub(crate) async fn pprof(
    State(_state): State<ProfilerState>,
    Query(_query): Query<CpuProfileQuery>,
) -> Response {
    #[cfg(not(unix))]
    let message = "CPU profiling requires Unix";
    #[cfg(all(unix, not(feature = "cpu")))]
    let message = "CPU profiling is disabled; enable the `cpu` feature on `axum-pprof`";
    #[cfg(all(unix, feature = "cpu", not(feature = "protobuf")))]
    let message = "protobuf output is disabled; enable the `protobuf` feature on `axum-pprof`";
    response::error(StatusCode::SERVICE_UNAVAILABLE, message)
}
