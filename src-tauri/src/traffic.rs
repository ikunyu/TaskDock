//! Read only the local Verge controller. No URLs, hostnames, paths or node names in IPC.
mod meter;
use crate::error::AppError;
use meter::{Meter, View};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime},
};
use tauri::async_runtime::{spawn, JoinHandle};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::time::{sleep, timeout};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sample {
    upload_total: u64,
    download_total: u64,
    connections: Option<Vec<Connection>>,
}
#[derive(Deserialize)]
struct Connection {
    id: String,
    upload: u64,
    download: u64,
    metadata: Metadata,
    chains: Option<Vec<String>>,
}
#[derive(Deserialize)]
struct Metadata {
    process: Option<String>,
    #[serde(rename = "processPath")]
    process_path: Option<String>,
}

impl Metadata {
    fn app_name(&self) -> &str {
        [self.process.as_deref(), self.process_path.as_deref()]
            .into_iter()
            .flatten()
            .filter_map(|s| s.rsplit(['/', '\\']).next())
            .map(str::trim)
            .find(|s| !s.is_empty() && s.len() <= 1024 && !s.contains(char::is_control))
            .unwrap_or("未知软件")
    }
}

// Only inspect the actual outbound, never the group names further down the chain.
fn multiplier(name: &str) -> Option<f64> {
    name.split(|c: char| c.is_whitespace() || "[]【】()（）|·".contains(c))
        .find_map(|part| {
            let value = part
                .strip_suffix(['x', 'X', '×'])
                .or_else(|| part.strip_suffix('倍'))
                .or_else(|| part.strip_prefix(['x', 'X', '×']))?;
            let rate = value.parse::<f64>().ok()?;
            (rate.is_finite() && (0.0..=100.0).contains(&rate)).then_some(rate)
        })
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Quota {
    total: u64,
    used: u64,
    updated: u64,
    expire: Option<u64>,
}

#[derive(Clone)]
struct Profile {
    uid: String,
    quota: Option<Quota>,
}

// Match the local Verge Rev writer's block layout. Fail closed for other layouts.
fn profile(text: &str) -> Option<Profile> {
    let uid = text
        .lines()
        .find_map(|s| s.strip_prefix("current: "))?
        .trim();
    if uid.is_empty()
        || uid.len() > 128
        || uid == "null"
        || !uid
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return None;
    }
    let block = text
        .split("\n- uid: ")
        .skip(1)
        .find(|b| b.lines().next() == Some(uid))?;
    if !block.lines().any(|s| s == "  type: remote") {
        return None;
    }
    Some(Profile {
        uid: uid.to_owned(),
        quota: quota(block),
    })
}

fn quota(block: &str) -> Option<Quota> {
    let extra = block
        .lines()
        .skip_while(|s| *s != "  extra:")
        .skip(1)
        .take_while(|s| s.starts_with("    "));
    let number = |key: &str| {
        extra
            .clone()
            .find_map(|s| s.strip_prefix(key))?
            .trim()
            .parse::<u64>()
            .ok()
    };
    // A provider may publish counters without a finite plan size.
    let total = number("    total: ").unwrap_or(0);
    let used = number("    upload: ")?.checked_add(number("    download: ")?)?;
    let updated = block
        .lines()
        .find_map(|s| s.strip_prefix("  updated: "))?
        .trim()
        .parse()
        .ok()?;
    if updated == 0 || updated > 253_402_300_799 {
        return None;
    }
    Some(Quota {
        total,
        used,
        updated,
        expire: number("    expire: ").filter(|n| (1..=253_402_300_799).contains(n)),
    })
}

fn pipe_name(config: &str) -> Option<&str> {
    let name = config
        .lines()
        .find_map(|s| s.strip_prefix("external-controller-pipe:"))?
        .trim()
        .trim_matches(['\'', '"']);
    let suffix = name.strip_prefix(r"\\.\pipe\verge-mihomo-sidecar-")?;
    (!suffix.is_empty()
        && suffix.len() <= 128
        && suffix
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-'))
    .then_some(name)
}

async fn response<T: serde::de::DeserializeOwned>(input: impl AsyncRead + Unpin) -> io::Result<T> {
    const LIMIT: usize = 8 * 1024 * 1024;
    let bad = || io::Error::from(io::ErrorKind::InvalidData);
    let mut reader = BufReader::new(input.take((LIMIT + 65536) as u64));
    let mut line = String::new();
    reader.read_line(&mut line).await?;
    if line.split_whitespace().nth(1) != Some("200") {
        return Err(bad());
    }
    let mut length = None;
    let mut chunked = false;
    loop {
        line.clear();
        reader.read_line(&mut line).await?;
        if line == "\r\n" {
            break;
        }
        let (key, value) = line.split_once(':').ok_or_else(bad)?;
        if key.eq_ignore_ascii_case("content-length") {
            length = Some(value.trim().parse::<usize>().map_err(|_| bad())?);
        }
        if key.eq_ignore_ascii_case("transfer-encoding") {
            chunked = value.trim().eq_ignore_ascii_case("chunked");
        }
    }
    let mut bytes = Vec::new();
    loop {
        let n = if chunked {
            line.clear();
            reader.read_line(&mut line).await?;
            usize::from_str_radix(line.trim(), 16).map_err(|_| bad())?
        } else {
            length.ok_or_else(bad)?
        };
        if n == 0 {
            break;
        }
        let start = bytes.len();
        if n > LIMIT - start {
            return Err(bad());
        }
        bytes.resize(start + n, 0);
        reader.read_exact(&mut bytes[start..]).await?;
        if !chunked {
            break;
        }
        let mut crlf = [0; 2];
        reader.read_exact(&mut crlf).await?;
        if crlf != *b"\r\n" {
            return Err(bad());
        }
    }
    serde_json::from_slice(&bytes).map_err(|_| bad())
}

#[cfg(windows)]
async fn fetch<T: serde::de::DeserializeOwned>(name: &str, request: &[u8]) -> Option<T> {
    use tokio::net::windows::named_pipe::ClientOptions;
    timeout(Duration::from_secs(2), async {
        let mut pipe = ClientOptions::new().security_qos_flags(0).open(name).ok()?;
        pipe.write_all(request).await.ok()?;
        response(pipe).await.ok()
    })
    .await
    .ok()
    .flatten()
}

#[cfg(not(windows))]
async fn fetch<T>(_: &str, _: &[u8]) -> Option<T> {
    None
}

// Only reparse the two local YAML files after a change. Never cache their contents.
struct Cached<T> {
    stamp: Option<(SystemTime, u64)>,
    value: Option<T>,
}

impl<T> Default for Cached<T> {
    fn default() -> Self {
        Self {
            stamp: None,
            value: None,
        }
    }
}
impl<T> Cached<T> {
    fn refresh(&mut self, path: &Path, limit: u64, parse: impl FnOnce(&str) -> Option<T>) -> bool {
        let stamp = fs::metadata(path).ok().and_then(|m| {
            (m.is_file() && m.len() <= limit).then_some((m.modified().ok()?, m.len()))
        });
        if stamp == self.stamp {
            return false;
        }
        self.stamp = None;
        self.value = stamp.and_then(|_| {
            let mut text = String::new();
            let file = fs::File::open(path).ok()?;
            std::io::Read::read_to_string(&mut std::io::Read::take(file, limit + 1), &mut text)
                .ok()?;
            if text.len() as u64 > limit {
                return None;
            }
            // Local or unsupported profiles are a valid cache miss. Retry I/O
            // failures, but don't read an unchanged unrecognized file every second.
            self.stamp = stamp;
            parse(&text)
        });
        true
    }
}

#[derive(Deserialize)]
struct ProxyKind {
    #[serde(rename = "type")]
    kind: String,
}
#[derive(Deserialize)]
struct Proxies {
    proxies: HashMap<String, ProxyKind>,
}

#[derive(Default)]
struct Source {
    pipe: Cached<String>,
    profile: Cached<Profile>,
    // Custom Direct adapters can be named anything. Keep only exclusions in memory.
    bypass: HashSet<String>,
    checked: bool,
}

impl Source {
    async fn read(&mut self, root: &Path) -> Option<Sample> {
        let changed = self
            .pipe
            .refresh(&root.join("clash-verge.yaml"), 256 * 1024, |s| {
                pipe_name(s).map(str::to_owned)
            });
        let profile_changed =
            self.profile
                .refresh(&root.join("profiles.yaml"), 1024 * 1024, profile);
        if changed || profile_changed {
            self.checked = false;
        }
        if changed {
            self.bypass.clear();
        }
        let pipe = self.pipe.value.as_ref()?;
        let sample = fetch::<Sample>(
            pipe,
            b"GET /connections HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        )
        .await;
        if sample.is_none() {
            self.checked = false;
            return None;
        }
        if !self.checked {
            if let Some(kinds) = fetch::<Proxies>(
                pipe,
                b"GET /proxies HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
            )
            .await
            {
                self.bypass = kinds
                    .proxies
                    .into_iter()
                    .filter_map(|(name, p)| {
                        matches!(
                            p.kind.as_str(),
                            "Direct" | "Compatible" | "Reject" | "RejectDrop" | "Pass" | "PassRule"
                        )
                        .then_some(name)
                    })
                    .collect();
            }
            self.checked = true;
        }
        sample
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Start,
    Stop,
    Summary,
    Proxy,
    All,
}

struct Session {
    worker: JoinHandle<()>,
    meter: Arc<Mutex<Meter>>,
}

pub struct Monitor {
    path: PathBuf,
    session: Mutex<Option<Session>>,
}

impl Monitor {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            session: Mutex::new(None),
        }
    }

    fn start(&self, root: PathBuf) -> Result<(), AppError> {
        let mut session = self.session.lock().map_err(AppError::internal)?;
        if session.is_some() {
            return Ok(());
        }
        let meter = Arc::new(Mutex::new(Meter::open(self.path.clone())));
        let current = Arc::clone(&meter);
        // No WebView timer, per-request thread, or stream of connection details to JS.
        let worker = spawn(async move {
            let mut source = Source::default();
            loop {
                let started = Instant::now();
                let sample = source.read(&root).await;
                let period = Duration::from_secs(if sample.is_some() { 1 } else { 3 });
                {
                    let Ok(mut m) = current.lock() else {
                        return;
                    };
                    if m.stopped {
                        return;
                    }
                    m.record(
                        source.profile.value.as_ref(),
                        sample,
                        &source.bypass,
                        Instant::now(),
                        chrono::Utc::now().timestamp().max(0) as u64,
                    );
                }
                sleep(period.saturating_sub(started.elapsed())).await;
            }
        });
        *session = Some(Session { worker, meter });
        Ok(())
    }

    fn view(&self, action: Action, page: usize) -> Result<Option<View>, AppError> {
        let session = self.session.lock().map_err(AppError::internal)?;
        let Some(current) = session.as_ref() else {
            return Ok(None);
        };
        let meter = current.meter.lock().map_err(AppError::internal)?;
        Ok(Some(meter.view(action, page)))
    }

    pub fn flush(&self) {
        if let Ok(session) = self.session.lock() {
            if let Some(s) = session.as_ref() {
                if let Ok(mut meter) = s.meter.lock() {
                    meter.flush();
                }
            }
        }
    }

    pub fn stop(&self) {
        if let Ok(mut session) = self.session.lock() {
            if let Some(s) = session.take() {
                s.worker.abort();
                if let Ok(mut meter) = s.meter.lock() {
                    meter.stopped = true;
                    meter.flush();
                }
            }
        }
    }
}

#[tauri::command]
pub async fn clash_traffic(
    window: tauri::WebviewWindow,
    monitor: tauri::State<'_, Monitor>,
    action: Action,
    page: Option<usize>,
) -> Result<Option<View>, AppError> {
    if window.label() != "widget" {
        return Err(AppError::forbidden());
    }
    match action {
        Action::Start => {
            let data =
                std::env::var_os("APPDATA").ok_or_else(|| AppError::internal("missing APPDATA"))?;
            monitor.start(PathBuf::from(data).join("io.github.clash-verge-rev.clash-verge-rev"))?;
        }
        Action::Stop => monitor.stop(),
        _ => return monitor.view(action, page.unwrap_or_default()),
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rates() {
        assert_eq!(multiplier("A1 [hy2 0.1x]"), Some(0.1));
        assert_eq!(multiplier("B1S [三网优化 3x]"), Some(3.0));
        assert_eq!(multiplier("B1 [2倍]"), Some(2.0));
        assert_eq!(multiplier("A3 [IPv4]"), None);
    }
    #[test]
    fn current_only() {
        let text="current: abc\nitems:\n- uid: other\n  type: remote\n  extra:\n    upload: 1\n    download: 99\n    total: 100\n  updated: 10\n- uid: abc\n  type: remote\n  extra:\n    upload: 2\n    download: 3\n    total: 100\n  updated: 11\n";
        assert_eq!(profile(text).unwrap().quota.unwrap().used, 5);
        let no_limit = text.replace("    total: 100\n", "");
        let counters = profile(&no_limit).unwrap().quota.unwrap();
        assert_eq!((counters.used, counters.total), (5, 0));
        assert!(profile(&text.replace("    upload: 2\n", ""))
            .unwrap()
            .quota
            .is_none());
        assert!(profile(&text.replace("current: abc", "current: missing")).is_none());
        assert_eq!(
            profile(&text.replace("total: 100", "total: 0"))
                .unwrap()
                .quota
                .unwrap()
                .total,
            0
        );
    }
    #[test]
    fn restrict_pipe() {
        assert!(
            pipe_name(r"external-controller-pipe: \\.\pipe\verge-mihomo-sidecar-release-123")
                .is_some()
        );
        for p in [
            r"\\server\pipe\foreign",
            r"\\.\pipe\other",
            r"\\.\pipe\verge-mihomo-sidecar-..\file",
        ] {
            assert!(pipe_name(&format!("external-controller-pipe: {p}")).is_none())
        }
    }
    #[test]
    fn framing_and_redaction() {
        let data = r#"{"uploadTotal":1,"downloadTotal":2,"connections":[{"id":"1","upload":1,"download":2,"metadata":{"host":"private","process":"demo.exe"},"chains":["DIRECT","private"]}]}"#;
        for body in [
            format!("Content-Length: {}\r\n\r\n{data}", data.len()),
            format!(
                "Transfer-Encoding: chunked\r\n\r\n{:x}\r\n{data}\r\n0\r\n\r\n",
                data.len()
            ),
        ] {
            let sample: Sample = tauri::async_runtime::block_on(response(
                format!("HTTP/1.1 200 OK\r\n{body}").as_bytes(),
            ))
            .unwrap();
            let mut m = Meter::default();
            m.record(None, Some(sample), &HashSet::new(), Instant::now(), 0);
            let text = serde_json::to_string(&m.view(Action::All, 0)).unwrap();
            assert!(!text.contains("private"));
        }
        assert!(tauri::async_runtime::block_on(response::<Sample>(
            &b"HTTP/1.1 200 OK\r\nContent-Length: 99999999\r\n\r\n"[..]
        ))
        .is_err());
    }
    #[cfg(windows)]
    #[test]
    fn hidden_capture_uses_one_native_worker_and_flushes_on_stop() {
        use tokio::net::windows::named_pipe::ServerOptions;

        // A synthetic controller, never the user's controller or APPDATA.
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("taskdock.sqlite3"), b"fixture").unwrap();
        let name = format!(
            r"\\.\pipe\verge-mihomo-sidecar-fixture-{}",
            uuid::Uuid::new_v4()
        );
        fs::write(
            root.join("clash-verge.yaml"),
            format!("external-controller-pipe: {name}\n"),
        )
        .unwrap();
        fs::write(root.join("profiles.yaml"),"current: abc\nitems:\n- uid: abc\n  type: remote\n  extra:\n    upload: 10\n    download: 90\n    total: 1000\n    expire: 4102444800\n  updated: 10\n").unwrap();
        let path = root.join("clash-traffic.json");
        let monitor = Monitor::new(path.clone());
        tauri::async_runtime::block_on(async {
            let mut pipe = ServerOptions::new()
                .first_pipe_instance(true)
                .create(&name)
                .unwrap();
            monitor.start(root.to_owned()).unwrap();
            monitor.start(root.to_owned()).unwrap();
            let task = async {
                for step in [0, 1, 2, 3] {
                    pipe.connect().await.unwrap();
                    let next = ServerOptions::new().create(&name).unwrap();
                    let mut request = vec![0; 256];
                    let n = pipe.read(&mut request).await.unwrap();
                    let header = std::str::from_utf8(&request[..n]).unwrap();
                    let body=if step==1 {
                        assert!(header.starts_with("GET /proxies "));
                        serde_json::json!({"proxies":{"wifi":{"type":"Direct"}}})
                    } else {
                        assert!(header.starts_with("GET /connections "));
                        serde_json::json!({
                            "uploadTotal":step*30,"downloadTotal":step*10,
                            "connections":[
                               {"id":"d","metadata":{"process":"local.exe"},"chains":["wifi"],"upload":step*30,"download":0},
                               {"id":"a","metadata":{"process":"proxy.exe"},"chains":["exit [2x]"],"upload":0,"download":step*10}
                            ]
                        })
                    }.to_string();
                    let data = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                        body.len()
                    );
                    pipe.write_all(data.as_bytes()).await.unwrap();
                    pipe.flush().await.unwrap();
                    // Keep this instance alive until the client has read its answer.
                    let _ = pipe.read(&mut request).await;
                    pipe = next;
                }
            };
            timeout(Duration::from_secs(8), task).await.unwrap();
            // There were no UI calls at all during the three samples.
            timeout(Duration::from_secs(2), async {
                loop {
                    let view = monitor.view(Action::Summary, 0).unwrap().unwrap();
                    if serde_json::to_value(view).unwrap()["received"] == 30 {
                        break;
                    }
                    sleep(Duration::from_millis(10)).await;
                }
            })
            .await
            .unwrap();
            monitor.stop();
            assert!(monitor.view(Action::Summary, 0).unwrap().is_none());
            let mut restored = Meter::open(path);
            restored.record(
                Some(&Profile {
                    uid: "abc".into(),
                    quota: None,
                }),
                None,
                &HashSet::new(),
                Instant::now(),
                3,
            );
            let v = serde_json::to_value(restored.view(Action::Summary, 0)).unwrap();
            assert_eq!(v["received"], 30);
            assert_eq!(v["sent"], 0);
            assert_eq!(v["billed"], 60.0);
            assert_eq!(v["estimated"], 160.0);
            let details = serde_json::to_value(restored.view(Action::Proxy, 0)).unwrap();
            assert!(details["appsSince"].as_u64().unwrap() > 0);
            assert_eq!(details["rows"].as_array().unwrap().len(), 1);
            assert_eq!(details["rows"][0]["name"], "proxy.exe");
            assert_eq!(details["rows"][0]["proxy"], 30);
        });
    }
    #[test]
    #[ignore = "requires running Clash Verge Rev"]
    fn local_verge() {
        let root = PathBuf::from(std::env::var_os("APPDATA").unwrap())
            .join("io.github.clash-verge-rev.clash-verge-rev");
        let mut source = Source::default();
        assert!(tauri::async_runtime::block_on(source.read(&root)).is_some());
    }
}
