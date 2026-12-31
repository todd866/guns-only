// Deliberately hold a camera result across a recenter or a long stall.
// No browser, model, real time or camera required.
import { test } from "node:test";
import assert from "node:assert/strict";
import { tracking } from "../apps/web/tracking.js";

test("only a fresh frame after recenter can establish the new neutral", async t => {
  let now = 100, worker, next, sent = 0;
  const poses = [];
  const button = { toggleAttribute() {}, setAttribute() {} }, centre = {};
  const video = { async play() {}, pause() {}, requestVideoFrameCallback(f) { next = f; } };
  const stream = { getVideoTracks: () => [{}], getTracks: () => [] };
  const stub = (object, key, value) => {
    const old = Object.getOwnPropertyDescriptor(object,key);
    Object.defineProperty(object,key,{configurable:true,value});
    t.after(() => old ? Object.defineProperty(object,key,old) : Reflect.deleteProperty(object,key));
  };
  stub(globalThis,"addEventListener",()=>{});
  stub(globalThis,"document",{ createElement:()=>video, addEventListener() {} });
  stub(globalThis,"navigator",{ mediaDevices:{ getUserMedia:async()=>stream } });
  stub(globalThis,"createImageBitmap",async()=>({}));
  stub(globalThis,"performance",{ now:()=>now });
  stub(globalThis,"Worker",class {
    constructor() { worker = this; }
    postMessage(data) { if (data.frame) sent++; }
    terminate() {}
  });
  tracking({head_pose:(...pose)=>poses.push(pose)},button,centre);
  button.onclick();
  const reply = data => worker.onmessage({data});
  await reply({ready:true});
  await next(now);
  now += 10;
  centre.onclick();
  now += 10;
  await reply({pose:[0.5,0]});
  assert.deepEqual(poses,[[0,0,true]],"old turn after recenter");
  now += 40;
  await next(now);
  await reply({pose:[0.01,0.02]});
  assert.deepEqual(poses.at(-1),[0.01,0.02,false]);
  now += 40;
  await next(now);
  now += 280;
  await reply({pose:[-0.5,0]});
  assert.equal(poses.length,2,"stale result after the view has begun easing home");
  await next(now);
  await reply({pose:[0.2,0.1]});
  assert.deepEqual(poses.at(-1),[0.2,0.1,false]);
  // Alternate early and late callbacks at a steady camera cadence.
  // A long gap before each run must not cause a burst of catch-up work.
  for (const hz of [24,30,60,120]) {
    const start = now + 1000;
    const accepted = [];
    for (let i = 0; i < hz*4; i++) {
      now = start + i*1000/hz + (i%2)*4;
      const before = sent;
      const tick = next;
      next = null;
      await tick(now);
      if (sent !== before) {
        assert.equal(next,null,"no second bitmap while inference is busy");
        accepted.push(now);
        await reply({pose:[0.1,0]});
      }
    }
    console.log(hz,"Hz source, frames accepted in four seconds",accepted.length);
    assert.equal(accepted.length,4*Math.min(hz,30));
    assert.ok(accepted.slice(1).every((time,i)=>time-accepted[i]>=21));
  }
  button.onclick();
  assert.deepEqual(poses.at(-1),[0,0,true]);
});

test("drag holds a wing view without a camera and lets go on release or interruption", t => {
  const poses = [], events = {}, button = { toggleAttribute() {}, setAttribute() {} };
  let flying = false, captured;
  const canvas = { clientWidth:1000, clientHeight:500, setPointerCapture:id=>{ captured=id; } };
  for (const [name,value] of Object.entries({
    document:{ addEventListener() {} }, addEventListener:(name,fn)=>{ events[name]=fn; },
    navigator:{ mediaDevices:{ getUserMedia() { assert.fail("unexpected camera"); } } },
    Worker:class { postMessage() {} terminate() {} }
  })) {
    const old = Object.getOwnPropertyDescriptor(globalThis,name);
    Object.defineProperty(globalThis,name,{configurable:true,value});
    t.after(()=>old ? Object.defineProperty(globalThis,name,old) : Reflect.deleteProperty(globalThis,name));
  }
  const frame = tracking({head_pose:(...p)=>poses.push(p)},button,{},canvas,()=>flying);
  const down = {pointerType:"mouse",pointerId:4,button:0,clientX:500,clientY:250};
  canvas.onpointerdown(down);
  flying = true;
  canvas.onpointerdown({...down,pointerType:"touch"});
  canvas.onpointerdown({...down,button:2});
  assert.equal(captured,undefined);
  canvas.onpointerdown(down);
  assert.equal(captured,4);
  canvas.onpointermove({...down,clientX:750,clientY:150});
  canvas.onpointerup({...down,pointerId:5});
  frame(0);
  frame(950);
  assert.deepEqual(poses,[[0,0,false],[0.3375,0.18,false],[0.3375,0.18,false]]);
  canvas.onpointerup(down);
  frame(performance.now());
  frame(performance.now()+700);
  assert.deepEqual(poses.slice(-2),[[0,0,false],[0,0,true]]);
  for (const stop of [events.blur,()=>{flying=false;},()=>button.onclick()]) {
    flying=true;
    canvas.onpointerdown(down);
    stop();
    frame(0);
    assert.deepEqual(poses.at(-1),[0,0,true]);
  }
  const count=poses.length;
  canvas.onpointerdown(down);
  frame(0);
  assert.equal(poses.length,count,"camera owns the view");
  button.onclick();
});

test("transfer camera frames directly, fall back once, discard delayed copies before inference", async t => {
  let now = 10, next, worker, delay = 280, failed = false;
  const button = { toggleAttribute() {}, setAttribute() {} }, centre = {};
  const frames = [], closed = [], poses = [];
  const video = { async play() {}, pause() {}, requestVideoFrameCallback(cb) { next = cb; } };
  const stream = { getVideoTracks: () => [{}], getTracks: () => [] };
  class Direct {
    constructor(source) { assert.equal(source,video); }
    close() { closed.push("direct"); }
  }
  for (const [key,value] of Object.entries({
    document:{ createElement:()=>video, addEventListener() {} }, addEventListener() {},
    navigator:{ mediaDevices:{ getUserMedia:async()=>stream } },
    performance:{ now:()=>now }, VideoFrame:Direct,
    async createImageBitmap() { now += delay; return { close:()=>closed.push("copy") }; },
    Worker:class {
      constructor() { worker=this; }
      postMessage({frame}, transfer) {
        if (!frame) return;
        assert.equal(transfer[0],frame);
        if (failed && frame instanceof Direct) throw Error("transfer unsupported");
        frames.push(frame instanceof Direct ? "direct" : "copy");
      }
      terminate() {}
    }
  })) {
    const old = Object.getOwnPropertyDescriptor(globalThis,key);
    Object.defineProperty(globalThis,key,{configurable:true,value});
    t.after(()=>old ? Object.defineProperty(globalThis,key,old) : Reflect.deleteProperty(globalThis,key));
  }
  tracking({head_pose:(...p)=>poses.push(p)},button,centre);
  button.onclick();
  const reply = data => worker.onmessage({data});
  await reply({ready:true});
  await next(now);
  await reply({pose:[0,0]});
  assert.deepEqual(frames,["direct"]);
  now += 50;
  failed = true;
  await next(now);
  assert.deepEqual(closed,["direct","copy"]);
  assert.deepEqual(frames,["direct"],"stale bitmap reached detector");
  failed = false;
  delay = 2;
  await next(now);
  assert.deepEqual(frames,["direct","copy"],"retrying failed transfer every picture");
  now += 250;
  await reply({pose:[0.5,0]});
  assert.match(button.textContent,/Waiting for frame/);
  assert.deepEqual(poses,[[0,0,false]]);
  await next(now);
  await reply({pose:null});
  assert.match(button.textContent,/Finding face/);
  now += 40;
  const copying = next(now);
  centre.onclick();
  await copying;
  assert.deepEqual(closed,["direct","copy","copy"],"old neutral entered detector");
  assert.deepEqual(frames,["direct","copy","copy"]);
  button.onclick();
});
