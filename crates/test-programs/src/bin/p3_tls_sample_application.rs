use anyhow::{Context as _, Result, anyhow};
use bindings::wasi::tls::client::Connector;
use core::future::Future;
use test_programs::p3::sockets::*;
use wasip3::sockets::ip_name_lookup::resolve_addresses;
use wasip3::sockets::types::{IpAddress, IpSocketAddress, TcpSocket};
use wasip3::wit_stream;

mod bindings {
    wit_bindgen::generate!({
        inline: "
            package wasmtime:test;

            world testp3 {
                include wasi:tls/imports@0.3.0-draft;
            }
        ",
        path: "../wasi-tls/src/p3/wit",
        world: "wasmtime:test/testp3",
        default_bindings_module: "test_programs::p3",
        generate_all,
    });

    impl std::fmt::Display for wasi::tls::types::Error {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str(&self.to_debug_string())
        }
    }

    impl std::error::Error for wasi::tls::types::Error {}
}

struct Component;

wasip3::cli::command::export!(Component);

const PORT: u16 = 443;

async fn test_tls_sample_application(domain: &str, ip: IpAddress) -> Result<()> {
    let request = format!(
        "GET / HTTP/1.1\r\nHost: {domain}\r\nUser-Agent: wasmtime-wasi-rust\r\nConnection: close\r\n\r\n"
    );

    let sock = TcpSocket::create(ip.family()).unwrap();
    sock.connect(IpSocketAddress::new(ip, PORT))
        .await
        .context("tcp connect failed")?;

    let conn = Connector::new();

    let (sock_rx, sock_rx_fut) = sock.receive();
    let (tls_rx, tls_rx_fut) = conn.receive(sock_rx);

    let (mut data_tx, data_rx) = wit_stream::new();
    let (tls_tx, tls_tx_err_fut) = conn.send(data_rx);
    let sock_tx_fut = sock.send(tls_tx);

    Connector::connect(conn, domain.into())
        .await
        .context("tls handshake failed")?;
    let buf = data_tx.write_all(request.into()).await;
    assert!(buf.is_empty());

    let response = tls_rx.collect().await;
    let response = String::from_utf8(response)?;
    if !response.contains("HTTP/1.1 200 OK") {
        return Err(anyhow!("server did not respond with 200 OK: {response}"));
    }
    drop(data_tx);
    sock_rx_fut.await.context("tcp recv")?;
    sock_tx_fut.await.context("tcp send")?;
    tls_rx_fut.await.context("tls recv")?;
    tls_tx_err_fut.await.context("tls send")?;

    Ok(())
}

/// This test sets up a TCP connection using one domain, and then attempts to
/// perform a TLS handshake using another unrelated domain. This should result
/// in a handshake error.
async fn test_tls_invalid_certificate(_domain: &str, ip: IpAddress) -> Result<()> {
    const BAD_DOMAIN: &str = "wrongdomain.localhost";

    let sock = TcpSocket::create(ip.family()).unwrap();
    sock.connect(IpSocketAddress::new(ip, PORT))
        .await
        .context("tcp connect failed")?;

    let (_, data_rx) = wit_stream::new();
    let conn = Connector::new();

    conn.receive(sock.receive().0);
    sock.send(conn.send(data_rx).0);

    match Connector::connect(conn, BAD_DOMAIN.into()).await {
        Err(e) => {
            let debug_string = e.to_debug_string();
            // We're expecting an error regarding certificates in some form or
            // another. When we add more TLS backends this naive check will
            // likely need to be revisited/expanded:
            if debug_string.contains("certificate") || debug_string.contains("HandshakeFailure") {
                return Ok(());
            }
            Err(anyhow!(debug_string))
        }
        Ok(_) => panic!("expecting server name mismatch"),
    }
}

async fn try_live_endpoints<'a, Fut>(test: impl Fn(&'a str, IpAddress) -> Fut)
where
    Fut: Future<Output = Result<()>> + 'a,
{
    // since this is testing remote endpoints to ensure system cert store works
    // the test uses a couple different endpoints to reduce the number of flakes
    const DOMAINS: &[&str] = &[
        "example.com",
        "api.github.com",
        "docs.wasmtime.dev",
        "bytecodealliance.org",
        "www.rust-lang.org",
    ];

    for &domain in DOMAINS {
        let result = (|| async {
            let ip = resolve_addresses(domain.into())
                .await?
                .first()
                .map(|a| a.to_owned())
                .ok_or_else(|| anyhow!("DNS lookup failed."))?;
            test(domain, ip).await
        })();

        match result.await {
            Ok(()) => return,
            Err(e) => {
                eprintln!("test for {domain} failed: {e:#}");
            }
        }
    }

    panic!("all tests failed");
}

impl wasip3::exports::cli::run::Guest for Component {
    async fn run() -> Result<(), ()> {
        println!("sample app");
        try_live_endpoints(test_tls_sample_application).await;
        println!("invalid cert");
        try_live_endpoints(test_tls_invalid_certificate).await;
        Ok(())
    }
}

fn main() {}
