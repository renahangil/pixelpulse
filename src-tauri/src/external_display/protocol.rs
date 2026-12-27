//! PixelPulse serial protocol v1. Only framed, correlated replies are accepted.
use serde::{Deserialize, Serialize};

pub const VERSION: u8 = 1;
pub const PREFIX: &[u8] = b"PP1 ";
pub const MAX_LINE_BYTES: usize = 512;
pub const BOARD: &str = "esp32-4848s040c-ciy1";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Nonce(String);

impl Nonce {
    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
    /// The real caller must supply a fresh OS-random 128-bit challenge for each attempt.
    /// This correlates messages; it is not authentication.
    pub fn parse(value: &str) -> Result<Self, ProtocolError> {
        if value.len() == 32 && value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            Ok(Self(value.to_ascii_lowercase()))
        } else {
            Err(ProtocolError::InvalidNonce)
        }
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum ProtocolError {
    InvalidNonce,
    Oversize,
    Malformed,
    UnsupportedVersion,
    UnexpectedReply,
    UnsupportedBoard,
    InvalidIdentity,
}

#[derive(Serialize)]
struct Hello<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    version: u8,
    nonce: &'a str,
}

pub fn hello(nonce: &Nonce) -> Vec<u8> {
    let mut frame = PREFIX.to_vec();
    // Serialization of this fixed type and validated string is infallible.
    frame.extend(
        serde_json::to_vec(&Hello {
            kind: "hello",
            version: VERSION,
            nonce: &nonce.0,
        })
        .expect("fixed hello serializes"),
    );
    frame.push(b'\n');
    frame
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Capabilities {
    pub width: u16,
    pub height: u16,
    pub touch: bool,
    pub brightness: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    #[serde(rename = "type")]
    kind: String,
    version: u8,
    nonce: String,
    board: String,
    device_id: String,
    firmware: String,
    capabilities: Capabilities,
}

/// Self-reported compatibility metadata, not proof of hardware identity or authority.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerifiedDisplay {
    pub device_id: String,
    pub firmware: String,
    pub capabilities: Capabilities,
}

fn safe_token(value: &str, max: usize) -> bool {
    !value.is_empty()
        && value.len() <= max
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

fn parse_reply(line: &[u8], nonce: &Nonce) -> Result<VerifiedDisplay, ProtocolError> {
    let body = line.strip_prefix(PREFIX).ok_or(ProtocolError::Malformed)?;
    let reply: Reply = serde_json::from_slice(body).map_err(|_| ProtocolError::Malformed)?;
    if reply.version != VERSION {
        return Err(ProtocolError::UnsupportedVersion);
    }
    if reply.kind != "hello_ack" || reply.nonce != nonce.0 {
        return Err(ProtocolError::UnexpectedReply);
    }
    if reply.board != BOARD || reply.capabilities.width != 480 || reply.capabilities.height != 480 {
        return Err(ProtocolError::UnsupportedBoard);
    }
    if !safe_token(&reply.device_id, 64) || !safe_token(&reply.firmware, 32) {
        return Err(ProtocolError::InvalidIdentity);
    }
    Ok(VerifiedDisplay {
        device_id: reply.device_id,
        firmware: reply.firmware,
        capabilities: reply.capabilities,
    })
}

/// Streaming LF/CRLF decoder. Boot/library logs are ignored; a malformed protocol
/// line fails closed. Long non-protocol lines are discarded until the next LF.
#[derive(Default)]
pub struct Decoder {
    line: Vec<u8>,
    discarding_log: bool,
}

impl Decoder {
    pub fn push(
        &mut self,
        bytes: &[u8],
        nonce: &Nonce,
    ) -> Result<Option<VerifiedDisplay>, ProtocolError> {
        for &byte in bytes {
            if byte == b'\n' {
                if self.discarding_log {
                    self.discarding_log = false;
                    continue;
                }
                let line = self.line.strip_suffix(b"\r").unwrap_or(&self.line);
                let result = if line.starts_with(PREFIX) {
                    Some(parse_reply(line, nonce))
                } else {
                    None
                };
                self.line.clear();
                if let Some(result) = result {
                    return result.map(Some);
                }
            } else if !self.discarding_log {
                if self.line.len() == MAX_LINE_BYTES {
                    if self.line.starts_with(PREFIX) {
                        return Err(ProtocolError::Oversize);
                    }
                    self.line.clear();
                    self.discarding_log = true;
                } else {
                    self.line.push(byte);
                }
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_NONCE: &str = "00112233445566778899aabbccddeeff";
    fn nonce() -> Nonce {
        Nonce::parse(TEST_NONCE).unwrap()
    }
    fn reply() -> String {
        format!(
            r#"PP1 {{"type":"hello_ack","version":1,"nonce":"{TEST_NONCE}","board":"esp32-4848s040c-ciy1","device_id":"device-01","firmware":"1.0.0","capabilities":{{"width":480,"height":480,"touch":true,"brightness":true}}}}"#
        )
    }

    #[test]
    fn shared_protocol_fixtures_match_host_codec() {
        let request = include_str!("../../../protocol/v1/fixtures/hello.txt");
        let reply = include_str!("../../../protocol/v1/fixtures/hello-ack.txt");
        assert_eq!(hello(&nonce()), request.as_bytes());
        let display = Decoder::default()
            .push(reply.as_bytes(), &nonce())
            .unwrap()
            .unwrap();
        assert_eq!(display.device_id, "test-001");
        assert!(display.capabilities.touch);
    }

    #[test]
    fn hello_is_fixed_and_nonce_is_validated() {
        assert!(Nonce::parse("not-a-nonce").is_err());
        assert_eq!(
            String::from_utf8(hello(&nonce())).unwrap(),
            format!("PP1 {{\"type\":\"hello\",\"version\":1,\"nonce\":\"{TEST_NONCE}\"}}\n")
        );
    }

    #[test]
    fn fragmented_reply_and_interleaved_logs() {
        let mut decoder = Decoder::default();
        assert_eq!(decoder.push(b"[W] starting\nPP", &nonce()), Ok(None));
        let response = reply();
        assert_eq!(decoder.push(&response.as_bytes()[2..], &nonce()), Ok(None));
        let display = decoder.push(b"\r\n", &nonce()).unwrap().unwrap();
        assert_eq!(display.device_id, "device-01");
        assert!(display.capabilities.touch);
    }

    #[test]
    fn wrong_version_nonce_board_and_identity_fail_closed() {
        for (value, expected) in [
            (
                reply().replace("\"version\":1", "\"version\":2"),
                ProtocolError::UnsupportedVersion,
            ),
            (
                reply().replace(TEST_NONCE, "ffffffffffffffffffffffffffffffff"),
                ProtocolError::UnexpectedReply,
            ),
            (
                reply().replace(BOARD, "unknown-board"),
                ProtocolError::UnsupportedBoard,
            ),
            (
                reply().replace("\"width\":480", "\"width\":800"),
                ProtocolError::UnsupportedBoard,
            ),
            (
                reply().replace("device-01", "invalid/id"),
                ProtocolError::InvalidIdentity,
            ),
            (
                reply().replace("\"touch\":true", "\"touch\":true,\"unknown\":true"),
                ProtocolError::Malformed,
            ),
            (
                reply().replace("\"version\":1", "\"version\":1,\"version\":1"),
                ProtocolError::Malformed,
            ),
        ] {
            assert_eq!(
                Decoder::default().push(format!("{value}\n").as_bytes(), &nonce()),
                Err(expected)
            );
        }
    }

    #[test]
    fn oversized_protocol_rejected_and_oversized_logs_discarded() {
        let mut line = PREFIX.to_vec();
        line.extend(vec![b'x'; MAX_LINE_BYTES]);
        assert_eq!(
            Decoder::default().push(&line, &nonce()),
            Err(ProtocolError::Oversize)
        );
        let mut decoder = Decoder::default();
        assert_eq!(
            decoder.push(&vec![b'x'; MAX_LINE_BYTES * 2], &nonce()),
            Ok(None)
        );
        assert!(
            decoder
                .push(format!("\n{}\n", reply()).as_bytes(), &nonce())
                .unwrap()
                .is_some()
        );
        assert_eq!(
            decoder.push(b"PP1 \xff\n", &nonce()),
            Err(ProtocolError::Malformed)
        );
    }
}
