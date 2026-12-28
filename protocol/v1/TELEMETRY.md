# PP1 telemetry extension — v1 (F3.13.1)

Status: F3.13.2 adds a transport-independent Rust host engine and coherent
timestamped cache source, tested with synthetic transports and shared vectors.
No production serial worker or IPC activation, receiver, firmware update or
rendering yet. Existing verification and pairing remain unchanged.

## Transport and consent

Keep the existing PP1 hello/hello_ack grammar and exclusive 115200 8N1 serial
settings (DTR/RTS disabled). Pairing permits identity revalidation, not metric
sharing. A separate explicit telemetry authorization is required before opening
a streaming session. In that same exclusive session, perform a fresh hello and
match the remembered locator, identity and board profile; do not use COM number
as identity. The nonce correlates the session, not cryptographic authentication.

After a valid hello_ack, send telemetry_open with session equal to that hello
nonce; require matching telemetry_ready within a bounded 3 s negotiation
deadline. No samples before readiness. A verification-only firmware does not
respond to this extension: timeout, close, no samples. Unknown version,
mismatch, invalid PP1 response, disconnect, revocation or shutdown ends the
session and releases the port. No automatic in-session retries. A new session
requires fresh negotiation. A best-effort telemetry_stop ends authorized output;
no acknowledgement is required. No arbitrary commands or firmware writes.

## Wire format

Same PP1 prefix and LF (CRLF accepted); maximum 512 bytes before LF,
including prefix and optional CR. For **extension messages only**, use compact
canonical ASCII JSON, exact keys in the following order, no whitespace outside
strings, escapes, duplicate, additional or missing fields. All messages have
version=1 (base protocol) and telemetry_version=1 (extension), session is 32
lowercase hex digits. All examples synthetic.

```text
PP1 {"type":"telemetry_open","version":1,"telemetry_version":1,"session":"00112233445566778899aabbccddeeff"}
PP1 {"type":"telemetry_ready","version":1,"telemetry_version":1,"session":"00112233445566778899aabbccddeeff"}
PP1 {"type":"telemetry_sample","version":1,"telemetry_version":1,"session":"00112233445566778899aabbccddeeff","seq":1,"state":"live","sample_age_ms":0,"cpu_pct_x10":123,"ram_pct_x10":456,"gpu_pct_x10":null,"disk_pct_x10":789}
PP1 {"type":"telemetry_stop","version":1,"telemetry_version":1,"session":"00112233445566778899aabbccddeeff"}
```

Sample fields map only to the single existing cache snapshot:

| Field | Source | Unit |
| --- | --- | --- |
| cpu_pct_x10 | cpu_percent | 0.1% |
| ram_pct_x10 | ram_percent | 0.1% |
| gpu_pct_x10 | gpu.usage_percent | 0.1% |
| disk_pct_x10 | disk.used_percent | 0.1% |

Each metric is integer 0..1000 or null (unavailable); 0 is valid. Validate
finite source in 0..100 before multiplying by ten and rounding to nearest
integer (half up). Missing/out-of-range values become null, never fake zero.
No device identifiers, volume labels, AI, temperatures, VRAM, logs or personal
data in samples. No additions without a versioned contract change.

seq is uint32 1..4294967295, strictly increasing within the session (gaps
permitted); reject duplicates/reordering; renegotiate before wrap.
sample_age_ms measures age from the actual monotonic collection time, not
serialization or cache revision. The host cache attaches the conservative collection-start timestamp and
coherent pause state to the cached snapshot; no new collector is allowed.

- live: at least one non-null metric; age integer 0..9999.
- paused: frozen metrics, age uint32 (saturate), or all null and age null if
  no valid sample exists. Frozen values must be visibly labelled paused.
- unavailable: all metrics and age null; no snapshot or stale/invalid source.

At receipt, live data expires when age + monotonic elapsed since receipt >=
10000 ms; all states expire after 10000 ms without a new accepted sample.
Expire/stop/disconnect clears presentation to unavailable; no last-good
data masquerading as fresh. A paused frame does not imply live freshness.
A stale live frame cannot refresh the measurement age.

## Resource boundaries

At most one sample per 2 s; reuse 2 s expanded / 5 s collapsed cache cadence
and latest-only bounded queue (one frame); do not accumulate retries or
perform extra sensor reads. No device or authorization preserves existing
hidden sampling suspension. A future active external-display sampling policy
must reuse the same collector and be independently approved and measured.
Maximum wire usage 513 bytes / 2 s = 256.5 B/s (2.23% of theoretical 11520 B/s
at 115200 8N1), excluding negotiation and unrelated UART logs. This is a
calculated upper bound, not a measured throughput/latency result.

The dependency-free Node reference and synthetic fixtures are executable
specification tests only; not included in the production binary. Future Rust
and firmware implementations must independently pass these vectors and
physical checks before activation. No claim of universal compatibility.

### Firmware implementation gate (F3.13.3)

CIY1 telemetry receiver implements the canonical frames in an isolated build-only target, with bounded storage and fail-closed state. Portable tests and CI builds precede any physical write. Host transport integration, display rendering and live hardware validation remain separate gates.

### F3.13.4 native host integration

The Settings-only metric sharing controls require fresh explicit session consent and a revalidated receiver (0.2.0-telemetry). The worker uses a single exclusive native serial lease shared with verification, reads only the existing cache, and closes on stop, revision/identity/epoch changes, disconnect or shutdown. Pairing persistence does not persist sharing permission; no automatic sharing retry or firmware operation. Physical host performance and end-to-end display rendering remain separate gates.


## Negotiated presentation telemetry v2 (MAIN 0.3.1-main)

PP1 hello/ack envelope stays version 1. Only the exact firmware identity
0.3.1-main can negotiate telemetry_version 2; existing firmware uses v1
unchanged. Open/ready/stop keep their canonical fields with telemetry_version
2. Sample canonical ordering is unchanged through sample_age_ms, then
cpu_pct, ram_pct, gpu_pct, disk_pct (integer 0–100 or null), gpu_kind (0
generic GPU, 1 iGPU), disk_letter (0 generic DISK, ASCII 65–90 otherwise).
No arbitrary strings or paths. Metadata is zero when no measurement exists.
Example:
```text
PP1 {"type":"telemetry_sample","version":1,"telemetry_version":2,"session":"00112233445566778899aabbccddeeff","seq":1,"state":"live","sample_age_ms":0,"cpu_pct":12,"ram_pct":13,"gpu_pct":null,"disk_pct":100,"gpu_kind":1,"disk_letter":68}
```
Whole percentages are rounded once from the original cached measurement.
Strict parsing, ownership, explicit consent, age TTL, sequence, stop and
fail-closed behavior remain. No sample or stop ACK. V2 checks the cache at
250 ms intervals and sends newly published snapshots or pause changes,
with a 2/5 s heartbeat and no new hardware collection; v1 retains original
cadence. Physical visible skew is not proven by these timing bounds.
