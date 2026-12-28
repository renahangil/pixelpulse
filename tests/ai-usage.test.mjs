import test from 'node:test';
import assert from 'node:assert/strict';
import {quotaPresentation, durationLabel} from '../src/ui/ai-usage.mjs';
const w=(minutes, usedPercent, state='current')=>({minutes,usedPercent,state});
const snap=(chatgpt,claude,enabled=true)=>({enabled,providers:{chatgpt,claude}});
const p=(...windows)=>({enabled:true,windows});
test('off by default and master off',()=>{assert.deepEqual(quotaPresentation({}),[]);assert.deepEqual(quotaPresentation(snap(p(w(300,70)),p(),false)),[])});
test('one enabled provider',()=>{assert.equal(quotaPresentation(snap(null,p(w(300,4))))[0].id,'claude')});
test('provider order and highest fresh window',()=>{const x=quotaPresentation(snap(p(w(300,30),w(10080,80)),p(w(300,40))));assert.deepEqual(x.map(y=>y.id),['chatgpt','claude']);assert.equal(x[0].highest.label,'WEEKLY')});
test('stale is never used in highest',()=>{const [x]=quotaPresentation(snap(p(w(300,99,'stale'),w(10080,4)),null));assert.equal(x.highest.usedPercent,4);assert.equal(x.windows[0].usedPercent,null)});
test('zero and full are real values',()=>{const [x]=quotaPresentation(snap(p(w(300,0),w(10080,100)),null));assert.equal(x.windows[0].usedPercent,0);assert.equal(x.highest.usedPercent,100)});
test('invalid or absent percent unavailable',()=>{for(const v of [null,NaN,Infinity,-1,101,true,'5'])assert.equal(quotaPresentation(snap(p(w(300,v)),null))[0].state,'unavailable')});
test('unknown durations are dynamic and duplicates omitted',()=>{const [x]=quotaPresentation(snap(p(w(120,9),w(120,7),w(0,50),w(45,99)),null));assert.deepEqual(x.windows.map(a=>a.label),['45M','2H']);assert.equal(durationLabel(10080),'WEEKLY')});
test('missing window is not a zero',()=>{const [x]=quotaPresentation(snap(p(),null));assert.equal(x.highest,null);assert.equal(x.state,'unavailable');assert.equal(x.windows.length,0)});
test('tie resolved by shorter duration',()=>{assert.equal(quotaPresentation(snap(p(w(10080,30),w(300,30)),null))[0].highest.minutes,300)});

// Minimal deterministic DOM double: verifies the renderer's structure and update policy, not browser layout.
import {renderAiUsage} from '../src/ui/ai-usage.mjs';
class Element {
  constructor(doc,tag){this.ownerDocument=doc;this.tag=tag;this.children=[];this.attrs={};this.hidden=false;this.replacements=0;}
  setAttribute(k,v){this.attrs[k]=v} append(...children){this.children.push(...children)}
  replaceChildren(...children){this.children=children;this.replacements++}
}
const doc={createElement:t=>new Element(doc,t),createDocumentFragment:()=>new Element(doc,'fragment')};
const strings={unavailable:'N/A',stale:'STALE',reset:'Reset'};
const textOf=node=>[node.textContent??'',...node.children.flatMap(textOf)];
const flattened=node=>[node,...node.children.flatMap(flattened)];
test('collapsed renderer contains one highest fresh window per provider',()=>{const c=doc.createElement('div');renderAiUsage(c,snap(p(w(300,30),w(10080,80)),p(w(300,24))),false,strings,String);assert.ok(textOf(c).includes('WEEKLY 80%'));assert.ok(textOf(c).includes('5H 24%'));assert.ok(!textOf(c).includes('5H 30%'));});
test('expanded renderer has 16 segments per valid window and reset text',()=>{const c=doc.createElement('div');renderAiUsage(c,snap(p({...w(300,50),resetsAt:123}),null),true,strings,String);const nodes=flattened(c);assert.equal(nodes.filter(x=>x.className?.startsWith('block')).length,16);assert.equal(nodes.filter(x=>x.className==='block ai-lit').length,8);assert.ok(textOf(c).includes('Reset: 123'));assert.ok(nodes.every(x=>!('aria-live' in x.attrs)));});
test('same presentation does not rebuild DOM and master revoke hides content',()=>{const c=doc.createElement('div');const data=snap(p(w(300,50)),null);renderAiUsage(c,data,false,strings,String);renderAiUsage(c,data,false,strings,String);assert.equal(c.replacements,1);renderAiUsage(c,{enabled:false},false,strings,String);assert.equal(c.hidden,true);assert.equal(c.replacements,2);assert.ok(!textOf(c).includes('50%'));});
test('duplicate duration fails closed consistently with Rust and LCD',()=>{const [x]=quotaPresentation(snap(p(w(300,5),w(300,90)),null));assert.equal(x.windows.length,1);assert.equal(x.windows[0].state,'unavailable');assert.equal(x.highest,null)});
