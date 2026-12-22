//! "Play in browser": serves one web export from `127.0.0.1` on a random port, under a random
//! path that other programs cannot guess. It stops when it is dropped, or after 30 minutes with no
//! request.

use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use percent_encoding::percent_decode_str;
use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;

const IDLE: Duration = Duration::from_mins(30);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_REQUEST: u64 = 16 * 1024;

pub struct Preview {
    pub url: String,
    folder: PathBuf,
    /// The server stops when this is dropped.
    stop: oneshot::Sender<()>,
}

impl Preview {
    pub fn start(folder: &Path) -> io::Result<Self> {
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).map_err(|error| io::Error::other(error.to_string()))?;
        let token = format!("{:032x}", u128::from_le_bytes(bytes));
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0))?;
        listener.set_nonblocking(true)?;
        let url = format!("http://{}/{token}/", listener.local_addr()?);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let (stop, stopped) = oneshot::channel();
        let site = Arc::new(Site {
            folder: folder.to_path_buf(),
            token,
        });
        std::thread::Builder::new()
            .name("web-preview".into())
            .spawn(move || {
                runtime.block_on(async {
                    tokio::select! {
                        () = serve(listener, site) => {}
                        _ = stopped => {}
                    }
                });
            })?;
        Ok(Self {
            url,
            folder: folder.to_path_buf(),
            stop,
        })
    }

    /// True while the server runs and `folder` is what it serves.
    pub fn serves(&self, folder: &Path) -> bool {
        self.folder == folder && !self.stop.is_closed()
    }
}

struct Site {
    folder: PathBuf,
    token: String,
}

async fn serve(listener: std::net::TcpListener, site: Arc<Site>) {
    let Ok(listener) = TcpListener::from_std(listener) else {
        return;
    };
    while let Ok(accepted) = tokio::time::timeout(IDLE, listener.accept()).await {
        if let Ok((stream, _)) = accepted {
            let site = Arc::clone(&site);
            tokio::spawn(async move {
                let _ = answer(stream, &site).await;
            });
        }
    }
}

/// Answers one request, then closes the connection.
async fn answer(mut stream: TcpStream, site: &Site) -> io::Result<()> {
    let Ok(target) = tokio::time::timeout(REQUEST_TIMEOUT, read_target(&mut stream)).await else {
        return Ok(());
    };
    let file = target?.and_then(|target| site.file(&target));
    let (status, kind, body) = match file.map(|file| (content_type(&file), std::fs::read(&file))) {
        Some((kind, Ok(body))) => ("200 OK", kind, body),
        _ => ("404 Not Found", "text/plain", b"Not found".to_vec()),
    };
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\n\
         X-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(&body).await?;
    stream.shutdown().await
}

/// Reads the whole request. Returns its path when it is a GET.
async fn read_target(stream: &mut TcpStream) -> io::Result<Option<String>> {
    let mut lines = BufReader::new(stream.take(MAX_REQUEST)).lines();
    let first = lines.next_line().await?.unwrap_or_default();
    while lines
        .next_line()
        .await?
        .is_some_and(|line| !line.is_empty())
    {}
    Ok(first
        .strip_prefix("GET ")
        .and_then(|rest| rest.split([' ', '?']).next())
        .map(str::to_owned))
}

impl Site {
    /// The file for a URL path, or `None` when it is not inside the export.
    fn file(&self, target: &str) -> Option<PathBuf> {
        let path = target
            .strip_prefix('/')?
            .strip_prefix(&self.token)?
            .strip_prefix('/')?;
        let path = percent_decode_str(path).decode_utf8().ok()?;
        let path = Path::new(if path.is_empty() {
            "index.html"
        } else {
            path.as_ref()
        });
        let inside = path
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
        inside.then(|| self.folder.join(path))
    }
}

fn content_type(file: &Path) -> &'static str {
    match file.extension().and_then(|extension| extension.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript",
        Some("wasm") => "application/wasm",
        Some("json") => "application/json",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("ogg") => "audio/ogg",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read as _, Write as _};

    use super::*;

    fn get(address: &str, path: &str) -> io::Result<String> {
        let mut stream = std::net::TcpStream::connect(address)?;
        write!(stream, "GET {path} HTTP/1.1\r\nHost: {address}\r\n\r\n")?;
        let mut text = String::new();
        stream.read_to_string(&mut text)?;
        Ok(text)
    }

    #[test]
    fn serves_only_the_export_and_stops() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("export");
        std::fs::create_dir_all(folder.join("assets")).unwrap();
        std::fs::write(home.path().join("secret"), "secret").unwrap();
        std::fs::write(folder.join("index.html"), "<p>page</p>").unwrap();
        std::fs::write(folder.join("game_bg.wasm"), "module").unwrap();
        std::fs::write(folder.join("assets/a b.png"), "picture").unwrap();

        let preview = Preview::start(&folder).unwrap();
        assert!(preview.serves(&folder));
        assert!(!preview.serves(home.path()));
        let (address, token) = preview
            .url
            .trim_start_matches("http://")
            .trim_end_matches('/')
            .split_once('/')
            .unwrap();
        assert!(address.starts_with("127.0.0.1:"));

        let page = get(address, &format!("/{token}/")).unwrap();
        assert!(page.starts_with("HTTP/1.1 200 OK\r\n"), "{page}");
        assert!(page.contains("Content-Type: text/html"), "{page}");
        assert!(page.ends_with("\r\n\r\n<p>page</p>"), "{page}");
        let module = get(address, &format!("/{token}/game_bg.wasm?v=1")).unwrap();
        assert!(module.contains("Content-Type: application/wasm\r\n"));
        let picture = get(address, &format!("/{token}/assets/a%20b.png")).unwrap();
        assert!(picture.ends_with("picture"), "{picture}");

        for path in [
            "/".to_owned(),
            "/index.html".to_owned(),
            format!("/{token}"),
            format!("/{token}/none.png"),
            format!("/{token}/../secret"),
            format!("/{token}/%2e%2e/secret"),
            format!("/{token}/{}", home.path().join("secret").display()),
        ] {
            let text = get(address, &path).unwrap();
            assert!(text.starts_with("HTTP/1.1 404"), "{path}: {text}");
        }

        let address = address.to_owned();
        drop(preview);
        let stopped = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(20));
            std::net::TcpStream::connect(&address).is_err()
        });
        assert!(stopped);
    }
}
