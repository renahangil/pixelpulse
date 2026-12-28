//! One lock keeps the latest snapshot and its history consistent.

pub(crate) mod sampler;

use crate::collectors::Snapshot;
use serde::Deserialize;
use std::{
    collections::VecDeque,
    sync::{
        Arc, RwLock,
        atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender, TrySendError},
    },
    time::{Duration, Instant},
};

const HISTORY_LIMIT: usize = 60;

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[repr(u8)]
pub enum Mode {
    Collapsed = 0,
    Expanded = 1,
}

impl Mode {
    pub fn interval(self) -> Duration {
        match self {
            Self::Collapsed => Duration::from_secs(5),
            Self::Expanded => Duration::from_secs(2),
        }
    }
}

#[derive(Clone)]
struct TimedSnapshot {
    snapshot: Snapshot,
    measured_at: Instant,
}

struct SnapshotCache {
    latest: Option<TimedSnapshot>,
    history: VecDeque<Snapshot>,
    // Some(None) represents pausing before the first sample.
    frozen: Option<Option<TimedSnapshot>>,
}

#[derive(Clone)]
pub struct AppState {
    cache: Arc<RwLock<SnapshotCache>>,
    mode: Arc<AtomicU8>,
    stopped: Arc<AtomicBool>,
    ui_visible: Arc<AtomicBool>,
    wake: SyncSender<()>,
    revision: Arc<AtomicU64>,
}

impl AppState {
    pub fn new_with_receiver() -> (Self, Receiver<()>) {
        // Coalesce rapid mode changes into a single pending wake-up.
        let (wake, receiver) = mpsc::sync_channel(1);
        (
            Self {
                cache: Arc::new(RwLock::new(SnapshotCache {
                    latest: None,
                    history: VecDeque::with_capacity(HISTORY_LIMIT),
                    frozen: None,
                })),
                mode: Arc::new(AtomicU8::new(Mode::Collapsed as u8)),
                stopped: Arc::new(AtomicBool::new(false)),
                ui_visible: Arc::new(AtomicBool::new(true)),
                wake,
                revision: Arc::new(AtomicU64::new(0)),
            },
            receiver,
        )
    }

    pub fn snapshot(&self) -> Result<Option<Snapshot>, String> {
        self.cache
            .read()
            .map(|cache| {
                cache
                    .frozen
                    .as_ref()
                    .unwrap_or(&cache.latest)
                    .as_ref()
                    .map(|sample| sample.snapshot.clone())
            })
            .map_err(|_| "não foi possível ler o cache de métricas".to_owned())
    }

    pub fn monitoring_paused(&self) -> Result<bool, String> {
        self.cache
            .read()
            .map(|cache| cache.frozen.is_some())
            .map_err(|_| "Unable to read monitoring state".to_owned())
    }

    pub fn set_monitoring_paused(&self, paused: bool) -> Result<bool, String> {
        let mut cache = self
            .cache
            .write()
            .map_err(|_| "Unable to update monitoring state".to_owned())?;
        if paused && cache.frozen.is_none() {
            cache.frozen = Some(cache.latest.clone());
        } else if !paused {
            cache.frozen = None;
        }
        Ok(cache.frozen.is_some())
    }

    pub fn store_at(&self, snapshot: &Snapshot, measured_at: Instant) -> Result<(), String> {
        let mut cache = self
            .cache
            .write()
            .map_err(|_| "não foi possível atualizar o cache de métricas".to_owned())?;
        // Evict first so the buffer never temporarily exceeds 60 samples.
        if cache.history.len() == HISTORY_LIMIT {
            cache.history.pop_front();
        }
        cache.history.push_back(snapshot.clone());
        cache.latest = Some(TimedSnapshot {
            snapshot: snapshot.clone(),
            measured_at,
        });
        Ok(())
    }

    pub fn mode(&self) -> Mode {
        // The atomic selects the interval, while the lock protects the collected metrics.
        match self.mode.load(Ordering::Relaxed) {
            1 => Mode::Expanded,
            _ => Mode::Collapsed,
        }
    }

    pub fn set_mode(&self, mode: Mode) -> Result<(), String> {
        if self.mode.swap(mode as u8, Ordering::Relaxed) != mode as u8 {
            self.notify()?;
            #[cfg(debug_assertions)]
            eprintln!("[modo] {mode:?}: intervalo={}s", mode.interval().as_secs());
        }
        Ok(())
    }

    fn notify(&self) -> Result<(), String> {
        match self.wake.try_send(()) {
            Ok(()) | Err(TrySendError::Full(())) => Ok(()),
            Err(TrySendError::Disconnected(())) => Err("thread de amostragem encerrada".to_owned()),
        }
    }

    pub fn set_ui_visible(&self, visible: bool) -> Result<(), String> {
        if self.ui_visible.swap(visible, Ordering::Relaxed) != visible {
            self.notify()?;
        }
        Ok(())
    }

    pub fn request_sample(&self) {
        self.revision.fetch_add(1, Ordering::Relaxed);
        let _ = self.notify();
    }

    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Relaxed)
    }

    pub fn ui_visible(&self) -> bool {
        self.ui_visible.load(Ordering::Relaxed)
    }

    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
        let _ = self.notify();
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }
}

// Read only the approved percentages; the pause flag, snapshot and timestamp
// come from the same lock acquisition. No history clone or new sensor reads.
impl crate::external_display::telemetry::MetricSource for AppState {
    fn reading(&self) -> Result<crate::external_display::telemetry::CachedReading, String> {
        let cache = self
            .cache
            .read()
            .map_err(|_| "Unable to read telemetry cache")?;
        let paused = cache.frozen.is_some();
        let selected = cache.frozen.as_ref().unwrap_or(&cache.latest).as_ref();
        let (measured_at, values) = selected.map_or((None, [None; 4]), |sample| {
            let s = &sample.snapshot;
            (
                Some(sample.measured_at),
                [
                    Some(f64::from(s.cpu_percent)),
                    Some(f64::from(s.ram_percent)),
                    s.gpu.as_ref().and_then(|g| g.usage_percent).map(f64::from),
                    s.disk.as_ref().map(|d| f64::from(d.used_percent)),
                ],
            )
        });
        Ok(crate::external_display::telemetry::CachedReading {
            paused,
            measured_at,
            values,
            gpu_integrated: selected.is_some_and(|s| {
                s.snapshot
                    .gpu
                    .as_ref()
                    .is_some_and(|g| g.integrated == Some(true))
            }),
            disk_letter: selected
                .and_then(|s| s.snapshot.system_volume.as_deref())
                .and_then(crate::external_display::telemetry::drive_letter),
        })
    }
    fn interval(&self) -> Duration {
        self.mode().interval()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collectors::DiskInfo;

    #[test]
    fn historico_mantem_as_ultimas_60_e_leitura_nao_altera_o_cache() {
        let (state, _receiver) = AppState::new_with_receiver();
        assert!(state.snapshot().unwrap().is_none());
        for value in 0..65 {
            state
                .store_at(
                    &Snapshot {
                        cpu_percent: value as f32,
                        ram_used_mb: 1.0,
                        ram_total_mb: 2.0,
                        ram_percent: 50.0,
                        disk: Some(DiskInfo {
                            used_percent: 50.0,
                            used_gb: 1.0,
                        }),
                        system_volume: Some("C:\\".to_owned()),
                        volumes: Vec::new(),
                        gpu: None,
                    },
                    Instant::now(),
                )
                .unwrap();
        }
        let cache = state.cache.read().unwrap();
        assert_eq!(cache.history.len(), 60);
        assert_eq!(cache.history.front().unwrap().cpu_percent, 5.0);
        assert_eq!(cache.history.back().unwrap().cpu_percent, 64.0);
        drop(cache);
        let mut copy = state.snapshot().unwrap().unwrap();
        copy.cpu_percent = 0.0;
        assert_eq!(copy.cpu_percent, 0.0);
        assert_eq!(state.snapshot().unwrap().unwrap().cpu_percent, 64.0);
    }

    #[test]
    fn presentation_freezes_without_discarding_live_samples() {
        let (state, _receiver) = AppState::new_with_receiver();
        let mut sample = Snapshot {
            cpu_percent: 10.0,
            ram_used_mb: 1.0,
            ram_total_mb: 2.0,
            ram_percent: 50.0,
            disk: None,
            system_volume: None,
            volumes: Vec::new(),
            gpu: None,
        };
        assert!(state.set_monitoring_paused(true).unwrap());
        state.store_at(&sample, Instant::now()).unwrap();
        assert!(state.snapshot().unwrap().is_none());
        assert!(!state.set_monitoring_paused(false).unwrap());
        assert_eq!(state.snapshot().unwrap().unwrap().cpu_percent, 10.0);
        state.set_monitoring_paused(true).unwrap();
        sample.cpu_percent = 80.0;
        state.store_at(&sample, Instant::now()).unwrap();
        state.set_monitoring_paused(true).unwrap();
        assert_eq!(state.snapshot().unwrap().unwrap().cpu_percent, 10.0);
        assert_eq!(state.cache.read().unwrap().history.len(), 2);
        state.set_monitoring_paused(false).unwrap();
        assert_eq!(state.snapshot().unwrap().unwrap().cpu_percent, 80.0);
    }

    #[test]
    fn telemetry_retains_original_time_and_coherent_frozen_values() {
        use crate::external_display::telemetry::MetricSource;
        let (state, _) = AppState::new_with_receiver();
        let start = Instant::now();
        let mut sample = Snapshot {
            cpu_percent: 10.0,
            ram_used_mb: 1.0,
            ram_total_mb: 2.0,
            ram_percent: 50.0,
            disk: None,
            system_volume: None,
            volumes: Vec::new(),
            gpu: None,
        };
        state.set_monitoring_paused(true).unwrap();
        state.store_at(&sample, start).unwrap();
        let empty = state.reading().unwrap();
        assert!(empty.paused && empty.measured_at.is_none());
        state.set_monitoring_paused(false).unwrap();
        state.set_monitoring_paused(true).unwrap();
        sample.cpu_percent = 90.0;
        state
            .store_at(&sample, start + Duration::from_secs(2))
            .unwrap();
        let frozen = state.reading().unwrap();
        assert!(frozen.paused);
        assert_eq!(frozen.measured_at, Some(start));
        assert_eq!(frozen.values, [Some(10.0), Some(50.0), None, None]);
        state.set_monitoring_paused(false).unwrap();
        let live = state.reading().unwrap();
        assert!(!live.paused);
        assert_eq!(live.measured_at, Some(start + Duration::from_secs(2)));
        assert_eq!(live.values[0], Some(90.0));
    }

    #[test]
    fn modo_acorda_a_thread_e_nao_acumula_avisos() {
        let (state, receiver) = AppState::new_with_receiver();
        assert_eq!(state.mode().interval(), Duration::from_secs(5));
        let expanded: Mode = serde_json::from_str("\"Expanded\"").unwrap();
        state.set_mode(expanded).unwrap();
        state.set_mode(Mode::Collapsed).unwrap();
        state.set_mode(expanded).unwrap();
        assert_eq!(state.mode().interval(), Duration::from_secs(2));
        assert!(receiver.try_recv().is_ok());
        assert!(receiver.try_recv().is_err());
        state.stop();
        assert!(state.is_stopped());
        assert!(receiver.try_recv().is_ok());
    }
}
