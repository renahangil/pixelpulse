//! Dedicated, consent-bound native telemetry worker. No idle thread or retry.
use super::{
    RememberedDisplay, Snapshot,
    native_serial::{NativeFactory, fresh_nonce},
    pairing::Pairing,
    telemetry::{Consent, HostSession},
};
use crate::cache::AppState;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, SyncSender},
    },
    thread::{self, JoinHandle},
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Status {
    #[default]
    Idle,
    Starting,
    Sharing,
    Stopping,
    Stopped,
    Failed,
}

#[derive(Default)]
pub(super) struct Worker {
    status: Arc<Mutex<Status>>,
    active: Option<Active>,
}

struct Active {
    cancel: Arc<AtomicBool>,
    wake: SyncSender<()>,
    join: JoinHandle<()>,
}

fn publish(app: &AppHandle, status: &Mutex<Status>, next: Status) {
    if let Ok(mut current) = status.lock() {
        *current = next;
    }
    let _ = app.emit_to("settings", "external-displays-changed", ());
}

// A revision, identity and pairing epoch must all remain unchanged.
fn current(
    snapshot: &Mutex<Snapshot>,
    pairing: &Mutex<Pairing>,
    revision: u64,
    epoch: u64,
    record: &RememberedDisplay,
) -> Option<Snapshot> {
    let snapshot = snapshot.lock().ok()?;
    let pairing = pairing.lock().ok()?;
    let (paired, paired_epoch) = pairing.telemetry_record()?;
    if snapshot.revision != revision
        || paired_epoch != epoch
        || paired != record
        || record.target(&snapshot).is_none()
    {
        return None;
    }
    Some(snapshot.clone())
}

impl Worker {
    pub(super) fn status(&self) -> Status {
        self.status.lock().map_or(Status::Failed, |status| *status)
    }

    pub(super) fn start(
        &mut self,
        app: AppHandle,
        snapshot: Arc<Mutex<Snapshot>>,
        pairing: Arc<Mutex<Pairing>>,
        revision: u64,
        explicitly_approved: bool,
    ) -> Result<(), &'static str> {
        if !explicitly_approved {
            return Err("denied");
        }
        if self.active.as_ref().is_some_and(|a| !a.join.is_finished()) {
            return Err("busy");
        }
        self.shutdown();
        let (initial, record, epoch) = {
            let snapshot = snapshot.lock().map_err(|_| "unavailable")?;
            let pairing = pairing.lock().map_err(|_| "unavailable")?;
            let (record, epoch) = pairing.telemetry_record().ok_or("denied")?;
            if snapshot.revision != revision {
                return Err("stale");
            }
            (snapshot.clone(), record.clone(), epoch)
        };
        let consent = Consent::new(&initial, &record, true).map_err(|_| "stale")?;
        let source = (*app.state::<AppState>()).clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancelled = cancel.clone();
        let (wake, receiver) = mpsc::sync_channel(1);
        let status = self.status.clone();
        publish(&app, &status, Status::Starting);
        let join = thread::Builder::new()
            .name("pixelpulse-display-telemetry".into())
            .spawn(move || {
                let authorized = || {
                    !cancelled.load(Ordering::Acquire)
                        && !source.is_stopped()
                        && current(&snapshot, &pairing, revision, epoch, &record).is_some()
                };
                let result = fresh_nonce().ok().and_then(|nonce| {
                    HostSession::start(
                        &initial,
                        Some(&record),
                        consent,
                        nonce,
                        &mut NativeFactory,
                        authorized,
                    )
                    .ok()
                });
                let Some(session) = result else {
                    let next = if authorized() {
                        Status::Failed
                    } else {
                        Status::Stopped
                    };
                    publish(&app, &status, next);
                    return;
                };
                let mut session = Some(session);
                if authorized() {
                    publish(&app, &status, Status::Sharing);
                }
                let outcome = loop {
                    if cancelled.load(Ordering::Acquire) {
                        // A user Stop only sends the control frame on the still
                        // current handle. Hot-plug/revocation just drops it.
                        if current(&snapshot, &pairing, revision, epoch, &record).is_some()
                            && let Some(session) = session.take()
                        {
                            let _ = session.stop();
                        }
                        break Status::Stopped;
                    }
                    let Some(view) = current(&snapshot, &pairing, revision, epoch, &record) else {
                        break Status::Stopped;
                    };
                    if !authorized() {
                        break Status::Stopped;
                    }
                    let Some(active) = session.as_mut() else {
                        break Status::Stopped;
                    };
                    if active
                        .tick(&view, Some(&record), &source, authorized)
                        .is_err()
                    {
                        break if authorized() {
                            Status::Failed
                        } else {
                            Status::Stopped
                        };
                    }
                    // No extra hardware sampling, only a bounded wait to check
                    // revocation. V1 keeps its cadence; V2 observes the latest cached snapshot.
                    let _ = receiver.recv_timeout(Duration::from_millis(250));
                };
                // Drop the handle before publishing a terminal status.
                drop(session);
                publish(&app, &status, outcome);
            });
        match join {
            Ok(join) => {
                self.active = Some(Active { cancel, wake, join });
                Ok(())
            }
            Err(_) => {
                if let Ok(mut status) = self.status.lock() {
                    *status = Status::Failed;
                }
                Err("unavailable")
            }
        }
    }

    pub(super) fn cancel(&self) {
        if let Some(active) = &self.active
            && !active.join.is_finished()
        {
            active.cancel.store(true, Ordering::Release);
            let _ = active.wake.try_send(());
            if let Ok(mut status) = self.status.lock()
                && matches!(*status, Status::Starting | Status::Sharing)
            {
                *status = Status::Stopping;
            }
        }
    }

    pub(super) fn shutdown(&mut self) {
        self.cancel();
        if let Some(active) = self.active.take() {
            let _ = active.join.join();
        }
    }
}
