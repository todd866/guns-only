import {rigTests} from "./rig.mjs";
import assert from "node:assert/strict";
import {test,after} from "node:test";
import {copyFile,mkdtemp,unlink,rmdir} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {pathToFileURL} from "node:url";

// Read the articulated toe in its own frame, independently of the heel.
const solePoints=boot=>[
  boot.localToWorld(new Vector3(0,-.092,-.09)),
  boot.getObjectByName("toe tread").getWorldPosition(new Vector3())
];

// Reproduce the adjacent modules installed by pack.sh without a browser.
const dir=await mkdtemp(join(tmpdir(),"pilot-"));
const helmet=join(dir,"helmet.mjs");
const stride=join(dir,"stride.mjs");
const pilot=join(dir,"pilot.mjs"),engine=join(dir,"three.module.js");
after(async()=>{
  await unlink(helmet);
  await unlink(stride);
  await unlink(pilot);
  await unlink(engine);
  await rmdir(dir);
});
await copyFile(new URL("../helmet.mjs",import.meta.url),helmet);
await copyFile(new URL("../stride.mjs",import.meta.url),stride);
await copyFile(new URL("../pilot.mjs",import.meta.url),pilot);
await copyFile(new URL("../../../web/wwwroot/vendor/three.module.js",import.meta.url),engine);
const {Group,Vector3}=await import(pathToFileURL(engine));
const {aircrew,StrideMemory,reference,steer,walkApron,runningOrbit}=await import(pathToFileURL(pilot));

for(const fps of [30,60,120])test("plant, reverse, settle and look around at "+fps+" fps",()=>{
  const root=new Group(),move=aircrew(root),dt=1/fps;
  const hips=root.getObjectByName("pelvis"),head=root.getObjectByName("helmet");
  const boots=["left boot","right boot"].map(name=>root.getObjectByName(name));
  const strides=[0,0],last=[new Vector3(),new Vector3()];
  const previousSoles=[];
  let planted=0,scan=0;
  for(let i=0;i<fps*8;i++){
    const t=i*dt,z=1.65*(Math.min(2,Math.max(0,t-2))-Math.min(2,t));
    move(new Vector3(0,0,z),dt);
    assert.ok(hips.position.y>.81 && hips.position.y<.95,"preserve leg reach at "+t);
    let held=false;
    for(const [j,boot] of boots.entries()){
      const world=boot.position.clone().add(root.position);
      assert.ok(world.y>=.091,"boot went through concrete");
      if(world.y>.15 && last[j].y<=.15)strides[j]++;
      // Heel and toe take turns bearing weight. A planted tread
      // can stay fixed while the ankle rolls forward above it.
      const sole=solePoints(boot);
      if(previousSoles[j]&&sole.some((point,k)=>point.y<.0001&&
          point.distanceTo(previousSoles[j][k])<.0001))held=true;
      previousSoles[j]=sole;
      if(t>5)assert.ok(world.distanceTo(last[j])<.0001,"sliding at rest");
      last[j].copy(world);
    }
    if(t>.5 && t<1.9 && held)planted++;
    if(t>5)scan=Math.max(scan,Math.abs(head.rotation.y));
  }
  assert.equal(planted,Math.round(fps*1.4)-1,"a tread should stay planted throughout the walk");
  assert.ok(strides.every(n=>n>=4 && n<=9),"both boots swing at a walking cadence");
  assert.ok(scan>.16,"head moves independently at rest");
});

for(const fps of [30,60,120])test("jog has a flight phase and a planted stance at "+fps+" fps",()=>{
  const root=new Group(),move=aircrew(root);
  const boots=["left boot","right boot"].map(name=>root.getObjectByName(name));
  const shin=root.getObjectByName("left shin");
  let airborne=0,supported=0,previous,previousSoles;
  for(let i=0;i<fps*4;i++){
    const t=i/fps;
    move(new Vector3(0,0,-3.2*Math.min(t,2)),1/fps);
    const feet=boots.map(b=>b.getWorldPosition(new Vector3()));
    // The ankle rises well before toe-off. Use the actual sole corners
    // for both flight and support, retaining the ankle speed check below.
    const soles=boots.flatMap(b=>solePoints(b));
    if(t>1 && t<2){
      if(soles.every(v=>v.y>.0005))airborne++;
      if(soles.some((v,j)=>v.y<.0005 && v.distanceTo(previousSoles[j])<.0001))supported++;
      for(const [j,v] of feet.entries()){
        assert.ok(v.y<.53 && v.y>=.091,"heel recovery stays in reach");
        assert.ok(v.distanceTo(previous[j])*fps<12,"no discontinuity at toe-off");
      }
    }
    if(t>3){
      assert.ok(feet.every(v=>v.y<.094),"both boots return to the ground");
      assert.ok(shin.getWorldDirection(new Vector3()).z<-.9,"knee pads face forward");
    }
    previous=feet;
    previousSoles=soles;
  }
  assert.ok(airborne>.18*fps && airborne<.45*fps);
  assert.ok(supported>.48*fps);
});

test("forward estimate beats holding the last pose after a change of cadence",()=>{
  for(const hz of [120,240]){
    const memory=new StrideMemory();
    let error=0,hold=0;
    for(let i=0;i<10*hz;i++){
      const t=i/hz,period=t<5?.75:.586,rate=2*Math.PI/period,phase=rate*(t-5);
      const x=Math.sin(phase),y=Math.cos(phase);
      const [estimate]=memory.observe(1/hz,period,x,y,1);
      if(t%5>2){
        const actual=Math.sin(phase+rate*.05);
        error+=(estimate-actual)**2;
        hold+=(x-actual)**2;
      }
    }
    assert.ok(error<.1*hold);
  }
});

test("a disturbed upper body returns to the same gait given the same foot contacts",()=>{
  const reference=new StrideMemory(),disturbed=new StrideMemory();
  for(let i=0;i<240;i++){
    const phase=2*Math.PI*i/90;
    if(i===180){
      disturbed.pose[0]+=.6;
      disturbed.rate[1]-=5;
      disturbed.pose[2]-=.8;
      disturbed.rate[3]+=10;
    }
    for(const m of [reference,disturbed])m.advance(1/120,.75,Math.sin(phase),Math.cos(phase),1);
    const distance=Math.hypot(...reference.pose.map((x,j)=>x-disturbed.pose[j]));
    if(i===180)assert.ok(distance>.6);
    if(i===239)assert.ok(distance<.002);
  }
});

test("capture loops at contact and preserves the change of arm carriage",()=>{
  for(const blend of [0,.5,1]){
    for(let i=0;i<120;i++){
      const phase=i/120;
      const [a,b]=reference(phase,blend);
      const [opposite]=reference(phase+.5,blend);
      const [repeat]=reference(phase+1,blend);
      for(const key of Object.keys(a)){
        assert.ok(Math.abs(a[key]-repeat[key])<1e-10,key);
        assert.ok(Math.abs(b[key]-opposite[key])<1e-10,key);
      }
      if(blend===0)assert.ok(a.elbow>.35 && a.elbow<.7);
      if(blend===1)assert.ok(a.elbow>1.55 && a.elbow<2.25);
    }
  }
});

test("the heel and toe clear the apron through acceleration and braking",()=>{
  const root=new Group(),move=aircrew(root);
  const boots=["left boot","right boot"].map(name=>root.getObjectByName(name));
  const position=new Vector3();
  for(let i=0;i<480;i++){
    position.z-=Math.min(3.2,i/60,Math.max(0,(390-i)/25))/60;
    move(position,1/60);
    for(const boot of boots)for(const corner of solePoints(boot)){
      assert.ok(corner.y>=-1e-6,"sole penetrated at frame "+i);
    }
  }
});

for(const fps of [30,60,120])test("brake, pivot and drive out without crossing the feet at "+fps+" fps",()=>{
  const dt=1/fps;
  for(const angle of [-Math.PI+.01,Math.PI-.01]){
    const root=new Group(),move=aircrew(root),body=root.getObjectByName("pelvis");
    const state={vx:0,vz:0},position=new Vector3(),input=new Vector3();
    const boots=["left boot","right boot"].map(name=>root.getObjectByName(name));
    const pivot=angle<0?1.35:1.65;
    let minimum=4,heading=Math.PI;
    for(let frame=0;frame<fps*3;frame++){
      const t=frame*dt,a=t<pivot?0:angle;
      input.set(Math.sin(a),0,-Math.cos(a));
      if(t<.2)input.set(0,0,0);
      steer(state,input,true,dt);
      position.x+=state.vx*dt;position.z+=state.vz*dt;
      move(position,dt,state.facing,state.aim);
      const yaw=body.rotation.y;
      const span=boots[1].position.clone().sub(boots[0].position);
      assert.ok(span.x*Math.cos(yaw)-span.z*Math.sin(yaw)>.08,"knees and feet stay ordered");
      assert.ok(Math.abs(yaw-heading)<dt*9,"no heading snap");
      heading=yaw;
      if(t>=pivot && t<pivot+.45)minimum=Math.min(minimum,Math.hypot(state.vx,state.vz));
    }
    assert.ok(minimum<.5,"decelerate before changing direction");
    assert.ok(state.vz>3 && Math.cos(heading)>.95,"drive away facing the new direction");
  }
});

test("a running reversal keeps near-ground boot travel below two centimetres",()=>{
  const root=new Group(),move=aircrew(root),state={vx:0,vz:0},position=new Vector3();
  const feet=["left boot","right boot"].map(name=>root.getObjectByName(name));
  const dt=1/60;
  let last,travel=0;
  for(let frame=0;frame<292;frame++){
    const z=frame<12 || frame>=192?0:frame<99?-1:1;
    steer(state,new Vector3(0,0,z),true,dt);
    position.x+=state.vx*dt;position.z+=state.vz*dt;
    move(position,dt,state.facing,state.aim);
    const now=feet.map(foot=>foot.getWorldPosition(new Vector3()));
    if(last){
      const drift=now.map((p,i)=>p.y<.093 && last[i].y<.093?p.distanceTo(last[i]):0);
      travel+=Math.max(...drift);
    }
    last=now;
  }
  assert.ok(travel<.02,"near-ground travel in metres "+travel);
});

for(const fps of [30,60,120])test("carry the arms through a turn and release them separately at a stop at "+fps+" fps",()=>{
  for(const direction of ["stop","left","right","reverse"]){
    const root=new Group(),move=aircrew(root),state={vx:0,vz:0};
    const forearms=["left","right"].map(side=>root.getObjectByName(side+" forearm"));
    const position=new Vector3(),input=new Vector3(0,0,-1),dt=1/fps;
    const start=Math.round(1.65*fps);
    let previous,peak=0,minimum=Infinity,asymmetry=0;
    for(let i=0;i<start+1.55*fps;i++){
      const age=(i-start)*dt;
      if(i===start){
        input.set(direction==="left"?-1:direction==="right"?1:0,0,direction==="reverse"?1:0);
      }
      steer(state,input,true,dt);
      position.x+=state.vx*dt;position.z+=state.vz*dt;
      move(position,dt,state.facing,state.aim);
      const bend=forearms.map(arm=>-arm.rotation.x);
      if(age>=0){
        peak=Math.max(peak,...bend.map((a,j)=>Math.abs(a-previous[j])*fps));
        if(age<.28)minimum=Math.min(minimum,...bend);
        if(age>.4 && age<.8)asymmetry=Math.max(asymmetry,Math.abs(bend[0]-bend[1]));
      }
      previous=bend;
    }
    assert.ok(minimum>1,"elbows released too soon during "+direction);
    assert.ok(peak<7,"abrupt elbow motion during "+direction+" at "+peak+" rad/s");
    if(direction==="stop"){
      assert.ok(asymmetry>.3,"arms should swing through at different times");
      assert.ok(previous.every(a=>Math.abs(a-.32)<.04),"both arms settle");
    }else assert.ok(previous.every(a=>a>1.25),"back in running posture");
  }
});

test("apron turns preserve joints, gear and cloth at matching render times",()=>{
  function replay(hz){
    const root=new Group(),move=aircrew(root),pos=new Vector3(),rows=[];
    const state={x:-5,z:5,vx:0,vz:0,azimuth:0};
    const joints=["pelvis","helmet","left boot","right boot","left glove","right glove",
      "vest load","right webbing"].map(name=>root.getObjectByName(name));
    const meshes=["oxygen hose","right sleeve"].map(name=>root.getObjectByName(name));
    let frames=0;
    const pose=(s,dt,publish,alpha)=>{
      move(pos.set(s.x,0,s.z),dt,s.facing,s.aim,publish,alpha);
      if(publish)frames++;
    };
    for(let i=0;i<4*hz;i++){
      const t=i/hz;
      const x=t>=2.5&&t<3.5?1:0,z=t<1.5?-1:t<2.5?1:0;
      walkApron(state,x,z,1/hz,true,t>=3&&t<3.5?1.9:0,pose);
      assert.equal(frames,i+1,"publish once per display frame");
      if((i+1)%(hz/30))continue;
      const points=joints.map(j=>j.getWorldPosition(new Vector3()));
      for(const mesh of meshes){
        const vertices=mesh.geometry.attributes.position;
        points.push(mesh.localToWorld(new Vector3().fromBufferAttribute(vertices,Math.floor(vertices.count/2))));
      }
      rows.push(points);
    }
    return rows;
  }
  const fine=replay(120);
  for(const hz of [30,60,90])replay(hz).forEach((row,i)=>row.forEach((point,j)=>{
    assert.ok(point.distanceTo(fine[i][j])<1e-6,"pose drift at "+hz+" Hz frame "+i+" marker "+j);
  }));
});

test("irregular frames preserve ground contact and leg length during cuts",()=>{
  function replay(uneven){
    const root=new Group(),move=aircrew(root),pos=new Vector3(),rows=[];
    const state={x:-5,z:5,vx:0,vz:0,azimuth:0};
    const legs=["left","right"].map(side=>["thigh","shin","boot"].map(k=>root.getObjectByName(side+" "+k)));
    const pose=(s,dt,publish,alpha)=>move(pos.set(s.x,0,s.z),dt,s.facing,s.aim,publish,alpha);
    for(let i=0;i<40;i++){
      const x=i>=25&&i<35?1:0,z=i<15?-1:i<25?1:0;
      const frames=uneven?(i%5===3?[80,4,16]:[11,5,19,12,23,30]):Array(12).fill(1000/120);
      for(const ms of frames){
        walkApron(state,x,z,ms/1000,true,i>=30&&i<35?1.9:0,pose);
        for(const [hip,knee,boot] of legs){
          for(const [a,b] of [[hip,knee],[knee,boot]]){
            assert.ok(Math.abs(a.position.distanceTo(b.position)-.425)<1e-5,"shortened leg");
          }
          assert.ok(solePoints(boot).every(p=>p.y>=-1e-6),"tread under ground");
        }
      }
      rows.push(legs.map(([,,boot])=>boot.getWorldPosition(new Vector3())));
    }
    return rows;
  }
  const fixed=replay(false);
  replay(true).forEach((row,i)=>row.forEach((p,j)=>{
    assert.ok(p.distanceTo(fixed[i][j])<1e-6,"footfall drift after "+(i+1)*100+" ms");
  }));
});

test("short display frames interpolate without advancing the next footfall",()=>{
  const root=new Group(),move=aircrew(root),pos=new Vector3();
  const state={x:-5,z:5,vx:0,vz:0,azimuth:0};
  const boot=root.getObjectByName("left boot"),head=root.getObjectByName("helmet");
  const pose=(s,dt,publish,alpha)=>move(pos.set(s.x,0,s.z),dt,s.facing,s.aim,publish,alpha);
  const sample=dt=>{
    walkApron(state,0,-1,dt,true,0,pose);
    return [root,boot,head].map(o=>o.getWorldPosition(new Vector3()));
  };
  for(let i=0;i<120;i++)sample(1/120);
  const start=sample(1/120),quarter=sample(1/480),tick=state.z;
  const middle=sample(1/480),end=sample(1/240);
  assert.equal(state.z,tick,"only one physics update over the three frames");
  for(const [j,p] of start.entries()){
    assert.ok(quarter[j].distanceTo(p.clone().lerp(end[j],.25))<.0005,"quarter pose "+j);
    assert.ok(middle[j].distanceTo(p.clone().lerp(end[j],.5))<.0005,"half pose "+j);
  }
  assert.ok(start[0].distanceTo(end[0])>.02,"running at speed");
});

test("a slow frame cannot move the pilot through the parked kart",()=>{
  const state={x:-2,z:1.28,vx:0,vz:-3.2,azimuth:0};
  let ticks=0;
  const near=walkApron(state,0,-1,.1,true,0,s=>{
    ticks++;
    assert.ok(s.z>1.26,"kart boundary crossed");
  });
  assert.equal(ticks,12);
  assert.ok(near);
});

rigTests({Group,Vector3,aircrew,runningOrbit,reference,steer});
