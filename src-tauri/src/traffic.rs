//! Read only Verge's local controller. Never return URLs, hosts, paths or node names.
use serde::{Deserialize, Serialize};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    upload_total: u64,
    download_total: u64,
    connections: Option<Vec<Connection>>,
    #[serde(skip_deserializing)]
    quota: Option<Quota>,
}
#[derive(Deserialize, Serialize)]
struct Connection {
    id: String,
    upload: u64,
    download: u64,
    metadata: Metadata,
    #[serde(skip_serializing, default)]
    chains: Option<Vec<String>>,
    #[serde(skip_deserializing)]
    multiplier: Option<f64>,
    #[serde(skip_deserializing)]
    route: Route,
}
#[derive(Default, Serialize)]
#[serde(rename_all = "lowercase")]
enum Route {
    Direct,
    Proxy,
    #[default]
    Unknown,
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

#[derive(Serialize)]
struct Quota {
    uid: String,
    total: u64,
    used: u64,
    updated: u64,
    expire: Option<u64>,
}

// Match the local Verge Rev writer's block layout. Fail closed for other layouts.
fn quota(text: &str) -> Option<Quota> {
    let uid = text
        .lines()
        .find_map(|s| s.strip_prefix("current: "))?
        .trim();
    if uid.is_empty()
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
    let total = number("    total: ")?;
    let used = number("    upload: ")?.checked_add(number("    download: ")?)?;
    let updated = block
        .lines()
        .find_map(|s| s.strip_prefix("  updated: "))?
        .trim()
        .parse()
        .ok()?;
    if total == 0 || updated == 0 {
        return None;
    }
    Some(Quota {
        uid: uid.into(),
        total,
        used,
        updated,
        expire: number("    expire: ").filter(|n| *n > 0),
    })
}

fn local_quota(path: &std::path::Path) -> Option<Quota> {
    let mut text = String::new();
    std::fs::File::open(path)
        .ok()?
        .take(1024 * 1024)
        .read_to_string(&mut text)
        .ok()?;
    quota(&text)
}
#[derive(Deserialize, Serialize)]
struct Metadata {
    #[serde(default)]
    process: Option<String>,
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

fn response(input: impl Read) -> io::Result<Sample> {
    const LIMIT: usize = 8 * 1024 * 1024;
    let bad = || io::Error::from(io::ErrorKind::InvalidData);
    let mut reader = BufReader::new(input.take((LIMIT + 65536) as u64));
    let mut line = String::new();
    reader.read_line(&mut line)?;
    if line.split_whitespace().nth(1) != Some("200") {
        return Err(bad());
    }
    let mut length = None;
    let mut chunked = false;
    loop {
        line.clear();
        reader.read_line(&mut line)?;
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
            reader.read_line(&mut line)?;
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
        reader.read_exact(&mut bytes[start..])?;
        if !chunked {
            break;
        }
        let mut crlf = [0; 2];
        reader.read_exact(&mut crlf)?;
        if crlf != *b"\r\n" {
            return Err(bad());
        }
    }
    let mut sample: Sample = serde_json::from_slice(&bytes).map_err(|_| bad())?;
    for c in sample.connections.iter_mut().flatten() {
        c.route = match c
            .chains
            .take()
            .as_deref()
            .and_then(|chain| chain.first())
            .map(String::as_str)
        {
            Some("DIRECT") => Route::Direct,
            Some("REJECT" | "REJECT-DROP" | "") | None => Route::Unknown,
            Some(name) => {
                c.multiplier = multiplier(name);
                Route::Proxy
            }
        }
    }
    Ok(sample)
}

#[cfg(windows)]
fn read_sample() -> Option<Sample> {
    use std::os::windows::fs::OpenOptionsExt;
    let path = std::path::PathBuf::from(std::env::var_os("APPDATA")?)
        .join("io.github.clash-verge-rev.clash-verge-rev")
        .join("clash-verge.yaml");
    let mut config = String::new();
    std::fs::File::open(&path)
        .ok()?
        .take(256 * 1024)
        .read_to_string(&mut config)
        .ok()?;
    let mut pipe = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .security_qos_flags(0) // SECURITY_ANONYMOUS
        .open(pipe_name(&config)?)
        .ok()?;
    pipe.write_all(b"GET /connections HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .ok()?;
    let mut sample = response(pipe).ok()?;
    sample.quota = local_quota(&path.with_file_name("profiles.yaml"));
    Some(sample)
}
#[cfg(not(windows))]
fn read_sample() -> Option<Sample> {
    None
}

// Bound outstanding reads even if a controller stops responding.
static BUSY: AtomicBool = AtomicBool::new(false);
#[tauri::command]
pub async fn clash_traffic(window: tauri::WebviewWindow) -> Option<Sample> {
    if window.label() != "widget" || BUSY.swap(true, Ordering::AcqRel) {
        return None;
    }
    let (send, recv) = std::sync::mpsc::channel();
    if std::thread::Builder::new()
        .name("clash-sample".into())
        .spawn(move || {
            let sample = read_sample();
            BUSY.store(false, Ordering::Release);
            let _ = send.send(sample);
        })
        .is_err()
    {
        BUSY.store(false, Ordering::Release);
        return None;
    }
    tauri::async_runtime::spawn_blocking(move || {
        recv.recv_timeout(std::time::Duration::from_secs(2))
            .ok()
            .flatten()
    })
    .await
    .ok()
    .flatten()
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
        assert_eq!(quota(text).unwrap().used, 5);
        assert!(quota(&text.replace("current: abc", "current: missing")).is_none());
        assert!(quota(&text.replace("total: 100", "total: 0")).is_none());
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
            let sample = response(format!("HTTP/1.1 200 OK\r\n{body}").as_bytes()).unwrap();
            let text = serde_json::to_string(&sample).unwrap();
            assert!(text.contains("direct") && !text.contains("private"));
        }
        assert!(response(&b"HTTP/1.1 200 OK\r\nContent-Length: 99999999\r\n\r\n"[..]).is_err());
    }
    #[test]
    #[ignore = "requires running Clash Verge Rev"]
    fn local_verge() {
        let sample = read_sample().expect("no sample");
        if let Some(q) = sample.quota {
            println!("quota: {} used {} updated {}", q.total, q.used, q.updated)
        }
        println!(
            "rates: {:?}",
            sample
                .connections
                .iter()
                .flatten()
                .filter_map(|c| c.multiplier)
                .take(5)
                .collect::<Vec<_>>()
        );
        println!(
            "connections: {}",
            sample.connections.unwrap_or_default().len()
        );
    }
}
