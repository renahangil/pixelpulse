import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {encode,decode,metric,begin,apply,presentation} from './telemetry-contract.mjs';
const wires = readFileSync(new URL('./fixtures/telemetry-v1.jsonl', import.meta.url),'utf8').trimEnd().split(/\r?\n/).map(s=>s+'\n');
const [open,ready,live,paused,unavailable,stop] = wires.map(decode);
const session = open.session;
const start = () => begin(session,true,true,0);
const connected = () => apply(start(),ready,1);
test('six synthetic vectors round-trip exactly and accept CRLF',()=>{
  for (const wire of wires) { assert.equal(encode(decode(wire)),wire); assert.deepEqual(decode(wire.replace(/\n$/,'\r\n')),decode(wire)); }
});
test('percent mapping preserves zero, bounds and unavailable',()=>{
  assert.deepEqual([0,12.34,12.35,100,null,undefined,NaN,Infinity,-1,100.01,'10'].map(metric),[0,123,124,1000,null,null,null,null,null,null,null]);
});
test('rejects malformed, duplicate, escaped, noncanonical and oversized frames',()=>{
  for(const wire of [wires[0].replace('"version":1','"version":1,"version":1'), wires[0].replace('"version":1','"version":1.0'), wires[0].replace('"version"','"versi\\u006fn"'), wires[0].replace('{"type"','{ "type"'), wires[0].replace('PP1 ','PP2 '), wires[0].trimEnd(), 'PP1 '+ 'x'.repeat(509)+'\n', 'PP1 {bad}\n',wires[0]+wires[1]]) assert.throws(()=>decode(wire));
});
test('rejects versions, bad sessions, keys and out-of-range samples',()=>{
  for(const f of [{...live,version:2},{...live,telemetry_version:2},{...live,session:'ABC'},{...live,session:session+'\n'},{...live,extra:1},{...live,seq:0},{...live,seq:4294967296},{...live,cpu_pct_x10:1001},{...live,cpu_pct_x10:1.1},{...live,sample_age_ms:10000},{...live,state:'unknown'},{...unavailable,cpu_pct_x10:0},{...paused,sample_age_ms:null},{...live,gpu_pct_x10:undefined}]) assert.throws(()=>encode(f));
  const {cpu_pct_x10,...missing}=live; assert.throws(()=>encode(missing));
});
test('state combinations include empty pause and valid zero',()=>{
  assert.doesNotThrow(()=>encode({...unavailable,state:'paused'}));
  assert.doesNotThrow(()=>encode({...unavailable,state:'live',sample_age_ms:0,cpu_pct_x10:0}));
  assert.throws(()=>encode({...unavailable,state:'live',sample_age_ms:0}));
});
test('consent, identity, negotiation timeout and readiness gate',()=>{
  assert.throws(()=>begin(session,false,true,0)); assert.throws(()=>begin(session,true,false,0));
  assert.throws(()=>apply(start(),live,1)); assert.throws(()=>apply(start(),ready,3000));
  assert.throws(()=>apply(start(),{...ready,session:'f'.repeat(32)},1));
  assert.equal(connected().phase,'ready');
});
test('strict increasing sequence, session isolation and stop',()=>{
  const s=apply(connected(),live,20);
  assert.throws(()=>apply(s,live,21)); assert.throws(()=>apply(s,{...paused,seq:1},21));
  assert.throws(()=>apply(s,{...paused,session:'f'.repeat(32)},21));
  assert.equal(apply(s,{...paused,seq:10},21).seq,10);
  const closed=apply(s,stop,22); assert.equal(presentation(closed,22),null); assert.throws(()=>apply(closed,paused,23));
});
test('live source age and receive TTL, paused expiry, unavailable',()=>{
  const s=apply(connected(),{...live,sample_age_ms:9000},100);
  assert.ok(presentation(s,1099)); assert.equal(presentation(s,1100),null);
  const p=apply(s,paused,1200); assert.equal(presentation(p,11199).state,'paused'); assert.equal(presentation(p,11200),null);
  assert.equal(presentation(apply(p,unavailable,1300),1300).state,'unavailable');
});
test('maximum canonical sample fits framing budget',()=>{
  const f={...paused,seq:4294967295,cpu_pct_x10:1000,ram_pct_x10:1000,gpu_pct_x10:1000,disk_pct_x10:1000};
  const wire=encode(f); assert.ok(Buffer.byteLength(wire)<=512); assert.deepEqual(decode(wire.replace(/\n$/,'\r\n')),f);
  console.log('Maximum sample wire bytes (LF):',Buffer.byteLength(wire));
});
