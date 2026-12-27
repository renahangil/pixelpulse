//! External display discovery and transport-independent verification.
mod discovery;
mod pairing;
use crate::settings::Settings;
pub use pairing::RememberedDisplay;
use pairing::{Decision, Pairing, PairingView};
pub mod protocol;
pub mod session;
pub mod telemetry;
pub use discovery::{Candidate, Snapshot};
#[cfg(windows)]
mod native_serial;
#[cfg(windows)]
mod telemetry_worker;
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
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

pub struct Discovery {
    snapshot: Arc<Mutex<Snapshot>>,
    pairing: Arc<Mutex<Pairing>>,
    wake: SyncSender<()>,
    stop: Arc<AtomicBool>,
    worker: Mutex<Option<JoinHandle<()>>>,
    #[cfg(windows)]
    verification: Arc<Mutex<verification_worker::VerificationWorker>>,
    #[cfg(windows)]
    telemetry_worker: Arc<Mutex<telemetry_worker::Worker>>,
}

impl Discovery {
    pub fn start(app: AppHandle) -> Self {
        let snapshot = Arc::new(Mutex::new(Snapshot::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let (wake, receiver) = mpsc::sync_channel(1);
        let pairing = Arc::new(Mutex::new(Pairing::new(
            app.state::<Settings>().preferences().display_pairing,
        )));
        let paired = pairing.clone();
        #[cfg(windows)]
        let verification = Arc::new(Mutex::new(
            verification_worker::VerificationWorker::default(),
        ));
        #[cfg(windows)]
        let verifier = verification.clone();
        #[cfg(windows)]
        let telemetry_worker = Arc::new(Mutex::new(telemetry_worker::Worker::default()));
        #[cfg(windows)]
        let streamer = telemetry_worker.clone();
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
                    let (changed, target) =
                        if let (Ok(mut current), Ok(mut policy)) = (shared.lock(), paired.lock()) {
                            // Re-enumeration invalidates one-shot consent even if
                            // the OS reports exactly the same candidate metadata.
                            next.revision = current.revision.saturating_add(1);
                            let target = policy.on_scan(&next);
                            *current = next;
                            (true, target)
                        } else {
                            (false, None)
                        };
                    if changed {
                        let _ = app.emit_to("settings", "external-displays-changed", ());
                    }
                    // Any new revision revokes sharing. Join outside the policy
                    // locks before allowing the verifier to open the port.
                    #[cfg(windows)]
                    if let Ok(mut worker) = streamer.lock() {
                        worker.shutdown();
                    }
                    // Revalidate only a previously approved local locator, never all USB candidates.
                    #[cfg(windows)]
                    if let Some((epoch, candidate)) = target {
                        let revision = shared.lock().ok().map(|s| s.revision);
                        let mut verified = None;
                        if let (Some(revision), Ok(mut worker)) = (revision, verifier.try_lock()) {
                            let approved = paired
                                .lock()
                                .ok()
                                .is_some_and(|policy| policy.revalidation_current(epoch));
                            let started = approved
                                && worker
                                    .start(shared.clone(), revision, &candidate.interface_id, true)
                                    .is_ok();
                            if started {
                                while !stopping.load(Ordering::Acquire) {
                                    let outcome = {
                                        let current = shared.lock().ok();
                                        worker.poll(current.as_deref())
                                    };
                                    match outcome {
                                        VerificationStatus::Pending => {
                                            thread::sleep(std::time::Duration::from_millis(75))
                                        }
                                        VerificationStatus::Finished(Ok(display)) => {
                                            verified = Some(display);
                                            break;
                                        }
                                        _ => break,
                                    }
                                }
                            }
                        }
                        // A notification received during I/O invalidates this result.
                        if receiver.try_recv().is_ok() {
                            continue;
                        }
                        if let Ok(mut policy) = paired.lock() {
                            policy.finish_revalidation(epoch, verified.as_ref());
                        }
                        let _ = app.emit_to("settings", "external-displays-changed", ());
                    }
                    #[cfg(not(windows))]
                    let _ = target;
                    // Sleep until hot-plug, manual rescan or shutdown. No idle polling.
                    if stopping.load(Ordering::Acquire) || receiver.recv().is_err() {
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
            pairing,
            wake,
            stop,
            worker: Mutex::new(worker),
            #[cfg(windows)]
            verification,
            #[cfg(windows)]
            telemetry_worker,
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
        if self.telemetry_active() {
            return Err(StartError::Busy);
        }
        let mut worker = self.verification.try_lock().map_err(|_| StartError::Busy)?;
        worker.start(
            self.snapshot.clone(),
            revision,
            interface_id,
            explicitly_approved,
        )?;
        if let Ok(mut pairing) = self.pairing.lock() {
            pairing.clear_pending();
        }
        Ok(())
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

    #[cfg(windows)]
    fn telemetry_active(&self) -> bool {
        self.telemetry_worker.lock().map_or(true, |worker| {
            matches!(
                worker.status(),
                telemetry_worker::Status::Starting
                    | telemetry_worker::Status::Sharing
                    | telemetry_worker::Status::Stopping
            )
        })
    }

    fn cancel_telemetry(&self) {
        #[cfg(windows)]
        if let Ok(worker) = self.telemetry_worker.lock() {
            worker.cancel();
        }
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Release);
        let _ = self.wake.try_send(());
        #[cfg(windows)]
        if let Ok(mut worker) = self.telemetry_worker.lock() {
            worker.shutdown();
        }
        #[cfg(windows)]
        if let Ok(mut worker) = self.verification.lock() {
            worker.shutdown();
        }
        if let Ok(mut worker) = self.worker.lock()
            && let Some(join) = worker.take()
        {
            let _ = join.join();
        }
    }
}

#[derive(serde::Serialize)]
pub struct DisplayView {
    #[serde(flatten)]
    snapshot: Snapshot,
    pairing: PairingView,
    telemetry: TelemetryView,
}

#[derive(serde::Serialize)]
struct TelemetryView {
    state: &'static str,
    eligible: bool,
}

#[tauri::command]
pub fn get_external_displays(
    state: State<'_, Discovery>,
    window: WebviewWindow,
) -> Result<DisplayView, String> {
    if window.label() != "settings" {
        return Err("Settings window required".into());
    }
    #[cfg(windows)]
    let telemetry_status = {
        use telemetry_worker::Status;
        match state
            .telemetry_worker
            .try_lock()
            .map(|worker| worker.status())
            .unwrap_or(Status::Stopping)
        {
            Status::Idle => "idle",
            Status::Starting => "starting",
            Status::Sharing => "sharing",
            Status::Stopping => "stopping",
            Status::Stopped => "stopped",
            Status::Failed => "failed",
        }
    };
    #[cfg(not(windows))]
    let telemetry_status = "unsupported";
    let snapshot = state.snapshot.lock().map_err(|_| "Discovery unavailable")?;
    let pairing = state.pairing.lock().map_err(|_| "Pairing unavailable")?;
    Ok(DisplayView {
        pairing: pairing.view(&snapshot),
        snapshot: snapshot.clone(),
        telemetry: TelemetryView {
            state: telemetry_status,
            eligible: cfg!(windows) && pairing.telemetry_record().is_some(),
        },
    })
}

#[tauri::command]
pub fn set_external_pairing(
    app: AppHandle,
    window: WebviewWindow,
    receipt: u64,
    decision: Decision,
) -> Result<(), String> {
    if window.label() != "settings" {
        return Err("Settings window required".into());
    }
    let state = app.state::<Discovery>();
    state.cancel_telemetry();
    let snapshot = state.snapshot.lock().map_err(|_| "Discovery unavailable")?;
    let mut pairing = state.pairing.lock().map_err(|_| "Pairing unavailable")?;
    pairing.decide(&snapshot, receipt, decision, |value| {
        app.state::<Settings>()
            .update(|prefs| {
                prefs.display_pairing = value;
                Ok(())
            })
            .map(|_| ())
    })?;
    Ok(())
}

#[tauri::command]
pub fn forget_external_pairing(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    if window.label() != "settings" {
        return Err("Settings window required".into());
    }
    let state = app.state::<Discovery>();
    state.cancel_telemetry();
    let mut pairing = state.pairing.lock().map_err(|_| "Pairing unavailable")?;
    pairing.forget(|value| {
        app.state::<Settings>()
            .update(|prefs| {
                prefs.display_pairing = value;
                Ok(())
            })
            .map(|_| ())
    })?;
    Ok(())
}

#[tauri::command]
pub fn rescan_external_displays(
    state: State<'_, Discovery>,
    window: WebviewWindow,
) -> Result<(), String> {
    if window.label() != "settings" {
        return Err("Settings window required".into());
    }
    state.cancel_telemetry();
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
                    VerificationStatus::Finished(Ok(display)) => {
                        if let (Ok(snapshot), Ok(mut pairing)) =
                            (state.snapshot.lock(), state.pairing.lock())
                            && pairing.offer(&snapshot, revision, &interface_id, display)
                        {
                            return "compatible";
                        }
                        return "stale";
                    }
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

#[tauri::command]
pub fn start_external_telemetry(
    app: AppHandle,
    window: WebviewWindow,
    revision: u64,
    explicitly_approved: bool,
) -> Result<(), String> {
    if window.label() != "settings" || !explicitly_approved {
        return Err("denied".into());
    }
    #[cfg(windows)]
    {
        let state = app.state::<Discovery>();
        if state.stop.load(Ordering::Acquire) {
            return Err("unavailable".into());
        }
        let mut worker = state.telemetry_worker.try_lock().map_err(|_| "busy")?;
        worker
            .start(
                app.clone(),
                state.snapshot.clone(),
                state.pairing.clone(),
                revision,
                explicitly_approved,
            )
            .map_err(str::to_owned)
    }
    #[cfg(not(windows))]
    {
        let _ = (app, revision);
        Err("unsupported".into())
    }
}

#[tauri::command]
pub fn stop_external_telemetry(
    state: State<'_, Discovery>,
    window: WebviewWindow,
) -> Result<(), String> {
    if window.label() != "settings" {
        return Err("denied".into());
    }
    state.cancel_telemetry();
    Ok(())
}
