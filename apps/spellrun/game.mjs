import {Race,laps,spells} from "./race.mjs";
import {closeView,look,walk,draw,length,curvature} from "./scene.mjs";
const el=s=>document.querySelector(s);
const held=new Set();
const touch=matchMedia("(pointer:coarse)").matches;
let mode="title", race=new Race(length,curvature), last=0, bank=0, cast=false, padA=false, padStart=false;
const help=touch?"Auto throttle • steer with the arrows. Hold Drift through a turn and release to boost. Collect crystals and tap Cast.":"↑ Accelerate   ↓ Brake   ← → Steer\nHold Shift through a turn, then release to boost.\nCollect crystals and cast with Space.";
el("#help").style.whiteSpace="pre-line";
el("#help").textContent=touch?"Drag to walk the apron":"WASD  Walk     /     Shift  Jog     /     Q R  Look     /     C  Camera     /     Enter  Race";
const query=new URLSearchParams(location.search);
const arrival=query.has("arrival")||document.documentElement.hasAttribute("data-apron");
let besideKart=false;
if(query.get("audioQa")==="silent"){
  for(const link of document.querySelectorAll("a"))link.href+="&audioQa=silent";
}
el("#start").hidden=false;
if(!arrival){
  el("#course").textContent="NORTH APRON  /  3 LAPS";
  el("h1").textContent="Kart trials";
}else{
  document.body.classList.add("arrival");
  // Fly comes first in the tab order. Keep the buttons still when walking up to the kart.
  el("#flights").append(el("#start"));
  el("#start").textContent="Kart trials";
  el("#help").textContent=touch?"Drag farther to jog. Swipe right side to look.":"WASD  Walk     /     Shift  Jog     /     Q R  Look     /     C  Camera     /     Enter  Fly     /     E  Race";
}
const arrivalHelp=el("#help").textContent;
const action=el("#apronAction");
action.hidden=!touch;
action.onclick=()=>{
  if(mode==="title")closeView();
  else location.reload();
};
function screen(next) {
  mode=next;
  action.hidden=mode==="race";
  action.textContent="Return to apron";
  el("#course").textContent="NORTH APRON  /  3 LAPS";
  document.body.classList.remove("arrival");
  if(next==="race"&&arrival)el("#flights").prepend(el("#start"));
  held.clear();cast=false;
  const driving=mode==="race";
  if(!driving && sound) sound.ctx.suspend().catch(()=>{});
  el("#screen").hidden=driving;
  el("header").hidden=el("footer").hidden=!driving;
  el("nav").hidden=!touch || !driving;
  el("#call").textContent="";
  if(next==="paused"){
    el("h1").textContent="Paused";
    el("#start").textContent="Resume  ↵";
    el("#help").textContent=help;
  }
  if(next==="finished"){
    const place=race.rank(race.you), time=race.clock;
    let best=time;
    try {
      best=Math.min(time, Number(localStorage.getItem("spellrun-best"))||Infinity);
      localStorage.setItem("spellrun-best",String(best));
    }catch{}
    el("h1").textContent=place===1?"Victory!":"Finish!";
    el("#help").textContent="Place "+place+" of 6   /   "+time.toFixed(2)+" s\nPersonal best   "+best.toFixed(2)+" s";
    el("#start").textContent="Race again  ↵";
  }
}
function start(){
  if(mode==="race") return;
  if(mode!=="paused") race=new Race(length,curvature);
  startSound();
  screen("race");
}
function pause(){ if(mode==="race")screen("paused");else if(mode==="paused")start(); }
el("#start").onclick=start;
el("#pause").onclick=pause;
addEventListener("blur",()=>{held.clear();if(mode==="race") screen("paused");});
addEventListener("keydown",e=>{
  if(e.ctrlKey||e.metaKey||e.altKey||e.target.tagName==="A")return;
  if(e.code==="Escape"){if(!e.repeat)pause();return;}
  if(mode==="title"&&e.code==="KeyC"){if(!e.repeat)closeView();return;}
  if(mode==="title"&&e.code==="KeyE"){e.preventDefault();if(!e.repeat)start();return;}
  if(mode==="title"&&arrival&&!besideKart&&e.code==="Enter"&&e.target.tagName!=="BUTTON"){
    e.preventDefault();if(!e.repeat)el("#fly").click();return;
  }
  if(e.code==="Enter" && mode!=="race"){e.preventDefault();if(!e.repeat)start();return;}
  if(mode==="title"){held.add(e.code);return;}
  if(mode!=="race")return;
  if(e.code==="Space"&&!e.repeat)cast=true;
  if(e.code==="Space"||e.code.startsWith("Arrow"))e.preventDefault();
  held.add(e.code);
});
addEventListener("keyup",e=>held.delete(e.code));
for(const b of document.querySelectorAll("[data-key]")){
  b.onpointerdown=e=>{b.setPointerCapture(e.pointerId);held.add(b.dataset.key);if(b.dataset.key==="Space")cast=true;};
  b.onlostpointercapture=()=>held.delete(b.dataset.key);
}
const key=(...args)=>args.some(k=>held.has(k));
const drag={x:0,z:0,jog:false};
const apron=el("#screen");
const strip=el("#flights");
let edge=0;
function measureStrip(){edge=strip.getBoundingClientRect().right;}
new ResizeObserver(measureStrip).observe(strip);
addEventListener("resize",measureStrip);
measureStrip();
apron.onpointerdown=e=>{
  if(mode!=="title"||e.target.closest("button,a"))return;
  apron.setPointerCapture(e.pointerId);
  const pan=e.clientX>innerWidth*.65;
  let prior=e.clientX;
  apron.onpointermove=m=>{
    if(pan){look((prior-m.clientX)*.008);prior=m.clientX;return;}
    drag.jog=Math.hypot(m.clientX-e.clientX,m.clientY-e.clientY)>85;
    drag.x=Math.max(-1,Math.min(1,(m.clientX-e.clientX)/48));
    drag.z=Math.max(-1,Math.min(1,(m.clientY-e.clientY)/48));
  };
};
apron.onlostpointercapture=()=>{drag.x=drag.z=0;drag.jog=false;apron.onpointermove=null;};
function frame(now){
  const dt=Math.min(.1,(now-last)/1000);last=now;
  const pad=navigator.getGamepads?.()[0];
  const btn=i=>!!pad?.buttons[i]?.pressed;
  if(btn(9)&&!padStart) {if(mode==="race")pause();else start();}
  if(btn(0)&&!padA){if(mode==="race")cast=true;else start();}
  padStart=btn(9);padA=btn(0);
  if(mode==="title"){
    const turn=Number(key("KeyQ"))-Number(key("KeyR"))-(pad?.axes[2]||0);
    const near=walk((pad?.axes[0]||0)+Number(key("ArrowRight","KeyD"))-Number(key("ArrowLeft","KeyA"))+drag.x,
      (pad?.axes[1]||0)+Number(key("ArrowDown","KeyS"))-Number(key("ArrowUp","KeyW"))+drag.z,dt,drag.jog||btn(10)||key("ShiftLeft","ShiftRight"),
      Math.abs(turn)>.1?turn*1.9:0);
    if(arrival&&near!==besideKart){
      besideKart=near;
      el("#start").textContent=near?"Drive kart  ↵":"Kart trials";
      el("#help").textContent=near?(touch?"Three laps":"Enter  Drive kart"):arrivalHelp;
      document.body.classList.toggle("arrival",!near);
    }
  }
  if(mode==="race"){
    const stick=pad?.axes[0]||0;
    const input={gas:touch||key("ArrowUp","KeyW")||btn(7),brake:key("ArrowDown","KeyS")||btn(6),
      steer:Math.abs(stick)>.12?stick:Number(key("ArrowRight","KeyD")||btn(15))-Number(key("ArrowLeft","KeyA")||btn(14)),
      drift:key("ShiftLeft","ShiftRight")||btn(5),cast};
    bank+=dt;
    while(bank>=1/120){
      race.step(1/120,input);bank-=1/120;cast=input.cast=false;
    }
    const c=race.you;
    rev(c);
    el("#place").textContent=race.rank(c)+" / 6";
    el("#lap").textContent="Lap "+Math.min(laps,1+Math.floor(Math.max(c.s,0)/length))+" / "+laps;
    el("#speed").textContent=Math.round(c.v*3.6)+" km/h";
    el("#meter i").style.width=Math.min(100,(c.boost||c.charge)/1.6*100)+"%";
    el("#spell").textContent=c.spell<0?(c.shield>0? "Ward active":""):spells[c.spell]+(touch?"  • Cast":pad?"  • A":"  • Space");
    el("#call").textContent=race.clock<0?Math.ceil(-race.clock):race.clock<.65?"Go!":race.until>race.clock?race.event:"";
    if(c.done)screen("finished");
  }
  if(mode!=="paused")draw(race,now/1000,mode==="title",edge);
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);

// Quiet motor and spell effects, created only by an explicit race start.
let sound;
function startSound() {
  if(!window.AudioContext || new URLSearchParams(location.search).get("audioQa")==="silent") return;
  if(sound){sound.ctx.resume().catch(()=>{});return;}
  try{
    const ctx=new AudioContext(), motor=ctx.createOscillator(), level=ctx.createGain(), filter=ctx.createBiquadFilter();
    motor.type="sawtooth";
    filter.frequency.value=330;
    level.gain.value=0;
    motor.connect(filter).connect(level).connect(ctx.destination);
    motor.start();
    sound={ctx,motor,level,previous:""};
  }catch{ /* The race works with audio unavailable. */ }
}
function rev(c){
  if(!sound)return;
  const {ctx,motor,level}=sound, t=ctx.currentTime;
  motor.frequency.setTargetAtTime(40+c.v*2.2+(c.drift?24:0),t,.08);
  level.gain.setTargetAtTime(c.v>0?.046:.013,t,.09);
  if(sound.previous===race.until)return;
  sound.previous=race.until;
  if(race.until<race.clock)return;
  const fx=ctx.createOscillator(), gain=ctx.createGain();
  const fall=c.spin>0;
  fx.type=fall?"triangle":"sine";
  fx.frequency.setValueAtTime(fall?360:260,t);
  fx.frequency.exponentialRampToValueAtTime(fall?45:1050,t+.21);
  gain.gain.setValueAtTime(0,t);
  gain.gain.linearRampToValueAtTime(.06,t+.014);
  gain.gain.exponentialRampToValueAtTime(.0001,t+.25);
  fx.connect(gain).connect(ctx.destination);
  fx.start();fx.stop(t+.26);
}
