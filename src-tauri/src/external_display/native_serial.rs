//! Windows-only, one-shot native transport. Not registered as an app command.
use super::{
    Candidate, Snapshot,
    discovery::summarize,
    protocol::{Nonce, VerifiedDisplay},
    session::{
        self, CONFIG, Consent, SerialConfig, Transport, TransportError, TransportFactory,
        VerifyError,
    },
};
use ::windows::Win32::{
    Devices::Communication::{
        COMMTIMEOUTS, DCB, GetCommState, NOPARITY, ONESTOPBIT, SetCommState, SetCommTimeouts,
    },
    Foundation::HANDLE,
    Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom},
};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

/// The caller must run this on a dedicated worker and supply a current snapshot.
/// The factory is private: no raw port-open API or automatic retries.
pub fn verify_native(current: &Snapshot, consent: Consent) -> Result<VerifiedDisplay, VerifyError> {
    let nonce = fresh_nonce()?;
    session::verify(current, consent, &nonce, &mut NativeFactory)
}

pub(super) fn fresh_nonce() -> Result<Nonce, TransportError> {
    let mut bytes = [0u8; 16];
    // SAFETY: writable fixed-size buffer; NULL algorithm with system-preferred RNG.
    unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }
        .ok()
        .map_err(|_| TransportError::Io)?;
    const HEX: &[u8] = b"0123456789abcdef";
    let value: String = bytes
        .iter()
        .flat_map(|b| {
            [
                HEX[(b >> 4) as usize] as char,
                HEX[(b & 15) as usize] as char,
            ]
        })
        .collect();
    Nonce::parse(&value).map_err(|_| TransportError::Io)
}

fn classify_error(code: Option<i32>) -> TransportError {
    match code {
        Some(5 | 32 | 33 | 170) => TransportError::Busy,
        Some(2 | 3 | 6 | 55 | 1167) => TransportError::Disconnected,
        Some(121 | 1460) => TransportError::Timeout,
        _ => TransportError::Io,
    }
}

fn remaining(start: Instant, budget: Duration) -> Result<Duration, TransportError> {
    budget
        .checked_sub(start.elapsed())
        .filter(|d| !d.is_zero())
        .ok_or(TransportError::Timeout)
}

fn timeouts(budget: Duration) -> Result<COMMTIMEOUTS, TransportError> {
    // Zero would imply unbounded I/O. Floor to avoid increasing the budget.
    let ms = budget.as_millis().min(u128::from(u32::MAX - 1)) as u32;
    if ms == 0 {
        return Err(TransportError::Timeout);
    }
    Ok(COMMTIMEOUTS {
        ReadIntervalTimeout: u32::MAX,
        ReadTotalTimeoutMultiplier: u32::MAX,
        ReadTotalTimeoutConstant: ms,
        WriteTotalTimeoutMultiplier: 0,
        WriteTotalTimeoutConstant: ms,
    })
}

fn configure(dcb: &mut DCB) {
    dcb.BaudRate = CONFIG.baud;
    dcb.ByteSize = CONFIG.data_bits;
    dcb.Parity = NOPARITY;
    dcb.StopBits = ONESTOPBIT;
    // fBinary only; no DTR, RTS, CTS/DSR or software flow control.
    dcb._bitfield = 1;
}

// Verification and telemetry share one process-wide exclusive slot, even
// when discovery changes to another locator. Drop closes the handle first.
static SERIAL_IN_USE: AtomicBool = AtomicBool::new(false);

struct SerialLease;

impl SerialLease {
    fn acquire() -> Result<Self, TransportError> {
        SERIAL_IN_USE
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| Self)
            .map_err(|_| TransportError::Busy)
    }
}

impl Drop for SerialLease {
    fn drop(&mut self) {
        SERIAL_IN_USE.store(false, Ordering::Release);
    }
}

pub(super) struct NativeFactory;
pub(super) struct NativeTransport {
    file: File,
    _lease: SerialLease,
}

impl NativeTransport {
    fn handle(&self) -> HANDLE {
        HANDLE(self.file.as_raw_handle())
    }
    fn set_timeouts(&self, budget: Duration) -> Result<(), TransportError> {
        let timeouts = timeouts(budget)?;
        // SAFETY: owned live handle and initialized timeout structure.
        unsafe { SetCommTimeouts(self.handle(), &timeouts) }.map_err(|_| TransportError::Io)
    }
}

impl TransportFactory for NativeFactory {
    type Connection = NativeTransport;
    fn open_exclusive(
        &mut self,
        candidate: &Candidate,
        config: SerialConfig,
        budget: Duration,
    ) -> Result<Self::Connection, TransportError> {
        if config != CONFIG {
            return Err(TransportError::Io);
        }
        let lease = SerialLease::acquire()?;
        let start = Instant::now();
        // Reconcile passive OS metadata immediately before opening. Never use COM aliases.
        let fresh = summarize(
            super::windows::enumerate().map_err(|_| TransportError::Io)?,
            false,
        );
        if !fresh.candidates.contains(candidate) {
            return Err(TransportError::Disconnected);
        }
        remaining(start, budget)?;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .open(&candidate.interface_id)
            .map_err(|e| classify_error(e.raw_os_error()))?;
        let transport = NativeTransport {
            file,
            _lease: lease,
        };
        remaining(start, budget)?;
        let mut dcb = DCB {
            DCBlength: std::mem::size_of::<DCB>() as u32,
            ..Default::default()
        };
        // SAFETY: live handle and initialized, correctly sized DCB.
        unsafe { GetCommState(transport.handle(), &mut dcb) }.map_err(|_| TransportError::Io)?;
        remaining(start, budget)?;
        configure(&mut dcb);
        // SAFETY: DCB originates from the driver and has valid 115200 8N1 settings.
        unsafe { SetCommState(transport.handle(), &dcb) }.map_err(|_| TransportError::Io)?;
        transport.set_timeouts(remaining(start, budget)?)?;
        remaining(start, budget)?;
        Ok(transport)
    }
}

impl Transport for NativeTransport {
    fn write_all(&mut self, mut bytes: &[u8], budget: Duration) -> Result<(), TransportError> {
        let start = Instant::now();
        while !bytes.is_empty() {
            self.set_timeouts(remaining(start, budget)?)?;
            remaining(start, budget)?;
            let n = self
                .file
                .write(bytes)
                .map_err(|e| classify_error(e.raw_os_error()))?;
            remaining(start, budget)?;
            if n == 0 {
                return Err(TransportError::Timeout);
            }
            bytes = &bytes[n..];
        }
        Ok(())
    }
    fn read(&mut self, buffer: &mut [u8], budget: Duration) -> Result<usize, TransportError> {
        let start = Instant::now();
        self.set_timeouts(remaining(start, budget)?)?;
        remaining(start, budget)?;
        let n = self
            .file
            .read(buffer)
            .map_err(|e| classify_error(e.raw_os_error()))?;
        remaining(start, budget)?;
        if n == 0 {
            return Err(TransportError::Timeout);
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_config_clears_control_and_flow_bits() {
        let mut dcb = DCB {
            _bitfield: u32::MAX,
            ..Default::default()
        };
        configure(&mut dcb);
        assert_eq!((dcb.BaudRate, dcb.ByteSize, dcb._bitfield), (115200, 8, 1));
        assert_eq!((dcb.Parity, dcb.StopBits), (NOPARITY, ONESTOPBIT));
    }
    #[test]
    fn timeout_is_finite_and_never_rounded_up() {
        assert!(timeouts(Duration::ZERO).is_err());
        assert!(timeouts(Duration::from_micros(999)).is_err());
        let t = timeouts(Duration::from_micros(1234)).unwrap();
        assert_eq!(
            (
                t.ReadIntervalTimeout,
                t.ReadTotalTimeoutMultiplier,
                t.ReadTotalTimeoutConstant,
                t.WriteTotalTimeoutConstant
            ),
            (u32::MAX, u32::MAX, 1, 1)
        );
    }
    #[test]
    fn native_entropy_produces_valid_distinct_challenges() {
        assert_ne!(fresh_nonce().unwrap(), fresh_nonce().unwrap());
    }
    #[test]
    fn native_error_classes_are_explicit() {
        assert_eq!(classify_error(Some(32)), TransportError::Busy);
        assert_eq!(classify_error(Some(1167)), TransportError::Disconnected);
        assert_eq!(classify_error(Some(121)), TransportError::Timeout);
        assert_eq!(classify_error(None), TransportError::Io);
    }
    #[test]
    fn nonexistent_candidate_is_rejected_without_open() {
        let candidate = Candidate {
            interface_id: "not-a-present-interface".into(),
            port_name: None,
        };
        assert!(matches!(
            NativeFactory.open_exclusive(&candidate, CONFIG, Duration::from_secs(3)),
            Err(TransportError::Disconnected)
        ));
        let lease = SerialLease::acquire().unwrap();
        assert!(matches!(SerialLease::acquire(), Err(TransportError::Busy)));
        drop(lease);
        assert!(SerialLease::acquire().is_ok());
    }
}
