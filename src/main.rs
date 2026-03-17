use rama::{
    graceful::Shutdown,
    http::{server::HttpServer, Request, Response},
    layer::{ConsumeErrLayer, GetExtensionLayer},
    net::{
        forwarded::Forwarded,
        stream::SocketInfo,
        tls::{
            server::{SelfSignedData, ServerAuth, ServerConfig},
            SecureTransport,
        },
    },
    proxy::haproxy::server::HaProxyLayer as HaProxyServerLayer,
    rt::Executor,
    service::service_fn,
    tcp::server::TcpListener,
    tls::boring::server::{TlsAcceptorData, TlsAcceptorLayer},
    Context, Layer,
};
use std::{convert::Infallible, time::Duration};
use tokio::io::{copy_bidirectional, AsyncWriteExt};
use tracing::metadata::LevelFilter;
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

async fn http_service<S>(ctx: Context<S>, _req: Request) -> Result<Response, Infallible>
where
    S: Send + Sync + 'static,
{
    let client_addr = ctx
        .get::<Forwarded>()
        .expect("forwarded missing")
        .client_socket_addr()
        .expect("client addr missing");

    let socket_info = ctx.get::<SocketInfo>().expect("socket info missing");
    let proxy_addr = socket_info.peer_addr();

    Ok(Response::new(
        format!(
            "hello client {client_addr}, you were served by tls terminator proxy {proxy_addr}\r\n"
        )
        .into(),
    ))
}

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(fmt::layer())
        .with(
            EnvFilter::builder()
                .with_default_directive(LevelFilter::DEBUG.into())
                .from_env_lossy(),
        )
        .init();

    let tls_server_config = ServerConfig::new(ServerAuth::SelfSigned(SelfSignedData::default()));
    let acceptor_data = TlsAcceptorData::try_from(tls_server_config).expect("create acceptor data");
    let shutdown = Shutdown::default();

    shutdown.spawn_task_fn(|guard| async move {
        let tcp_service = (
            TlsAcceptorLayer::new(acceptor_data).with_store_client_hello(true),
            GetExtensionLayer::new(|st: SecureTransport| async move {
                if let Some(client_hello) = st.client_hello() {
                    tracing::debug!(?client_hello, "secure connection established");
                }
            }),
        )
            .layer(service_fn(|ctx: Context<()>, mut stream| async move {
                let socket_info = ctx.get::<SocketInfo>().expect("socket info");
                let peer_addr = socket_info.peer_addr();
                let local_addr = socket_info.local_addr().expect("local addr");

                let mut upstream = tokio::net::TcpStream::connect("127.0.0.1:62801")
                    .await
                    .expect("connect to upstream");

                let header = format!(
                    "PROXY TCP4 {} {} {} {}\r\n",
                    peer_addr.ip(),
                    local_addr.ip(),
                    peer_addr.port(),
                    local_addr.port()
                );

                upstream
                    .write_all(header.as_bytes())
                    .await
                    .expect("write haproxy header");
                copy_bidirectional(&mut stream, &mut upstream)
                    .await
                    .expect("proxy traffic");

                Ok::<_, Infallible>(())
            }));

        TcpListener::bind("127.0.0.1:63801")
            .await
            .expect("bind TCP listener: tls")
            .serve_graceful(guard, tcp_service)
            .await;
    });

    shutdown.spawn_task_fn(|guard| async {
        let exec = Executor::graceful(guard.clone());
        let http_service = HttpServer::auto(exec).service(service_fn(http_service));
        let tcp_service =
            (ConsumeErrLayer::default(), HaProxyServerLayer::new()).layer(http_service);

        TcpListener::bind("127.0.0.1:62801")
            .await
            .expect("bind TCP Listener: http")
            .serve_graceful(guard, tcp_service)
            .await;
    });

    shutdown
        .shutdown_with_limit(Duration::from_secs(30))
        .await
        .expect("graceful shutdown");

    println!("Hello, world!");
}
