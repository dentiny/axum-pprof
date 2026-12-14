use axum::{
    body::Body,
    http::{Request, StatusCode},
    routing::get,
    Router,
};
#[cfg(all(
    unix,
    feature = "cpu",
    any(feature = "flamegraph", feature = "protobuf")
))]
use http_body_util::BodyExt;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tower::ServiceExt;

#[cfg(all(
    unix,
    feature = "cpu",
    any(feature = "flamegraph", feature = "protobuf")
))]
static CPU_TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tokio::test]
async fn server_serves_healthz_and_additional_routes() {
    let extra = Router::new().route("/custom", get(|| async { "hello" }));
    let server = axum_pprof::start_with_routes("127.0.0.1:0".parse().unwrap(), extra)
        .await
        .expect("server should bind");
    let addr = server.address();
    assert_ne!(addr.port(), 0);

    let healthz = raw_http_get(addr, "/healthz").await;
    assert!(healthz.starts_with("HTTP/1.1 200 OK"), "{healthz}");
    assert!(healthz.ends_with("\r\n\r\nok"), "{healthz}");

    let custom = raw_http_get(addr, "/custom").await;
    assert!(custom.starts_with("HTTP/1.1 200 OK"), "{custom}");
    assert!(custom.ends_with("\r\n\r\nhello"), "{custom}");

    drop(server);
}

#[cfg(all(unix, feature = "cpu", feature = "flamegraph"))]
#[tokio::test]
async fn cpu_flamegraph_cancels_on_shutdown() {
    let _guard = CPU_TEST_LOCK.lock().await;
    let shutdown = axum_pprof::CancellationToken::new();
    let app = axum_pprof::routes(shutdown.clone());

    let cancel_handle = tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        shutdown.cancel();
    });

    let response = app
        .oneshot(
            Request::builder()
                .uri("/debug/pprof/cpu/flamegraph?seconds=30&frequency=99")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    cancel_handle.await.unwrap();
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let text = String::from_utf8_lossy(&body);
    assert!(text.contains("stopped"), "unexpected body: {text}");
}

#[cfg(all(unix, feature = "cpu", feature = "flamegraph"))]
#[tokio::test]
async fn cpu_flamegraph_rejects_overlapping_captures_with_conflict() {
    let _guard = CPU_TEST_LOCK.lock().await;
    let shutdown = axum_pprof::CancellationToken::new();
    let app = axum_pprof::routes(shutdown.clone());

    let first_app = app.clone();
    let first = tokio::spawn(async move {
        first_app
            .oneshot(
                Request::builder()
                    .uri("/debug/pprof/cpu/flamegraph?seconds=30&frequency=99")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap()
    });

    tokio::time::sleep(std::time::Duration::from_millis(100)).await;

    let second = app
        .oneshot(
            Request::builder()
                .uri("/debug/pprof/cpu/flamegraph?seconds=1&frequency=99")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(second.status(), StatusCode::CONFLICT);

    shutdown.cancel();
    let first_response = first.await.unwrap();
    assert_eq!(first_response.status(), StatusCode::SERVICE_UNAVAILABLE);
}

#[cfg(all(unix, feature = "cpu", feature = "flamegraph"))]
#[tokio::test]
async fn cpu_flamegraph_captures_svg() {
    let _guard = CPU_TEST_LOCK.lock().await;
    let shutdown = axum_pprof::CancellationToken::new();
    let app = axum_pprof::routes(shutdown);

    let stop_work = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let worker_flag = std::sync::Arc::clone(&stop_work);
    let worker = std::thread::spawn(move || {
        let mut acc: u64 = 0;
        while !worker_flag.load(std::sync::atomic::Ordering::Relaxed) {
            acc = acc.wrapping_add(1).rotate_left(3);
            std::hint::black_box(acc);
        }
    });

    let response = app
        .oneshot(
            Request::builder()
                .uri("/debug/pprof/cpu/flamegraph?seconds=1&frequency=200")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    stop_work.store(true, std::sync::atomic::Ordering::Relaxed);
    worker.join().unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get("content-type").unwrap(),
        "image/svg+xml"
    );
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let svg = String::from_utf8_lossy(&body);
    assert!(svg.contains("<svg"), "expected SVG payload");
}

#[cfg(all(unix, feature = "cpu", feature = "protobuf"))]
#[tokio::test]
async fn cpu_pprof_captures_gzipped_protobuf() {
    let _guard = CPU_TEST_LOCK.lock().await;
    let shutdown = axum_pprof::CancellationToken::new();
    let app = axum_pprof::routes(shutdown);

    let stop_work = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let worker_flag = std::sync::Arc::clone(&stop_work);
    let worker = std::thread::spawn(move || {
        let mut acc: u64 = 0;
        while !worker_flag.load(std::sync::atomic::Ordering::Relaxed) {
            acc = acc.wrapping_add(1).rotate_left(5);
            std::hint::black_box(acc);
        }
    });

    let response = app
        .oneshot(
            Request::builder()
                .uri("/debug/pprof/cpu?seconds=1&frequency=200")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    stop_work.store(true, std::sync::atomic::Ordering::Relaxed);
    worker.join().unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get("content-type").unwrap(),
        "application/octet-stream"
    );
    let body = response.into_body().collect().await.unwrap().to_bytes();
    assert!(body.len() > 2, "expected non-empty gzip payload");
    assert_eq!(&body[..2], &[0x1f, 0x8b], "expected gzip magic header");
}

#[cfg(not(all(unix, feature = "cpu", feature = "protobuf")))]
#[tokio::test]
async fn cpu_pprof_returns_503_when_disabled() {
    let app = axum_pprof::routes(axum_pprof::CancellationToken::new());
    let response = app
        .oneshot(
            Request::builder()
                .uri("/debug/pprof/cpu")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn heap_endpoints_return_503_without_jemalloc_prof() {
    let app = axum_pprof::routes(axum_pprof::CancellationToken::new());

    for path in ["/debug/pprof/heap/flamegraph", "/debug/pprof/heap"] {
        let response = app
            .clone()
            .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(
            response.status(),
            StatusCode::SERVICE_UNAVAILABLE,
            "path {path}"
        );
    }
}

async fn raw_http_get(addr: std::net::SocketAddr, path: &str) -> String {
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    let request = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    response
}
