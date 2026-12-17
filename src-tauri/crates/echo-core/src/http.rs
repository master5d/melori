//! Shared HTTP-client timeout policy (lab rule: no network call without a
//! timeout). Two shapes, because one number cannot fit both:
//!
//! - **one-shot** requests (an LLM completion, a model list) get a *total*
//!   deadline — a hung provider must not hold a dictation forever;
//! - **streams and large downloads** must NOT get a total deadline (it would
//!   kill a multi-gigabyte model download on a slow link). They get an *idle*
//!   timeout instead: reqwest's `read_timeout` applies to each read and resets
//!   after every successful one, so it fires only when the peer goes silent
//!   (e.g. a connection dropped without RST — before this, progress froze
//!   and the download hung forever).
//!
//! Every shape also gets a `connect_timeout`.

use std::time::Duration;

/// TCP+TLS connect. A healthy host (LAN, localhost sidecar, CDN) connects in
/// well under a second; 10 s tolerates a slow mobile/VPN handshake while still
/// failing fast on a black-holed address instead of waiting the OS default
/// (~2 min on Linux).
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Total deadline for a one-shot LLM request (post-processing, model list).
/// Post-processing is a short prompt; a cloud provider answers in seconds, but
/// a local model on CPU or a reasoning model can legitimately think for a
/// minute or more. 120 s covers that and still bounds the worst case.
pub const LLM_REQUEST_TIMEOUT: Duration = Duration::from_secs(120);

/// Idle timeout for model downloads: no byte for this long ⇒ the connection
/// is dead. CDNs (HuggingFace, GitHub releases) never pause a healthy transfer
/// for anywhere near this long; 60 s rides out a brief Wi-Fi/VPN hiccup
/// without leaving the progress bar frozen for minutes.
pub const DOWNLOAD_IDLE_TIMEOUT: Duration = Duration::from_secs(60);

/// Idle timeout for the psych-council SSE stream. Each specialist is an LLM
/// call on the wellbeing sidecar, and the gap between frames is a whole
/// generation (the sidecar may not send keep-alives), so this is wider than
/// the download idle; still bounded so a stalled sidecar ends the stream with
/// an error instead of an eternal spinner.
pub const COUNCIL_STREAM_IDLE_TIMEOUT: Duration = Duration::from_secs(180);

/// Builder for one-shot requests: connect timeout + total `deadline`.
pub fn oneshot_builder(deadline: Duration) -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(deadline)
}

/// Builder for streams/large downloads: connect timeout + per-read `idle`
/// timeout, and deliberately no total deadline.
pub fn streaming_builder(idle: Duration) -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(idle)
}

/// Client for model downloads ([`streaming_builder`] with
/// [`DOWNLOAD_IDLE_TIMEOUT`]).
pub fn download_client() -> reqwest::Result<reqwest::Client> {
    streaming_builder(DOWNLOAD_IDLE_TIMEOUT).build()
}

/// Human-readable description of a reqwest error. reqwest's own `Display`
/// hides the cause (a read timeout mid-body prints only "error decoding
/// response body"), so name timeouts explicitly — the user/log must see
/// *why* it stopped, not silence or a misleading decode error.
pub fn describe_error(e: &reqwest::Error) -> String {
    if e.is_timeout() {
        if e.is_connect() {
            format!(
                "connection timed out (no connect within {} s): {e}",
                CONNECT_TIMEOUT.as_secs()
            )
        } else {
            format!("request timed out (server stopped responding): {e}")
        }
    } else if e.is_connect() {
        format!("connection failed: {e}")
    } else {
        e.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[test]
    fn timeouts_are_ordered_sensibly() {
        // Connect must fail before any idle/total budget would.
        assert!(CONNECT_TIMEOUT < DOWNLOAD_IDLE_TIMEOUT);
        assert!(CONNECT_TIMEOUT < LLM_REQUEST_TIMEOUT);
        assert!(DOWNLOAD_IDLE_TIMEOUT <= COUNCIL_STREAM_IDLE_TIMEOUT);
        assert!(!CONNECT_TIMEOUT.is_zero());
    }

    /// Accepts the connection and then stays silent. Returns the bound URL
    /// and the task (keeps the accepted socket open, no RST).
    async fn silent_server() -> (String, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            let (_sock, _) = listener.accept().await.unwrap();
            tokio::time::sleep(Duration::from_secs(3600)).await;
        });
        (format!("http://{addr}/model.bin"), task)
    }

    /// Server sends headers and part of the body, then goes silent — the
    /// "dropped without RST mid-download" case.
    async fn stalling_body_server() -> (String, tokio::task::JoinHandle<()>) {
        use tokio::io::AsyncWriteExt;
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            // Read the request head so the client sees a normal exchange.
            let mut buf = [0u8; 1024];
            let _ = tokio::io::AsyncReadExt::read(&mut sock, &mut buf).await;
            sock.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000000\r\n\r\nabc")
                .await
                .unwrap();
            sock.flush().await.unwrap();
            tokio::time::sleep(Duration::from_secs(3600)).await;
        });
        (format!("http://{addr}/model.bin"), task)
    }

    // Before the fix (`Client::new()`, no read timeout) both tests hung
    // forever; the outer `tokio::time::timeout` turns that into a failure.
    const IDLE: Duration = Duration::from_millis(300);
    const OUTER: Duration = Duration::from_secs(10);

    #[tokio::test]
    async fn idle_timeout_fires_when_server_never_answers() {
        let (url, task) = silent_server().await;
        let client = streaming_builder(IDLE).build().unwrap();
        let res = tokio::time::timeout(OUTER, client.get(&url).send())
            .await
            .expect("request hung: idle timeout did not fire");
        let err = res.expect_err("silent server must yield an error");
        assert!(err.is_timeout(), "expected timeout, got {err:?}");
        assert!(describe_error(&err).contains("timed out"));
        task.abort();
    }

    #[tokio::test]
    async fn idle_timeout_fires_mid_body() {
        use futures_util::StreamExt;
        let (url, task) = stalling_body_server().await;
        let client = streaming_builder(IDLE).build().unwrap();
        let outcome = tokio::time::timeout(OUTER, async {
            let resp = client.get(&url).send().await.expect("headers arrive");
            let mut stream = resp.bytes_stream();
            let mut got = 0usize;
            while let Some(chunk) = stream.next().await {
                match chunk {
                    Ok(b) => got += b.len(),
                    Err(e) => return (got, Some(e)),
                }
            }
            (got, None)
        })
        .await
        .expect("download hung: idle timeout did not fire mid-body");
        let (got, err) = outcome;
        assert_eq!(got, 3, "the bytes sent before the stall are delivered");
        let err = err.expect("stalled body must end with an error, not EOF");
        assert!(err.is_timeout(), "expected timeout, got {err:?}");
        assert!(describe_error(&err).contains("timed out"));
        task.abort();
    }

    #[tokio::test]
    async fn oneshot_deadline_fires() {
        let (url, task) = silent_server().await;
        let client = oneshot_builder(IDLE).build().unwrap();
        let res = tokio::time::timeout(OUTER, client.get(&url).send())
            .await
            .expect("request hung: total deadline did not fire");
        assert!(res.expect_err("must time out").is_timeout());
        task.abort();
    }
}
