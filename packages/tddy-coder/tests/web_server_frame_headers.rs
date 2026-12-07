//! Acceptance test: the dashboard the daemon serves can never be framed by another page, so an app
//! debug eval prompt cannot be clickjacked (`#app-debug` n3, threat T8).

use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// A free loopback port: bound, read, released.
fn a_free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .expect("a loopback port")
        .local_addr()
        .expect("its address")
        .port()
}

/// The response head (status line and headers) of `GET path`, lower-cased.
async fn the_response_head_of(port: u16, path: &str) -> String {
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("the server answers");
    stream
        .write_all(
            format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                .as_bytes(),
        )
        .await
        .expect("the request is sent");
    let mut response = Vec::new();
    stream
        .read_to_end(&mut response)
        .await
        .expect("the response is read");
    let text = String::from_utf8_lossy(&response).to_lowercase();
    text.split("\r\n\r\n")
        .next()
        .unwrap_or_default()
        .to_string()
}

#[tokio::test]
async fn the_served_dashboard_forbids_framing() {
    // Given the daemon serving a dashboard bundle
    let bundle = tempfile::tempdir().expect("a bundle dir");
    std::fs::write(
        bundle.path().join("index.html"),
        "<!doctype html><title>tddy</title>",
    )
    .expect("index.html");
    let port = a_free_port();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(tddy_coder::web_server::serve_web_bundle_with_shutdown(
        "127.0.0.1",
        port,
        bundle.path().to_path_buf(),
        None,
        None,
        async move {
            let _ = stopped.await;
        },
    ));
    tokio::time::sleep(Duration::from_millis(200)).await;

    // When the page and a client-side route are fetched
    let page = the_response_head_of(port, "/").await;
    let route = the_response_head_of(port, "/sessions/some-session").await;

    // Then both forbid every framing ancestor, in both the CSP and the legacy header
    for head in [&page, &route] {
        assert!(head.starts_with("http/1.1 200"), "{head}");
        assert!(
            head.contains("content-security-policy: frame-ancestors 'none'"),
            "{head}"
        );
        assert!(head.contains("x-frame-options: deny"), "{head}");
    }
    let _ = stop.send(());
    let _ = server.await;
}
