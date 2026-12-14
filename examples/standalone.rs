use std::net::SocketAddr;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let addr: SocketAddr = "127.0.0.1:6060".parse().expect("valid loopback address");
    let server = axum_pprof::start(addr).await?;
    println!("Profiling server listening on http://{}", server.address());
    println!(
        "  CPU flamegraph: http://{}/debug/pprof/cpu/flamegraph?seconds=5",
        server.address()
    );
    println!("Press Ctrl+C to stop.");

    tokio::signal::ctrl_c().await?;
    drop(server);
    Ok(())
}
