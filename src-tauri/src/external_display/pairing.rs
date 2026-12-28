//! Local single-display policy; never treat a USB bridge or COM label as identity.
use super::{
    Candidate, Snapshot,
    protocol::{Capabilities, VERSION, VerifiedDisplay},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RememberedDisplay {
    // Local OS locator, not an authentication credential.
    interface_id: String,
    device_id: String,
    firmware: String,
    capabilities: Capabilities,
    protocol: u8,
}

impl RememberedDisplay {
    pub(super) fn new(candidate: &Candidate, display: VerifiedDisplay) -> Self {
        Self {
            interface_id: candidate.interface_id.clone(),
            device_id: display.device_id,
            firmware: display.firmware,
            capabilities: display.capabilities,
            protocol: VERSION,
        }
    }

    pub(super) fn valid(&self) -> bool {
        fn token(value: &str, max: usize) -> bool {
            !value.is_empty()
                && value.len() <= max
                && value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        }
        !self.interface_id.is_empty()
            && self.interface_id.len() <= 4096
            && self.protocol == VERSION
            && token(&self.device_id, 64)
            && token(&self.firmware, 32)
            && self.capabilities.width == 480
            && self.capabilities.height == 480
    }

    pub(super) fn target<'a>(&self, snapshot: &'a Snapshot) -> Option<&'a Candidate> {
        if !self.valid() || !snapshot.ready || !snapshot.available {
            return None;
        }
        let mut matches = snapshot
            .candidates
            .iter()
            .filter(|c| c.interface_id == self.interface_id);
        let candidate = matches.next()?;
        matches.next().is_none().then_some(candidate)
    }

    pub(super) fn presentation_v2(&self) -> bool {
        self.firmware == "0.3.1-main"
    }

    pub(super) fn matches(&self, display: &VerifiedDisplay) -> bool {
        self.device_id == display.device_id
            && self.firmware == display.firmware
            && self.capabilities == display.capabilities
            && self.protocol == VERSION
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Decision {
    AlwaysUse,
    UseOnce,
    NotNow,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
enum Status {
    None,
    Offline,
    Checking,
    Available,
    Unverified,
}

#[derive(Clone, Debug)]
struct Pending {
    receipt: u64,
    revision: u64,
    record: RememberedDisplay,
}

#[derive(Serialize)]
pub struct PairingView {
    mode: &'static str,
    status: Status,
    pending_receipt: Option<u64>,
    pending_port: Option<String>,
    port: Option<String>,
}

pub(super) struct Pairing {
    record: Option<RememberedDisplay>,
    persistent: bool,
    status: Status,
    pending: Option<Pending>,
    next_receipt: u64,
    epoch: u64,
}

impl Pairing {
    pub(super) fn new(remembered: Option<RememberedDisplay>) -> Self {
        let record = remembered.filter(RememberedDisplay::valid);
        Self {
            persistent: record.is_some(),
            status: if record.is_some() {
                Status::Offline
            } else {
                Status::None
            },
            record,
            pending: None,
            next_receipt: 0,
            epoch: 0,
        }
    }

    // Every discovery revision invalidates the one-shot receipt and previous online status.
    pub(super) fn on_scan(&mut self, snapshot: &Snapshot) -> Option<(u64, Candidate)> {
        self.pending = None;
        let Some(record) = &self.record else {
            self.status = Status::None;
            return None;
        };
        self.status = Status::Offline;
        let candidate = record.target(snapshot)?.clone();
        self.status = Status::Checking;
        Some((self.epoch, candidate))
    }

    pub(super) fn revalidation_current(&self, epoch: u64) -> bool {
        self.epoch == epoch && self.status == Status::Checking
    }

    pub(super) fn finish_revalidation(&mut self, epoch: u64, display: Option<&VerifiedDisplay>) {
        if epoch != self.epoch || self.status != Status::Checking {
            return;
        }
        self.status = if self
            .record
            .as_ref()
            .is_some_and(|record| display.is_some_and(|d| record.matches(d)))
        {
            Status::Available
        } else {
            Status::Unverified
        };
    }

    // Exact supported firmware versions; MAIN is a build-only candidate until physical acceptance.
    // Pairing never grants permission to transmit metrics by itself.
    pub(super) fn telemetry_record(&self) -> Option<(&RememberedDisplay, u64)> {
        self.record
            .as_ref()
            .filter(|record| {
                self.status == Status::Available
                    && matches!(
                        record.firmware.as_str(),
                        "0.2.0-telemetry" | "0.3.0-main" | "0.3.1-main"
                    )
            })
            .map(|record| (record, self.epoch))
    }

    pub(super) fn clear_pending(&mut self) {
        self.pending = None;
    }

    pub(super) fn offer(
        &mut self,
        snapshot: &Snapshot,
        revision: u64,
        interface_id: &str,
        display: VerifiedDisplay,
    ) -> bool {
        if !snapshot.ready || !snapshot.available || snapshot.revision != revision {
            return false;
        }
        let Some(candidate) = snapshot
            .candidates
            .iter()
            .find(|c| c.interface_id == interface_id)
        else {
            return false;
        };
        let record = RememberedDisplay::new(candidate, display);
        if !record.valid() {
            return false;
        }
        self.next_receipt = self.next_receipt.saturating_add(1);
        self.pending = Some(Pending {
            receipt: self.next_receipt,
            revision,
            record,
        });
        true
    }

    // Store first, publish only on success. A receipt is never accepted for another scan.
    pub(super) fn decide(
        &mut self,
        snapshot: &Snapshot,
        receipt: u64,
        decision: Decision,
        save: impl FnOnce(Option<RememberedDisplay>) -> Result<(), String>,
    ) -> Result<(), String> {
        let pending = self
            .pending
            .as_ref()
            .filter(|p| {
                p.receipt == receipt
                    && p.revision == snapshot.revision
                    && p.record.target(snapshot).is_some()
            })
            .ok_or("Verification expired")?;
        if decision == Decision::NotNow {
            self.pending = None;
            return Ok(());
        }
        let record = pending.record.clone();
        let persistent = decision == Decision::AlwaysUse;
        // Use once replaces any old remembered policy, but writes no new device identity.
        if persistent || self.persistent {
            save(persistent.then(|| record.clone()))?;
        }
        self.pending = None;
        self.record = Some(record);
        self.persistent = persistent;
        self.status = Status::Available;
        self.epoch = self.epoch.saturating_add(1);
        Ok(())
    }

    pub(super) fn forget(
        &mut self,
        save: impl FnOnce(Option<RememberedDisplay>) -> Result<(), String>,
    ) -> Result<(), String> {
        if self.persistent {
            save(None)?;
        }
        self.record = None;
        self.pending = None;
        self.persistent = false;
        self.status = Status::None;
        self.epoch = self.epoch.saturating_add(1);
        Ok(())
    }

    pub(super) fn view(&self, snapshot: &Snapshot) -> PairingView {
        let pending = self
            .pending
            .as_ref()
            .filter(|p| p.revision == snapshot.revision);
        PairingView {
            mode: if self.persistent {
                "always-use"
            } else if self.record.is_some() {
                "use-once"
            } else {
                "none"
            },
            status: self.status,
            pending_receipt: pending.map(|p| p.receipt),
            pending_port: pending
                .and_then(|p| p.record.target(snapshot))
                .and_then(|c| c.port_name.clone()),
            port: self
                .record
                .as_ref()
                .and_then(|r| r.target(snapshot))
                .and_then(|c| c.port_name.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn snapshot(revision: u64, path: &str, port: &str) -> Snapshot {
        Snapshot {
            revision,
            ready: true,
            available: true,
            candidates: vec![Candidate {
                interface_id: path.into(),
                port_name: Some(port.into()),
            }],
            ..Snapshot::default()
        }
    }

    fn display(id: &str) -> VerifiedDisplay {
        VerifiedDisplay {
            device_id: id.into(),
            firmware: "v1".into(),
            capabilities: Capabilities {
                width: 480,
                height: 480,
                touch: false,
                brightness: false,
            },
        }
    }

    #[test]
    fn persistent_policy_roundtrips_and_revalidates_same_locator_with_changed_com() {
        let s = snapshot(1, "locator", "COM3");
        let mut state = Pairing::new(None);
        assert!(state.on_scan(&s).is_none());
        assert!(state.offer(&s, 1, "locator", display("id-1")));
        let saved = RefCell::new(None);
        state
            .decide(&s, 1, Decision::AlwaysUse, |v| {
                saved.replace(v);
                Ok(())
            })
            .unwrap();
        let saved = serde_json::to_string(&saved.into_inner()).unwrap();
        assert!(!saved.contains("COM3"));
        let mut restarted = Pairing::new(serde_json::from_str(&saved).unwrap());
        assert_eq!(restarted.view(&s).status, Status::Offline);
        let renamed = snapshot(2, "locator", "COM4");
        let (epoch, c) = restarted.on_scan(&renamed).unwrap();
        assert_eq!(c.port_name.as_deref(), Some("COM4"));
        restarted.finish_revalidation(epoch, Some(&display("id-1")));
        assert_eq!(restarted.view(&renamed).status, Status::Available);
        let unknown = snapshot(3, "unknown", "COM4");
        assert!(restarted.on_scan(&unknown).is_none());
        assert_eq!(restarted.view(&unknown).status, Status::Offline);
    }

    #[test]
    fn telemetry_requires_available_receiver_and_revokes_on_scan() {
        let s = snapshot(1, "locator", "COM3");
        let mut state = Pairing::new(None);
        assert!(state.telemetry_record().is_none());
        assert!(state.offer(&s, 1, "locator", display("id-1")));
        state.decide(&s, 1, Decision::UseOnce, |_| Ok(())).unwrap();
        assert!(state.telemetry_record().is_none());
        let mut receiver = display("id-1");
        receiver.firmware = "0.2.0-telemetry".into();
        assert!(state.offer(&s, 1, "locator", receiver.clone()));
        state.decide(&s, 2, Decision::UseOnce, |_| Ok(())).unwrap();
        let (_, epoch) = state.telemetry_record().unwrap();
        let next = snapshot(2, "locator", "COM3");
        let (recheck, _) = state.on_scan(&next).unwrap();
        assert!(state.telemetry_record().is_none());
        state.finish_revalidation(recheck, Some(&receiver));
        assert_eq!(state.telemetry_record().unwrap().1, epoch);
        state.forget(|_| Ok(())).unwrap();
        assert!(state.telemetry_record().is_none());
    }

    #[test]
    fn main_candidate_requires_fresh_pairing_and_exact_version() {
        let s = snapshot(1, "locator", "COM3");
        let mut state = Pairing::new(None);
        let mut receiver = display("id-1");
        receiver.firmware = "0.2.0-telemetry".into();
        assert!(state.offer(&s, 1, "locator", receiver.clone()));
        state.decide(&s, 1, Decision::UseOnce, |_| Ok(())).unwrap();
        let (epoch, _) = state.on_scan(&s).unwrap();
        receiver.firmware = "0.3.0-main".into();
        state.finish_revalidation(epoch, Some(&receiver));
        assert!(state.telemetry_record().is_none());
        assert!(state.offer(&s, 1, "locator", receiver.clone()));
        state.decide(&s, 2, Decision::UseOnce, |_| Ok(())).unwrap();
        assert!(state.telemetry_record().is_some());
        receiver.firmware = "0.3.0-other".into();
        assert!(state.offer(&s, 1, "locator", receiver));
        state.decide(&s, 3, Decision::UseOnce, |_| Ok(())).unwrap();
        assert!(state.telemetry_record().is_none());
    }

    #[test]
    fn mismatch_and_revocation_fail_closed() {
        let s = snapshot(1, "locator", "COM3");
        let mut state = Pairing::new(None);
        state.offer(&s, 1, "locator", display("id-1"));
        state
            .decide(&s, 1, Decision::AlwaysUse, |_| Ok(()))
            .unwrap();
        let (epoch, _) = state.on_scan(&s).unwrap();
        state.finish_revalidation(epoch, Some(&display("different")));
        assert_eq!(state.view(&s).status, Status::Unverified);
        let (epoch, _) = state.on_scan(&s).unwrap();
        state
            .forget(|value| {
                assert!(value.is_none());
                Ok(())
            })
            .unwrap();
        state.finish_revalidation(epoch, Some(&display("id-1")));
        assert_eq!(state.view(&s).mode, "none");
        assert!(state.on_scan(&s).is_none());
    }

    #[test]
    fn use_once_not_now_stale_and_failed_save() {
        let s = snapshot(1, "locator", "COM3");
        let mut state = Pairing::new(None);
        state.offer(&s, 1, "locator", display("id-1"));
        assert!(
            state
                .decide(&s, 1, Decision::AlwaysUse, |_| Err("disk".into()))
                .is_err()
        );
        assert_eq!(state.view(&s).mode, "none");
        state
            .decide(&s, 1, Decision::NotNow, |_| panic!("must not write"))
            .unwrap();
        assert!(state.on_scan(&s).is_none());
        assert_eq!(state.view(&s).pending_receipt, None);
        state.offer(&s, 1, "locator", display("id-1"));
        let next = snapshot(2, "locator", "COM3");
        assert!(
            state
                .decide(&next, 2, Decision::UseOnce, |_| panic!("stale"))
                .is_err()
        );
        state.on_scan(&next);
        state.offer(&next, 2, "locator", display("id-1"));
        state
            .decide(&next, 3, Decision::UseOnce, |_| panic!("must not write"))
            .unwrap();
        assert_eq!(state.view(&next).mode, "use-once");
        assert_eq!(Pairing::new(None).view(&next).mode, "none");
    }
}
