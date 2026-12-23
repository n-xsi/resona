//! Sign-in: the browser OAuth flow and the stored Web API login.

use super::*;

pub(crate) const WEB_SCOPES: &[&str] = &[
    "user-read-private",
    "user-read-email",
    "playlist-read-private",
    "playlist-read-collaborative",
    "playlist-modify-private",
    "playlist-modify-public",
    "user-library-read",
    "user-library-modify",
    "user-follow-read",
    "user-top-read",
    "user-read-recently-played",
    "user-read-playback-state",
    "user-modify-playback-state",
    "user-read-currently-playing",
];

pub(crate) const LOGIN_PAGE: &str = r#"<!doctype html><html><head><meta charset="utf-8"><title>Resona</title></head>
<body style="margin:0;height:100vh;display:grid;place-items:center;background:#121015;color:#EEEAF2;font-family:'Segoe UI Variable Display','Segoe UI',sans-serif">
<div style="text-align:center"><div style="font-size:28px;font-weight:600;color:#B69CF5">Done</div>
<div style="margin-top:8px;color:#A39BAD">You can close this tab and go back to Resona.</div></div></body></html>"#;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct WebLogin {
    pub(crate) client_id: String,
    pub(crate) refresh_token: String,
}

pub(crate) fn web_login_path() -> std::path::PathBuf {
    config::data_dir().join("webapi.json")
}

pub(crate) fn load_web_login() -> WebLogin {
    std::fs::read_to_string(web_login_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub(crate) fn save_web_login(w: &WebLogin) {
    let _ = std::fs::create_dir_all(config::data_dir());
    if let Ok(s) = serde_json::to_string(w) {
        let _ = config::write_private(&web_login_path(), &s);
    }
}

pub(crate) fn oauth_client(client_id: &str, scopes: &[&str], open: bool) -> Result<librespot_oauth::OAuthClient> {
    let mut b = OAuthClientBuilder::new(client_id, REDIRECT_URI, scopes.to_vec()).with_custom_message(LOGIN_PAGE);
    if open {
        b = b.open_in_browser();
    }
    b.build().map_err(|e| anyhow!("{e}"))
}

pub(crate) async fn browser_login(
    client_id: String,
    scopes: &'static [&'static str],
) -> Result<librespot_oauth::OAuthToken> {
    let got = tokio::time::timeout(
        Duration::from_secs(300),
        tokio::task::spawn_blocking(move || {
            oauth_client(&client_id, scopes, true)?.get_access_token().map_err(|e| anyhow!("{e}"))
        }),
    )
    .await;
    match got {
        Ok(Ok(r)) => r,
        Ok(Err(e)) => Err(anyhow!("{e}")),
        Err(_) => {
            stop_waiting().await;
            Err(anyhow!("Timed out waiting for the browser."))
        }
    }
}

/// End a `browser_login` that's waiting for the browser, by answering it without a login. Left
/// alone it would keep the port, and the next login couldn't start.
pub(crate) async fn stop_waiting() {
    use tokio::io::AsyncWriteExt as _;
    if let Ok(mut s) = tokio::net::TcpStream::connect(("127.0.0.1", 8898)).await {
        let _ = s.write_all(b"GET /login HTTP/1.1\r\n\r\n").await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Waits for a login (without opening the browser) and cancels it, twice: the second can only
    /// listen if the first has let go of the port.
    #[tokio::test]
    #[ignore = "listens on the login port"]
    async fn a_cancelled_login_frees_the_port() {
        for _ in 0..2 {
            let wait = tokio::task::spawn_blocking(|| {
                oauth_client("test", &["streaming"], false)
                    .unwrap()
                    .get_access_token()
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            });
            tokio::time::sleep(Duration::from_millis(300)).await;
            assert!(!wait.is_finished(), "it isn't listening: {:?}", wait.await);
            stop_waiting().await;
            let ended = tokio::time::timeout(Duration::from_secs(3), wait).await.expect("still waiting").unwrap();
            assert!(ended.is_err());
        }
    }
}
