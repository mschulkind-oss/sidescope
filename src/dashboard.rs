//! Linux local telemetry. Histories are session-only, never spend estimates.
// Architecture and invariants: docs/reference/dashboard/README.md
use crate::{Card, CardMetric, CardState, CoreReading, Graph, MetricSeverity};
use serde::Deserialize;
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::ffi::CString;
use std::time::Instant;

pub const SAMPLE_SECS: u64 = 2;
pub const HISTORY_LIMIT: usize = 120;
/// Visible span of every local history graph: HISTORY_LIMIT slots at SAMPLE_SECS.
pub const HISTORY_WINDOW_SECS: u64 = HISTORY_LIMIT as u64 * SAMPLE_SECS;

/// Short label for the graph window, e.g. "4 min", so cards can name the span
/// their trend lines cover without repeating the slot arithmetic.
pub fn history_window() -> String {
    let secs = HISTORY_WINDOW_SECS;
    if secs.is_multiple_of(60) {
        format!("{} min", secs / 60)
    } else {
        format!("{secs} s")
    }
}
type NetworkCounters = BTreeMap<String, (u64, u64)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuTicks {
    pub busy: u64,
    pub total: u64,
}

pub fn parse_cpu(source: &str) -> Result<BTreeMap<String, CpuTicks>, String> {
    let mut rows = BTreeMap::new();
    for line in source.lines() {
        let mut fields = line.split_whitespace();
        let Some(name) = fields.next() else { continue };
        if name != "cpu"
            && !name
                .strip_prefix("cpu")
                .is_some_and(|v| !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit()))
        {
            continue;
        }
        let values: Vec<u64> = fields
            .take(8)
            .map(str::parse)
            .collect::<Result<_, _>>()
            .map_err(|_| "Invalid CPU counters")?;
        if values.len() < 4 {
            return Err("Incomplete CPU counters".into());
        }
        let total = values
            .iter()
            .try_fold(0u64, |sum, n| sum.checked_add(*n))
            .ok_or("CPU counter overflow")?;
        let idle = values[3]
            .checked_add(*values.get(4).unwrap_or(&0))
            .ok_or("CPU idle overflow")?;
        rows.insert(
            name.into(),
            CpuTicks {
                total,
                busy: total - idle,
            },
        );
    }
    if !rows.contains_key("cpu") {
        return Err("CPU counters unavailable".into());
    }
    Ok(rows)
}

pub fn cpu_percent(previous: CpuTicks, current: CpuTicks) -> Option<u64> {
    let total = current.total.checked_sub(previous.total)?;
    let busy = current.busy.checked_sub(previous.busy)?;
    if total == 0 || busy > total {
        return None;
    }
    Some((u128::from(busy) * 100 / u128::from(total)) as u64)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Memory {
    pub total: u64,
    pub used: u64,
    pub swap_total: u64,
    pub swap_used: u64,
}

pub fn parse_memory(source: &str) -> Result<Memory, String> {
    let mut fields = BTreeMap::new();
    for line in source.lines() {
        let parts: Vec<_> = line.split_whitespace().collect();
        if parts.len() == 3 && parts[2] == "kB" {
            let n = parts[1]
                .parse::<u64>()
                .map_err(|_| "Invalid memory counter")?
                .checked_mul(1024)
                .ok_or("Memory overflow")?;
            fields.insert(parts[0], n);
        }
    }
    let get = |key| {
        fields
            .get(key)
            .copied()
            .ok_or_else(|| format!("Missing {key}"))
    };
    let total = get("MemTotal:")?;
    if total == 0 {
        return Err("Zero RAM total".into());
    }
    let used = total
        .checked_sub(get("MemAvailable:")?)
        .ok_or("Invalid available RAM")?;
    let swap_total = get("SwapTotal:")?;
    let swap_used = swap_total
        .checked_sub(get("SwapFree:")?)
        .ok_or("Invalid free swap")?;
    Ok(Memory {
        total,
        used,
        swap_total,
        swap_used,
    })
}

pub fn parse_network(source: &str) -> Result<BTreeMap<String, (u64, u64)>, String> {
    let mut interfaces = BTreeMap::new();
    for line in source.lines() {
        let Some((name, values)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim();
        if name == "lo" {
            continue;
        }
        let values: Vec<_> = values.split_whitespace().collect();
        if values.len() < 16 {
            return Err("Incomplete network counters".into());
        }
        let rx = values[0]
            .parse()
            .map_err(|_| "Invalid network receive counter")?;
        let tx = values[8]
            .parse()
            .map_err(|_| "Invalid network transmit counter")?;
        interfaces.insert(name.into(), (rx, tx));
    }
    Ok(interfaces)
}

/// Match interfaces individually: resets/new devices cannot create aggregate spikes.
pub fn network_rate(
    previous: &BTreeMap<String, (u64, u64)>,
    current: &BTreeMap<String, (u64, u64)>,
    elapsed: f64,
) -> Option<(u64, u64)> {
    if !elapsed.is_finite() || elapsed <= 0.0 {
        return None;
    }
    let mut totals = (0u64, 0u64);
    let mut matched = false;
    for (name, &(rx, tx)) in current {
        let Some(&(old_rx, old_tx)) = previous.get(name) else {
            continue;
        };
        let (Some(rx), Some(tx)) = (rx.checked_sub(old_rx), tx.checked_sub(old_tx)) else {
            continue;
        };
        totals.0 = totals.0.checked_add(rx)?;
        totals.1 = totals.1.checked_add(tx)?;
        matched = true;
    }
    matched.then(|| {
        (
            (totals.0 as f64 / elapsed) as u64,
            (totals.1 as f64 / elapsed) as u64,
        )
    })
}

const MIB: u64 = 1_048_576;
const GIB: u64 = 1_073_741_824;
const TIB: u64 = 1_099_511_627_776;
const DISK_WARN_PCT: u16 = 80;
const DISK_CRIT_PCT: u16 = 90;
const DISK_WARN_FREE_BYTES: u64 = 500 * GIB;
const DISK_CRIT_FREE_BYTES: u64 = 300 * GIB;
const MAX_DISK_LABEL_CHARS: usize = 80;

/// One configured filesystem mountpoint for the built-in Disk card.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiskMountConfig {
    pub path: String,
    #[serde(default)]
    pub label: Option<String>,
}

/// Validates configured `disks` entries before startup.
pub fn validate_disk_mounts(mounts: &[DiskMountConfig]) -> Result<(), String> {
    let mut seen = HashSet::new();
    for (index, mount) in mounts.iter().enumerate() {
        let path = &mount.path;
        if path.is_empty() {
            return Err(format!("disks[{index}].path must not be empty"));
        }
        if !path.starts_with('/') {
            return Err(format!(
                "disks[{index}].path must be an absolute path starting with '/'"
            ));
        }
        if path.contains('\0') || path.chars().any(char::is_control) {
            return Err(format!(
                "disks[{index}].path must not contain control characters"
            ));
        }
        if path.len() > 1 && path.ends_with('/') {
            return Err(format!(
                "disks[{index}].path must not have a trailing '/' (use '{}')",
                path.trim_end_matches('/')
            ));
        }
        if !seen.insert(path.as_str()) {
            return Err(format!("duplicate disk mount path '{path}'"));
        }
        if let Some(label) = &mount.label {
            let trimmed = label.trim();
            if trimmed.is_empty() {
                return Err(format!("disks[{index}].label must not be empty"));
            }
            if trimmed.chars().count() > MAX_DISK_LABEL_CHARS {
                return Err(format!(
                    "disks[{index}].label must be at most {MAX_DISK_LABEL_CHARS} characters"
                ));
            }
            if label.chars().any(char::is_control) {
                return Err(format!(
                    "disks[{index}].label must not contain control characters"
                ));
            }
        }
    }
    Ok(())
}

/// Filesystem space in bytes: `used` matches `df` Used, `available`
/// matches `df` Available (excluding root-reserved blocks), `total` is total
/// filesystem capacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiskStats {
    pub used: u64,
    pub available: u64,
    pub total: u64,
}

impl DiskStats {
    /// Total space usable by normal users (`used + available`, excluding
    /// root-reserved blocks).
    pub fn non_root_total(self) -> Option<u64> {
        self.used.checked_add(self.available)
    }

    /// User-visible occupancy percentage matching `df` (`used / (used + available)`).
    pub fn used_pct(self) -> u16 {
        let usable = u128::from(self.used) + u128::from(self.available);
        (u128::from(self.used) * 100)
            .checked_div(usable)
            .map_or(0, |pct| pct.min(100) as u16)
    }
}

/// Formats disk byte counts in compact binary units: `MiB` below 1 GiB, `GiB`
/// below 1 TiB, and `TiB` at or above 1 TiB (one decimal place).
pub fn disk_bytes(value: u64) -> String {
    if value < GIB {
        format!("{:.1} MiB", value as f64 / MIB as f64)
    } else if value < TIB {
        format!("{:.1} GiB", value as f64 / GIB as f64)
    } else {
        format!("{:.1} TiB", value as f64 / TIB as f64)
    }
}

/// Low-headroom severity for a filesystem mount.
///
/// Percentage thresholds apply to every filesystem (`>= 80%` amber, `>= 90%`
/// red). Absolute free-space thresholds (`< 500 GiB` amber, `< 300 GiB` red)
/// apply when the volume is at least twice the threshold (`>= 1000 GiB` /
/// `>= 600 GiB`) so large NVMe drives warn before hitting SLC-cache cliffs
/// without falsely flagging smaller SSDs that still have plenty of free share.
pub fn disk_headroom(stats: DiskStats) -> Option<MetricSeverity> {
    let used_pct = stats.used_pct();
    let crit_free =
        stats.total >= DISK_CRIT_FREE_BYTES * 2 && stats.available < DISK_CRIT_FREE_BYTES;
    if used_pct >= DISK_CRIT_PCT || crit_free {
        return Some(MetricSeverity::Critical);
    }
    let warn_free =
        stats.total >= DISK_WARN_FREE_BYTES * 2 && stats.available < DISK_WARN_FREE_BYTES;
    if used_pct >= DISK_WARN_PCT || warn_free {
        return Some(MetricSeverity::Warning);
    }
    None
}

/// Used matches df; available excludes blocks reserved from ordinary users.
pub fn disk_stats(
    blocks: u64,
    free: u64,
    available: u64,
    block_size: u64,
) -> Result<DiskStats, String> {
    if available > free || block_size == 0 {
        return Err("Invalid available disk counters".into());
    }
    let used = blocks
        .checked_sub(free)
        .and_then(|n| n.checked_mul(block_size))
        .ok_or("Invalid disk counters")?;
    let available = available
        .checked_mul(block_size)
        .ok_or("Disk counter overflow")?;
    let total = blocks
        .checked_mul(block_size)
        .ok_or("Disk counter overflow")?;
    Ok(DiskStats {
        used,
        available,
        total,
    })
}

/// Used matches df; available excludes blocks reserved from ordinary users.
pub fn disk_usage(
    blocks: u64,
    free: u64,
    available: u64,
    block_size: u64,
) -> Result<(u64, u64), String> {
    let stats = disk_stats(blocks, free, available, block_size)?;
    Ok((stats.used, stats.available))
}

fn stat_mount(path: &str) -> Result<DiskStats, String> {
    let c_path = CString::new(path).map_err(|_| "Invalid mount path".to_string())?;
    let mut stat = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // `c_path` is NUL-terminated; `statvfs` initializes `stat` on success.
    let result = unsafe { libc::statvfs(c_path.as_ptr(), stat.as_mut_ptr()) };
    if result != 0 {
        let err = std::io::Error::last_os_error();
        return Err(format!("Filesystem statistics unavailable ({err})"));
    }
    let stat = unsafe { stat.assume_init() };
    disk_stats(stat.f_blocks, stat.f_bfree, stat.f_bavail, stat.f_frsize)
}

fn disk_mount_metric(
    mount: &DiskMountConfig,
    stats: DiskStats,
    stale_reason: Option<&str>,
) -> CardMetric {
    let label = mount
        .label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&mount.path)
        .to_owned();
    let pct = stats.used_pct();
    let severity = disk_headroom(stats);
    let free = disk_bytes(stats.available);
    let non_root_total = stats.non_root_total().unwrap_or(stats.total);
    let value = match stale_reason {
        Some(_) => format!("{pct}% · {free} free (stale)"),
        None => format!("{pct}% · {free} free"),
    };
    let mut detail = match stale_reason {
        Some(reason) => format!(
            "{} (stale: {reason}) · {} used of {} normal-user space (df Available; excludes reserved blocks)",
            mount.path,
            disk_bytes(stats.used),
            disk_bytes(non_root_total)
        ),
        None => format!(
            "{} · {} used of {} normal-user space (df Available; excludes reserved blocks)",
            mount.path,
            disk_bytes(stats.used),
            disk_bytes(non_root_total)
        ),
    };
    match severity {
        Some(MetricSeverity::Critical) => detail.push_str(" · CRITICAL HEADROOM"),
        Some(MetricSeverity::Warning) => detail.push_str(" · LOW HEADROOM"),
        None => {}
    }
    CardMetric {
        group: None,
        label,
        value,
        detail,
        fraction: Some(pct),
        elapsed_pct: None,
        pace: None,
        severity,
    }
}

pub fn disk_card(stats: DiskStats, subtitle: &str) -> Card {
    let root = DiskMountConfig {
        path: "/".into(),
        label: None,
    };
    card(
        "disk",
        "Disk",
        subtitle,
        vec![disk_mount_metric(&root, stats, None)],
    )
}

pub fn bytes(value: u64) -> String {
    format!("{:.1} GiB", value as f64 / 1_073_741_824.0)
}
fn rate(value: u64) -> String {
    format!("{:.1} KiB/s", value as f64 / 1024.0)
}
fn pct(used: u64, total: u64) -> u64 {
    if total == 0 {
        0
    } else {
        (u128::from(used) * 100 / u128::from(total)).min(100) as u64
    }
}

pub fn metric(label: &str, value: String, detail: &str) -> CardMetric {
    CardMetric {
        group: None,
        label: label.into(),
        value,
        detail: detail.into(),
        fraction: None,
        elapsed_pct: None,
        pace: None,
        severity: None,
    }
}
pub fn card(id: &str, title: &str, subtitle: &str, metrics: Vec<CardMetric>) -> Card {
    Card {
        id: id.into(),
        title: title.into(),
        eyebrow: title.into(),
        subtitle: subtitle.into(),
        state: CardState::Ready,
        metrics,
        graphs: vec![],
        weather: None,
        note: String::new(),
        cores: Vec::new(),
    }
}
pub fn unavailable(id: &str, title: &str, reason: &str) -> Card {
    let mut c = card(id, title, "", vec![]);
    c.state = CardState::Unavailable(reason.into());
    c
}

#[derive(Default)]
pub struct History(VecDeque<Option<u64>>);
impl History {
    pub fn push(&mut self, value: u64) {
        self.push_slot(Some(value));
    }
    pub fn push_slot(&mut self, value: Option<u64>) {
        if self.0.len() == HISTORY_LIMIT {
            self.0.pop_front();
        }
        self.0.push_back(value);
    }
    pub fn graph(&self, label: String, ceiling: u64) -> Graph {
        Graph::unsigned(label, self.0.iter().copied().collect(), ceiling.max(1))
    }
}

#[derive(Default)]
pub struct Sampler {
    cpu: Option<BTreeMap<String, CpuTicks>>,
    network: Option<(Instant, NetworkCounters)>,
    histories: BTreeMap<String, History>,
    cached: BTreeMap<String, Card>,
    disk_mounts: Option<Vec<DiskMountConfig>>,
    disk_last: BTreeMap<String, DiskStats>,
}
impl Sampler {
    pub fn with_disk_mounts(disk_mounts: Option<Vec<DiskMountConfig>>) -> Self {
        Self {
            disk_mounts,
            ..Self::default()
        }
    }

    pub fn sample_disks_with<F>(&mut self, mut query: F) -> Card
    where
        F: FnMut(&str) -> Result<DiskStats, String>,
    {
        if self.disk_mounts.as_deref() == Some(&[]) {
            self.disk_last.clear();
            return unavailable("disk", "Disk", "No disk mounts selected");
        }
        let default_mounts = [DiskMountConfig {
            path: "/".into(),
            label: None,
        }];
        let (mounts, subtitle): (&[DiskMountConfig], String) = match &self.disk_mounts {
            None => (&default_mounts, "Root filesystem /".into()),
            Some(list) if list.len() == 1 => (list.as_slice(), list[0].path.clone()),
            Some(list) => (list.as_slice(), format!("{} configured mounts", list.len())),
        };
        let active: HashSet<&str> = mounts.iter().map(|m| m.path.as_str()).collect();
        self.disk_last
            .retain(|path, _| active.contains(path.as_str()));

        let mut metrics = Vec::with_capacity(mounts.len());
        let mut failures = Vec::new();
        let mut any_live_or_retained = false;
        let mut any_stale = false;

        for mount in mounts {
            match query(&mount.path) {
                Ok(stats) => {
                    self.disk_last.insert(mount.path.clone(), stats);
                    metrics.push(disk_mount_metric(mount, stats, None));
                    any_live_or_retained = true;
                }
                Err(reason) => {
                    failures.push(format!("{}: {reason}", mount.path));
                    if let Some(&prior) = self.disk_last.get(&mount.path) {
                        metrics.push(disk_mount_metric(mount, prior, Some(&reason)));
                        any_live_or_retained = true;
                        any_stale = true;
                    } else {
                        let label = mount
                            .label
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .unwrap_or(&mount.path)
                            .to_owned();
                        metrics.push(CardMetric {
                            group: None,
                            label,
                            value: "Unavailable".into(),
                            detail: format!("{}: {reason}", mount.path),
                            fraction: None,
                            elapsed_pct: None,
                            pace: None,
                            severity: None,
                        });
                    }
                }
            }
        }

        if !any_live_or_retained {
            return unavailable("disk", "Disk", &failures.join("; "));
        }

        let mut c = card("disk", "Disk", &subtitle, metrics);
        let mut note = format!("Linux · {SAMPLE_SECS}s · statvfs");
        if any_stale {
            c.state = CardState::Stale;
            note.push_str("\nSTALE · last successful sample retained for failing mount(s)");
        } else {
            note.push_str("\nSampled just now");
        }
        for failure in &failures {
            note.push('\n');
            note.push_str(failure);
        }
        c.note = note;
        c
    }
    fn history(&mut self, key: &str, value: u64, label: String, ceiling: u64) -> Graph {
        let history = self.histories.entry(key.into()).or_default();
        history.push(value);
        history.graph(label, ceiling)
    }
    fn retain(&mut self, id: &str, title: &str, result: Result<Card, String>) -> Card {
        match result {
            Ok(mut c) => {
                c.note = format!("Linux · {SAMPLE_SECS}s · {HISTORY_LIMIT} slots");
                // Sampled atomically with this tick, so it is always fresh here.
                c.note.push_str("\nSampled just now");
                self.cached.insert(id.into(), c.clone());
                c
            }
            Err(reason) => {
                for (key, history) in &mut self.histories {
                    if (id == "cpu" && key.starts_with("cpu"))
                        || (id == "ram" && matches!(key.as_str(), "ram" | "swap"))
                        || (id == "network" && matches!(key.as_str(), "rx" | "tx"))
                    {
                        history.push_slot(None);
                    }
                }
                match self.cached.get(id) {
                    Some(c) => {
                        let mut c = c.clone();
                        c.state = CardState::Stale;
                        c.note = format!(
                            "STALE · {reason} · last successful sample retained\n{}",
                            c.note
                        );
                        c
                    }
                    None => unavailable(id, title, &reason),
                }
            }
        }
    }
    pub fn sample(&mut self) -> Vec<Card> {
        let cpu = std::fs::read_to_string("/proc/stat")
            .map_err(|_| "Cannot read /proc/stat".into())
            .and_then(|s| parse_cpu(&s))
            .inspect_err(|_| self.cpu = None)
            .and_then(|current| self.cpu_card(current));
        let ram = std::fs::read_to_string("/proc/meminfo")
            .map_err(|_| "Cannot read /proc/meminfo".into())
            .and_then(|s| parse_memory(&s))
            .map(|m| self.memory_card(m));
        let network = std::fs::read_to_string("/proc/net/dev")
            .map_err(|_| "Cannot read /proc/net/dev".into())
            .and_then(|s| parse_network(&s))
            .inspect_err(|_| self.network = None)
            .and_then(|n| self.network_card(n, Instant::now()));
        let disk = self.sample_disks_with(stat_mount);
        vec![
            self.retain("cpu", "CPU", cpu),
            self.retain("ram", "Memory", ram),
            self.retain("network", "Network", network),
            disk,
        ]
    }
    fn cpu_card(&mut self, current: BTreeMap<String, CpuTicks>) -> Result<Card, String> {
        let previous = self
            .cpu
            .replace(current.clone())
            .ok_or("CPU history warming up: waiting for second sample")?;
        self.histories
            .retain(|key, _| !key.starts_with("cpu") || current.contains_key(key));
        let mut c = card(
            "cpu",
            "CPU",
            &format!(
                "{} logical cores · utilization",
                current.len().saturating_sub(1)
            ),
            vec![],
        );
        for (name, ticks) in current {
            let reading = previous.get(&name).and_then(|old| cpu_percent(*old, ticks));
            if let Some(core) = name
                .strip_prefix("cpu")
                .and_then(|n| n.parse::<usize>().ok())
            {
                c.cores.push(CoreReading {
                    core,
                    percent: reading.map(|percent| percent as u8),
                });
            }
            if let Some(percent) = reading {
                let label = if name == "cpu" {
                    format!("Total · {percent}%")
                } else {
                    format!("Core {} · {percent}%", &name[3..])
                };
                c.graphs.push(self.history(&name, percent, label, 100));
            } else {
                let history = self.histories.entry(name.clone()).or_default();
                history.push_slot(None);
                let label = if name == "cpu" {
                    "Total · —".into()
                } else {
                    format!("Core {} · —", &name[3..])
                };
                c.graphs.push(history.graph(label, 100));
            }
        }
        c.cores.sort_by_key(|reading| reading.core);
        c.graphs.sort_by_key(|graph| {
            graph
                .label
                .strip_prefix("Core ")
                .and_then(|s| s.split(' ').next())
                .and_then(|n| n.parse::<usize>().ok())
                .map(|n| n + 1)
                .unwrap_or(0)
        });
        if c.graphs.is_empty() {
            return Err("CPU counters reset or unchanged; resampling".into());
        }
        Ok(c)
    }
    fn memory_card(&mut self, m: Memory) -> Card {
        let mut c = card(
            "ram",
            "Memory",
            "RAM and swap are separate",
            vec![
                metric(
                    "RAM used / total",
                    format!("{} / {}", bytes(m.used), bytes(m.total)),
                    "Used = total − MemAvailable",
                ),
                metric(
                    "Swap used / total",
                    format!("{} / {}", bytes(m.swap_used), bytes(m.swap_total)),
                    if m.swap_total == 0 {
                        "No swap configured"
                    } else {
                        ""
                    },
                ),
            ],
        );
        c.graphs.push(self.history(
            "ram",
            pct(m.used, m.total),
            format!("RAM · {}%", pct(m.used, m.total)),
            100,
        ));
        if m.swap_total == 0 {
            self.histories.remove("swap");
        } else {
            c.graphs.push(self.history(
                "swap",
                pct(m.swap_used, m.swap_total),
                format!("Swap · {}%", pct(m.swap_used, m.swap_total)),
                100,
            ));
        }
        c
    }
    fn network_card(
        &mut self,
        current: BTreeMap<String, (u64, u64)>,
        now: Instant,
    ) -> Result<Card, String> {
        let old = self
            .network
            .replace((now, current.clone()))
            .ok_or("Throughput warming up: waiting for second sample")?;
        let (rx, tx) = network_rate(&old.1, &current, now.duration_since(old.0).as_secs_f64())
            .ok_or("No comparable non-loopback counters; resampling")?;
        let mut c = card(
            "network",
            "Network",
            "All non-loopback interfaces",
            vec![
                metric("Receive", rate(rx), ""),
                metric(
                    "Transmit",
                    rate(tx),
                    "Virtual interfaces may double-count traffic",
                ),
            ],
        );
        for (key, value, name) in [("rx", rx, "Receive"), ("tx", tx, "Transmit")] {
            let history = self.histories.entry(key.into()).or_default();
            history.push(value);
            let max = history
                .0
                .iter()
                .flatten()
                .copied()
                .max()
                .unwrap_or(1)
                .max(1024);
            c.graphs
                .push(history.graph(format!("{name} · auto Y 0–{}", rate(max)), max));
        }
        Ok(c)
    }
}

/// Busy four-minute CPU fixture, generated from a seeded synthetic workload, not /proc.
pub fn busy_cpu_demo() -> Card {
    let cores: Vec<Vec<Option<u64>>> =
        serde_json::from_str(include_str!("../tests/fixtures/cpu-busy.json")).unwrap();
    let total: Vec<_> = (0..HISTORY_LIMIT)
        .map(|slot| {
            cores
                .iter()
                .map(|core| core[slot])
                .sum::<Option<u64>>()
                .map(|v| v / cores.len() as u64)
        })
        .collect();
    let mut cpu = card(
        "cpu",
        "CPU",
        "12 logical cores · synthetic utilization",
        vec![],
    );
    for (index, samples) in std::iter::once(total).chain(cores).enumerate() {
        let name = if index == 0 {
            "Total".into()
        } else {
            format!("Core {}", index - 1)
        };
        let current = samples.last().copied().flatten().unwrap();
        cpu.graphs.push(Graph::unsigned(
            format!("{name} · {current}%"),
            samples,
            100,
        ));
    }
    cpu
}

/// Invented CPU card: `cores` logical cores with deterministic histories; the
/// listed cores have never been sampled.
pub fn demo_cpu_card(cores: usize, unsampled: &[usize]) -> Card {
    let mut cpu = card(
        "cpu",
        "CPU",
        &format!("{cores} logical cores · synthetic utilization"),
        vec![],
    );
    let core_samples: Vec<Vec<Option<u64>>> = (0..cores)
        .map(|core| {
            (0..60)
                .map(|i| {
                    (!unsampled.contains(&core)).then_some((i * 7 + core as u64 * 13) % 72 + 8)
                })
                .collect()
        })
        .collect();
    let total: Vec<Option<u64>> = (0..60)
        .map(|i| {
            let known: Vec<u64> = core_samples.iter().filter_map(|core| core[i]).collect();
            (!known.is_empty()).then(|| known.iter().sum::<u64>() / known.len() as u64)
        })
        .collect();
    let percent_text = |samples: &[Option<u64>]| match samples[59] {
        Some(value) => format!("{value}%"),
        None => "—".to_string(),
    };
    cpu.graphs.push(Graph::unsigned(
        format!("Total · {}", percent_text(&total)),
        total,
        100,
    ));
    for (core, samples) in core_samples.into_iter().enumerate() {
        cpu.cores.push(CoreReading {
            core,
            percent: samples[59].map(|value| value as u8),
        });
        cpu.graphs.push(Graph::unsigned(
            format!("Core {core} · {}", percent_text(&samples)),
            samples,
            100,
        ));
    }
    cpu
}

pub fn demo_cards() -> Vec<Card> {
    let mut s = Sampler::default();
    let cpu = demo_cpu_card(8, &[]);
    let mut memory = s.memory_card(Memory {
        total: 16 << 30,
        used: 7 << 30,
        swap_total: 4 << 30,
        swap_used: 1 << 29,
    });
    memory.graphs[0].samples = (0..60).map(|i| Some(40 + (i + 7) % 9)).collect();
    memory.graphs[1].samples = vec![Some(12); 60];
    let mut net = card(
        "network",
        "Network",
        "Synthetic non-loopback traffic",
        vec![
            metric("Receive", "128.0 KiB/s".into(), ""),
            metric("Transmit", "32.0 KiB/s".into(), ""),
        ],
    );
    net.graphs = ["Receive", "Transmit"]
        .into_iter()
        .enumerate()
        .map(|(j, label)| {
            Graph::unsigned(
                format!("{label} · auto Y 0–256 KiB/s"),
                (0..60)
                    .map(|i| Some(((i * 17 + j as u64 * 9) % 200) * 1024))
                    .collect(),
                256 * 1024,
            )
        })
        .collect();
    net.graphs[0].samples[59] = Some(128 * 1024);
    net.graphs[1].samples[59] = Some(32 * 1024);
    vec![
        cpu,
        memory,
        net,
        {
            let mounts = [
                (
                    DiskMountConfig {
                        path: "/".into(),
                        label: Some("NVMe".into()),
                    },
                    DiskStats {
                        used: 186 * GIB,
                        available: 280 * GIB,
                        total: 466 * GIB,
                    },
                ),
                (
                    DiskMountConfig {
                        path: "/workspace".into(),
                        label: Some("SATA".into()),
                    },
                    DiskStats {
                        used: 560 * GIB,
                        available: 371 * GIB,
                        total: 931 * GIB,
                    },
                ),
                (
                    DiskMountConfig {
                        path: "/archive".into(),
                        label: Some("HDD".into()),
                    },
                    DiskStats {
                        used: 2 * TIB + 256 * GIB,
                        available: TIB + 410 * GIB,
                        total: 3 * TIB + 666 * GIB,
                    },
                ),
            ];
            let metrics = mounts
                .iter()
                .map(|(m, stats)| disk_mount_metric(m, *stats, None))
                .collect();
            card("disk", "Disk", "3 synthetic mounts", metrics)
        },
        crate::sensors::demo_card(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn busy_cpu_fixture_has_full_history_twelve_distinct_cores_and_raw_excursions() {
        let cpu = busy_cpu_demo();
        assert_eq!(cpu.graphs.len(), 13);
        for (index, graph) in cpu.graphs.iter().enumerate() {
            assert_eq!(graph.samples.len(), HISTORY_LIMIT);
            assert_eq!(graph.ceiling, 100);
            let last = graph.samples[119].unwrap();
            assert!(graph.label.ends_with(&format!("{last}%")));
            assert!(graph.samples.iter().flatten().all(|v| *v <= 100));
            if index > 0 {
                assert!(graph.samples.contains(&Some(100)));
                assert!(graph.samples.iter().flatten().any(|v| *v < 5));
                if index > 1 {
                    assert_ne!(graph.samples, cpu.graphs[index - 1].samples);
                }
            }
        }
        for slot in 0..120 {
            let sum: Option<u64> = cpu.graphs[1..].iter().map(|g| g.samples[slot]).sum();
            assert_eq!(cpu.graphs[0].samples[slot], sum.map(|v| v / 12));
        }
        assert_eq!(cpu.graphs[3].samples[52], None);
        assert_eq!(cpu.graphs[10].samples[119], Some(69));
        let points = crate::plot::history_points(&cpu.graphs[3].samples, 100, 119.0, 28.0);
        assert_eq!(points[52], None);
        assert_eq!(points[23], Some((23.0, 0.0)));
        assert_eq!(points.len(), 120);
    }

    #[test]
    fn cpu_excludes_guest_ticks_and_counts_iowait_idle() {
        let a = parse_cpu("cpu 10 0 10 70 10 0 0 0 9 0\ncpu0 10 0 10 70 10\n").unwrap();
        assert_eq!(
            a["cpu"],
            CpuTicks {
                busy: 20,
                total: 100
            }
        );
        assert_eq!(
            cpu_percent(
                a["cpu"],
                CpuTicks {
                    busy: 45,
                    total: 200
                }
            ),
            Some(25)
        );
        assert_eq!(cpu_percent(a["cpu"], a["cpu"]), None);
        assert_eq!(cpu_percent(a["cpu"], CpuTicks { busy: 1, total: 10 }), None);
        assert!(parse_cpu("cpu 1 x 3 4").is_err());
        assert!(parse_cpu("intr 123").is_err());
    }
    #[test]
    fn memory_uses_available_and_separates_swap() {
        let m = parse_memory(
            "MemTotal: 100 kB\nMemAvailable: 40 kB\nSwapTotal: 20 kB\nSwapFree: 15 kB",
        )
        .unwrap();
        assert_eq!(
            m,
            Memory {
                total: 102400,
                used: 61440,
                swap_total: 20480,
                swap_used: 5120
            }
        );
        assert!(parse_memory("MemTotal: 100 kB").is_err());
        assert!(parse_memory("MemTotal: 0 kB\nMemAvailable: 0 kB").is_err());
    }
    #[test]
    fn network_excludes_loopback_and_handles_hotplug_reset_and_elapsed() {
        let text =
            "lo: 90 0 0 0 0 0 0 0 80 0 0 0 0 0 0 0\neth0: 100 0 0 0 0 0 0 0 200 0 0 0 0 0 0 0";
        let previous = parse_network(text).unwrap();
        assert_eq!(previous.len(), 1);
        let mut current = previous.clone();
        current.insert("eth0".into(), (300, 300));
        current.insert("new".into(), (999999, 999999));
        assert_eq!(network_rate(&previous, &current, 2.0), Some((100, 50)));
        current.insert("eth0".into(), (1, 1));
        assert_eq!(network_rate(&previous, &current, 2.0), None);
        assert_eq!(network_rate(&previous, &previous, 0.0), None);
    }
    #[test]
    fn history_is_bounded_and_disk_arithmetic_checked() {
        let (used, available) = disk_usage(100, 30, 20, 1).unwrap();
        assert_eq!((used, available), (70, 20));
        assert_eq!(100 - used - available, 10); // reserved, not counted as used
        assert!(disk_usage(100, 30, 31, 1).is_err());
        let mut h = History::default();
        for n in 0..500 {
            h.push(n);
        }
        assert_eq!(h.0.len(), HISTORY_LIMIT);
        assert_eq!(h.0.front(), Some(&Some(380)));
        assert_eq!(disk_usage(100, 30, 30, 1024), Ok((71680, 30720)));
        assert!(disk_usage(1, 2, 1, 1024).is_err());
        assert!(disk_usage(u64::MAX, 0, 0, 2).is_err());
        assert!(disk_usage(u64::MAX, u64::MAX, u64::MAX, 2).is_err());
        assert!(disk_usage(100, 30, 20, 0).is_err());
    }
    #[test]
    fn disk_headroom_flags_warning_and_critical_thresholds() {
        // Healthy 4 TiB volume: 60% used, 1600 GiB free.
        let healthy = DiskStats {
            used: 2400 * GIB,
            available: 1600 * GIB,
            total: 4000 * GIB,
        };
        assert_eq!(healthy.used_pct(), 60);
        assert_eq!(disk_headroom(healthy), None);

        // Amber by percentage (>= 80%) even with > 500 GiB free.
        let warn_pct = DiskStats {
            used: 3200 * GIB,
            available: 800 * GIB,
            total: 4000 * GIB,
        };
        assert_eq!(warn_pct.used_pct(), 80);
        assert_eq!(disk_headroom(warn_pct), Some(MetricSeverity::Warning));

        // Amber by absolute free space (< 500 GiB) on a >= 1000 GiB volume.
        let warn_free = DiskStats {
            used: 700 * GIB,
            available: 499 * GIB,
            total: 1200 * GIB,
        };
        assert_eq!(warn_free.used_pct(), 58);
        assert_eq!(disk_headroom(warn_free), Some(MetricSeverity::Warning));

        // Red by percentage (>= 90%).
        let crit_pct = DiskStats {
            used: 3600 * GIB,
            available: 400 * GIB,
            total: 4000 * GIB,
        };
        assert_eq!(crit_pct.used_pct(), 90);
        assert_eq!(disk_headroom(crit_pct), Some(MetricSeverity::Critical));

        // Red by absolute free space (< 300 GiB) on a >= 600 GiB volume
        // (e.g. matt-desktop 4 TB NVMe at 94% / 237 GiB free).
        let crit_free = DiskStats {
            used: 3500 * GIB,
            available: 237 * GIB,
            total: 3737 * GIB,
        };
        assert_eq!(disk_headroom(crit_free), Some(MetricSeverity::Critical));

        // Smaller 466 GiB SSD at 40% used (280 GiB free) must not falsely alert.
        let small_healthy = DiskStats {
            used: 186 * GIB,
            available: 280 * GIB,
            total: 466 * GIB,
        };
        assert_eq!(small_healthy.used_pct(), 39);
        assert_eq!(disk_headroom(small_healthy), None);

        // Smaller 466 GiB SSD still alerts on percentage thresholds.
        let small_warn = DiskStats {
            used: 380 * GIB,
            available: 86 * GIB,
            total: 466 * GIB,
        };
        assert_eq!(disk_headroom(small_warn), Some(MetricSeverity::Warning));
    }
    #[test]
    fn disk_card_formats_used_total_percent_bar_and_headroom_alert() {
        let stats = DiskStats {
            used: 3500 * GIB,
            available: 237 * GIB,
            total: 3737 * GIB,
        };
        let card = disk_card(stats, "Root filesystem /");
        assert_eq!(card.id, "disk");
        assert_eq!(card.metrics.len(), 1);
        assert_eq!(card.metrics[0].label, "/");
        assert_eq!(card.metrics[0].value, "93% · 237.0 GiB free");
        assert_eq!(card.metrics[0].fraction, Some(93));
        assert_eq!(card.metrics[0].severity, Some(MetricSeverity::Critical));
        assert!(card.metrics[0].detail.contains("CRITICAL HEADROOM"));
        assert!(card.metrics[0].detail.contains("normal-user space"));
    }

    #[test]
    fn disk_bytes_and_non_root_percent_math_cover_units_and_edges() {
        assert_eq!(disk_bytes(512 * MIB), "512.0 MiB");
        assert_eq!(disk_bytes(GIB - 1), "1024.0 MiB");
        assert_eq!(disk_bytes(GIB), "1.0 GiB");
        assert_eq!(disk_bytes(280 * GIB), "280.0 GiB");
        assert_eq!(disk_bytes(TIB), "1.0 TiB");
        assert_eq!(disk_bytes(2 * TIB + 512 * GIB), "2.5 TiB");

        // Zero-size filesystem yields 0% without dividing by zero.
        let empty = DiskStats {
            used: 0,
            available: 0,
            total: 0,
        };
        assert_eq!(empty.non_root_total(), Some(0));
        assert_eq!(empty.used_pct(), 0);

        // Full for normal users (available == 0) with root-reserved blocks still reports 100%.
        let full_with_reserve = disk_stats(100, 5, 0, GIB).unwrap();
        assert_eq!(full_with_reserve.used, 95 * GIB);
        assert_eq!(full_with_reserve.available, 0);
        assert_eq!(full_with_reserve.non_root_total(), Some(95 * GIB));
        assert_eq!(full_with_reserve.used_pct(), 100);
    }

    #[test]
    fn multi_mount_sampler_handles_empty_partial_stale_and_total_failures() {
        // Explicit empty list: intentional empty state, clears cached readings.
        let mut empty_sampler = Sampler::with_disk_mounts(Some(vec![]));
        let empty_card = empty_sampler.sample_disks_with(|_| unreachable!());
        assert_eq!(
            empty_card.state,
            CardState::Unavailable("No disk mounts selected".into())
        );
        assert!(empty_card.metrics.is_empty());

        // Multi-mount: partial failure where one mount was never read and another succeeds.
        let mounts = vec![
            DiskMountConfig {
                path: "/".into(),
                label: Some("NVMe".into()),
            },
            DiskMountConfig {
                path: "/forge".into(),
                label: None,
            },
            DiskMountConfig {
                path: "/data".into(),
                label: Some("HDD".into()),
            },
        ];
        let mut sampler = Sampler::with_disk_mounts(Some(mounts));
        let first = sampler.sample_disks_with(|path| match path {
            "/" => Ok(DiskStats {
                used: 200 * GIB,
                available: 800 * GIB,
                total: 1000 * GIB,
            }),
            "/forge" => Ok(DiskStats {
                used: 500 * GIB,
                available: 500 * GIB,
                total: 1000 * GIB,
            }),
            "/data" => Err("No such file or directory".into()),
            _ => unreachable!(),
        });
        assert_eq!(first.state, CardState::Ready);
        assert_eq!(first.subtitle, "3 configured mounts");
        assert_eq!(first.metrics.len(), 3);
        assert_eq!(first.metrics[0].label, "NVMe");
        assert_eq!(first.metrics[0].fraction, Some(20));
        assert_eq!(first.metrics[1].label, "/forge");
        assert_eq!(first.metrics[1].fraction, Some(50));
        assert_eq!(first.metrics[2].label, "HDD");
        assert_eq!(first.metrics[2].value, "Unavailable");
        assert_eq!(first.metrics[2].fraction, None);
        assert!(first.note.contains("/data: No such file or directory"));

        // Second tick: /forge fails after prior read -> retained stale, card becomes Stale, / stays live.
        let second = sampler.sample_disks_with(|path| match path {
            "/" => Ok(DiskStats {
                used: 250 * GIB,
                available: 750 * GIB,
                total: 1000 * GIB,
            }),
            "/forge" => Err("Input/output error".into()),
            "/data" => Err("No such file or directory".into()),
            _ => unreachable!(),
        });
        assert_eq!(second.state, CardState::Stale);
        assert_eq!(second.metrics[0].value, "25% · 750.0 GiB free");
        assert_eq!(second.metrics[0].fraction, Some(25));
        assert_eq!(second.metrics[1].value, "50% · 500.0 GiB free (stale)");
        assert_eq!(second.metrics[1].fraction, Some(50));
        assert_eq!(second.metrics[2].value, "Unavailable");
        assert_eq!(second.metrics[2].fraction, None);
        assert!(second.note.contains("/forge: Input/output error"));

        // Total failure with no prior readings -> CardState::Unavailable.
        let mut fresh = Sampler::with_disk_mounts(Some(vec![DiskMountConfig {
            path: "/missing".into(),
            label: Some("Missing".into()),
        }]));
        let total_fail = fresh.sample_disks_with(|_| Err("ENOENT".into()));
        assert!(matches!(total_fail.state, CardState::Unavailable(_)));
        assert!(total_fail.metrics.is_empty());
    }
    #[test]
    #[cfg(target_os = "linux")]
    fn linux_proc_sampling_smoke_uses_real_local_sources_without_network_requests() {
        let mut s = Sampler::default();
        let first = s.sample();
        assert_eq!(first.len(), 4);
        assert_eq!(first[1].state, CardState::Ready);
        assert_eq!(first[3].state, CardState::Ready);
        std::thread::sleep(std::time::Duration::from_millis(100));
        let second = s.sample();
        assert_eq!(second[0].state, CardState::Ready);
        assert!(!second[0].graphs.is_empty());
        assert!(
            second[0]
                .graphs
                .iter()
                .all(|g| g.samples.len() <= HISTORY_LIMIT)
        );
    }

    #[test]
    fn cpu_hotplug_history_and_no_swap_are_explicit() {
        let mut sampler = Sampler::default();
        let initial = parse_cpu(
            "cpu 10 0 0 90
cpu0 10 0 0 90",
        )
        .unwrap();
        assert!(sampler.cpu_card(initial).is_err());
        let next = parse_cpu(
            "cpu 20 0 0 180
cpu0 20 0 0 180
cpu1 20 0 0 180",
        )
        .unwrap();
        let warming = sampler.cpu_card(next).unwrap();
        assert_eq!(warming.graphs.len(), 3);
        assert_eq!(warming.graphs[2].samples, vec![None]); // new core has no invented value
        let third = parse_cpu(
            "cpu 30 0 0 270
cpu0 30 0 0 270
cpu1 30 0 0 270",
        )
        .unwrap();
        assert_eq!(sampler.cpu_card(third).unwrap().graphs.len(), 3);
        let removed = parse_cpu(
            "cpu 40 0 0 360
cpu0 40 0 0 360",
        )
        .unwrap();
        sampler.cpu_card(removed).unwrap();
        assert!(!sampler.histories.contains_key("cpu1"));
        let c = sampler.memory_card(Memory {
            total: 1024,
            used: 512,
            swap_total: 0,
            swap_used: 0,
        });
        assert_eq!(c.graphs.len(), 1);
        assert_eq!(c.metrics[1].detail, "No swap configured");
    }

    #[test]
    fn history_window_matches_retained_slots_and_sample_interval() {
        assert_eq!(HISTORY_WINDOW_SECS, 240);
        assert_eq!(history_window(), "4 min");
        let mut s = Sampler::default();
        let ram = s.memory_card(Memory {
            total: 1024,
            used: 512,
            swap_total: 4096,
            swap_used: 1024,
        });
        let retained = s.retain("ram", "Memory", Ok(ram));
        assert!(retained.note.contains("120 slots"), "{}", retained.note);
        assert!(!retained.note.contains("session history"));
    }

    #[test]
    fn failures_record_missing_slots_without_inventing_values() {
        let mut s = Sampler::default();
        let c = s.memory_card(Memory {
            total: 1024,
            used: 512,
            swap_total: 0,
            swap_used: 0,
        });
        s.retain("ram", "Memory", Ok(c));
        let stale = s.retain("ram", "Memory", Err("denied".into()));
        assert_eq!(stale.graphs[0].samples, vec![Some(50)]); // retained success is frozen/stale
        let recovered = s.memory_card(Memory {
            total: 1024,
            used: 512,
            swap_total: 0,
            swap_used: 0,
        });
        assert_eq!(recovered.graphs[0].samples, vec![Some(50), None, Some(50)]);
        let mut h = History::default();
        for _ in 0..500 {
            h.push_slot(None);
        }
        assert_eq!(h.0.len(), HISTORY_LIMIT);
        assert!(h.0.iter().all(Option::is_none));
    }

    #[test]
    fn cpu_core_order_is_numeric_and_reset_slots_are_missing() {
        let source = |ticks| {
            format!(
                "cpu {ticks} 0 0 100\ncpu0 {ticks} 0 0 100\ncpu2 {ticks} 0 0 100\ncpu10 {ticks} 0 0 100"
            )
        };
        let mut s = Sampler::default();
        assert!(s.cpu_card(parse_cpu(&source(10)).unwrap()).is_err());
        let c = s.cpu_card(parse_cpu(&source(20)).unwrap()).unwrap();
        assert!(c.graphs[1].label.starts_with("Core 0"));
        assert!(c.graphs[2].label.starts_with("Core 2"));
        assert!(c.graphs[3].label.starts_with("Core 10"));
        let reset = s.cpu_card(parse_cpu(&source(1)).unwrap()).unwrap();
        assert!(reset.graphs.iter().all(|g| g.samples.last() == Some(&None)));
        assert!(reset.graphs.iter().all(|g| g.ceiling == 100));
    }

    #[test]
    fn demo_is_deterministic_and_failures_retain_stale_only() {
        assert_eq!(demo_cards(), demo_cards());
        assert_eq!(demo_cards()[0].graphs.len(), 9);
        let mut s = Sampler::default();
        let c = card("ram", "Memory", "", vec![]);
        assert_eq!(s.retain("ram", "Memory", Ok(c)).state, CardState::Ready);
        assert_eq!(
            s.retain("ram", "Memory", Err("denied".into())).state,
            CardState::Stale
        );
        assert!(matches!(
            s.retain("cpu", "CPU", Err("denied".into())).state,
            CardState::Unavailable(_)
        ));
    }

    #[test]
    fn cpu_card_carries_typed_core_readings_with_unsampled_cores_as_none() {
        let mut sampler = Sampler::default();
        let first = parse_cpu("cpu 10 0 0 90\ncpu0 10 0 0 90\ncpu2 10 0 0 90").unwrap();
        assert!(sampler.cpu_card(first).is_err());
        // cpu10 appears only now: it has no earlier tick to measure against.
        let next = parse_cpu("cpu 20 0 0 180\ncpu0 20 0 0 180\ncpu2 15 0 0 185\ncpu10 20 0 0 180")
            .unwrap();
        let card = sampler.cpu_card(next).unwrap();
        let readings: Vec<_> = card.cores.iter().map(|r| (r.core, r.percent)).collect();
        assert_eq!(
            readings,
            vec![(0, Some(10)), (2, Some(5)), (10, None)],
            "numeric core order, the new core unsampled and never zero"
        );
        assert!(card.graphs[0].label.starts_with("Total"));
    }

    #[test]
    fn demo_cpu_cards_fill_typed_cores_and_leave_unsampled_cores_empty() {
        let demo = demo_cards();
        assert_eq!(demo[0].cores.len(), 8);
        assert!(demo[0].cores.iter().all(|r| r.percent.is_some()));
        let big = demo_cpu_card(32, &[5]);
        assert_eq!(big.cores.len(), 32);
        assert_eq!(big.graphs.len(), 33);
        assert_eq!(big.cores[5].percent, None);
        assert_eq!(big.graphs[6].label, "Core 5 · —");
        assert!(big.cores[6].percent.is_some());
    }
}
