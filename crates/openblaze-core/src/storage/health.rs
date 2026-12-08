//! Local health snapshot storage, summaries, and exports.

use std::env;
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::protocol::Pedometer;

/// File name used for the JSON Lines health history.
pub const HEALTH_FILE_NAME: &str = "health.jsonl";

/// One saved pedometer measurement.
///
/// The snapshot stores a device name or label, never a device address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthSnapshot {
    /// Snapshot time as Unix seconds.
    pub timestamp_unix_secs: u64,
    /// Device name or label. Never a device address.
    pub device_name: String,
    /// Step count.
    pub steps: u32,
    /// Distance in meters, when the watch reported it.
    pub distance_meters: Option<u32>,
    /// Calories, when the watch reported them.
    pub calories: Option<u32>,
}

impl HealthSnapshot {
    /// Builds a snapshot from a decoded pedometer value.
    #[must_use]
    pub fn new(
        timestamp_unix_secs: u64,
        device_name: impl Into<String>,
        pedometer: Pedometer,
    ) -> Self {
        Self {
            timestamp_unix_secs,
            device_name: device_name.into(),
            steps: pedometer.steps,
            distance_meters: pedometer.distance_meters,
            calories: pedometer.calories,
        }
    }
}

/// Aggregate view over the local history.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct HealthSummary {
    /// Number of valid snapshots.
    pub count: usize,
    /// Most recent snapshot.
    pub latest: Option<HealthSnapshot>,
    /// Snapshot before the most recent one.
    pub previous: Option<HealthSnapshot>,
    /// Step difference between the latest and previous snapshots.
    pub steps_delta: Option<i64>,
    /// Highest step count in the history.
    pub max_steps: Option<u32>,
}

impl HealthSummary {
    /// Summarizes snapshots in file order.
    #[must_use]
    pub fn from_snapshots(snapshots: &[HealthSnapshot]) -> Self {
        let latest = snapshots.last().cloned();
        let previous = snapshots
            .len()
            .checked_sub(2)
            .map(|index| snapshots[index].clone());
        let steps_delta = match (&latest, &previous) {
            (Some(latest), Some(previous)) => {
                Some(i64::from(latest.steps) - i64::from(previous.steps))
            }
            _ => None,
        };

        Self {
            count: snapshots.len(),
            latest,
            previous,
            steps_delta,
            max_steps: snapshots.iter().map(|snapshot| snapshot.steps).max(),
        }
    }
}

/// JSON Lines history stored in a local file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthStore {
    path: PathBuf,
}

impl HealthStore {
    /// Creates a store at the given history file path.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Returns the history file path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Appends one snapshot as a JSON line.
    ///
    /// Parent directories are created on demand.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] when the directory or file cannot be
    /// created, or when the snapshot cannot be serialized or written.
    pub fn append(&self, snapshot: &HealthSnapshot) -> Result<()> {
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .map_err(|error| storage_io("create the health data directory", parent, error))?;
        }

        let line = serde_json::to_string(snapshot).map_err(|error| {
            Error::Storage(format!("failed to encode a health snapshot: {error}"))
        })?;
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|error| storage_io("open the health history", &self.path, error))?;
        writeln!(file, "{line}")
            .map_err(|error| storage_io("write the health history", &self.path, error))?;
        file.flush()
            .map_err(|error| storage_io("flush the health history", &self.path, error))
    }

    /// Loads every valid snapshot in file order.
    ///
    /// A missing file is treated as an empty history. Blank and malformed
    /// lines are skipped so one damaged line does not hide the rest of the
    /// history.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] when the file exists but cannot be read.
    pub fn load_all(&self) -> Result<Vec<HealthSnapshot>> {
        let contents = match fs::read_to_string(&self.path) {
            Ok(contents) => contents,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(storage_io("read the health history", &self.path, error)),
        };

        let mut snapshots = Vec::new();
        for (index, line) in contents.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            match serde_json::from_str(line) {
                Ok(snapshot) => snapshots.push(snapshot),
                Err(error) => tracing::warn!(
                    file = %self.path.display(),
                    line = index + 1,
                    %error,
                    "skipping malformed health snapshot"
                ),
            }
        }
        Ok(snapshots)
    }

    /// Loads the history and builds a summary.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] when the history cannot be read.
    pub fn summarize(&self) -> Result<HealthSummary> {
        let snapshots = self.load_all()?;
        Ok(HealthSummary::from_snapshots(&snapshots))
    }
}

/// Exports snapshots as a pretty-printed JSON array.
///
/// # Errors
///
/// Returns [`Error::Storage`] when serialization fails.
pub fn export_json(snapshots: &[HealthSnapshot]) -> Result<String> {
    serde_json::to_string_pretty(snapshots).map_err(|error| {
        Error::Storage(format!("failed to export health history as JSON: {error}"))
    })
}

/// Exports snapshots as CSV with RFC 4180 field escaping.
#[must_use]
pub fn export_csv(snapshots: &[HealthSnapshot]) -> String {
    const HEADER: &str = "timestamp_unix_secs,device_name,steps,distance_meters,calories";
    let mut csv = String::from(HEADER);
    csv.push('\n');

    for snapshot in snapshots {
        csv.push_str(&snapshot.timestamp_unix_secs.to_string());
        csv.push(',');
        csv.push_str(&escape_csv_field(&snapshot.device_name));
        csv.push(',');
        csv.push_str(&snapshot.steps.to_string());
        csv.push(',');
        if let Some(distance) = snapshot.distance_meters {
            csv.push_str(&distance.to_string());
        }
        csv.push(',');
        if let Some(calories) = snapshot.calories {
            csv.push_str(&calories.to_string());
        }
        csv.push('\n');
    }

    csv
}

/// Returns the current Unix time in seconds.
///
/// Times before the Unix epoch are reported as `0`.
#[must_use]
pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

/// Resolves the default health history path.
///
/// `OPENBLAZE_DATA_DIR` wins on every platform. Otherwise Windows uses
/// `LOCALAPPDATA`, and Linux uses `XDG_DATA_HOME` or `HOME`.
///
/// # Errors
///
/// Returns [`Error::Storage`] when no data directory can be resolved.
pub fn default_health_store_path() -> Result<PathBuf> {
    resolve_health_store_path(
        env::var_os("OPENBLAZE_DATA_DIR").as_deref(),
        env::var_os("LOCALAPPDATA").as_deref(),
        env::var_os("XDG_DATA_HOME").as_deref(),
        env::var_os("HOME").as_deref(),
        cfg!(windows),
    )
    .ok_or_else(|| {
        Error::Storage(
            "could not resolve the health data directory; set OPENBLAZE_DATA_DIR or pass --store"
                .to_string(),
        )
    })
}

fn resolve_health_store_path(
    openblaze_data_dir: Option<&OsStr>,
    local_app_data: Option<&OsStr>,
    xdg_data_home: Option<&OsStr>,
    home: Option<&OsStr>,
    windows: bool,
) -> Option<PathBuf> {
    if let Some(directory) = non_empty(openblaze_data_dir) {
        return Some(PathBuf::from(directory).join(HEALTH_FILE_NAME));
    }

    if windows {
        let directory = non_empty(local_app_data)?;
        return Some(
            PathBuf::from(directory)
                .join("OpenBlaze")
                .join(HEALTH_FILE_NAME),
        );
    }

    if let Some(directory) = non_empty(xdg_data_home) {
        return Some(
            PathBuf::from(directory)
                .join("openblaze")
                .join(HEALTH_FILE_NAME),
        );
    }

    let directory = non_empty(home)?;
    Some(
        PathBuf::from(directory)
            .join(".local")
            .join("share")
            .join("openblaze")
            .join(HEALTH_FILE_NAME),
    )
}

fn non_empty(value: Option<&OsStr>) -> Option<&OsStr> {
    value.filter(|value| !value.is_empty())
}

fn escape_csv_field(value: &str) -> String {
    if value
        .chars()
        .any(|character| matches!(character, ',' | '"' | '\n' | '\r'))
    {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn storage_io(action: &str, path: &Path, error: std::io::Error) -> Error {
    Error::Storage(format!("failed to {action} {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(label: &str) -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock should be after the Unix epoch")
                .as_nanos();
            let path = env::temp_dir().join(format!(
                "openblaze-health-test-{label}-{}-{nanos}-{counter}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("temporary directory should be created");
            Self { path }
        }

        fn join(&self, name: &str) -> PathBuf {
            self.path.join(name)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn snapshot(steps: u32) -> HealthSnapshot {
        HealthSnapshot {
            timestamp_unix_secs: 1_700_000_000,
            device_name: "GTR 3 Pro".to_string(),
            steps,
            distance_meters: Some(1_000),
            calories: Some(100),
        }
    }

    #[test]
    fn append_and_load_round_trip() {
        let temp = TempDir::new("round-trip");
        let path = temp.join(HEALTH_FILE_NAME);
        let store = HealthStore::new(&path);

        let first = snapshot(1_000);
        let second = snapshot(2_000);
        store.append(&first).expect("first snapshot");
        store.append(&second).expect("second snapshot");

        assert_eq!(store.path(), path.as_path());
        assert_eq!(store.load_all().expect("load"), vec![first, second]);
    }

    #[test]
    fn append_creates_parent_directories() {
        let temp = TempDir::new("create-parents");
        let path = temp.join("nested").join("data").join(HEALTH_FILE_NAME);
        let store = HealthStore::new(&path);

        store.append(&snapshot(10)).expect("append");

        assert!(path.is_file());
    }

    #[test]
    fn missing_file_loads_as_empty() {
        let temp = TempDir::new("missing");
        let store = HealthStore::new(temp.join(HEALTH_FILE_NAME));

        assert!(store.load_all().expect("load").is_empty());
        assert_eq!(
            store.summarize().expect("summary"),
            HealthSummary::default()
        );
    }

    #[test]
    fn malformed_lines_are_skipped() {
        let temp = TempDir::new("malformed");
        let store = HealthStore::new(temp.join(HEALTH_FILE_NAME));
        let first = snapshot(100);
        let second = snapshot(200);
        let contents = format!(
            "{}\nnot json\n\n{}\n",
            serde_json::to_string(&first).expect("first JSON"),
            serde_json::to_string(&second).expect("second JSON")
        );
        fs::write(store.path(), contents).expect("write history");

        assert_eq!(store.load_all().expect("load"), vec![first, second]);
    }

    #[test]
    fn summary_for_one_snapshot_has_no_delta() {
        let summary = HealthSummary::from_snapshots(&[snapshot(500)]);

        assert_eq!(summary.count, 1);
        assert_eq!(summary.latest, Some(snapshot(500)));
        assert!(summary.previous.is_none());
        assert!(summary.steps_delta.is_none());
        assert_eq!(summary.max_steps, Some(500));
    }

    #[test]
    fn summary_uses_the_latest_two_snapshots() {
        let summary = HealthSummary::from_snapshots(&[snapshot(100), snapshot(900), snapshot(400)]);

        assert_eq!(summary.count, 3);
        assert_eq!(summary.latest, Some(snapshot(400)));
        assert_eq!(summary.previous, Some(snapshot(900)));
        assert_eq!(summary.steps_delta, Some(-500));
        assert_eq!(summary.max_steps, Some(900));
    }

    #[test]
    fn summary_reports_positive_and_negative_deltas() {
        let positive = HealthSummary::from_snapshots(&[snapshot(100), snapshot(175)]);
        assert_eq!(positive.steps_delta, Some(75));

        let negative = HealthSummary::from_snapshots(&[snapshot(175), snapshot(100)]);
        assert_eq!(negative.steps_delta, Some(-75));
    }

    #[test]
    fn csv_escapes_comma_quote_and_newline() {
        let mut value = snapshot(10);
        value.device_name = "GTR, \"Pro\"\nWatch".to_string();

        let csv = export_csv(&[value]);

        assert!(
            csv.starts_with("timestamp_unix_secs,device_name,steps,distance_meters,calories\n")
        );
        assert!(csv.contains("\"GTR, \"\"Pro\"\"\nWatch\",10,1000,100"));
    }

    #[test]
    fn csv_renders_missing_optional_fields_as_empty() {
        let mut value = snapshot(10);
        value.distance_meters = None;
        value.calories = None;

        let csv = export_csv(&[value]);

        assert!(csv.contains(",10,,\n"));
    }

    #[test]
    fn json_export_round_trips() {
        let snapshots = vec![snapshot(10), snapshot(20)];
        let json = export_json(&snapshots).expect("export");
        let decoded: Vec<HealthSnapshot> = serde_json::from_str(&json).expect("decode");

        assert_eq!(decoded, snapshots);
    }

    #[test]
    fn data_directory_override_wins_on_windows_and_linux() {
        let expected = PathBuf::from("custom-data").join(HEALTH_FILE_NAME);
        for windows in [true, false] {
            let resolved = resolve_health_store_path(
                Some(OsStr::new("custom-data")),
                Some(OsStr::new("local-app-data")),
                Some(OsStr::new("xdg-data")),
                Some(OsStr::new("home")),
                windows,
            );
            assert_eq!(resolved, Some(expected.clone()));
        }
    }

    #[test]
    fn windows_path_uses_local_app_data() {
        let resolved = resolve_health_store_path(
            None,
            Some(OsStr::new("local-app-data")),
            Some(OsStr::new("xdg-data")),
            Some(OsStr::new("home")),
            true,
        );

        assert_eq!(
            resolved,
            Some(
                PathBuf::from("local-app-data")
                    .join("OpenBlaze")
                    .join(HEALTH_FILE_NAME)
            )
        );
    }

    #[test]
    fn linux_path_prefers_xdg_data_home() {
        let resolved = resolve_health_store_path(
            None,
            Some(OsStr::new("local-app-data")),
            Some(OsStr::new("xdg-data")),
            Some(OsStr::new("home")),
            false,
        );

        assert_eq!(
            resolved,
            Some(
                PathBuf::from("xdg-data")
                    .join("openblaze")
                    .join(HEALTH_FILE_NAME)
            )
        );
    }

    #[test]
    fn linux_path_falls_back_to_home() {
        let resolved = resolve_health_store_path(None, None, None, Some(OsStr::new("home")), false);

        assert_eq!(
            resolved,
            Some(
                PathBuf::from("home")
                    .join(".local")
                    .join("share")
                    .join("openblaze")
                    .join(HEALTH_FILE_NAME)
            )
        );
    }

    #[test]
    fn empty_environment_values_are_ignored() {
        let resolved = resolve_health_store_path(
            Some(OsStr::new("")),
            Some(OsStr::new("")),
            Some(OsStr::new("")),
            Some(OsStr::new("home")),
            false,
        );

        assert_eq!(
            resolved,
            Some(
                PathBuf::from("home")
                    .join(".local")
                    .join("share")
                    .join("openblaze")
                    .join(HEALTH_FILE_NAME)
            )
        );
    }

    #[test]
    fn unresolved_path_returns_none() {
        assert_eq!(
            resolve_health_store_path(None, None, None, None, true),
            None
        );
        assert_eq!(
            resolve_health_store_path(None, None, None, None, false),
            None
        );
    }
}
