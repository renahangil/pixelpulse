//! One attempt at a time, on demand. No background polling or automatic retry.
use super::{
    Snapshot,
    protocol::VerifiedDisplay,
    session::{Consent, VerifyError},
};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StartError {
    Busy,
    Stopped,
    Unavailable,
    Rejected(VerifyError),
}

#[derive(Debug, Eq, PartialEq)]
pub enum VerificationStatus {
    Idle,
    Pending,
    Cancelled,
    Stale,
    Failed,
    Finished(Result<VerifiedDisplay, VerifyError>),
}

struct Active {
    revision: u64,
    cancelled: Arc<AtomicBool>,
    thread: JoinHandle<Result<VerifiedDisplay, VerifyError>>,
}

/// Own one worker for the lifetime of Discovery. Cancellation suppresses results;
/// it cannot interrupt a blocking driver call, and does not release the busy slot.
#[derive(Default)]
pub struct VerificationWorker {
    active: Option<Active>,
    stopped: bool,
}

impl VerificationWorker {
    #[cfg(windows)]
    pub fn start(
        &mut self,
        shared: Arc<Mutex<Snapshot>>,
        revision: u64,
        interface_id: &str,
        explicitly_approved: bool,
    ) -> Result<(), StartError> {
        self.start_with(
            shared,
            revision,
            interface_id,
            explicitly_approved,
            super::verify_native,
        )
    }

    #[cfg(any(windows, test))]
    fn start_with(
        &mut self,
        shared: Arc<Mutex<Snapshot>>,
        revision: u64,
        interface_id: &str,
        explicitly_approved: bool,
        verify: impl FnOnce(&Snapshot, Consent) -> Result<VerifiedDisplay, VerifyError> + Send + 'static,
    ) -> Result<(), StartError> {
        if self.stopped {
            return Err(StartError::Stopped);
        }
        if self.active.is_some() {
            return Err(StartError::Busy);
        }
        let consent = {
            let snapshot = shared.lock().map_err(|_| StartError::Unavailable)?;
            if snapshot.revision != revision {
                return Err(StartError::Rejected(VerifyError::StaleCandidate));
            }
            Consent::from_selection(&snapshot, interface_id, explicitly_approved)
                .map_err(StartError::Rejected)?
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        let abort = cancelled.clone();
        let thread = thread::Builder::new()
            .name("pixelpulse-display-verify".into())
            .spawn(move || {
                // Clone under the lock, then release before doing any native I/O.
                let current = shared
                    .lock()
                    .map_err(|_| VerifyError::StaleCandidate)?
                    .clone();
                if abort.load(Ordering::Acquire) {
                    return Err(VerifyError::NotAuthorized);
                }
                if current.revision != revision {
                    return Err(VerifyError::StaleCandidate);
                }
                verify(&current, consent)
            })
            .map_err(|_| StartError::Unavailable)?;
        self.active = Some(Active {
            revision,
            cancelled,
            thread,
        });
        Ok(())
    }

    /// Never block waiting for a serial operation. A completed result is consumed once.
    pub fn poll(&mut self, current: Option<&Snapshot>) -> VerificationStatus {
        let Some(active) = self.active.as_ref() else {
            return VerificationStatus::Idle;
        };
        if !active.thread.is_finished() {
            return VerificationStatus::Pending;
        }
        let active = self.active.take().expect("checked active");
        let result = active.thread.join();
        if active.cancelled.load(Ordering::Acquire) {
            return VerificationStatus::Cancelled;
        }
        if !current.is_some_and(|s| s.ready && s.available && s.revision == active.revision) {
            return VerificationStatus::Stale;
        }
        match result {
            Ok(result) => VerificationStatus::Finished(result),
            Err(_) => VerificationStatus::Failed,
        }
    }

    pub fn cancel(&mut self) {
        if let Some(active) = self.active.as_ref() {
            active.cancelled.store(true, Ordering::Release);
        }
    }

    /// Exit must not hang on a faulty driver. No new work can start after shutdown;
    /// an in-flight driver call may finish later, and process exit closes handles.
    pub fn shutdown(&mut self) {
        self.stopped = true;
        self.cancel();
        // Preserve the busy slot until completion if the owner remains alive.
    }
}

impl Drop for VerificationWorker {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::external_display::{Candidate, protocol::Capabilities};
    use std::{
        sync::mpsc,
        time::{Duration, Instant},
    };

    fn inventory() -> Arc<Mutex<Snapshot>> {
        Arc::new(Mutex::new(Snapshot {
            revision: 7,
            ready: true,
            available: true,
            notifications_available: true,
            present_interfaces: 1,
            candidates: vec![Candidate {
                interface_id: "selected".into(),
                port_name: Some("COM3".into()),
            }],
        }))
    }
    fn display() -> VerifiedDisplay {
        VerifiedDisplay {
            device_id: "example".into(),
            firmware: "1.0.0".into(),
            capabilities: Capabilities {
                width: 480,
                height: 480,
                touch: true,
                brightness: true,
            },
        }
    }
    fn collect(
        worker: &mut VerificationWorker,
        shared: &Arc<Mutex<Snapshot>>,
    ) -> VerificationStatus {
        let until = Instant::now() + Duration::from_secs(3);
        loop {
            let status = worker.poll(Some(&shared.lock().unwrap()));
            if status != VerificationStatus::Pending {
                return status;
            }
            assert!(Instant::now() < until, "mock did not complete");
            thread::sleep(Duration::from_millis(1));
        }
    }
    #[test]
    fn idle_and_invalid_requests_do_not_spawn() {
        let shared = inventory();
        let mut w = VerificationWorker::default();
        assert_eq!(w.poll(None), VerificationStatus::Idle);
        for (revision, id, approved, expected) in [
            (7, "selected", false, VerifyError::NotAuthorized),
            (6, "selected", true, VerifyError::StaleCandidate),
            (7, "other", true, VerifyError::StaleCandidate),
        ] {
            assert_eq!(
                w.start_with(shared.clone(), revision, id, approved, |_, _| panic!(
                    "unexpected verification"
                )),
                Err(StartError::Rejected(expected))
            );
            assert_eq!(w.poll(None), VerificationStatus::Idle);
        }
    }
    #[test]
    fn pending_is_nonblocking_and_no_second_attempt_or_queued_retry() {
        let shared = inventory();
        let mut w = VerificationWorker::default();
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        w.start_with(shared.clone(), 7, "selected", true, move |_, _| {
            entered_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            Ok(display())
        })
        .unwrap();
        entered_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(
            w.poll(Some(&shared.lock().unwrap())),
            VerificationStatus::Pending
        );
        assert_eq!(
            w.start_with(shared.clone(), 7, "selected", true, |_, _| panic!(
                "second attempt"
            )),
            Err(StartError::Busy)
        );
        release_tx.send(()).unwrap();
        assert_eq!(
            collect(&mut w, &shared),
            VerificationStatus::Finished(Ok(display()))
        );
        assert_eq!(w.poll(None), VerificationStatus::Idle);
    }
    #[test]
    fn cancellation_does_not_release_slot_before_work_finishes() {
        let shared = inventory();
        let mut w = VerificationWorker::default();
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        w.start_with(shared.clone(), 7, "selected", true, move |_, _| {
            entered_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            Ok(display())
        })
        .unwrap();
        entered_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        w.cancel();
        assert_eq!(w.poll(None), VerificationStatus::Pending);
        assert_eq!(
            w.start_with(shared.clone(), 7, "selected", true, |_, _| panic!(
                "second attempt"
            )),
            Err(StartError::Busy)
        );
        release_tx.send(()).unwrap();
        assert_eq!(collect(&mut w, &shared), VerificationStatus::Cancelled);
    }
    #[test]
    fn rescan_invalidates_a_completed_result() {
        let shared = inventory();
        let mut w = VerificationWorker::default();
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        w.start_with(shared.clone(), 7, "selected", true, move |_, _| {
            entered_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            Ok(display())
        })
        .unwrap();
        entered_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        shared.lock().unwrap().revision += 1;
        release_tx.send(()).unwrap();
        assert_eq!(collect(&mut w, &shared), VerificationStatus::Stale);
    }
    #[test]
    fn failed_verification_is_consumed_once_and_shutdown_rejects_new_work() {
        let shared = inventory();
        let mut w = VerificationWorker::default();
        w.start_with(shared.clone(), 7, "selected", true, |_, _| {
            Err(VerifyError::ResponseLimit)
        })
        .unwrap();
        assert_eq!(
            collect(&mut w, &shared),
            VerificationStatus::Finished(Err(VerifyError::ResponseLimit))
        );
        assert_eq!(w.poll(None), VerificationStatus::Idle);
        w.shutdown();
        assert_eq!(
            w.start_with(shared, 7, "selected", true, |_, _| panic!("stopped")),
            Err(StartError::Stopped)
        );
    }
}
