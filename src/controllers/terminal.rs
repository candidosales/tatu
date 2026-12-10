//! A shell inside an app's running container, in the browser: a WebSocket
//! carries keystrokes in and the terminal's output back. `docker exec` runs on
//! a pty, so full-screen programs and colors work.
use axum::extract::{
    ws::{Message, WebSocket},
    Query, WebSocketUpgrade,
};
use loco_rs::prelude::*;
use serde::Deserialize;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::{
    data::server,
    dtos::apps::Service,
    models::{apps, users},
};

type Signed = CurrentUser<users::Model>;

/// `(service, container)` for each running container of the app.
async fn containers(slug: &str) -> Vec<(String, String)> {
    let filter = format!("label=com.docker.compose.project={slug}");
    let format = "{{.Label \"com.docker.compose.service\"}}\t{{.Names}}";
    let out = server::output("docker", &["ps", "--filter", &filter, "--format", format])
        .await
        .unwrap_or_default();
    let mut all: Vec<_> = out
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(s, c)| (s.to_string(), c.to_string()))
        .collect();
    all.sort();
    all
}

/// Every service of the app, stopped ones included, in name order.
#[debug_handler]
async fn services(
    _: Signed,
    State(ctx): State<AppContext>,
    Path(slug): Path<String>,
) -> Result<Response> {
    let app = apps::Model::find_by_slug(&ctx.db, &slug).await?;
    let filter = format!("label=com.docker.compose.project={}", app.slug);
    let format = "{{.Label \"com.docker.compose.service\"}}\t{{.State}}\t{{.Status}}\t{{.Ports}}";
    let out = server::output(
        "docker",
        &["ps", "-a", "--filter", &filter, "--format", format],
    )
    .await
    .unwrap_or_default();
    let mut all: Vec<Service> = out
        .lines()
        .filter_map(|l| {
            let mut f = l.splitn(4, '\t');
            let (name, state, status) = (f.next()?, f.next()?, f.next()?);
            // `Exited (1) 3 minutes ago`
            let exit_code = status
                .strip_prefix("Exited (")
                .and_then(|r| r.split_once(')'))
                .and_then(|(c, _)| c.parse().ok())
                .filter(|c| *c != 0);
            // `127.0.0.1:8080->8080/tcp, …`
            let port = f
                .next()
                .unwrap_or_default()
                .split(", ")
                .find_map(|p| p.split_once("->")?.0.rsplit(':').next()?.parse().ok());
            Some(Service {
                name: name.to_string(),
                state: state.to_string(),
                exit_code,
                port,
            })
        })
        .collect();
    all.sort_by(|a, b| a.name.cmp(&b.name));
    all.dedup_by(|a, b| a.name == b.name);
    format::json(all)
}

#[derive(Deserialize)]
struct Params {
    service: String,
}

#[debug_handler]
async fn open(
    _: Signed,
    State(ctx): State<AppContext>,
    Path(slug): Path<String>,
    Query(params): Query<Params>,
    ws: WebSocketUpgrade,
) -> Result<Response> {
    let app = apps::Model::find_by_slug(&ctx.db, &slug).await?;
    let container = containers(&app.slug)
        .await
        .into_iter()
        .find(|(s, _)| *s == params.service)
        .ok_or(Error::NotFound)?
        .1;
    Ok(ws.on_upgrade(move |socket| shell(socket, container)))
}

/// A text frame resizes the terminal; binary frames are keystrokes.
#[derive(Deserialize)]
struct Resize {
    rows: u16,
    cols: u16,
}

async fn shell(mut ws: WebSocket, container: String) {
    let Ok((pty, pts)) = pty_process::open() else {
        return;
    };
    let child = pty_process::Command::new("docker")
        .env("DOCKER_CLI_HINTS", "false")
        .args(["exec", "-it", "-e", "TERM=xterm-256color", &container])
        .args([
            "sh",
            "-c",
            "command -v bash >/dev/null && exec bash || exec sh",
        ])
        .kill_on_drop(true)
        .spawn(pts);
    let Ok(mut child) = child else {
        return;
    };
    let (mut out, mut input) = pty.into_split();
    let mut buf = vec![0; 8192];
    loop {
        tokio::select! {
            n = out.read(&mut buf) => match n {
                Ok(n) if n > 0 => {
                    if ws.send(Message::Binary(buf[..n].to_vec().into())).await.is_err() {
                        break;
                    }
                }
                _ => break,
            },
            msg = ws.recv() => match msg {
                Some(Ok(Message::Binary(b))) => {
                    if input.write_all(&b).await.is_err() {
                        break;
                    }
                }
                Some(Ok(Message::Text(t))) => {
                    if let Ok(r) = serde_json::from_str::<Resize>(&t) {
                        let _ = input.resize(pty_process::Size::new(r.rows, r.cols));
                    }
                }
                Some(Ok(_)) => {}
                _ => break,
            },
        }
    }
    let _ = child.kill().await;
    let _ = ws.send(Message::Close(None)).await;
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api/apps")
        .add("/{slug}/services", get(services))
        .add("/{slug}/terminal", get(open))
}
