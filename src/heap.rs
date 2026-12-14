use axum::{http::StatusCode, response::Response};

use crate::response;

#[cfg(all(target_os = "linux", feature = "jemalloc", feature = "flamegraph"))]
pub(crate) async fn flamegraph() -> Response {
    let Some(profiler) = jemalloc_pprof::PROF_CTL.as_ref().cloned() else {
        return response::error(
            StatusCode::SERVICE_UNAVAILABLE,
            "jemalloc heap profiling is unavailable; enable prof at process startup",
        );
    };
    let result = tokio::task::spawn_blocking(move || {
        let mut profiler = profiler.blocking_lock();
        if !profiler.activated() {
            profiler.activate().map_err(|error| error.to_string())?;
        }
        profiler
            .dump_flamegraph()
            .map_err(|error| error.to_string())
    })
    .await;
    match result {
        Ok(Ok(svg)) => response::svg(svg, "heap-flamegraph.svg"),
        Ok(Err(error)) => response::error(StatusCode::INTERNAL_SERVER_ERROR, error),
        Err(error) => response::error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
    }
}

#[cfg(not(all(target_os = "linux", feature = "jemalloc", feature = "flamegraph")))]
pub(crate) async fn flamegraph() -> Response {
    #[cfg(not(target_os = "linux"))]
    let message = "heap profiling requires Linux";
    #[cfg(all(target_os = "linux", not(feature = "jemalloc")))]
    let message = "heap profiling is disabled; enable the `jemalloc` feature on `axum-pprof`";
    #[cfg(all(target_os = "linux", feature = "jemalloc", not(feature = "flamegraph")))]
    let message = "flamegraph output is disabled; enable the `flamegraph` feature on `axum-pprof`";
    response::error(StatusCode::SERVICE_UNAVAILABLE, message)
}

#[cfg(all(target_os = "linux", feature = "jemalloc", feature = "protobuf"))]
pub(crate) async fn pprof() -> Response {
    let Some(profiler) = jemalloc_pprof::PROF_CTL.as_ref().cloned() else {
        return response::error(
            StatusCode::SERVICE_UNAVAILABLE,
            "jemalloc heap profiling is unavailable; enable prof at process startup",
        );
    };
    let result = tokio::task::spawn_blocking(move || {
        let mut profiler = profiler.blocking_lock();
        if !profiler.activated() {
            profiler.activate().map_err(|error| error.to_string())?;
        }
        profiler.dump_pprof().map_err(|error| error.to_string())
    })
    .await;
    match result {
        Ok(Ok(bytes)) => response::pprof(bytes, "heap.pb.gz"),
        Ok(Err(error)) => response::error(StatusCode::INTERNAL_SERVER_ERROR, error),
        Err(error) => response::error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
    }
}

#[cfg(not(all(target_os = "linux", feature = "jemalloc", feature = "protobuf")))]
pub(crate) async fn pprof() -> Response {
    #[cfg(not(target_os = "linux"))]
    let message = "heap profiling requires Linux";
    #[cfg(all(target_os = "linux", not(feature = "jemalloc")))]
    let message = "heap profiling is disabled; enable the `jemalloc` feature on `axum-pprof`";
    #[cfg(all(target_os = "linux", feature = "jemalloc", not(feature = "protobuf")))]
    let message = "protobuf output is disabled; enable the `protobuf` feature on `axum-pprof`";
    response::error(StatusCode::SERVICE_UNAVAILABLE, message)
}
