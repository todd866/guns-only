import assert from "node:assert/strict";
import {test} from "node:test";
import {Race,laps} from "../race.mjs";
const drive={gas:true,steer:0};
const advance=(r,ticks,input=drive)=>{for(let i=0;i<ticks;i++)r.step(1/120,input);};

test("three complete laps, no finish on the first crossing, restart from the grid",()=>{
  const r=new Race(820,s=>Math.sin(s/45)*.35);
  advance(r,300);
  assert.equal(r.you.s,-15);
  advance(r,300);
  assert.ok(r.you.s>0&&!r.you.done);
  advance(r,18000);
  assert.ok(r.you.done && r.you.s>=laps*r.length);
  assert.equal(r.finish.indexOf(r.you)+1,r.rank(r.you));
  assert.equal(new Set(r.finish).size,r.finish.length);
  assert.equal(new Race(820,()=>0).finish.length,0);
});
test("drifting needs a turn and boosts on release",()=>{
  const r=new Race(800,()=>0);
  r.clock=1;r.you.v=31;r.you.s=120; // Clear of the grid and other karts.
  advance(r,70,{...drive,drift:true,steer:1});
  assert.ok(r.you.charge>.35);
  advance(r,1);
  assert.ok(r.you.boost>0 && r.you.charge===0);
});
test("pickup cooldown, ward absorbs once, briar and frost affect other racers",()=>{
  const r=new Race(800,()=>0);
  r.clock=1;
  const [you,other]=r.cars;
  const box=r.boxes[1];
  Object.assign(you,{s:box.s-.02,x:box.x,v:12});
  advance(r,1);
  assert.equal(you.spell,1);
  assert.ok(box.ready>0);
  r.cast(you);
  Object.assign(other,{s:you.s-3,x:you.x});
  advance(r,1);
  assert.ok(other.spin>0 && !you.spin);
  you.spell=2;r.cast(you);r.hit(you);
  assert.equal(you.shield,0);assert.equal(you.spin,0);
  r.hit(you);assert.ok(you.spin>0);
  Object.assign(you,{spin:0,spell:3});
  Object.assign(other,{s:you.s+8,spin:0});
  r.cast(you);advance(r,20);
  assert.ok(other.spin>0);
  you.spell=0;r.cast(you);assert.ok(you.boost>1);
});
test("the grid and final straight are clear of pickups",()=>{
  const r=new Race(880,()=>0);
  assert.ok(r.boxes.length>0);
  assert.ok(r.boxes.every(b=>b.s>100 && b.s<780));
});
