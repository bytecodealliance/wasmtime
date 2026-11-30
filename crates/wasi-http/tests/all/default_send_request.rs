use crate::http_server::Server;
use bytes::Bytes;
use http_body_util::{BodyExt as _, Empty};
use rustls::pki_types::CertificateDer;
use rustls::pki_types::pem::PemObject as _;
use std::sync::Arc;
use wasmtime_wasi_http::{Error, default_send_request, default_send_request_with_tls_config};

fn get(addr: String) -> http::Request<impl http_body::Body<Data = Bytes, Error = Error>> {
    http::Request::get(format!("https://{addr}/"))
        .body(Empty::new().map_err(|e| match e {}))
        .unwrap()
}

fn tls_config_trusting_test_ca() -> Arc<rustls::ClientConfig> {
    let ca = CertificateDer::from_pem_slice(include_bytes!("tls/ca.pem")).unwrap();
    let mut roots = rustls::RootCertStore::empty();
    roots.add(ca).unwrap();
    let config = rustls::ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    Arc::new(config)
}

#[test_log::test(tokio::test)]
async fn default_tls_config_rejects_private_ca() {
    let server = Server::https1(1).unwrap();
    let Err(Error::Tls(err)) = default_send_request(get(server.addr()), None).await else {
        panic!("expected a TLS error");
    };
    let err = err
        .get_ref()
        .and_then(|e| e.downcast_ref::<rustls::Error>());
    assert_eq!(
        err,
        Some(&rustls::Error::InvalidCertificate(
            rustls::CertificateError::UnknownIssuer
        ))
    );
}

#[test_log::test(tokio::test)]
async fn custom_tls_config_trusts_private_ca() {
    let server = Server::https1(1).unwrap();
    let (res, io) = default_send_request_with_tls_config(
        get(server.addr()),
        None,
        tls_config_trusting_test_ca(),
    )
    .await
    .unwrap();
    assert_eq!(res.status(), http::StatusCode::OK);
    assert_eq!(res.headers()["x-wasmtime-test-method"], "GET");
    res.into_body().collect().await.unwrap();
    io.await.unwrap();
}
