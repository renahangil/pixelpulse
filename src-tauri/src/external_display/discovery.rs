//! OS-independent discovery classification and reconciliation.
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Interface {
    pub path: String,
    pub instance_id: Option<String>,
    pub port_name: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Candidate {
    // A local, transient interface key; never use a COM number as durable consent.
    pub interface_id: String,
    pub port_name: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Default)]
pub struct Snapshot {
    // Every completed scan invalidates a previous one-shot consent.
    pub revision: u64,
    pub ready: bool,
    pub available: bool,
    pub notifications_available: bool,
    pub present_interfaces: usize,
    // Candidates are NOT verified displays. No enabled or connected state exists here.
    pub candidates: Vec<Candidate>,
}

impl Snapshot {
    pub(super) fn unavailable(watching: bool) -> Self {
        Self {
            ready: true,
            notifications_available: watching,
            ..Self::default()
        }
    }
}

// A device instance ID is OS metadata. Do not parse the opaque interface link,
// match the COM number, or infer display identity from a USB bridge.
fn is_known_bridge(instance_id: &str) -> bool {
    let upper = instance_id.to_ascii_uppercase();
    let mut parts = upper.split('\\');
    if parts.next() != Some("USB") {
        return false;
    }
    let Some(device) = parts.next() else {
        return false;
    };
    device.split('&').any(|token| token == "VID_1A86")
        && device.split('&').any(|token| token == "PID_7523")
}

pub(super) fn summarize(interfaces: Vec<Interface>, watching: bool) -> Snapshot {
    let mut unique = BTreeMap::new();
    for item in interfaces {
        if !item.path.is_empty() {
            unique.entry(item.path.to_ascii_lowercase()).or_insert(item);
        }
    }
    let candidates = unique
        .values()
        .filter(|item| item.instance_id.as_deref().is_some_and(is_known_bridge))
        .map(|item| Candidate {
            interface_id: item.path.clone(),
            port_name: item.port_name.clone(),
        })
        .collect();
    Snapshot {
        revision: 0,
        ready: true,
        available: true,
        notifications_available: watching,
        present_interfaces: unique.len(),
        candidates,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn interface(path: &str, id: Option<&str>, port: Option<&str>) -> Interface {
        Interface {
            path: path.into(),
            instance_id: id.map(str::to_owned),
            port_name: port.map(str::to_owned),
        }
    }

    #[test]
    fn only_explicit_bridge_metadata_is_a_candidate() {
        let snapshot = summarize(
            vec![
                interface("one", Some(r"USB\VID_1A86&PID_7523\A"), Some("COM3")),
                interface("two", Some(r"USB\VID_1234&PID_5678\B"), Some("COM4")),
                interface("VID_1A86&PID_7523", None, None),
                interface("spoof", Some(r"ROOT\VID_1A86&PID_7523\C"), None),
                interface("near", Some(r"USB\VID_1A86&PID_75230\D"), None),
                interface("wrong-order", Some(r"USB\PID_7523&VID_1A86\E"), None),
            ],
            true,
        );
        assert_eq!(snapshot.present_interfaces, 6);
        assert_eq!(snapshot.candidates.len(), 2);
        assert_eq!(snapshot.candidates[0].port_name.as_deref(), Some("COM3"));
    }

    #[test]
    fn deduplicates_case_insensitive_interface_ids_and_has_no_stale_candidates() {
        let snapshot = summarize(
            vec![
                interface("PATH", Some(r"usb\vid_1a86&pid_7523\a"), Some("COM3")),
                interface("path", Some(r"usb\vid_1a86&pid_7523\a"), Some("COM3")),
            ],
            true,
        );
        assert_eq!(snapshot.present_interfaces, 1);
        assert_eq!(snapshot.candidates.len(), 1);
        let removed = summarize(vec![], true);
        assert!(removed.candidates.is_empty());
        assert_eq!(removed.present_interfaces, 0);
        assert!(removed.available);
    }

    #[test]
    fn port_renumbering_is_not_identity_and_metadata_can_be_missing() {
        let before = summarize(
            vec![interface(
                "path",
                Some(r"USB\VID_1A86&PID_7523\A"),
                Some("COM3"),
            )],
            true,
        );
        let after = summarize(
            vec![interface(
                "path",
                Some(r"USB\VID_1A86&PID_7523\A"),
                Some("COM11"),
            )],
            true,
        );
        assert_eq!(
            before.candidates[0].interface_id,
            after.candidates[0].interface_id
        );
        assert_ne!(before, after);
        let no_name = summarize(
            vec![interface("path", Some(r"USB\VID_1A86&PID_7523\A"), None)],
            false,
        );
        assert_eq!(no_name.candidates[0].port_name, None);
        assert!(!no_name.notifications_available);
    }

    #[test]
    fn failed_scan_is_distinct_from_empty_scan() {
        let failed = Snapshot::unavailable(true);
        assert!(failed.ready);
        assert!(!failed.available);
        assert!(failed.candidates.is_empty());
        assert_ne!(failed, summarize(vec![], true));
    }
}
