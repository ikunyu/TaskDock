#[cfg(test)]
mod tests;

use super::{multiplier, Action, Profile, Quota, Sample};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs, io,
    path::PathBuf,
    time::{Duration, Instant},
};

const PAGE_SIZE: usize = 5;
const MAX_APPS: usize = 4096;
const MAX_LEDGER_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Default, Serialize, Deserialize)]
struct Cycle {
    quota: Option<Quota>,
    sent: u64,
    received: u64,
    billed: f64,
    // Only this part of the local estimate should be added to the provider's counter.
    pending: f64,
    rates: BTreeMap<String, f64>,
    // Older ledgers contain subscription totals only. Never apportion those
    // bytes across programs that happen to be connected at upgrade time.
    #[serde(default)]
    apps_since: Option<u64>,
    #[serde(default)]
    apps: BTreeMap<String, Row>,
}

impl Cycle {
    fn app(&mut self, name: &str) -> &mut Row {
        let key = name.to_lowercase();
        let (key, name) = if self.apps.len() >= MAX_APPS && !self.apps.contains_key(&key) {
            ("其他软件".to_owned(), "其他软件")
        } else {
            (key, name)
        };
        self.apps.entry(key).or_insert_with(|| Row {
            name: name.to_owned(),
            ..Row::default()
        })
    }

    fn expired(&self, now: u64) -> bool {
        self.quota
            .as_ref()
            .and_then(|q| q.expire)
            .is_some_and(|end| now >= end)
    }

    fn refresh(&mut self, new: &Quota, now: u64) -> bool {
        let previous = self.quota.as_ref();
        if previous.is_some_and(|old| new.updated < old.updated || old == new) {
            return false;
        }
        // Renewing early extends the active period. A refresh alone never resets it.
        let rollover = self.expired(now) && new.expire.is_some_and(|end| end > now);
        if rollover {
            *self = Self::default();
        } else if previous.is_none_or(|old| old.used != new.used) {
            self.pending = 0.0;
        }
        self.quota = Some(new.clone());
        rollover
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    name: String,
    up: u64,
    down: u64,
    proxy: u64,
    proxy_up: u64,
    billed: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    online: Option<bool>,
    up: Option<f64>,
    down: Option<f64>,
    sent: u64,
    received: u64,
    billed: f64,
    quota: Option<Quota>,
    estimated: f64,
    expired: bool,
    saved: bool,
    core: u64,
    apps_since: Option<u64>,
    page: usize,
    pages: usize,
    rows: Vec<Row>,
    rates: BTreeMap<String, f64>,
}

#[derive(Default)]
pub(super) struct Meter {
    path: PathBuf,
    cycles: BTreeMap<String, Cycle>,
    profile: String,
    temporary: Cycle,
    previous: HashMap<String, (u64, u64)>,
    totals: Option<(u64, u64, Instant)>,
    speed: Option<(f64, f64)>,
    online: Option<bool>,
    expired: bool,
    dirty: bool,
    last_write: Option<Instant>,
    read_error: bool,
    write_error: bool,
    pub(super) stopped: bool,
}

impl Meter {
    pub(super) fn open(path: PathBuf) -> Self {
        let mut meter = Self {
            path,
            ..Self::default()
        };
        if !matches!(meter.path.try_exists(), Ok(false)) {
            meter.load();
        }
        meter
    }

    fn load(&mut self) {
        let loaded = (|| -> io::Result<_> {
            let dir = self.path.parent().ok_or(io::ErrorKind::InvalidInput)?;
            if crate::storage::ordinary(dir).is_err()
                || crate::storage::ordinary(&self.path).is_err()
            {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let file = fs::File::open(&self.path)?;
            let metadata = file.metadata()?;
            if !metadata.is_file() || metadata.len() > MAX_LEDGER_BYTES {
                return Err(io::ErrorKind::InvalidData.into());
            }
            Ok(serde_json::from_reader(io::Read::take(
                io::BufReader::new(file),
                MAX_LEDGER_BYTES,
            ))?)
        })();
        match loaded {
            Ok(book) => self.cycles = book,
            Err(_) => self.read_error = true, // preserve an unreadable existing ledger
        }
    }

    fn save(&self) -> io::Result<()> {
        let dir = self.path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        // Never create a data directory ahead of portable storage initialization.
        if crate::storage::ordinary(dir).is_err() || !dir.join("taskdock.sqlite3").is_file() {
            return Err(io::ErrorKind::NotFound.into());
        }
        let tmp = dir.join(format!(".clash-{}.tmp", uuid::Uuid::new_v4()));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        let result = (|| {
            let mut writer = io::BufWriter::new(&mut file);
            serde_json::to_writer(&mut writer, &self.cycles)?;
            io::Write::flush(&mut writer)?;
            drop(writer);
            if file.metadata()?.len() > MAX_LEDGER_BYTES {
                return Err(io::ErrorKind::InvalidData.into());
            }
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, &self.path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        result
    }

    pub(super) fn flush(&mut self) {
        if self.dirty && !self.read_error {
            self.write_error = self.save().is_err();
            self.dirty = self.write_error;
            self.last_write = Some(Instant::now());
        }
    }

    pub(super) fn record(
        &mut self,
        profile: Option<&Profile>,
        sample: Option<Sample>,
        bypass: &HashSet<String>,
        at: Instant,
        now: u64,
    ) {
        let uid = profile.map_or("", |p| p.uid.as_str());
        let switched = uid != self.profile;
        if switched {
            self.profile = uid.to_owned();
            self.temporary = Cycle::default();
        }
        let cycle = if uid.is_empty() {
            &mut self.temporary
        } else {
            self.cycles.entry(uid.to_owned()).or_default()
        };
        let old = cycle.quota.clone();
        let rollover = profile
            .and_then(|p| p.quota.as_ref())
            .is_some_and(|q| cycle.refresh(q, now));
        let refreshed = old != cycle.quota;
        let recalibrated = old.as_ref().map(|q| q.used) != cycle.quota.as_ref().map(|q| q.used);
        self.expired = cycle.expired(now);
        if switched || rollover {
            self.previous.clear();
            self.totals = None;
        }
        self.speed = None;
        let was_online = self.online == Some(true);
        self.online = Some(sample.is_some());
        let mut sent = 0u64;
        let mut received = 0u64;
        let mut apps_changed = false;
        if let Some(sample) = sample {
            if !self.expired && cycle.apps_since.is_none() {
                cycle.apps_since = Some(now);
                apps_changed = true;
            }
            let prev = self
                .totals
                .replace((sample.upload_total, sample.download_total, at));
            let interval = prev.and_then(|(u, d, t)| {
                (sample.upload_total >= u && sample.download_total >= d)
                    .then(|| at.saturating_duration_since(t))
            });
            let connections = sample.connections.unwrap_or_default();
            let mut current = HashMap::with_capacity(connections.len());
            for c in connections {
                let last = self.previous.get(&c.id).copied().unwrap_or_default();
                if current.insert(c.id, (c.upload, c.download)).is_some()
                    || interval.is_none()
                    || self.expired
                {
                    continue;
                }
                let up = c.upload.saturating_sub(last.0);
                let down = c.download.saturating_sub(last.1);
                let bytes = up.saturating_add(down);
                if bytes == 0 {
                    continue;
                }
                // Keep the optional all-traffic direction counters separate from proxy usage.
                apps_changed = true;
                let row = cycle.app(c.metadata.app_name());
                row.up = row.up.saturating_add(up);
                row.down = row.down.saturating_add(down);
                let Some(node) = c.chains.as_ref().and_then(|v| v.first()).map(|s| s.trim()) else {
                    continue;
                };
                if matches!(
                    node,
                    "" | "DIRECT" | "REJECT" | "REJECT-DROP" | "COMPATIBLE" | "PASS" | "PASS-RULE"
                ) || bypass.contains(node)
                {
                    continue;
                }
                let rate = multiplier(node);
                let charge = bytes as f64 * rate.unwrap_or(1.0);
                sent = sent.saturating_add(up);
                received = received.saturating_add(down);
                row.proxy = row.proxy.saturating_add(bytes);
                row.proxy_up = row.proxy_up.saturating_add(up);
                row.billed += charge;
                cycle.billed += charge;
                let label = rate.map_or_else(|| "未标 · 1×".to_owned(), |r| format!("{r}×"));
                *cycle.rates.entry(label).or_default() += charge;
                if !recalibrated {
                    cycle.pending += charge;
                }
            }
            self.previous = current;
            cycle.sent = cycle.sent.saturating_add(sent);
            cycle.received = cycle.received.saturating_add(received);
            // Retain deltas on surviving connections across a gap, but don't show a speed spike.
            if let Some(dt) = interval
                .filter(|dt| was_online && !dt.is_zero() && dt.as_secs() < 10 && !self.expired)
            {
                self.speed = Some((
                    sent as f64 / dt.as_secs_f64(),
                    received as f64 / dt.as_secs_f64(),
                ));
            }
        }
        self.dirty |= !uid.is_empty() && (refreshed || apps_changed);
        if switched
            || rollover
            || self
                .last_write
                .is_none_or(|t| at.saturating_duration_since(t) >= Duration::from_secs(30))
        {
            self.flush();
        }
    }

    pub(super) fn view(&self, action: Action, requested_page: usize) -> View {
        let cycle = self.cycles.get(&self.profile).unwrap_or(&self.temporary);
        let mut rows = Vec::new();
        let mut rates = BTreeMap::new();
        let (mut page, mut pages) = (0, 0);
        if matches!(action, Action::Proxy | Action::All) {
            let proxy = matches!(action, Action::Proxy);
            let mut entries: Vec<_> = cycle
                .apps
                .values()
                .filter(|r| !proxy || r.proxy > 0)
                .collect();
            entries.sort_unstable_by(|a, b| {
                if proxy {
                    b.proxy.cmp(&a.proxy)
                } else {
                    b.up.saturating_add(b.down)
                        .cmp(&a.up.saturating_add(a.down))
                }
                .then_with(|| a.name.cmp(&b.name))
            });
            pages = entries.len().div_ceil(PAGE_SIZE);
            page = requested_page.min(pages.saturating_sub(1));
            rows.extend(
                entries
                    .into_iter()
                    .skip(page * PAGE_SIZE)
                    .take(PAGE_SIZE)
                    .cloned(),
            );
            rates = cycle.rates.clone();
        }
        View {
            online: self.online,
            up: self.speed.map(|s| s.0),
            down: self.speed.map(|s| s.1),
            sent: cycle.sent,
            received: cycle.received,
            billed: cycle.billed,
            estimated: cycle
                .quota
                .as_ref()
                .map_or(cycle.billed, |q| q.used as f64 + cycle.pending),
            quota: cycle.quota.clone(),
            expired: self.expired,
            saved: !self.read_error && !self.write_error && !self.profile.is_empty(),
            core: self.totals.map_or(0, |(u, d, _)| u.saturating_add(d)),
            apps_since: cycle.apps_since,
            page,
            pages,
            rows,
            rates,
        }
    }
}
