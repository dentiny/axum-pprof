use axum::{
    body::Body,
    http::{header::CONTENT_TYPE, StatusCode},
    response::Response,
};

#[cfg(any(
    all(
        unix,
        feature = "cpu",
        any(feature = "flamegraph", feature = "protobuf")
    ),
    all(
        target_os = "linux",
        feature = "jemalloc",
        any(feature = "flamegraph", feature = "protobuf")
    )
))]
use axum::http::{header::CONTENT_DISPOSITION, HeaderValue};

#[cfg(any(
    all(unix, feature = "cpu", feature = "flamegraph"),
    all(target_os = "linux", feature = "jemalloc", feature = "flamegraph")
))]
pub(crate) fn svg(bytes: Vec<u8>, filename: &str) -> Response {
    let mut response = Response::new(Body::from(bytes));
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static("image/svg+xml"));
    response.headers_mut().insert(
        CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!("inline; filename=\"{filename}\""))
            .expect("profile filename is a valid header value"),
    );
    response
}

#[cfg(any(
    all(unix, feature = "cpu", feature = "protobuf"),
    all(target_os = "linux", feature = "jemalloc", feature = "protobuf")
))]
pub(crate) fn pprof(bytes: Vec<u8>, filename: &str) -> Response {
    let mut response = Response::new(Body::from(bytes));
    response.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    response.headers_mut().insert(
        CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!("attachment; filename=\"{filename}\""))
            .expect("profile filename is a valid header value"),
    );
    response
}

pub(crate) fn error(status: StatusCode, message: impl Into<String>) -> Response {
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(Body::from(message.into()))
        .expect("static profiling error response is valid")
}
