// Executable specification only: no serial, OS, sensors or application integration.
export const METRICS = ['cpu_pct_x10','ram_pct_x10','gpu_pct_x10','disk_pct_x10'];
export const TTL = 10000;
const MAX = 0xffffffff;
const types = ['telemetry_open','telemetry_ready','telemetry_sample','telemetry_stop'];
const uint = (v, max) => Number.isInteger(v) && v >= 0 && v <= max;
const assert = (condition) => { if (!condition) throw new Error('Invalid telemetry contract'); };
export function metric(value) {
  return typeof value === 'number' && Number.isFinite(value) && value >= 0 && value <= 100
    ? Math.round(value * 10) : null;
}
function canonical(f) {
  assert(f && typeof f === 'object' && !Array.isArray(f));
  const {type, version, telemetry_version, session} = f;
  assert(types.includes(type) && version === 1 && telemetry_version === 1);
  assert(typeof session === 'string' && session.length === 32 && /^[0-9a-f]{32}$/.test(session));
  const out = {type, version, telemetry_version, session};
  if (type === 'telemetry_sample') {
    const {seq, state, sample_age_ms} = f;
    assert(uint(seq, MAX) && seq > 0);
    assert(['live','paused','unavailable'].includes(state));
    const values = METRICS.map(k => f[k]);
    assert(values.every(v => v === null || uint(v, 1000)));
    const available = values.some(v => v !== null);
    if (state === 'live') assert(available && uint(sample_age_ms, TTL - 1));
    if (state === 'unavailable') assert(!available && sample_age_ms === null);
    if (state === 'paused') assert(available ? uint(sample_age_ms, MAX) : sample_age_ms === null);
    Object.assign(out, {seq, state, sample_age_ms});
    METRICS.forEach((key, i) => { out[key] = values[i]; });
  }
  assert(Object.keys(f).length === Object.keys(out).length && Object.keys(out).every(k => Object.hasOwn(f, k)));
  return out;
}
export function encode(f) {
  const wire = 'PP1 ' + JSON.stringify(canonical(f));
  assert(Buffer.byteLength(wire, 'ascii') <= 512);
  return wire + '\n';
}
export function decode(line) {
  assert(typeof line === 'string' && /^[\x20-\x7e]+\r?\n$/.test(line));
  assert(line.startsWith('PP1 ') && Buffer.byteLength(line, 'ascii') - 1 <= 512);
  const body = line.slice(4).replace(/\r?\n$/, '');
  const f = canonical(JSON.parse(body));
  // Canonical equality also rejects duplicate keys, escapes and noncanonical numbers.
  assert(JSON.stringify(f) === body);
  return f;
}
// Pure state-machine model. Caller must supply elapsed monotonic milliseconds
// and already-validated hello identity; no actual I/O or permissions here.
export function begin(session, authorized, identityMatched, now) {
  assert(authorized === true && identityMatched === true);
  canonical({type:'telemetry_open',version:1,telemetry_version:1,session});
  assert(Number.isFinite(now));
  return {session, phase:'negotiating', start:now, last:now, seq:0, sample:null};
}
export function apply(s, f, now) {
  f = canonical(f);
  assert(Number.isFinite(now) && now >= s.last && f.session === s.session);
  if (s.phase === 'negotiating') {
    assert(f.type === 'telemetry_ready' && now - s.start < 3000);
    return {...s,phase:'ready',last:now};
  }
  assert(s.phase === 'ready');
  if (f.type === 'telemetry_stop') return {...s,phase:'closed',last:now,sample:null};
  assert(f.type === 'telemetry_sample' && f.seq > s.seq);
  return {...s,last:now,seq:f.seq,sample:f};
}
export function presentation(s, now) {
  if (s.phase !== 'ready' || !s.sample || now < s.last || now - s.last >= TTL) return null;
  if (s.sample.state === 'live' && s.sample.sample_age_ms + now - s.last >= TTL) return null;
  return s.sample;
}
