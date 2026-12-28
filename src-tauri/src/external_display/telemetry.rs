//! Host-side PP1 telemetry engine. Driven by a separate consent-bound worker.
//! The caller owns the exclusive worker slot, fresh OS-random nonce, and live
//! authorization checks. No hardware collector or firmware command is used here.
use super::{
    Candidate, RememberedDisplay, Snapshot,
    protocol::{Decoder, MAX_LINE_BYTES, Nonce, PREFIX, hello},
    session::{
        CONFIG, MAX_RESPONSE_BYTES, Transport, TransportError, TransportFactory, VERIFY_TIMEOUT,
    },
};
use serde::Serialize;
use std::time::{Duration, Instant};

const MIN_INTERVAL: Duration = Duration::from_secs(2);
const MAX_INTERVAL: Duration = Duration::from_secs(5);
const LIVE_TTL_MS: u32 = 10_000;

#[derive(Debug, Clone, Copy)]
pub struct CachedReading {
    pub paused: bool,
    pub measured_at: Option<Instant>,
    pub values: [Option<f64>; 4],
    pub gpu_integrated: bool,
    pub disk_letter: Option<u8>,
}

pub trait MetricSource {
    fn reading(&self) -> Result<CachedReading, String>;
    fn interval(&self) -> Duration;
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Error {
    Denied,
    Stale,
    Identity,
    Protocol,
    Limit,
    Cache,
    Sequence,
    Transport(TransportError),
}

impl From<TransportError> for Error {
    fn from(value: TransportError) -> Self {
        Self::Transport(value)
    }
}

/// Single-use, in-memory permission, separate from pairing. It must never be
/// reconstructed from a persisted preference without a fresh explicit approval.
#[derive(Debug)]
pub struct Consent {
    candidate: Candidate,
    record: RememberedDisplay,
    revision: u64,
}

impl Consent {
    pub fn new(
        current: &Snapshot,
        record: &RememberedDisplay,
        explicitly_approved: bool,
    ) -> Result<Self, Error> {
        if !explicitly_approved {
            return Err(Error::Denied);
        }
        let candidate = record.target(current).ok_or(Error::Stale)?.clone();
        Ok(Self {
            candidate,
            record: record.clone(),
            revision: current.revision,
        })
    }

    fn current(
        &self,
        snapshot: &Snapshot,
        record: Option<&RememberedDisplay>,
        authorized: bool,
    ) -> Result<(), Error> {
        if !authorized {
            return Err(Error::Denied);
        }
        if record != Some(&self.record)
            || snapshot.revision != self.revision
            || self.record.target(snapshot) != Some(&self.candidate)
        {
            return Err(Error::Stale);
        }
        Ok(())
    }
}

fn budget(started: Instant) -> Result<Duration, Error> {
    VERIFY_TIMEOUT
        .checked_sub(started.elapsed())
        .filter(|d| !d.is_zero())
        .ok_or(Error::Transport(TransportError::Timeout))
}

fn check(authorized: &mut impl FnMut() -> bool) -> Result<(), Error> {
    if authorized() {
        Ok(())
    } else {
        Err(Error::Denied)
    }
}

fn control(kind: &str, nonce: &Nonce, version: u8) -> Vec<u8> {
    // Only fixed internal kinds and the validated lower-case hexadecimal nonce.
    format!(
        "PP1 {{\"type\":\"{kind}\",\"version\":1,\"telemetry_version\":{version},\"session\":\"{}\"}}\n",
        nonce.as_str()
    )
    .into_bytes()
}

// Bound each negotiation to one deadline and a total received-byte limit.
// Logs are discarded without keeping an unbounded buffer. Only a complete
// currently expected prefixed frame is returned; later bytes in the same read
// cannot constitute a reply to a request not yet sent.
fn read_line(
    transport: &mut impl Transport,
    started: Instant,
    authorized: &mut impl FnMut() -> bool,
) -> Result<Vec<u8>, Error> {
    let mut input = [0u8; 256];
    let mut line = Vec::with_capacity(MAX_LINE_BYTES + 1);
    let mut discard = false;
    let mut received = 0;
    loop {
        check(authorized)?;
        let n = transport.read(&mut input, budget(started)?)?;
        budget(started)?;
        check(authorized)?;
        if n == 0 {
            return Err(Error::Transport(TransportError::Disconnected));
        }
        if n > input.len() {
            return Err(Error::Transport(TransportError::Io));
        }
        received += n;
        if received > MAX_RESPONSE_BYTES {
            return Err(Error::Limit);
        }
        for &b in &input[..n] {
            if b == b'\n' {
                if !discard && line.starts_with(PREFIX) {
                    line.push(b);
                    return Ok(line);
                }
                line.clear();
                discard = false;
            } else if !discard {
                if line.len() == MAX_LINE_BYTES {
                    if line.starts_with(PREFIX) {
                        return Err(Error::Protocol);
                    }
                    line.clear();
                    discard = true;
                } else {
                    line.push(b);
                }
            }
        }
    }
}

fn percent(value: Option<f64>) -> Option<u16> {
    value
        .filter(|v| v.is_finite() && (0.0..=100.0).contains(v))
        .map(|v| (v * 10.0).round() as u16)
}

// Only the three-character ASCII volume label, never an arbitrary path.
pub(crate) fn drive_letter(label: &str) -> Option<u8> {
    match label.as_bytes() {
        [letter, b':', b'\\'] if letter.is_ascii_uppercase() => Some(*letter),
        _ => None,
    }
}

fn whole_percent(value: Option<f64>) -> Option<u16> {
    value
        .filter(|v| v.is_finite() && (0.0..=100.0).contains(v))
        .map(|v| v.round() as u16)
}

#[derive(Serialize)]
struct Sample<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    version: u8,
    telemetry_version: u8,
    session: &'a str,
    seq: u32,
    state: &'static str,
    sample_age_ms: Option<u32>,
    cpu_pct_x10: Option<u16>,
    ram_pct_x10: Option<u16>,
    gpu_pct_x10: Option<u16>,
    disk_pct_x10: Option<u16>,
}

fn sample_frame(
    reading: CachedReading,
    now: Instant,
    nonce: &Nonce,
    seq: u32,
    version: u8,
) -> Result<Vec<u8>, Error> {
    let mut values = if version == 2 {
        reading.values.map(whole_percent)
    } else {
        reading.values.map(percent)
    };
    let mut age = reading
        .measured_at
        .and_then(|t| now.checked_duration_since(t))
        .map(|d| d.as_millis().min(u128::from(u32::MAX)) as u32);
    if age.is_none() || values.iter().all(Option::is_none) {
        age = None;
        values = [None; 4];
    }
    let state = if reading.paused {
        "paused"
    } else if age.is_some_and(|v| v < LIVE_TTL_MS) {
        "live"
    } else {
        age = None;
        values = [None; 4];
        "unavailable"
    };
    let [cpu_pct_x10, ram_pct_x10, gpu_pct_x10, disk_pct_x10] = values;
    let sample = Sample {
        kind: "telemetry_sample",
        version: 1,
        telemetry_version: version,
        session: nonce.as_str(),
        seq,
        state,
        sample_age_ms: age,
        cpu_pct_x10,
        ram_pct_x10,
        gpu_pct_x10,
        disk_pct_x10,
    };
    let mut frame = PREFIX.to_vec();
    let mut encoded = serde_json::to_string(&sample).map_err(|_| Error::Protocol)?;
    if version == 2 {
        // V2 carries whole presentation integers and bounded label enums.
        encoded = encoded.replace("_pct_x10", "_pct");
        encoded.pop();
        let gpu_kind = u8::from(age.is_some() && reading.gpu_integrated);
        let disk_letter = if age.is_some() {
            reading.disk_letter.unwrap_or(0)
        } else {
            0
        };
        encoded.push_str(&format!(
            ",\"gpu_kind\":{gpu_kind},\"disk_letter\":{disk_letter}}}"
        ));
    }
    frame.extend(encoded.as_bytes());
    if frame.len() > MAX_LINE_BYTES {
        return Err(Error::Limit);
    }
    frame.push(b'\n');
    Ok(frame)
}

/// One exclusive connection. No thread, retries or queued frames. Dropping this
/// value closes the connection; the native worker drives it at deadlines.
pub struct HostSession<T: Transport> {
    transport: Option<T>,
    consent: Consent,
    nonce: Nonce,
    sequence: u32,
    last_sent: Option<Instant>,
    version: u8,
    last_reading: Option<CachedReading>,
}

impl<T: Transport> HostSession<T> {
    pub fn start(
        current: &Snapshot,
        record: Option<&RememberedDisplay>,
        consent: Consent,
        nonce: Nonce,
        factory: &mut impl TransportFactory<Connection = T>,
        mut authorized: impl FnMut() -> bool,
    ) -> Result<Self, Error> {
        consent.current(current, record, authorized())?;
        let start = Instant::now();
        let mut transport = factory.open_exclusive(&consent.candidate, CONFIG, budget(start)?)?;
        check(&mut authorized)?;
        transport.write_all(&hello(&nonce), budget(start)?)?;
        let line = read_line(&mut transport, start, &mut authorized)?;
        let verified = Decoder::default()
            .push(&line, &nonce)
            .map_err(|_| Error::Protocol)?
            .ok_or(Error::Protocol)?;
        if !consent.record.matches(&verified) {
            return Err(Error::Identity);
        }
        let version = if consent.record.presentation_v2() {
            2
        } else {
            1
        };
        let negotiate = Instant::now();
        check(&mut authorized)?;
        transport.write_all(
            &control("telemetry_open", &nonce, version),
            budget(negotiate)?,
        )?;
        let line = read_line(&mut transport, negotiate, &mut authorized)?;
        let expected = control("telemetry_ready", &nonce, version);
        // Accept the exact canonical frame, allowing only the optional CR before LF.
        let matches = line == expected
            || (line.ends_with(b"\r\n")
                && line[..line.len() - 2] == expected[..expected.len() - 1]);
        if !matches {
            return Err(Error::Protocol);
        }
        check(&mut authorized)?;
        Ok(Self {
            transport: Some(transport),
            consent,
            nonce,
            sequence: 0,
            last_sent: None,
            version,
            last_reading: None,
        })
    }

    /// Drive from a dedicated worker, never the UI thread. A false/changed
    /// authorization closes even when no sample is due. Cache reads happen only
    /// after readiness and cadence checks. No extra sampling is requested.
    pub fn tick(
        &mut self,
        current: &Snapshot,
        record: Option<&RememberedDisplay>,
        source: &impl MetricSource,
        mut authorized: impl FnMut() -> bool,
    ) -> Result<bool, Error> {
        let result = self.tick_at(current, record, source, &mut authorized, Instant::now());
        if result.is_err() {
            self.transport.take();
        }
        result
    }

    fn tick_at(
        &mut self,
        current: &Snapshot,
        record: Option<&RememberedDisplay>,
        source: &impl MetricSource,
        authorized: &mut impl FnMut() -> bool,
        now: Instant,
    ) -> Result<bool, Error> {
        self.consent.current(current, record, authorized())?;
        let transport = self.transport.as_mut().ok_or(Error::Stale)?;
        let interval = source.interval().clamp(MIN_INTERVAL, MAX_INTERVAL);
        if self.version == 1
            && self
                .last_sent
                .is_some_and(|last| now.saturating_duration_since(last) < interval)
        {
            return Ok(false);
        }
        let sequence = self.sequence.checked_add(1).ok_or(Error::Sequence)?;
        let reading = source.reading().map_err(|_| Error::Cache)?;
        if self.version == 2
            && let Some(last) = self.last_sent
        {
            let elapsed = now.saturating_duration_since(last);
            let changed = self.last_reading.is_none_or(|old| {
                old.measured_at != reading.measured_at || old.paused != reading.paused
            });
            if elapsed < Duration::from_millis(250) || (!changed && elapsed < interval) {
                return Ok(false);
            }
        }
        // A cache update may race the cadence clock; use the current monotonic
        // instant as an upper bound in production, not the cache publication time.
        let at = now.max(Instant::now());
        let frame = sample_frame(reading, at, &self.nonce, sequence, self.version)?;
        check(authorized)?;
        transport.write_all(&frame, VERIFY_TIMEOUT)?;
        check(authorized)?;
        self.sequence = sequence;
        self.last_sent = Some(at);
        self.last_reading = Some(reading);
        Ok(true)
    }

    /// Best-effort stop. No acknowledgement or retry, and close even on failure.
    pub fn stop(mut self) -> Result<(), Error> {
        if let Some(mut transport) = self.transport.take() {
            transport.write_all(
                &control("telemetry_stop", &self.nonce, self.version),
                VERIFY_TIMEOUT,
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::external_display::protocol::{Capabilities, VerifiedDisplay};
    use std::{cell::RefCell, collections::VecDeque, rc::Rc};

    const TOKEN: &str = "00112233445566778899aabbccddeeff";
    fn nonce() -> Nonce {
        Nonce::parse(TOKEN).unwrap()
    }
    fn inventory() -> Snapshot {
        Snapshot {
            revision: 7,
            ready: true,
            available: true,
            present_interfaces: 1,
            notifications_available: true,
            candidates: vec![Candidate {
                interface_id: "locator".into(),
                port_name: Some("COM3".into()),
            }],
        }
    }
    fn record(s: &Snapshot) -> RememberedDisplay {
        RememberedDisplay::new(
            &s.candidates[0],
            VerifiedDisplay {
                device_id: "test-001".into(),
                firmware: "1.0.0".into(),
                capabilities: Capabilities {
                    width: 480,
                    height: 480,
                    touch: true,
                    brightness: true,
                },
            },
        )
    }
    fn ack() -> Vec<u8> {
        include_bytes!("../../../protocol/v1/fixtures/hello-ack.txt").to_vec()
    }

    #[derive(Default)]
    struct Trace {
        opens: usize,
        writes: Vec<Vec<u8>>,
        drops: usize,
    }
    struct MockFactory {
        trace: Rc<RefCell<Trace>>,
        reads: VecDeque<Result<Vec<u8>, TransportError>>,
    }
    struct MockTransport {
        trace: Rc<RefCell<Trace>>,
        reads: VecDeque<Result<Vec<u8>, TransportError>>,
    }
    impl TransportFactory for MockFactory {
        type Connection = MockTransport;
        fn open_exclusive(
            &mut self,
            _: &Candidate,
            config: super::super::session::SerialConfig,
            duration: Duration,
        ) -> Result<MockTransport, TransportError> {
            assert_eq!(config, CONFIG);
            assert!(duration <= VERIFY_TIMEOUT && !duration.is_zero());
            self.trace.borrow_mut().opens += 1;
            Ok(MockTransport {
                trace: self.trace.clone(),
                reads: std::mem::take(&mut self.reads),
            })
        }
    }
    impl Transport for MockTransport {
        fn write_all(&mut self, data: &[u8], duration: Duration) -> Result<(), TransportError> {
            assert!(duration <= VERIFY_TIMEOUT && !duration.is_zero());
            self.trace.borrow_mut().writes.push(data.to_vec());
            Ok(())
        }
        fn read(&mut self, buffer: &mut [u8], duration: Duration) -> Result<usize, TransportError> {
            assert!(duration <= VERIFY_TIMEOUT && !duration.is_zero());
            let b = self
                .reads
                .pop_front()
                .unwrap_or(Err(TransportError::Timeout))?;
            let n = b.len().min(buffer.len());
            buffer[..n].copy_from_slice(&b[..n]);
            if n < b.len() {
                self.reads.push_front(Ok(b[n..].to_vec()));
            }
            Ok(n)
        }
    }
    impl Drop for MockTransport {
        fn drop(&mut self) {
            self.trace.borrow_mut().drops += 1;
        }
    }
    fn factory(reads: Vec<Result<Vec<u8>, TransportError>>) -> MockFactory {
        MockFactory {
            trace: Rc::new(RefCell::new(Trace::default())),
            reads: reads.into(),
        }
    }
    fn ready() -> Vec<u8> {
        control("telemetry_ready", &nonce(), 1)
    }
    fn start(
        s: &Snapshot,
        record: &RememberedDisplay,
        f: &mut MockFactory,
    ) -> Result<HostSession<MockTransport>, Error> {
        HostSession::start(
            s,
            Some(record),
            Consent::new(s, record, true).unwrap(),
            nonce(),
            f,
            || true,
        )
    }
    struct Source {
        reading: CachedReading,
        interval: Duration,
        reads: std::cell::Cell<usize>,
    }
    impl MetricSource for Source {
        fn reading(&self) -> Result<CachedReading, String> {
            self.reads.set(self.reads.get() + 1);
            Ok(self.reading)
        }
        fn interval(&self) -> Duration {
            self.interval
        }
    }
    fn sample(t: Instant) -> CachedReading {
        CachedReading {
            paused: false,
            measured_at: Some(t),
            values: [Some(12.3), Some(45.6), None, Some(78.9)],
            gpu_integrated: false,
            disk_letter: None,
        }
    }
    fn source(t: Instant, seconds: u64) -> Source {
        Source {
            reading: sample(t),
            interval: Duration::from_secs(seconds),
            reads: std::cell::Cell::new(0),
        }
    }
    fn payload(frame: &[u8]) -> serde_json::Value {
        serde_json::from_slice(&frame[4..]).unwrap()
    }

    #[test]
    fn shared_telemetry_vectors_match_rust_wire_bytes() {
        let fixtures = include_str!("../../../protocol/v1/fixtures/telemetry-v1.jsonl");
        let lines: Vec<_> = fixtures.lines().collect();
        let t = Instant::now();
        let live = sample(t);
        let frozen = CachedReading {
            paused: true,
            ..live
        };
        let none = CachedReading {
            paused: false,
            measured_at: None,
            values: [None; 4],
            gpu_integrated: false,
            disk_letter: None,
        };
        let expected = [
            control("telemetry_open", &nonce(), 1),
            ready(),
            sample_frame(live, t, &nonce(), 1, 1).unwrap(),
            sample_frame(
                frozen,
                t + Duration::from_millis(u64::from(u32::MAX)),
                &nonce(),
                2,
                1,
            )
            .unwrap(),
            sample_frame(none, t, &nonce(), 3, 1).unwrap(),
            control("telemetry_stop", &nonce(), 1),
        ];
        assert_eq!(lines.len(), expected.len());
        for (line, bytes) in lines.iter().zip(expected) {
            assert_eq!(format!("{line}\n").as_bytes(), bytes);
        }
    }

    #[test]
    fn unavailable_invalid_and_stale_are_never_zero_filled() {
        let now = Instant::now();
        let mut r = sample(now);
        r.values = [Some(0.0), Some(f64::NAN), Some(101.0), Some(-1.0)];
        let p = payload(&sample_frame(r, now, &nonce(), 1, 1).unwrap());
        assert_eq!(p["cpu_pct_x10"], 0);
        assert!(
            p["ram_pct_x10"].is_null() && p["gpu_pct_x10"].is_null() && p["disk_pct_x10"].is_null()
        );
        assert_eq!(p["state"], "live");
        let p = payload(&sample_frame(r, now + Duration::from_secs(10), &nonce(), 2, 1).unwrap());
        assert_eq!(p["state"], "unavailable");
        assert!(p["cpu_pct_x10"].is_null() && p["sample_age_ms"].is_null());
        r.paused = true;
        let p = payload(&sample_frame(r, now + Duration::from_secs(30), &nonce(), 3, 1).unwrap());
        assert_eq!(p["state"], "paused");
        assert_eq!(p["sample_age_ms"], 30_000);
        r.measured_at = None;
        let p = payload(&sample_frame(r, now, &nonce(), 4, 1).unwrap());
        assert_eq!(p["state"], "paused");
        assert!(p["sample_age_ms"].is_null() && p["cpu_pct_x10"].is_null());
    }

    #[test]
    fn v2_rounds_original_value_and_bounds_labels() {
        let now = Instant::now();
        let mut reading = sample(now);
        reading.values = [Some(12.49), Some(12.5), None, Some(100.0)];
        reading.gpu_integrated = true;
        reading.disk_letter = drive_letter("D:\\");
        let frame = sample_frame(reading, now, &nonce(), 1, 2).unwrap();
        let p = payload(&frame);
        assert_eq!(p["telemetry_version"], 2);
        assert_eq!(p["cpu_pct"], 12);
        assert_eq!(p["ram_pct"], 13);
        assert!(p["gpu_pct"].is_null());
        assert_eq!(p["disk_pct"], 100);
        assert_eq!(p["gpu_kind"], 1);
        assert_eq!(p["disk_letter"], 68);
        assert_eq!(drive_letter("/home/user"), None);
        assert_eq!(drive_letter("D:\\private"), None);
        assert_eq!(drive_letter("C:\\"), Some(67));
        assert!(frame.len() <= MAX_LINE_BYTES + 1);
    }

    #[test]
    fn denied_stale_and_changed_record_never_open() {
        let s = inventory();
        let r = record(&s);
        assert!(matches!(Consent::new(&s, &r, false), Err(Error::Denied)));
        let mut f = factory(vec![]);
        let mut changed = s.clone();
        changed.revision += 1;
        let consent = Consent::new(&s, &r, true).unwrap();
        assert!(matches!(
            HostSession::start(&changed, Some(&r), consent, nonce(), &mut f, || true),
            Err(Error::Stale)
        ));
        let consent = Consent::new(&s, &r, true).unwrap();
        assert!(matches!(
            HostSession::start(&s, None, consent, nonce(), &mut f, || true),
            Err(Error::Stale)
        ));
        assert_eq!(f.trace.borrow().opens, 0);
    }

    #[test]
    fn verification_only_firmware_never_gets_samples() {
        let s = inventory();
        let r = record(&s);
        let mut f = factory(vec![Ok(ack()), Err(TransportError::Timeout)]);
        assert!(matches!(
            start(&s, &r, &mut f),
            Err(Error::Transport(TransportError::Timeout))
        ));
        let tr = f.trace.borrow();
        assert_eq!(tr.opens, 1);
        assert_eq!(tr.drops, 1);
        assert_eq!(
            tr.writes,
            [hello(&nonce()), control("telemetry_open", &nonce(), 1)]
        );
    }

    #[test]
    fn mismatched_identity_or_ready_fails_closed() {
        let s = inventory();
        let r = record(&s);
        let mismatch = String::from_utf8(ack())
            .unwrap()
            .replace("test-001", "other-id")
            .into_bytes();
        let mut f = factory(vec![Ok(mismatch)]);
        assert!(matches!(start(&s, &r, &mut f), Err(Error::Identity)));
        assert_eq!(f.trace.borrow().writes.len(), 1);
        assert_eq!(f.trace.borrow().drops, 1);
        let noncanonical = String::from_utf8(ready())
            .unwrap()
            .replace("{", "{ ")
            .into_bytes();
        let mut f = factory(vec![Ok(ack()), Ok(noncanonical)]);
        assert!(matches!(start(&s, &r, &mut f), Err(Error::Protocol)));
        assert_eq!(f.trace.borrow().drops, 1);
        let mut f = factory(vec![
            Ok(ack()),
            Ok(control(
                "telemetry_ready",
                &Nonce::parse("ffffffffffffffffffffffffffffffff").unwrap(),
                1,
            )),
        ]);
        assert!(matches!(start(&s, &r, &mut f), Err(Error::Protocol)));
    }

    #[test]
    fn fragmented_ready_and_crlf_are_accepted_with_bounded_lines() {
        let s = inventory();
        let r = record(&s);
        let mut wire = ready();
        wire.insert(wire.len() - 1, b'\r');
        let mut f = factory(vec![
            Ok(ack()),
            Ok(b"boot log\n".to_vec()),
            Ok(wire[..10].to_vec()),
            Ok(wire[10..].to_vec()),
        ]);
        let session = start(&s, &r, &mut f).unwrap();
        session.stop().unwrap();
        assert_eq!(
            f.trace.borrow().writes.last().unwrap(),
            &control("telemetry_stop", &nonce(), 1)
        );
        assert_eq!(f.trace.borrow().drops, 1);
        let mut over = PREFIX.to_vec();
        over.extend(vec![b'x'; MAX_LINE_BYTES]);
        over.push(b'\n');
        let mut f = factory(vec![Ok(ack()), Ok(over)]);
        assert!(matches!(start(&s, &r, &mut f), Err(Error::Protocol)));
        let mut f = factory(vec![Ok(ack()), Ok(vec![b'x'; MAX_RESPONSE_BYTES + 256])]);
        assert!(matches!(start(&s, &r, &mut f), Err(Error::Limit)));
    }

    #[test]
    fn cadence_reads_latest_only_and_sequence_is_monotonic() {
        let s = inventory();
        let r = record(&s);
        let t = Instant::now();
        let mut f = factory(vec![Ok(ack()), Ok(ready())]);
        let mut host = start(&s, &r, &mut f).unwrap();
        let src = source(t, 5);
        assert!(host.tick_at(&s, Some(&r), &src, &mut || true, t).unwrap());
        let first = host.last_sent.unwrap();
        assert!(
            !host
                .tick_at(
                    &s,
                    Some(&r),
                    &src,
                    &mut || true,
                    first + Duration::from_secs(4)
                )
                .unwrap()
        );
        assert_eq!(src.reads.get(), 1);
        let newer = source(first + Duration::from_secs(5), 5);
        assert!(
            host.tick_at(
                &s,
                Some(&r),
                &newer,
                &mut || true,
                first + Duration::from_secs(5)
            )
            .unwrap()
        );
        let second = host.last_sent.unwrap();
        let expanded = source(second, 2);
        assert!(
            !host
                .tick_at(
                    &s,
                    Some(&r),
                    &expanded,
                    &mut || true,
                    second + Duration::from_secs(1)
                )
                .unwrap()
        );
        assert!(
            host.tick_at(
                &s,
                Some(&r),
                &expanded,
                &mut || true,
                second + Duration::from_secs(2)
            )
            .unwrap()
        );
        let tr = f.trace.borrow();
        assert_eq!(tr.writes.len(), 5);
        for (i, bytes) in tr.writes[2..].iter().enumerate() {
            assert_eq!(payload(bytes)["seq"], i + 1);
        }
    }

    #[test]
    fn v2_dispatches_new_cache_before_heartbeat() {
        let s = inventory();
        let r = RememberedDisplay::new(
            &s.candidates[0],
            VerifiedDisplay {
                device_id: "test-001".into(),
                firmware: "0.3.1-main".into(),
                capabilities: Capabilities {
                    width: 480,
                    height: 480,
                    touch: true,
                    brightness: true,
                },
            },
        );
        let ack2 = String::from_utf8(ack())
            .unwrap()
            .replace("1.0.0", "0.3.1-main")
            .into_bytes();
        let mut f = factory(vec![Ok(ack2), Ok(control("telemetry_ready", &nonce(), 2))]);
        let mut host = start(&s, &r, &mut f).unwrap();
        let t = Instant::now();
        let src = source(t, 5);
        assert!(host.tick_at(&s, Some(&r), &src, &mut || true, t).unwrap());
        let first = host.last_sent.unwrap();
        let next = first + Duration::from_millis(250);
        let mut newer = source(next, 5);
        assert!(
            !host
                .tick_at(&s, Some(&r), &src, &mut || true, next)
                .unwrap()
        );
        assert!(
            host.tick_at(&s, Some(&r), &newer, &mut || true, next)
                .unwrap()
        );
        let pause = host.last_sent.unwrap() + Duration::from_millis(250);
        newer.reading.paused = true;
        assert!(
            host.tick_at(&s, Some(&r), &newer, &mut || true, pause)
                .unwrap()
        );
        host.stop().unwrap();
        let tr = f.trace.borrow();
        assert_eq!(payload(&tr.writes[2])["telemetry_version"], 2);
        assert_eq!(payload(&tr.writes[4])["state"], "paused");
        assert_eq!(
            tr.writes.last().unwrap(),
            &control("telemetry_stop", &nonce(), 2)
        );
    }

    #[test]
    fn revoke_or_discovery_change_releases_even_before_next_sample() {
        let s = inventory();
        let r = record(&s);
        for changed in [false, true] {
            let mut f = factory(vec![Ok(ack()), Ok(ready())]);
            let mut host = start(&s, &r, &mut f).unwrap();
            let src = source(Instant::now(), 5);
            let mut current = s.clone();
            if changed {
                current.revision += 1;
            }
            assert!(host.tick(&current, Some(&r), &src, || changed).is_err());
            assert_eq!(src.reads.get(), 0);
            assert_eq!(f.trace.borrow().writes.len(), 2);
            assert_eq!(f.trace.borrow().drops, 1);
        }
    }

    #[test]
    fn cancellation_during_negotiation_and_sequence_wrap_do_not_send_metrics() {
        let s = inventory();
        let r = record(&s);
        let mut f = factory(vec![Ok(ack()), Ok(ready())]);
        let mut count = 0;
        let result = HostSession::start(
            &s,
            Some(&r),
            Consent::new(&s, &r, true).unwrap(),
            nonce(),
            &mut f,
            || {
                count += 1;
                count < 4
            },
        );
        assert!(matches!(result, Err(Error::Denied)));
        assert_eq!(f.trace.borrow().drops, 1);
        let mut f = factory(vec![Ok(ack()), Ok(ready())]);
        let mut host = start(&s, &r, &mut f).unwrap();
        host.sequence = u32::MAX;
        assert_eq!(
            host.tick(&s, Some(&r), &source(Instant::now(), 2), || true),
            Err(Error::Sequence)
        );
        assert_eq!(f.trace.borrow().drops, 1);
        assert_eq!(f.trace.borrow().writes.len(), 2);
    }
}
