use axum::{routing::get, Router};

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let shutdown = axum_pprof::CancellationToken::new();
    let _profiling_guard = shutdown.clone().drop_guard();

    let app = Router::new()
        .route("/", get(|| async { "hello world" }))
        .merge(axum_pprof::routes(shutdown));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    println!("App listening on http://{}", listener.local_addr()?);
    axum::serve(listener, app).await
}
