# axum-pprof

Reusable CPU and jemalloc heap profiling (`pprof` / flamegraph) endpoints for [Axum](https://github.com/tokio-rs/axum) services.

## Endpoints

| Endpoint | Description | Required features |
| --- | --- | --- |
| `GET /debug/pprof/cpu/flamegraph?seconds=10&frequency=99` | CPU flamegraph (`image/svg+xml`) | `cpu`, `flamegraph` (Unix) |
| `GET /debug/pprof/cpu?seconds=10&frequency=99` | Gzipped CPU pprof protobuf (`application/octet-stream`) | `cpu`, `protobuf` (Unix) |
| `GET /debug/pprof/heap/flamegraph` | Jemalloc heap flamegraph (`image/svg+xml`) | `jemalloc`, `flamegraph` (Linux) |
| `GET /debug/pprof/heap` | Gzipped jemalloc heap pprof protobuf (`application/octet-stream`) | `jemalloc`, `protobuf` (Linux) |

Behavior notes:
- CPU captures sample the entire process, defaulting to 10 seconds at 99 Hz (clamped to `1..=120` seconds and `1..=1000` Hz by default; customizable via `Config`).
- Overlapping CPU captures return `409 Conflict`.
- Canceled captures, empty captures, disabled features, or unsupported platforms return `503 Service Unavailable`.

## Installation

```toml
[dependencies]
axum-pprof = "0.1"
```

### Feature Flags

- `default = ["cpu", "flamegraph"]`
- `cpu`: Enable Unix CPU profiling via `pprof`.
- `jemalloc`: Enable Linux heap profiling via `jemalloc_pprof`.
- `flamegraph`: Enable browser-viewable SVG flamegraph endpoints.
- `protobuf`: Enable gzipped pprof protobuf endpoints (compatible with `go tool pprof`).

For both CPU and Linux heap profiling with SVG and protobuf outputs:

```toml
[dependencies]
axum-pprof = { version = "0.1", features = ["cpu", "jemalloc", "flamegraph", "protobuf"] }
```

## Quick Start

### Merge into an existing Axum router

```rust,no_run
use axum::{Router, routing::get};

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let shutdown = axum_pprof::CancellationToken::new();
    let _guard = shutdown.clone().drop_guard();

    let app = Router::new()
        .route("/", get(|| async { "ok" }))
        .merge(axum_pprof::routes(shutdown));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    axum::serve(listener, app).await
}
```

### Start a dedicated profiling listener

```rust,no_run
#[tokio::main]
async fn main() -> std::io::Result<()> {
    let server = axum_pprof::start("127.0.0.1:6060".parse().unwrap()).await?;
    println!("Profiling listening on http://{}", server.address());
    // Dropping `server` closes the listener and cancels pending CPU captures.
    tokio::signal::ctrl_c().await?;
    Ok(())
}
```

### Customize limits

```rust,no_run
let config = axum_pprof::Config::new()
    .default_seconds(15)
    .max_seconds(60)
    .default_frequency(100)
    .max_frequency(500);

let shutdown = axum_pprof::CancellationToken::new();
let router = axum_pprof::routes_with_config(shutdown, config);
```

## Linux Heap Profiling Setup

`axum-pprof` deliberately leaves allocator selection to the consuming binary. To enable heap profiling on Linux:

1. Enable the `jemalloc` feature on `axum-pprof` and add `tikv-jemallocator` to your binary:

```toml
[target.'cfg(target_os = "linux")'.dependencies]
tikv-jemallocator = { version = "0.7", features = ["profiling", "unprefixed_malloc_on_supported_platforms"] }
```

2. Register `Jemalloc` as your global allocator:

```rust,ignore
#[cfg(target_os = "linux")]
#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;
```

3. Enable allocation sampling at process startup:

```sh
MALLOC_CONF=prof:true,prof_active:true,lg_prof_sample:19 ./your-binary
```

## Security

`axum-pprof` does not add authentication. Bind the dedicated server to a loopback address (e.g. `127.0.0.1:6060`), or merge `routes` behind your application's access controls.

## License

MIT
