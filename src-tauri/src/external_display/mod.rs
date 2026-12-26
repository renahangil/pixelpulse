//! External display discovery and transport-independent verification.
mod discovery;
pub mod protocol;
pub mod session;
pub use discovery::{Candidate, Snapshot};
#[cfg(windows)]
mod native_serial;
#[cfg(windows)]
mod verification_worker;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use native_serial::verify_native;
#[cfg(windows)]
pub use verification_worker::{StartError, VerificationStatus};

#[cfg(windows)]
use discovery::summarize;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, SyncSender, TrySendError},
    },
    thread::{self, JoinHandle},
};
use tauri::{AppHandle, Emitter, State, WebviewWindow};

pub struct Discovery {
    snapshot: Arc<Mutex<Snapshot>>,
    wake: SyncSender<()>,
    stop: Arc<AtomicBool>,
    worker: Mutex<Option<JoinHandle<()>>>,
    #[cfg(windows)]
    verification: Mutex<verification_worker::VerificationWorker>,
}

impl Discovery {
    pub fn start(app: AppHandle) -> Self {
        let snapshot = Arc::new(Mutex::new(Snapshot::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let (wake, receiver) = mpsc::sync_channel(1);
        let shared = snapshot.clone();
        let stopping = stop.clone();
        #[cfg(windows)]
        let callback_wake = wake.clone();
        let worker = thread::Builder::new()
            .name("pixelpulse-display-discovery".into())
            .spawn(move || {
                // Subscribe before enumeration so arrivals during the scan are not missed.
                #[cfg(windows)]
                let registration = windows::Registration::new(callback_wake).ok();
                #[cfg(windows)]
                let watching = registration.is_some();
                #[cfg(not(windows))]
                let watching = false;
                loop {
                    if stopping.load(Ordering::Acquire) {
                        break;
                    }
                    #[cfg(windows)]
                    let mut next = match windows::enumerate() {
                        Ok(interfaces) => summarize(interfaces, watching),
                        Err(_) => Snapshot::unavailable(watching),
                    };
                    #[cfg(not(windows))]
                    let mut next = Snapshot::unavailable(false);
                    let changed = if let Ok(mut current) = shared.lock() {
                        // Re-enumeration invalidates one-shot consent even if
                        // the OS reports exactly the same candidate metadata.
                        next.revision = current.revision.saturating_add(1);
                        *current = next;
                        true
                    } else {
                        false
                    };
                    if changed {
                        let _ = app.emit_to("settings", "external-displays-changed", ());
                    }
                    // Sleep until hot-plug, manual rescan or shutdown. No timer or I/O.
                    if receiver.recv().is_err() {
                        break;
                    }
                }
                // Registration drops here on this worker, outside the Windows callback.
            })
            .ok();
        if worker.is_none()
            && let Ok(mut current) = snapshot.lock()
        {
            *current = Snapshot::unavailable(false);
        }
        Self {
            snapshot,
            wake,
            stop,
            worker: Mutex::new(worker),
            #[cfg(windows)]
            verification: Mutex::new(verification_worker::VerificationWorker::default()),
        }
    }

    /// Start one explicitly authorized, revision-bound native verification.
    #[cfg(windows)]
    pub fn request_verification(
        &self,
        revision: u64,
        interface_id: &str,
        explicitly_approved: bool,
    ) -> Result<(), StartError> {
        self.verification
            .lock()
            .map_err(|_| StartError::Unavailable)?
            .start(
                self.snapshot.clone(),
                revision,
                interface_id,
                explicitly_approved,
            )
    }

    #[cfg(windows)]
    pub fn poll_verification(&self) -> VerificationStatus {
        let Ok(mut worker) = self.verification.lock() else {
            return VerificationStatus::Failed;
        };
        let current = self.snapshot.lock().ok();
        worker.poll(current.as_deref())
    }

    #[cfg(windows)]
    pub fn cancel_verification(&self) {
        if let Ok(mut worker) = self.verification.lock() {
            worker.cancel();
        }
    }

    pub fn stop(&self) {
        #[cfg(windows)]
        if let Ok(mut worker) = self.verification.lock() {
            worker.shutdown();
        }
        self.stop.store(true, Ordering::Release);
        let _ = self.wake.try_send(());
        if let Ok(mut worker) = self.worker.lock()
            && let Some(join) = worker.take()
        {
            let _ = join.join();
        }
    }
}

#[tauri::command]
pub fn get_external_displays(
    state: State<'_, Discovery>,
    window: WebviewWindow,
) -> Result<Snapshot, String> {
    if window.label() != "settings" {
        return Err("Settings window required".into());
    }
    state
        .snapshot
        .lock()
        .map(|s| s.clone())
        .map_err(|_| "Discovery unavailable".into())
}

#[tauri::command]
pub fn rescan_external_displays(
    state: State<'_, Discovery>,
    window: WebviewWindow,
) -> Result<(), String> {
    if window.label() != "settings" {
        return Err("Settings window required".into());
    }
    match state.wake.try_send(()) {
        Ok(()) | Err(TrySendError::Full(())) => Ok(()),
        Err(TrySendError::Disconnected(())) => Err("Discovery unavailable".into()),
    }
}

/// The only serial verification IPC entry point. The worker consumes one approved
/// selection and releases its exclusive slot only after the driver operation exits.
#[tauri::command]
pub async fn verify_external_display(
    app: AppHandle,
    window: WebviewWindow,
    revision: u64,
    interface_id: String,
    explicitly_approved: bool,
) -> Result<&'static str, String> {
    if window.label() != "settings" {
        return Err("Settings window required".into());
    }
    if !explicitly_approved {
        return Ok("denied");
    }
    #[cfg(windows)]
    {
        use session::{TransportError, VerifyError};
        use std::time::Duration;
        use tauri::Manager;
        tauri::async_runtime::spawn_blocking(move || {
            let state = app.state::<Discovery>();
            match state.request_verification(revision, &interface_id, explicitly_approved) {
                Ok(()) => {}
                Err(StartError::Busy) => return "busy",
                Err(StartError::Rejected(VerifyError::StaleCandidate)) => return "stale",
                Err(StartError::Rejected(VerifyError::NotAuthorized)) => return "denied",
                Err(_) => return "unavailable",
            }
            // Only during an accepted attempt; no idle polling, second attempt,
            // or frontend timer. The native driver owns the actual I/O deadline.
            loop {
                if state.stop.load(Ordering::Acquire) {
                    return "unavailable";
                }
                match state.poll_verification() {
                    VerificationStatus::Pending => thread::sleep(Duration::from_millis(75)),
                    VerificationStatus::Finished(Ok(_)) => return "compatible",
                    VerificationStatus::Finished(Err(VerifyError::Transport(
                        TransportError::Busy,
                    ))) => return "busy",
                    VerificationStatus::Finished(Err(VerifyError::Transport(
                        TransportError::Disconnected,
                    ))) => return "disconnected",
                    VerificationStatus::Finished(Err(VerifyError::Transport(
                        TransportError::Timeout,
                    ))) => return "timeout",
                    VerificationStatus::Finished(Err(VerifyError::StaleCandidate))
                    | VerificationStatus::Stale => return "stale",
                    VerificationStatus::Finished(Err(VerifyError::NotAuthorized))
                    | VerificationStatus::Cancelled => return "denied",
                    VerificationStatus::Finished(Err(
                        VerifyError::Protocol(_) | VerifyError::ResponseLimit,
                    )) => return "incompatible",
                    _ => return "unavailable",
                }
            }
        })
        .await
        .map_err(|_| "Verification unavailable".into())
    }
    #[cfg(not(windows))]
    {
        let _ = (app, revision, interface_id);
        Ok("unavailable")
    }
}
