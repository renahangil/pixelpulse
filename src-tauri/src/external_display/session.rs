//! Transport-independent, single-attempt verification. No native serial adapter
//! or command exposing an actual port open is registered at this stage.
use super::{
    Candidate, Snapshot,
    protocol::{Decoder, Nonce, ProtocolError, VerifiedDisplay, hello},
};
use std::time::{Duration, Instant};

pub const VERIFY_TIMEOUT: Duration = Duration::from_secs(3);
pub const MAX_RESPONSE_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SerialConfig {
    pub baud: u32,
    pub data_bits: u8,
    pub stop_bits: u8,
    pub parity: bool,
    pub dtr: bool,
    pub rts: bool,
}

pub const CONFIG: SerialConfig = SerialConfig {
    baud: 115_200,
    data_bits: 8,
    stop_bits: 1,
    parity: false,
    dtr: false,
    rts: false,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransportError {
    Busy,
    Disconnected,
    Timeout,
    Io,
}

/// Implementation must enforce each remaining deadline and exclusive access; dropping
/// the transport must close the handle. No modem-control toggles or boot/reset commands.
pub trait Transport {
    fn write_all(&mut self, bytes: &[u8], remaining: Duration) -> Result<(), TransportError>;
    fn read(&mut self, buffer: &mut [u8], remaining: Duration) -> Result<usize, TransportError>;
}

pub trait TransportFactory {
    type Connection: Transport;
    fn open_exclusive(
        &mut self,
        candidate: &Candidate,
        config: SerialConfig,
        remaining: Duration,
    ) -> Result<Self::Connection, TransportError>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VerifyError {
    NotAuthorized,
    StaleCandidate,
    Transport(TransportError),
    Protocol(ProtocolError),
    ResponseLimit,
}

impl From<TransportError> for VerifyError {
    fn from(error: TransportError) -> Self {
        Self::Transport(error)
    }
}

impl From<ProtocolError> for VerifyError {
    fn from(error: ProtocolError) -> Self {
        Self::Protocol(error)
    }
}

/// In-memory consent, bound to a candidate's exact current metadata, consumed by
/// one verification attempt. Never persist this or infer consent from a COM number.
#[derive(Debug)]
pub struct Consent {
    candidate: Candidate,
    revision: u64,
}

impl Consent {
    pub fn from_selection(
        snapshot: &Snapshot,
        interface_id: &str,
        explicitly_approved: bool,
    ) -> Result<Self, VerifyError> {
        if !explicitly_approved {
            return Err(VerifyError::NotAuthorized);
        }
        if !snapshot.ready || !snapshot.available {
            return Err(VerifyError::StaleCandidate);
        }
        let candidate = snapshot
            .candidates
            .iter()
            .find(|candidate| candidate.interface_id == interface_id)
            .ok_or(VerifyError::StaleCandidate)?;
        Ok(Self {
            candidate: candidate.clone(),
            revision: snapshot.revision,
        })
    }
}

fn remaining(start: Instant) -> Result<Duration, VerifyError> {
    VERIFY_TIMEOUT
        .checked_sub(start.elapsed())
        .filter(|time| !time.is_zero())
        .ok_or(VerifyError::Transport(TransportError::Timeout))
}

/// Verify a consented candidate against a fresh inventory, with no retry or
/// persistent connection. The caller must obtain the current snapshot immediately
/// before calling; the native factory must revalidate presence before open.
pub fn verify(
    current: &Snapshot,
    consent: Consent,
    nonce: &Nonce,
    factory: &mut impl TransportFactory,
) -> Result<VerifiedDisplay, VerifyError> {
    if !current.ready
        || !current.available
        || current.revision != consent.revision
        || !current.candidates.contains(&consent.candidate)
    {
        return Err(VerifyError::StaleCandidate);
    }
    let started = Instant::now();
    let mut transport = factory.open_exclusive(&consent.candidate, CONFIG, remaining(started)?)?;
    transport.write_all(&hello(nonce), remaining(started)?)?;
    let mut decoder = Decoder::default();
    let mut buffer = [0u8; 256];
    let mut read_bytes = 0;
    loop {
        let count = transport.read(&mut buffer, remaining(started)?)?;
        // Check elapsed time after transport operations too, including a late reply.
        remaining(started)?;
        if count == 0 {
            return Err(VerifyError::Transport(TransportError::Disconnected));
        }
        if count > buffer.len() {
            return Err(VerifyError::Transport(TransportError::Io));
        }
        read_bytes += count;
        if read_bytes > MAX_RESPONSE_BYTES {
            return Err(VerifyError::ResponseLimit);
        }
        if let Some(display) = decoder.push(&buffer[..count], nonce)? {
            return Ok(display);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::external_display::protocol::BOARD;
    use std::{cell::RefCell, collections::VecDeque, rc::Rc};

    const CHALLENGE: &str = "00112233445566778899aabbccddeeff";
    type ResultRead = Result<Vec<u8>, TransportError>;

    #[derive(Default)]
    struct Trace {
        opens: usize,
        writes: Vec<Vec<u8>>,
        drops: usize,
        config: Option<SerialConfig>,
    }

    struct MockFactory {
        trace: Rc<RefCell<Trace>>,
        open_error: Option<TransportError>,
        write_error: Option<TransportError>,
        reads: VecDeque<ResultRead>,
        endless_logs: bool,
    }

    struct MockTransport {
        trace: Rc<RefCell<Trace>>,
        write_error: Option<TransportError>,
        reads: VecDeque<ResultRead>,
        endless_logs: bool,
    }

    impl TransportFactory for MockFactory {
        type Connection = MockTransport;
        fn open_exclusive(
            &mut self,
            _candidate: &Candidate,
            config: SerialConfig,
            remaining: Duration,
        ) -> Result<Self::Connection, TransportError> {
            assert!(remaining <= VERIFY_TIMEOUT && !remaining.is_zero());
            let mut trace = self.trace.borrow_mut();
            trace.opens += 1;
            trace.config = Some(config);
            if let Some(error) = self.open_error {
                return Err(error);
            }
            Ok(MockTransport {
                trace: self.trace.clone(),
                write_error: self.write_error,
                reads: std::mem::take(&mut self.reads),
                endless_logs: self.endless_logs,
            })
        }
    }

    impl Transport for MockTransport {
        fn write_all(&mut self, bytes: &[u8], remaining: Duration) -> Result<(), TransportError> {
            assert!(remaining <= VERIFY_TIMEOUT && !remaining.is_zero());
            self.trace.borrow_mut().writes.push(bytes.to_vec());
            self.write_error.map_or(Ok(()), Err)
        }
        fn read(
            &mut self,
            buffer: &mut [u8],
            remaining: Duration,
        ) -> Result<usize, TransportError> {
            assert!(remaining <= VERIFY_TIMEOUT && !remaining.is_zero());
            if self.endless_logs {
                buffer.fill(b'x');
                return Ok(buffer.len());
            }
            let data = self
                .reads
                .pop_front()
                .unwrap_or(Err(TransportError::Timeout))?;
            assert!(data.len() <= buffer.len());
            buffer[..data.len()].copy_from_slice(&data);
            Ok(data.len())
        }
    }

    impl Drop for MockTransport {
        fn drop(&mut self) {
            self.trace.borrow_mut().drops += 1;
        }
    }

    fn snapshot() -> Snapshot {
        Snapshot {
            revision: 1,
            ready: true,
            available: true,
            notifications_available: true,
            present_interfaces: 1,
            candidates: vec![Candidate {
                interface_id: "transient-key".into(),
                port_name: Some("COM3".into()),
            }],
        }
    }

    fn consent(snapshot: &Snapshot) -> Consent {
        Consent::from_selection(snapshot, "transient-key", true).unwrap()
    }

    fn mock(reads: Vec<ResultRead>) -> MockFactory {
        MockFactory {
            trace: Rc::new(RefCell::new(Trace::default())),
            open_error: None,
            write_error: None,
            reads: reads.into(),
            endless_logs: false,
        }
    }

    fn nonce() -> Nonce {
        Nonce::parse(CHALLENGE).unwrap()
    }

    #[test]
    fn denied_unknown_or_stale_candidate_never_opens() {
        let original = snapshot();
        assert_eq!(
            Consent::from_selection(&original, "transient-key", false).unwrap_err(),
            VerifyError::NotAuthorized
        );
        assert_eq!(
            Consent::from_selection(&original, "unknown", true).unwrap_err(),
            VerifyError::StaleCandidate
        );
        let mut factory = mock(vec![]);
        let mut changed = original.clone();
        changed.candidates[0].port_name = Some("COM9".into());
        assert_eq!(
            verify(&changed, consent(&original), &nonce(), &mut factory),
            Err(VerifyError::StaleCandidate)
        );
        let mut same = original.clone();
        same.revision += 1;
        assert_eq!(
            verify(&same, consent(&original), &nonce(), &mut factory),
            Err(VerifyError::StaleCandidate)
        );
        changed.candidates.clear();
        assert_eq!(
            verify(&changed, consent(&original), &nonce(), &mut factory),
            Err(VerifyError::StaleCandidate)
        );
        assert_eq!(factory.trace.borrow().opens, 0);
    }

    #[test]
    fn authorized_compatible_reply_verifies_once_and_closes() {
        let response = format!(
            r#"PP1 {{"type":"hello_ack","version":1,"nonce":"{CHALLENGE}","board":"{BOARD}","device_id":"test-001","firmware":"1.0.0","capabilities":{{"width":480,"height":480,"touch":false,"brightness":true}}}}"#
        );
        let mut factory = mock(vec![
            Ok(b"[boot]\n".to_vec()),
            Ok(response.into_bytes()),
            Ok(b"\n".to_vec()),
        ]);
        let original = snapshot();
        let display = verify(&original, consent(&original), &nonce(), &mut factory).unwrap();
        assert_eq!(display.device_id, "test-001");
        assert!(!display.capabilities.touch);
        let trace = factory.trace.borrow();
        assert_eq!(trace.opens, 1);
        assert_eq!(trace.writes, vec![hello(&nonce())]);
        assert_eq!(trace.config, Some(CONFIG));
        assert_eq!(trace.drops, 1);
    }

    #[test]
    fn port_busy_never_writes_and_does_not_retry() {
        let mut factory = mock(vec![]);
        factory.open_error = Some(TransportError::Busy);
        let original = snapshot();
        assert_eq!(
            verify(&original, consent(&original), &nonce(), &mut factory),
            Err(VerifyError::Transport(TransportError::Busy))
        );
        let trace = factory.trace.borrow();
        assert_eq!(trace.opens, 1);
        assert!(trace.writes.is_empty());
    }

    #[test]
    fn failed_and_disconnected_transports_close_without_retry() {
        let original = snapshot();
        for error in [
            TransportError::Timeout,
            TransportError::Disconnected,
            TransportError::Io,
        ] {
            let mut factory = mock(vec![Err(error)]);
            assert_eq!(
                verify(&original, consent(&original), &nonce(), &mut factory),
                Err(VerifyError::Transport(error))
            );
            assert_eq!(factory.trace.borrow().drops, 1);
            assert_eq!(factory.trace.borrow().opens, 1);
        }
        let mut factory = mock(vec![Ok(vec![])]);
        assert_eq!(
            verify(&original, consent(&original), &nonce(), &mut factory),
            Err(VerifyError::Transport(TransportError::Disconnected))
        );
        let mut factory = mock(vec![]);
        factory.write_error = Some(TransportError::Io);
        assert_eq!(
            verify(&original, consent(&original), &nonce(), &mut factory),
            Err(VerifyError::Transport(TransportError::Io))
        );
        assert_eq!(factory.trace.borrow().drops, 1);
    }

    #[test]
    fn malformed_protocol_and_unbounded_log_stream_fail_closed() {
        let original = snapshot();
        let mut factory = mock(vec![Ok(b"PP1 {bad}\n".to_vec())]);
        assert_eq!(
            verify(&original, consent(&original), &nonce(), &mut factory),
            Err(VerifyError::Protocol(ProtocolError::Malformed))
        );
        assert_eq!(factory.trace.borrow().drops, 1);
        let mut factory = mock(vec![]);
        factory.endless_logs = true;
        assert_eq!(
            verify(&original, consent(&original), &nonce(), &mut factory),
            Err(VerifyError::ResponseLimit)
        );
        assert_eq!(factory.trace.borrow().drops, 1);
    }
}
