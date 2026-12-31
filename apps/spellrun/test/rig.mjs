import {bootReference} from "./boot-reference.mjs";
import {turnReference} from "./turn-reference.mjs";
import {slowReference,travelReference} from "./slow-reference.mjs";
import assert from "node:assert/strict";
import {test} from "node:test";

// Exercise the same character rig against the host's installed Three build.
export function rigTests({Group,Vector3,aircrew,runningOrbit,reference,steer}){
  // Read the articulated toe in its own frame, independently of the heel.
  const solePoints=boot=>[
    boot.localToWorld(new Vector3(0,-.092,-.09)),
    boot.getObjectByName("toe tread").getWorldPosition(new Vector3())
  ];

  test("slow torso and arm timing follows an independent walker",()=>{
    const root=new Group(),move=aircrew(root),samples=[];
    const pos=name=>root.getObjectByName(name).getWorldPosition(new Vector3());
    // Travel along +Z to read yaw in the capture's frame, reflecting X.
    for(let i=0;i<960;i++){
      const phase=move(new Vector3(0,0,.94*i/120),1/120,0);
      if(i<240)continue;
      const hips=pos("left thigh").sub(pos("right thigh"));
      const chest=pos("left shoulder").sub(pos("right shoulder"));
      const upper=pos("left forearm").sub(pos("left shoulder"));
      samples.push({phase,hipYaw:Math.atan2(-hips.z,-hips.x),chestYaw:Math.atan2(-chest.z,-chest.x),
        arm:Math.atan2(-upper.z,-upper.y),elbow:-root.getObjectByName("left forearm").rotation.x});
    }
    // Remove the pilot's mean posture. Retain amplitude and phase errors.
    const limit={hipYaw:.038,chestYaw:.024,arm:.03,elbow:.04};
    for(const [key,coefficients] of Object.entries(slowReference)){
      const mean=samples.reduce((sum,p)=>sum+p[key],0)/samples.length;
      let total=0;
      for(const p of samples){
        let target=0;
        for(let i=0;i<coefficients.length;i+=2){
          const angle=Math.PI*(i+2)*p.phase;
          target+=coefficients[i]*Math.cos(angle)+coefficients[i+1]*Math.sin(angle);
        }
        total+=(p[key]-mean-target)**2;
      }
      const error=Math.sqrt(total/samples.length);
      assert.ok(error<limit[key],key+" RMS error "+error+" radians");
    }
  });

  test("short analogue strides transfer weight without marching or backtracking",()=>{
    for(const speed of [.25,.8]){
      const root=new Group(),move=aircrew(root),hip=root.getObjectByName("pelvis");
      const feet=["left","right"].map(side=>root.getObjectByName(side+" boot"));
      let prev,steps=0,both=0,back=0,bias=0,loaded=0;
      for(let i=0;i<480;i++){
        move(new Vector3(0,0,-speed*i/60),1/60);
        const soles=feet.map(boot=>Math.min(...solePoints(boot).map(p=>p.y)));
        const ankles=feet.map(boot=>boot.getWorldPosition(new Vector3()).z);
        if(i>=120){
          if(Math.max(...soles)<.001)both++;
          if(Math.max(...soles)>.02){
            bias+=(soles[0]>soles[1]?-1:1)*hip.position.x;
            loaded++;
          }
          for(let k=0;k<2;k++){
            if(soles[k]>.012&&prev.soles[k]<=.012)steps++;
            back+=Math.max(0,ankles[k]-prev.ankles[k]);
          }
        }
        prev={soles,ankles};
      }
      const expected=speed<.5?8:11;
      assert.ok(Math.abs(steps-expected)<=1,steps+" steps in six seconds at "+speed);
      assert.ok(both>90&&both<190,both+" frames on both feet");
      assert.ok(back<.015,back+" m of reverse ankle travel");
      assert.ok(bias/loaded>.035&&bias/loaded<.075,bias/loaded+" m towards stance leg");
    }
  });

  test("accelerating halfway through a short step preserves leg reach",()=>{
    const dt=1/120;
    for(const change of [180,206,232,258]){
      const root=new Group(),move=aircrew(root),pos=new Vector3(),input=new Vector3();
      const state={vx:0,vz:0},hip=root.getObjectByName("pelvis");
      let last=0,velocity=0,peak=0;
      for(let i=0;i<change+150;i++){
        if(i===24)input.z=-.15;
        if(i===change)input.z=-1;
        steer(state,input,false,dt);
        pos.z+=state.vz*dt;
        move(pos,dt,state.facing,state.aim);
        const rate=(hip.position.y-last)/dt;
        if(i>=change)peak=Math.max(peak,Math.abs(rate-velocity)/dt);
        last=hip.position.y;
        velocity=rate;
      }
      assert.ok(peak<40,"pelvis acceleration "+peak+" after tick "+change);
    }
  });

  test("braking coasts over the settled boots without a final shuffle",()=>{
    const root=new Group(),move=aircrew(root),pos=new Vector3(),input=new Vector3(0,0,-1);
    const state={vx:0,vz:0},boots=["left boot","right boot"].map(n=>root.getObjectByName(n));
    let planted;
    for(let i=-120;i<=95;i++){
      if(i===0)input.z=0;
      if(i===80)input.z=-1;
      steer(state,input,false,1/60);
      pos.z+=state.vz/60;
      move(pos,1/60,state.facing,state.aim);
      const feet=boots.map(b=>b.getWorldPosition(new Vector3()));
      if(i===20)planted=feet;
      if(i>20&&i<80)feet.forEach((p,j)=>{
        assert.ok(Math.abs(p.y-.092)<1e-5&&p.distanceTo(planted[j])<1e-5,"extra step "+i);
      });
      if(i===95)assert.ok(feet.some((p,j)=>planted[j].z-p.z>.35),"restart failed");
    }
  });

  test("departure unloads the free foot without a backward kick",()=>{
    for(const seconds of [2,8])for(const jog of [false,true]){
      const root=new Group(),move=aircrew(root),pos=new Vector3(),input=new Vector3(),state={vx:0,vz:0};
      const hip=root.getObjectByName("pelvis");
      const boots=["left","right"].map(side=>root.getObjectByName(side+" boot"));
      for(let i=0;i<seconds*60;i++)move(pos,1/60);
      // Facing -Z, the left boot lies on world +X. The two pauses
      // sample opposite sides of the pilot's standing weight shift.
      const loaded=hip.position.x>0?0:1;
      assert.equal(loaded,seconds===2?1:0);
      const held=boots[loaded],free=boots[1-loaded];
      const anchor=held.getWorldPosition(new Vector3());
      let last=free.getWorldPosition(new Vector3()),x=hip.position.x,peak=0;
      input.z=-1;
      for(let i=0;i<16;i++){
        steer(state,input,jog,1/60);
        pos.z+=state.vz/60;
        move(pos,1/60,state.facing,state.aim);
        const foot=free.getWorldPosition(new Vector3());
        if(i<8)assert.ok(held.getWorldPosition(new Vector3()).distanceTo(anchor)<.001,"support slid");
        if(i===7)assert.ok(foot.y>.13&&foot.z<-.11,"free boot failed to advance");
        assert.ok(foot.z<.002,"backward kick");
        peak=Math.max(peak,60*(last.z-foot.z));
        assert.ok(Math.abs(hip.position.x-x)*60<(jog?.65:.45),"hip jerk on departure");
        last=foot;x=hip.position.x;
      }
      assert.ok(peak<(jog?6:4.5),"first step speed "+peak);
    }
  });

  test("the pelvis recovers when a cut takes the hip past the planted toe",()=>{
    const root=new Group(),move=aircrew(root),pos=new Vector3();
    const pelvis=root.getObjectByName("pelvis");
    const legs=["left","right"].map(side=>["thigh","shin","boot"].map(n=>root.getObjectByName(side+" "+n)));
    let last;
    // Replay the raw input, bypassing steer. At frame 503 the departing
    // toe points away from travel and used to pull the pelvis into a dive.
    for(let i=0;i<565;i++){
      const angle=2.4*Math.floor(i/45),speed=i%360<45?0:i%360<270?3.2:1.65;
      pos.x+=speed*Math.sin(angle)/60;
      pos.z+=speed*Math.cos(angle)/60;
      move(pos,1/60);
      const h=pelvis.position.y;
      assert.ok(h>.74,"collapsed pelvis at frame "+i);
      if(last!=null)assert.ok(Math.abs(h-last)*60<1.8,"vertical lurch at frame "+i);
      last=h;
      for(const [thigh,shin,boot] of legs){
        const top=shin.position.clone().sub(thigh.position);
        const bottom=boot.position.clone().sub(shin.position);
        assert.ok(Math.abs(top.length()-.425)<1e-5&&Math.abs(bottom.length()-.425)<1e-5);
        assert.ok(top.angleTo(bottom)<2.05,"overfolded knee at frame "+i);
      }
    }
  });

  test("braking into a new heading follows the same path across render rates",()=>{
    for(const degrees of [5,45,-90,135,-179,180]){
      const angle=degrees*Math.PI/180;
      const input=new Vector3(Math.sin(angle),0,-Math.cos(angle));
      const paths=[30,60,120].map(fps=>{
        const state={vx:0,vz:-3.2},pos=new Vector3(),path=[];
        let rate=0;
        for(let i=1;i<=fps;i++){
          const before=new Vector3(state.vx,0,state.vz);
          steer(state,input,true,1/fps);
          const velocity=new Vector3(state.vx,0,state.vz);
          assert.ok(velocity.distanceTo(before)*fps<14.01,"horizontal impulse");
          assert.ok(Math.abs(state.yawSpeed-rate)*fps<84.01,"yaw impulse");
          assert.ok(state.aim*angle<1e-8,"overshot the target");
          rate=state.yawSpeed;
          pos.addScaledVector(velocity,1/fps);
          if(i%(fps/30)===0)path.push(pos.clone());
        }
        assert.ok(Math.abs(state.aim)<1e-8&&Math.abs(rate)<1e-8,"turn failed to settle");
        return path;
      });
      for(const path of paths.slice(1))path.forEach((p,i)=>{
        assert.ok(p.distanceTo(paths[0][i])<1e-6,"frame-dependent path");
      });
    }
  });

  test("the hips and helmet carry horizontal momentum through a reversal",()=>{
    const root=new Group(),move=aircrew(root),pos=new Vector3(),input=new Vector3(0,0,-1);
    const state={vx:0,vz:0},dt=1/120;
    const markers=["pelvis","helmet"].map(name=>({
      bone:root.getObjectByName(name),last:new Vector3(),velocity:new Vector3(),peak:0
    }));
    for(let i=-198;i<132;i++){
      if(i===0)input.z=1;
      steer(state,input,true,dt);
      pos.x+=state.vx*dt;pos.z+=state.vz*dt;
      move(pos,dt,state.facing,state.aim);
      for(const marker of markers){
        const point=marker.bone.getWorldPosition(new Vector3());
        point.y=0;
        const velocity=point.clone().sub(marker.last).divideScalar(dt);
        if(i>=0)marker.peak=Math.max(marker.peak,velocity.distanceTo(marker.velocity)/dt);
        marker.velocity.copy(velocity);
        marker.last.copy(point);
      }
    }
    for(const {bone,peak} of markers)assert.ok(peak<36,bone.name+" horizontal acceleration "+peak);
  });

  test("braking and turning distribute the load across the stride",()=>{
    const dt=1/120;
    for(const [x,z] of [[0,0],[1,0],[0,1]])for(const change of [180,183,195,198,215,216,234]){
      const root=new Group(),move=aircrew(root),pos=new Vector3(),input=new Vector3();
      const state={vx:0,vz:0},hip=root.getObjectByName("pelvis");
      let last=0,velocity=0,peak=0;
      for(let i=0;i<change+180;i++){
        if(i===24)input.set(0,0,-1);
        if(i===change)input.set(x,0,z);
        steer(state,input,true,dt);
        pos.x+=state.vx*dt;
        pos.z+=state.vz*dt;
        move(pos,dt,state.facing,state.aim);
        const rate=(hip.position.y-last)/dt;
        if(i>=change)peak=Math.max(peak,Math.abs(rate-velocity)/dt);
        last=hip.position.y;
        velocity=rate;
      }
      assert.ok(peak<(x||z?45:32),"pelvis acceleration "+peak+" toward "+[x,z]+" at tick "+change);
    }
  });

  test("timestamp subtraction preserves the pivot through a 60 Hz replay",()=>{
    const replay=clock=>{
      const root=new Group(),move=aircrew(root),pos=new Vector3(),input=new Vector3(0,0,-1);
      const state={vx:0,vz:0},boot=root.getObjectByName("left boot"),points=[];
      for(let i=0;i<145;i++){
        if(i===94)input.z=1;
        const dt=clock?(1000*(i+1)/60-1000*i/60)/1000:1/60;
        steer(state,input,true,dt);
        pos.x+=state.vx*dt;pos.z+=state.vz*dt;
        move(pos,dt,state.facing,state.aim);
        points.push(boot.getWorldPosition(new Vector3()));
      }
      return points;
    };
    const fixed=replay(false);
    replay(true).forEach((p,i)=>assert.ok(p.distanceTo(fixed[i])<1e-6,"boot diverged at "+i));
  });

  test("the runner brings the torso over the landing foot in a second reversal",()=>{
    const root=new Group(),move=aircrew(root),pos=new Vector3(),input=new Vector3(0,0,-1);
    const state={vx:0,vz:0},dt=1/60;
    const boots=["left boot","right boot"].map(name=>root.getObjectByName(name));
    const head=root.getObjectByName("helmet"),hip=root.getObjectByName("pelvis");
    let support=0,behind=0,seat=0;
    // Replay forward, reverse, right, left. The final turn starts with
    // both feet off the ground and the rear boot across the landing lane.
    for(let i=0;i<=252;i++){
      if(i===94)input.set(0,0,1);
      if(i===164)input.set(1,0,0);
      if(i===236)input.set(-1,0,0);
      steer(state,input,true,dt);
      pos.x+=state.vx*dt;pos.z+=state.vz*dt;
      move(pos,dt,state.facing,state.aim);
      if(i<242)continue;
      const forward=new Vector3(Math.sin(state.facing),0,Math.cos(state.facing));
      for(const boot of boots){
        if(!solePoints(boot).some(p=>p.y<.001))continue;
        support++;
        const ankle=boot.getWorldPosition(new Vector3()).dot(forward);
        behind=Math.max(behind,ankle-head.getWorldPosition(new Vector3()).dot(forward));
        seat=Math.max(seat,ankle-hip.getWorldPosition(new Vector3()).dot(forward));
      }
    }
    assert.ok(support>=9,"missing support through pivot");
    assert.ok(seat<.17&&behind<.12,"hip and helmet behind boot "+[seat,behind]);
  });

  test("the shin follows the planted boot through cuts off either foot",()=>{
    // Vary the command tick as well as the angle. The vulnerable step
    // has one heel coming down just as the opposite toe rolls forward.
    for(const [angle,phase,hz=120] of [
      [135,7],[-135,3],[90,3],[-90,6],[179,4],[-179,0],[-179,4,30],[135,6,30],[135,7,60]
    ]){
      const root=new Group(),move=aircrew(root),pos=new Vector3(),input=new Vector3(0,0,-1);
      const state={vx:0,vz:0},dt=1/hz,change=Math.round((1.45+.08*phase)*hz);
      const feet=["left","right"].map(side=>({
        boot:root.getObjectByName(side+" boot"),shin:root.getObjectByName(side+" shin")
      }));
      let previous,travel=0,twist=0,peak=0,contact=0;
      for(let i=0;i<change+Math.round(1.3*hz);i++){
        if(i===change)input.set(Math.sin(angle*Math.PI/180),0,-Math.cos(angle*Math.PI/180));
        steer(state,input,true,dt);
        pos.x+=state.vx*dt;pos.z+=state.vz*dt;
        move(pos,dt,state.facing,state.aim);
        if(i<change-1)continue;
        const soles=feet.flatMap(({boot})=>solePoints(boot));
        let drift=0;
        for(const [k,p] of soles.entries()){
          assert.ok(p.y>=-1e-6);
          if(previous && Math.max(p.y,previous[k].y)<.001)drift=Math.max(drift,p.distanceTo(previous[k]));
        }
        if(soles.some(p=>p.y<.001))contact++;
        travel+=drift;peak=Math.max(peak,drift);
        for(const {boot,shin} of feet){
          if(boot.position.y>.12)continue;
          const a=boot.getWorldDirection(new Vector3()),b=shin.getWorldDirection(new Vector3());
          a.y=b.y=0;
          twist=Math.max(twist,a.angleTo(b));
        }
        previous=soles;
      }
      assert.ok(contact>.87*hz,"maintain ground support through the turn");
      assert.ok(travel<.012&&peak<.003,"sole travel "+travel+" peak "+peak+" at "+angle);
      assert.ok(twist<.4,"shin twist "+twist+" at "+angle);
    }
  });

  test("late changes of lane brake the airborne boot before it plants",()=>{
    // Enter the cut at five different heel and toe configurations.
    // Sample both boots in world space to include motion of the root.
    for(const [degrees,delay] of [[45,25],[90,35],[-90,75],[135,70],[180,35]]){
      const root=new Group(),move=aircrew(root),pos=new Vector3(),input=new Vector3(0,0,-1);
      const state={vx:0,vz:0},dt=1/120,change=240+delay;
      const feet=["left","right"].map(side=>({
        boot:root.getObjectByName(side+" boot"),last:new Vector3(),velocity:new Vector3()
      }));
      const world=new Vector3(),rate=new Vector3();
      let peak=0,loaded=0,width=0;
      for(let i=0;i<change+127;i++){
        if(i===change){
          const angle=degrees*Math.PI/180;
          input.set(Math.sin(angle),0,-Math.cos(angle));
        }
        steer(state,input,true,dt);
        pos.x+=state.vx*dt;pos.z+=state.vz*dt;
        move(pos,dt,state.facing,state.aim,false);
        if(i<change-2)continue;
        for(const {boot,last,velocity} of feet){
          boot.getWorldPosition(world);
          rate.subVectors(world,last).multiplyScalar(120);
          if(i>=change){
            const acceleration=rate.distanceTo(velocity)*120;
            peak=Math.max(peak,acceleration);
            if(solePoints(boot).some(p=>p.y<.001)){
              loaded=Math.max(loaded,acceleration);
              const {x,z}=boot.position;
              width=Math.max(width,Math.abs(x*Math.cos(state.facing)-z*Math.sin(state.facing)));
            }
          }
          velocity.copy(rate);last.copy(world);
        }
      }
      assert.ok(peak<580,degrees+" degrees, peak boot acceleration "+peak);
      assert.ok(loaded>0&&loaded<520,degrees+" degrees, landing acceleration "+loaded);
      assert.ok(width<.29,degrees+" degrees, planted boot lateral reach "+width);
    }
  });

  test("a reversal carries the rising heel through the exchange of support",()=>{
    // Turn on a rising heel and again just before toe-off. Measure the
    // knee in world space through braking and the first return step.
    for(const delay of [55,70]){
      const root=new Group(),move=aircrew(root),pos=new Vector3(),input=new Vector3(0,0,-1);
      const state={vx:0,vz:0},dt=1/120,change=240+delay;
      const knees=["left","right"].map(side=>({
        shin:root.getObjectByName(side+" shin"),last:new Vector3(),velocity:new Vector3()
      }));
      const world=new Vector3(),rate=new Vector3();
      let peak=0;
      for(let i=0;i<change+127;i++){
        if(i===change)input.z=1;
        steer(state,input,true,dt);
        pos.x+=state.vx*dt;pos.z+=state.vz*dt;
        move(pos,dt,state.facing,state.aim,false);
        if(i<change-2)continue;
        for(const {shin,last,velocity} of knees){
          shin.getWorldPosition(world);
          rate.subVectors(world,last).divideScalar(dt);
          if(i>=change)peak=Math.max(peak,rate.distanceTo(velocity)/dt);
          velocity.copy(rate);last.copy(world);
        }
      }
      assert.ok(peak<450,"reversal at tick "+change+", peak knee acceleration "+peak);
    }
  });

  test("the loaded runner absorbs each landing without a hip hitch or excessive sway",()=>{
    for(const gear of [0,9.5,18]){
      const root=new Group(),move=aircrew(root,null,gear);
      const [hip,left,right,helmet]=["pelvis","left shoulder","right shoulder","helmet"]
        .map(name=>root.getObjectByName(name));
      const track=[[],[],[]];
      let previous,velocity,peak=0;
      for(let i=0;i<456;i++){
        move(new Vector3(0,0,-3.2*i/120),1/120);
        const rate=(hip.position.y-previous)*120;
        if(i>=228){
          peak=Math.max(peak,Math.abs(rate-velocity)*120);
          const x=joint=>joint.getWorldPosition(new Vector3()).x;
          track[0].push(x(hip));
          track[1].push((x(left)+x(right))*.5);
          track[2].push(x(helmet));
        }
        previous=hip.position.y;
        velocity=rate;
      }
      assert.ok(peak<20,gear+" kg pelvis acceleration "+peak);
      const spans=track.map(values=>Math.max(...values)-Math.min(...values));
      for(const [i,max] of [.035,.042,.05].entries()){
        assert.ok(spans[i]>.014&&spans[i]<max,gear+" kg lateral excursions "+spans);
      }
    }
  });

  test("running compression travels from hips to shoulders and helmet within one tick",()=>{
    // Twice-per-stride Fourier coefficients in mm, cosine then sine.
    // Detrend each left stride and scale it to the pilot's leg length.
    // The last two trials used by --check-sway stay outside the fit.
    const trials=[
      [[14.9,-51.3],[15.4,-53.3],[15.4,-53.7]], // CMU 02_03
      [[9.2,-40.9],[9.6,-42.1],[9.8,-42.6]]     // CMU 35_21
    ];
    const root=new Group(),move=aircrew(root),pos=new Vector3(),point=new Vector3();
    const [hip,left,right,head]=["pelvis","left shoulder","right shoulder","helmet"]
      .map(key=>root.getObjectByName(key));
    const modes=[[0,0],[0,0],[0,0]];
    const height=bone=>bone.getWorldPosition(point).y;
    for(let i=0;i<380;i++){
      const phase=move(pos.set(0,0,3.2*i/120),1/120,0,0,false);
      if(i<228)continue;
      const angle=4*Math.PI*phase;
      const y=[height(hip),.5*(height(left)+height(right)),height(head)];
      modes.forEach((pair,j)=>{
        pair[0]+=y[j]*Math.cos(angle)*1000/76;
        pair[1]+=y[j]*Math.sin(angle)*1000/76;
      });
    }
    const trough=modes.map(([c,s])=>Math.atan2(-s,-c)*76/(4*Math.PI));
    assert.ok(Math.max(...trough)-Math.min(...trough)<1,"compression timing "+trough);
    for(const [i,trial] of trials.entries())for(const [j,[c,s]] of modes.entries()){
      const [x,y]=trial[j];
      const error=Math.hypot(x-c,y-s)/Math.SQRT2;
      assert.ok(error<[11,7][i],"trial "+i+" joint "+j+" vertical mode RMS in mm "+error);
    }
  });

  test("the hips and shoulders travel forward together and load the knee early in stance",()=>{
    // Measure the two pulses per stride in the runner's own frame. Both
    // directions must give the same result after subtracting root travel.
    for(const sign of [-1,1]){
      const root=new Group(),move=aircrew(root);
      const joints=["pelvis","left shoulder","right shoulder"].map(name=>root.getObjectByName(name));
      const p=new Vector3();
      let hip=0,chest=0,rise=0;
      for(let i=0;i<456;i++){
        const phase=move(new Vector3(0,0,sign*3.2*i/120),1/120,sign>0?0:Math.PI);
        if(i<228)continue;
        const along=j=>sign*(j.getWorldPosition(p).z-root.position.z);
        const a=4*Math.PI*phase;
        hip+=along(joints[0])*Math.cos(a);
        chest+=.5*(along(joints[1])+along(joints[2]))*Math.cos(a);
        rise+=joints[0].position.y*Math.sin(a);
      }
      // Scale the Fourier sums over three 76-tick strides to metres.
      assert.ok(hip/114>.013 && hip/114<.020,"braking and push-off at pelvis");
      assert.ok(chest/114>.003 && chest/114<.012,"shoulder motion reversed");
      assert.ok(rise/114<-.026 && rise/114>-.041,"late or excessive compression");
    }
  });

  test("both boots recover continuously across the step change under load",()=>{
    let previousPeak=Infinity;
    for(const gear of [0,9.5,22.8]){
      const root=new Group(),move=aircrew(root,null,gear);
      const legs=["left","right"].map(side=>["thigh","shin","boot"]
        .map(name=>root.getObjectByName(side+" "+name).position));
      const peak=[0,0],last=[],velocity=[];
      const prev=[],speeds=[],strikes=[0,0];
      const feet=["left","right"].map(side=>root.getObjectByName(side+" boot"));
      for(let i=0;i<304;i++){
        const phase=move(new Vector3(0,0,-3.2*i/120),1/120);
        for(const [j,[hip,knee,boot]] of legs.entries()){
          const cycle=(phase+j*.5)%1;
          // Read the final knee, including the translation introduced
          // by the heel rocker. Root velocity is constant on this run.
          if(prev[j]){
            const speed=knee.clone().sub(prev[j]).multiplyScalar(120);
            if(i>=152&&(cycle>.9||cycle<.075)){
              const acceleration=speed.distanceTo(speeds[j])*120;
              assert.ok(acceleration<185,gear+" kg knee "+j+" landing acceleration "+acceleration);
              if(cycle===0){
                const [heel,toe]=solePoints(feet[j]);
                assert.ok(Math.abs(heel.y)<1e-5&&toe.y>.018,"land heel first");
                strikes[j]++;
              }
            }
            speeds[j]=speed;
          }
          prev[j]=knee.clone();
          const rate=(boot.z-last[j])*120;
          if(i>=152&&cycle>.44&&cycle<.82){
            const angle=knee.clone().sub(hip).angleTo(boot.clone().sub(knee))*180/Math.PI;
            peak[j]=Math.max(peak[j],angle);
            const change=Math.abs(rate-velocity[j])*120;
            assert.ok(change<260,gear+" kg boot "+j+" forward acceleration "+change);
          }
          last[j]=boot.z;
          velocity[j]=rate;
        }
      }
      assert.ok(strikes.every(n=>n>=1),"observe both landings");
      for(const angle of peak){
        assert.ok(angle>90&&angle<103&&angle<previousPeak-1,gear+" kg peak swing flexion "+angle);
      }
      previousPeak=Math.min(...peak);
    }
  });

  test("the toe follows two independent runners through heel recovery",()=>{
    const root=new Group(),move=aircrew(root),pos=new Vector3();
    const boots=["left","right"].map(side=>root.getObjectByName(side+" boot"));
    const samples=[[],[]],dt=1/120;
    for(let i=0;i<304;i++){
      const phase=move(pos.set(0,0,3.2*i*dt),dt,0,0,false);
      if(i<228)continue;
      for(const [j,boot] of boots.entries()){
        const axis=boot.getWorldDirection(new Vector3());
        samples[j].push([(phase+j*.5)%1,Math.asin(-axis.y)]);
      }
    }
    for(const [index,row] of bootReference.entries()){
      const trace=samples[index===2?1:0].sort((a,b)=>a[0]-b[0]);
      const errors=row.map((pitch,k)=>{
        const phase=(8+k)/20;
        const j=trace.findIndex(([t])=>t>=phase);
        const [u,a]=trace[j-1],[v,b]=trace[j];
        return a+(b-a)*(phase-u)/(v-u)-pitch;
      });
      const rms=Math.sqrt(errors.reduce((s,x)=>s+x*x,0)/row.length)*180/Math.PI;
      assert.ok(rms<[13,9,7][index],"recovery "+index+" toe pitch RMS in degrees "+rms);
    }
  });

  test("toe release carries ankle velocity through the swing handoff under load",()=>{
    for(const gear of [0,7.6,9.5,15.2,22.8]){
      const root=new Group(),move=aircrew(root,null,gear),pos=new Vector3();
      const legs=["left","right"].map(side=>["shin","boot"].map(bone=>({
        point:root.getObjectByName(side+" "+bone).position,
        last:new Vector3(),rate:new Vector3(),peak:0
      })));
      const velocity=new Vector3();
      for(let i=0;i<305;i++){
        const phase=move(pos.set(0,0,3.2*i/120),1/120,0,0,false);
        for(const [j,leg] of legs.entries()){
          const cycle=(phase+j*.5)%1;
          for(const joint of leg){
            velocity.subVectors(joint.point,joint.last).multiplyScalar(120);
            if(i>152&&cycle>=.25&&cycle<.56){
              joint.peak=Math.max(joint.peak,velocity.distanceTo(joint.rate)*120);
            }
            joint.last.copy(joint.point);
            joint.rate.copy(velocity);
          }
        }
      }
      for(const [knee,ankle] of legs){
        assert.ok(ankle.peak>0&&ankle.peak<150,gear+" kg ankle acceleration "+ankle.peak);
        assert.ok(knee.peak>0&&knee.peak<(gear<=9.5?135:195),gear+" kg knee acceleration "+knee.peak);
      }
    }
  });

  test("braking in flight does not drag the boot back to its last toe print",()=>{
    const root=new Group(),move=aircrew(root),pos=new Vector3(),input=new Vector3(0,0,-1);
    const state={vx:0,vz:0},dt=1/120;
    const joints=["right shin","right boot"].map(name=>({
      bone:root.getObjectByName(name),point:new Vector3(),velocity:new Vector3()
    }));
    const world=new Vector3(),rate=new Vector3();
    let peak=0;
    for(let i=0;i<315;i++){
      if(i===245)input.set(0,0,0);
      steer(state,input,true,dt);
      pos.x+=state.vx*dt;pos.z+=state.vz*dt;
      move(pos,dt,state.facing,state.aim,false);
      for(const {bone,point,velocity} of joints){
        bone.getWorldPosition(world);
        rate.subVectors(world,point).multiplyScalar(120);
        if(i>=245)peak=Math.max(peak,rate.distanceTo(velocity)*120);
        point.copy(world);velocity.copy(rate);
      }
    }
    assert.ok(peak<385,"braking acceleration "+peak);
  });

  test("vest loads preserve measured support times and knee flexion trends",()=>{
    // Silder et al. (2015), table 1 and figure 4. Compare at the apron
    // run speed. Forces are normalized by body weight without the vest.
    let lastAngle=0;
    for(const [load,contact,peak] of [[0,.24,2.5],[.1,.25,2.6],[.2,.25,2.7],[.3,.26,2.8]]){
      const gear=76*load,orbit=runningOrbit(gear);
      const force=orbit.sample(.5*orbit.contact/orbit.period).force;
      assert.ok(Math.abs(force/(orbit.body*9.81)-peak)<.2);
      assert.ok(Math.abs(orbit.contact-contact)<.01);
      const root=new Group(),move=aircrew(root,null,gear);
      const [hip,knee,boot]=["thigh","shin","boot"].map(name=>root.getObjectByName("left "+name));
      let support=0,maximum=0,landing=0;
      for(let i=0;i<380;i++){
        const phase=move(new Vector3(0,0,-3.2*i/120),1/120);
        if(i<304)continue;
        const sole=Math.min(...solePoints(boot).map(p=>p.y));
        if(sole>.0005)continue;
        const thigh=knee.position.clone().sub(hip.position),shin=boot.position.clone().sub(knee.position);
        const flexion=thigh.angleTo(shin)*180/Math.PI;
        if(phase%1===0)landing=flexion;
        maximum=Math.max(maximum,flexion);
        support++;
      }
      assert.ok(Math.abs(support/120-contact)<.012,load+" support ticks "+support);
      assert.ok(landing>lastAngle&&landing>9&&landing<21,load+" landing "+landing);
      assert.ok(maximum>38&&maximum<50,load+" peak stance flexion "+maximum);
      lastAngle=landing;
    }
  });

  test("the loaded orbit supports the full weight and joins free flight continuously",()=>{
    const light=runningOrbit(0),pilot=runningOrbit();
    assert.ok(pilot.stiffness>light.stiffness && pilot.contact>light.contact);
    for(const model of [light,pilot,runningOrbit(19)]){
      const {contact,period,mass,sample}=model;
      assert.ok(contact>0 && contact<period);
      const start=sample(0),end=sample(1),release=contact/period;
      assert.ok(Math.abs(start.y-end.y)<1e-9 && Math.abs(start.velocity-end.velocity)<1e-9);
      const before=sample(release-1e-7),after=sample(release+1e-7);
      assert.ok(Math.abs(before.y-after.y)<1e-6 && Math.abs(before.velocity-after.velocity)<1e-6);
      let impulse=0;
      for(let i=0;i<1024;i++){
        const u=(i+.5)/1024,point=sample(u);
        assert.ok(point.force>=0);
        if(u>release)assert.equal(point.force,0);
        impulse+=point.force*period/1024;
      }
      assert.ok(Math.abs(impulse/(mass*9.81*period)-1)<1e-5);
    }
  });

  test("boot tread flexes at the ball and stays on the apron through push-off",()=>{
    for(const speed of [.8,1.65,3.2]){
      const root=new Group(),move=aircrew(root),boot=root.getObjectByName("left boot");
      const mesh=boot.getObjectByName("boot leather and tread"),p=new Vector3();
      const vertices=mesh.geometry.attributes.position;
      let peak=0,flat=false;
      for(let frame=0;frame<210;frame++){
        move(new Vector3(0,0,-speed*frame/60),1/60);
        const [heel,toe]=solePoints(boot);
        mesh.updateWorldMatrix(true,false);
        let low=Infinity;
        for(let i=0;i<vertices.count;i++)
          low=Math.min(low,p.fromBufferAttribute(vertices,i).applyMatrix4(mesh.matrixWorld).y);
        assert.ok(low>=-1e-6,"tread below the apron at "+frame);
        assert.ok(Math.abs(low-Math.min(heel.y,toe.y))<1e-6,"contact separated from tread");
        const bend=-boot.getObjectByName("forefoot").rotation.x;
        if(low>.046)assert.ok(bend<1e-6,"sole held under tension in flight");
        if(toe.y<.0005 && heel.y>.025)peak=Math.max(peak,bend);
        if(Math.max(heel.y,toe.y)<.0005 && bend<.002)flat=true;
      }
      assert.ok(flat && peak>.18 && peak<.37,"missing loaded toe roll at "+speed);
    }
  });

  for(const fps of [30,60,120])test("loaded heel and toe contacts stay put at "+fps+" fps",()=>{
    for(const speed of [1.65,3.2]){
      const root=new Group(),move=aircrew(root);
      const feet=["left boot","right boot"].map(name=>root.getObjectByName(name));
      let previous,contacts=[0,0,0,0],drift=0;
      for(let frame=0;frame<fps*3;frame++){
        move(new Vector3(0,0,-speed*frame/fps),1/fps);
        const now=feet.flatMap(solePoints);
        if(frame>fps)now.forEach((point,i)=>{
          if(Math.max(point.y,previous[i].y)<.001){
            contacts[i]++;
            drift+=Math.hypot(point.x-previous[i].x,point.z-previous[i].z);
          }
        });
        previous=now;
      }
      assert.ok(contacts.every(x=>x>fps*.2));
      assert.ok(drift<.005,"accumulated slide "+drift+" m at "+speed+" m/s");
    }
  });

  test("normalised ankle travel agrees with an independent walker",()=>{
    const root=new Group(),move=aircrew(root),pos=new Vector3();
    const boots=["left boot","right boot"].map(n=>root.getObjectByName(n));
    const samples=[[],[]];
    let previous=0;
    for(let i=0;i<440;i++){
      pos.z=-i*1.65/120;
      const phase=move(pos,1/120);
      if(i>180)boots.forEach((boot,j)=>{
        const rows=samples[j],u=2*phase-(j?0:1);
        if(rows.length&&rows.at(-1)[0]>=1)return;
        if((j&&phase===1)||(!j&&previous<.5&&phase===.5))rows.push([0,-boot.getWorldPosition(new Vector3()).z]);
        else if(rows.length&&u>0&&u<=1)rows.push([u,-boot.getWorldPosition(new Vector3()).z]);
      });
      previous=phase;
    }
    for(const rows of samples){
      assert.equal(rows.at(-1)?.[0],1);
      const origin=rows[0][1],length=rows.at(-1)[1]-origin;
      let error=0;
      for(let i=1;i<travelReference.length;i++){
        const t=i/(travelReference.length-1),k=rows.findIndex(row=>row[0]>=t);
        const [a,x]=rows[k-1],[b,y]=rows[k];
        const travel=(x+(y-x)*(t-a)/(b-a)-origin)/length;
        error+=(travel-travelReference[i])**2;
      }
      assert.ok(Math.sqrt(error/travelReference.length)<.012,"ankle timing outside reference");
    }
  });

  test("a brisk walk transfers weight from the trailing toe to the leading heel",()=>{
    const root=new Group(),move=aircrew(root),pos=new Vector3();
    const legs=["left","right"].map(side=>["thigh","shin","boot"]
      .map(name=>root.getObjectByName(side+" "+name)));
    const strikes=[0,0];
    let kneeError=0,thighError=0,count=0;
    for(let i=0;i<440;i++){
      const phase=move(pos.set(0,0,1.65*i/120),1/120,0,0,false);
      if(i<187)continue;
      const target=reference(phase,0);
      for(const [j,[hip,knee,boot]] of legs.entries()){
        const upper=knee.position.clone().sub(hip.position);
        const lower=boot.position.clone().sub(knee.position);
        kneeError+=(upper.angleTo(lower)-target[j].knee)**2;
        thighError+=(Math.atan2(upper.z,-upper.y)-target[j].thigh)**2;
        count++;
        if((phase+.5*j)%1!==0)continue;
        const [heel,toe]=solePoints(boot);
        const [rear,tip]=solePoints(legs[1-j][2]);
        assert.ok(heel.y<1e-5&&toe.y>.03,"front heel must arrive before the toe");
        assert.ok(tip.y<1e-5&&rear.y>.025,"rear toe supports the raised heel");
        strikes[j]++;
      }
    }
    assert.ok(strikes.every(n=>n>=2));
    assert.ok(Math.sqrt(kneeError/count)<.115,"walking knee flexion");
    assert.ok(Math.sqrt(thighError/count)<.08,"walking thigh swing");
  });

  test("the walking boot follows the capture without a speed spike after toe-off",()=>{
    const root=new Group(),move=aircrew(root),pos=new Vector3();
    const feet=["left boot","right boot"].map(n=>root.getObjectByName(n));
    const last=[0,0],rate=[0,0];
    let peak=0,acceleration=0,reverse=0,error=0,count=0;
    for(let i=0;i<440;i++){
      pos.z=-i*1.65/120;
      const phase=move(pos,1/120),target=reference(phase,0);
      for(const [j,boot] of feet.entries()){
        const z=boot.getWorldPosition(new Vector3()).z;
        const speed=(last[j]-z)*120;
        if(i>186){
          peak=Math.max(peak,speed);
          acceleration=Math.max(acceleration,Math.abs(speed-rate[j])*120);
          reverse+=Math.max(0,z-last[j]);
          if((j===0)===(phase>.5)){
            error+=(-boot.position.z-target[j].reach)**2;
            count++;
          }
        }
        last[j]=z;rate[j]=speed;
      }
    }
    assert.ok(peak<6.2,"peak ankle speed "+peak);
    assert.ok(acceleration<145,"peak ankle acceleration "+acceleration);
    assert.ok(reverse<.001,"reverse ankle travel "+reverse);
    assert.ok(Math.sqrt(error/count)<.036,"swing reach drifted from the hip-relative fit");
  });

  test("a boot already rolling in the walk-run transition carries through toe-off",()=>{
    const root=new Group(),move=aircrew(root),pos=new Vector3();
    const feet=["left boot","right boot"].map(name=>root.getObjectByName(name));
    const previous=[0,0];
    let exchanges=0;
    for(let i=0;i<435;i++){
      pos.z=-i*2.1/120;
      const phase=move(pos,1/120);
      feet.forEach((boot,j)=>{
        const z=boot.getWorldPosition(new Vector3()).z;
        const age=phase-(j===0?.5:0);
        if(i>180&&age>0&&age<.02){
          exchanges++;
          assert.ok(Math.abs(z-previous[j])<.008,"abrupt travel into swing");
        }
        previous[j]=z;
      });
    }
    assert.ok(exchanges>=6);
  });

  test("linked legs follow the stride signature without jolting the pelvis",()=>{
    for(const speed of [1.65,3.2]){
      const root=new Group(),move=aircrew(root);
      const legs=["left","right"].map(side=>["thigh","shin","boot"]
        .map(name=>root.getObjectByName(side+" "+name).position));
      const pelvis=root.getObjectByName("pelvis");
      let peak=0,y=0,dy=0,error=0,count=0;
      for(let i=0;i<480;i++){
        const phase=move(new Vector3(0,0,-speed*i/120),1/120);
        const velocity=(pelvis.position.y-y)*120;
        if(i>180){
          peak=Math.max(peak,Math.abs(velocity-dy)*120);
          const target=reference(phase,speed>2?1:0);
          for(const [j,[hip,knee,ankle]] of legs.entries()){
            const thigh=knee.clone().sub(hip),shin=ankle.clone().sub(knee);
            const q=target[j];
            const swing=Math.atan2(-thigh.z,-thigh.y);
            error+=(swing-q.thigh)**2+(thigh.angleTo(shin)-q.knee)**2+4*(-ankle.z-q.reach)**2;
            count++;
          }
        }
        dy=velocity;y=pelvis.position.y;
      }
      assert.ok(peak<25,"peak vertical acceleration "+peak+" at "+speed);
      const rms=Math.sqrt(error/count);
      assert.ok(rms<(speed>2?.36:.23),"stride error "+rms+" at "+speed);
    }
  });

  test("the pelvis clears the supporting leg between walking and running speeds",()=>{
    for(const speed of [1.8,1.9,2.2,2.4,2.6,2.8,3]){
      const root=new Group(),move=aircrew(root),hip=root.getObjectByName("pelvis");
      let y=0,dy=0,peak=0;
      for(let i=0;i<330;i++){
        move(new Vector3(0,0,-speed*i/120),1/120);
        const velocity=(hip.position.y-y)*120;
        if(i>180)peak=Math.max(peak,Math.abs(velocity-dy)*120);
        dy=velocity;y=hip.position.y;
      }
      assert.ok(peak<25,"vertical acceleration "+peak+" at "+speed+" m/s");
    }
  });

  test("the hip and shoulder lines follow the recorded side of the stride",()=>{
    for(const speed of [1.65,3.2]){
      const root=new Group(),move=aircrew(root);
      const lines=[["hip","thigh"],["chest","shoulder"]].map(([key,bone])=>({
        key,ends:["left","right"].map(side=>root.getObjectByName(side+" "+bone))
      }));
      const errors={hipYaw:0,hipRoll:0,chestYaw:0,chestRoll:0};
      let count=0;
      for(let i=0;i<180;i++){
        const phase=move(new Vector3(0,0,-speed*i/60),1/60);
        if(i<90)continue;
        const [left,right]=reference(phase,speed>2?1:0);
        for(const {key,ends} of lines){
          // Heading is -Z. Read back the final rendered joint positions,
          // including the clavicle motion and both spine segments.
          const [a,b]=ends.map(end=>end.getWorldPosition(new Vector3()));
          const d=a.sub(b);
          assert.ok(d.x>0,"left and right joint order");
          for(const [suffix,axis] of [["Yaw",d.z],["Roll",d.y]]){
            const channel=key+suffix;
            const target=.5*(left[channel]-right[channel]);
            errors[channel]+=(Math.atan2(axis,d.x)-target)**2;
          }
        }
        count++;
      }
      for(const [key,error] of Object.entries(errors)){
        const rms=Math.sqrt(error/count);
        assert.ok(rms<.025,key+" error "+rms+" rad at "+speed+" m/s");
      }
    }
  });

  test("the running arm orbit stays centred relative to the hips under load",()=>{
    let previous=0;
    for(const gear of [0,9.5,19]){
      const root=new Group(),move=aircrew(root,null,gear),p=new Vector3();
      const hip=root.getObjectByName("pelvis");
      const arms=["left","right"].map(side=>["shoulder","forearm","glove"]
        .map(key=>root.getObjectByName(side+" "+key)));
      const means=arms.map(()=>[0,0,0]),rear=[Infinity,Infinity];
      // Two full cycles at cruise. A shoulder-relative check alone
      // misses a whole torso pitched too far ahead of the pelvis.
      for(let i=0;i<304;i++){
        move(p.set(0,0,3.2*i/120),1/120,0);
        if(i<152)continue;
        const z=hip.getWorldPosition(p).z;
        arms.forEach((arm,j)=>arm.forEach((bone,k)=>{
          const depth=bone.getWorldPosition(p).z-z;
          means[j][k]+=depth/152;
          if(k===2)rear[j]=Math.min(rear[j],depth);
        }));
      }
      for(const [j,[shoulder,elbow,wrist]] of means.entries()){
        assert.ok(shoulder>.005&&shoulder<.055);
        assert.ok(elbow<-.055&&wrist>.135&&wrist<.20);
        assert.ok(rear[j]<.04,"glove returns alongside the belt");
      }
      const midpoint=(means[0][0]+means[1][0])*.5;
      assert.ok(midpoint>previous+.008,"added gear increases forward inclination");
      previous=midpoint;
    }
  });

  test("the moving wrist follows the fitted shoulder and elbow through a full stride",()=>{
    for(const speed of [1.65,3.2]){
      const root=new Group(),move=aircrew(root),pelvis=root.getObjectByName("pelvis");
      const arms=["left","right"].map(side=>["shoulder","forearm","glove"]
        .map(name=>root.getObjectByName(side+" "+name)));
      let sweep=0,bend=0,count=0;
      const low=[Infinity,Infinity],high=[-Infinity,-Infinity];
      for(let i=0;i<210;i++){
        const phase=move(new Vector3(0,0,-speed*i/60),1/60);
        if(i<90)continue;
        const target=reference(phase,speed>2?1:0);
        for(const [j,arm] of arms.entries()){
          const [shoulder,elbow,wrist]=arm.map(b=>b.getWorldPosition(new Vector3()));
          const upper=elbow.clone().sub(shoulder),lower=wrist.clone().sub(elbow);
          sweep+=(Math.atan2(upper.z,-upper.y)-target[j].arm)**2;
          bend+=(upper.angleTo(lower)-target[j].elbow)**2;
          const h=wrist.y-pelvis.position.y;
          low[j]=Math.min(low[j],h);high[j]=Math.max(high[j],h);
          count++;
        }
      }
      assert.ok(Math.sqrt(sweep/count)<.065,"shoulder sweep in world space");
      assert.ok(Math.sqrt(bend/count)<.055,"elbow flexion in world space");
      if(speed>2)for(let j=0;j<2;j++){
        assert.ok(high[j]>.18 && high[j]-low[j]>.13,"running wrist clears the belt");
      }
    }
  });

  test("the radio reach rolls the sleeve with the radius and keeps a hinged elbow",()=>{
    const root=new Group(),move=aircrew(root),pos=new Vector3();
    const elbow=root.getObjectByName("right forearm"),radius=root.getObjectByName("right radius");
    const hand=root.getObjectByName("right glove"),sleeve=root.getObjectByName("right sleeve");
    const {position,cutPosition:cut}=sleeve.geometry.attributes;
    const marker=new Vector3(),expected=new Vector3();
    let last,peak=0,travel=0,previousRoll;
    for(let i=0;i<202;i++){
      move(pos,1/30);
      const roll=radius.rotation.y;
      if(i>=100){
        const q=elbow.parent.quaternion.clone().multiply(elbow.quaternion)
          .multiply(radius.quaternion).multiply(hand.quaternion);
        if(last){
          assert.ok(last.angleTo(q)<.30,"hand turned too quickly at "+i);
          travel+=Math.abs(roll-previousRoll);
        }
        last=q;previousRoll=roll;
        peak=Math.max(peak,roll);
        assert.ok(Math.abs(elbow.quaternion.y)+Math.abs(elbow.quaternion.z)<1e-6);
        assert.ok(Math.abs(hand.position.length()-.291)<1e-6,"forearm stretched");
        assert.ok(2*Math.acos(Math.abs(hand.quaternion.w))<.7,"excessive wrist bend at "+i);
        assert.ok(Math.abs(hand.quaternion.y)<1e-6,"axial rotation leaked into wrist");
        // First ring of the sleeve sits under the moving strap.
        marker.fromBufferAttribute(position,0);
        expected.fromBufferAttribute(cut,0).applyQuaternion(radius.quaternion).applyQuaternion(elbow.quaternion);
        assert.ok(marker.distanceTo(expected)<1e-5,"cuff slipped off the sleeve");
      }
    }
    assert.ok(peak>.2 && peak<.45 && travel<1.65,"one smooth roll out and back");
    assert.ok(Math.abs(radius.rotation.y)<.2,"returned to the resting grip");
  });

  test("sprinting mid-gesture releases the hand without snapping or delaying the feet",()=>{
    const root=new Group(),move=aircrew(root),pos=new Vector3();
    const hand=root.getObjectByName("right glove"),chest=root.getObjectByName("rib cage");
    const attitude=()=>chest.getWorldQuaternion(chest.quaternion.clone()).invert()
      .multiply(hand.getWorldQuaternion(hand.quaternion.clone()));
    for(let i=0;i<135;i++)move(pos,1/30);
    let previous=attitude();
    for(let i=1;i<=15;i++){
      pos.z=-3.2*i/30;
      move(pos,1/30);
      const q=attitude();
      assert.ok(previous.angleTo(q)<(i===1?.15:.38),"snap on release frame "+i);
      assert.equal(root.position.z,pos.z);
      previous=q;
    }
    assert.ok(Math.abs(hand.parent.rotation.y)<.2);
  });

  test("the glove yields across both wrist axes at the same stride phase on slow frames",()=>{
    const sample=fps=>{
      const root=new Group(),move=aircrew(root);
      const hands=["left","right"].map(side=>root.getObjectByName(side+" glove"));
      const rows=[];
      for(let i=0;i<=4*fps;i++){
        move(new Vector3(0,0,3.2*i/fps),1/fps,0);
        if(i<2*fps||i%(fps/30))continue;
        rows.push(hands.flatMap(hand=>{
          const axis=new Vector3(0,-1,0).applyQuaternion(hand.quaternion)
            .applyQuaternion(hand.parent.quaternion);
          return [axis.x,axis.z];
        }));
      }
      return rows;
    };
    const fine=sample(120),coarse=sample(30);
    for(let j=0;j<4;j++){
      const values=fine.map(row=>row[j]);
      const mean=values.reduce((a,b)=>a+b)/values.length;
      const rms=Math.sqrt(values.reduce((s,v)=>s+(v-mean)**2,0)/values.length);
      assert.ok(rms>.016&&rms<.065,"wrist excursion "+rms);
      assert.ok(values.every((v,i)=>Math.abs(v-coarse[i][j])<.003),"frame-dependent wrist response");
    }
  });

  test("the gloved fingers clear both moving waist pouches on the return swing",()=>{
    const root=new Group(),move=aircrew(root),pos=new Vector3(),p=new Vector3();
    const vest=root.getObjectByName("flight suit"),vertices=vest.geometry.attributes.position;
    const sides=["left","right"].map((side,j)=>{
      // Recover the rigid box from its eight bind corners. All corners
      // share weights, so its deformed edge vectors form an affine basis.
      const sign=j?1:-1,ids=[];
      for(let k=0;k<8;k++){
        const x=k&1?.042:-.042,y=k&2?.0715:-.0715,z=k&4?.0435:-.0435;
        const corner=new Vector3(x,y,z).applyAxisAngle(new Vector3(0,0,1),-sign*.13)
          .add(new Vector3(sign*.146,.053,.084));
        let id=0;
        while(id<vertices.count&&p.fromBufferAttribute(vertices,id).distanceToSquared(corner)>1e-12)id++;
        assert.ok(id<vertices.count,"missing "+side+" pouch corner "+k);
        ids.push(id);
      }
      const hand=root.getObjectByName(side+" glove");
      return {ids,meshes:[hand.children[0],hand.getObjectByName("glove fingers")]};
    });
    const basis=vest.matrixWorld.clone(),local=basis.clone();
    let minimum=Infinity;
    for(let i=0;i<380;i++){
      move(pos.set(0,0,3.2*i/120),1/120,0,0,i>=304);
      if(i<304)continue;
      root.updateMatrixWorld(true);
      for(const {ids,meshes} of sides){
        const corner=k=>vest.applyBoneTransform(ids[k],new Vector3().fromBufferAttribute(vertices,ids[k]));
        const start=corner(0);
        basis.makeBasis(corner(1).sub(start),corner(2).sub(start),corner(4).sub(start));
        basis.setPosition(start).premultiply(vest.matrixWorld).invert();
        for(const mesh of meshes){
          local.multiplyMatrices(basis,mesh.matrixWorld);
          const points=mesh.geometry.attributes.position;
          for(let k=0;k<points.count;k++){
            p.fromBufferAttribute(points,k);
            if(mesh.isSkinnedMesh)mesh.applyBoneTransform(k,p);
            p.applyMatrix4(local);
            const gap=Math.max((Math.abs(p.x-.5)-.5)*.084,(Math.abs(p.y-.5)-.5)*.143,(Math.abs(p.z-.5)-.5)*.087);
            minimum=Math.min(minimum,gap);
          }
        }
      }
    }
    assert.ok(minimum>.001,"glove clearance in pouch coordinates "+minimum);
  });

  test("running gloves sweep past the vest and breathing hose without snapping",()=>{
    const root=new Group(),move=aircrew(root),pos=new Vector3(),p=new Vector3(),q=new Vector3();
    const tube=root.getObjectByName("oxygen hose"),vertices=tube.geometry.attributes.position;
    const hands=["left","right"].map(side=>root.getObjectByName(side+" glove"));
    const fingers=hands[1].getObjectByName("glove fingers");
    const rings=Array.from({length:vertices.count/12},()=>new Vector3());
    const last=hands.map(()=>new Vector3()),rates=hands.map(()=>new Vector3());
    let peak=0,nearest=Infinity,loopPeak=0,sweep=0,count=0;
    const loop=new Vector3(),loopRate=new Vector3(),step=new Vector3();
    const upper=["left","right"].map(side=>["shoulder","forearm"]
      .map(key=>root.getObjectByName(side+" "+key)));
    for(let i=0;i<532;i++){
      const phase=move(pos.set(0,0,3.2*i/120),1/120,0);
      if(i<302)continue;
      root.updateMatrixWorld(true);
      const pose=reference(phase,1);
      upper.forEach(([shoulder,elbow],j)=>{
        elbow.getWorldPosition(p).sub(shoulder.getWorldPosition(q));
        sweep+=(Math.atan2(-p.z,-p.y)-pose[j].arm)**2;
        count++;
      });
      hands.forEach((hand,j)=>{
        const now=hand.getWorldPosition(new Vector3());
        const rate=now.clone().sub(last[j]).multiplyScalar(120);
        if(i>303)peak=Math.max(peak,rate.distanceTo(rates[j])*120);
        last[j].copy(now);rates[j].copy(rate);
      });
      // Opposite tube vertices give the centre of each corrugation.
      rings.forEach((r,j)=>r.fromBufferAttribute(vertices,j*12)
        .lerp(q.fromBufferAttribute(vertices,j*12+6),.5));
      // Measure the free loop in the chest frame. The changing nearest
      // finger should not make the hose snap between two solutions.
      step.subVectors(rings[66],loop).multiplyScalar(120);
      if(i>303)loopPeak=Math.max(loopPeak,step.distanceTo(loopRate)*120);
      loop.copy(rings[66]);loopRate.copy(step);
      for(const mesh of [hands[1].children[0],fingers]){
        const local=tube.matrixWorld.clone().invert().multiply(mesh.matrixWorld);
        const points=mesh.geometry.attributes.position;
        for(let j=0;j<points.count;j++){
          p.fromBufferAttribute(points,j);
          if(mesh===fingers)mesh.applyBoneTransform(j,p);
          p.applyMatrix4(local);
          for(const ring of rings)nearest=Math.min(nearest,p.distanceToSquared(ring));
        }
      }
    }
    assert.ok(Math.sqrt(sweep/count)<.035,"running swing error "+Math.sqrt(sweep/count));
    assert.ok(loopPeak<45,"hose acceleration "+loopPeak);
    assert.ok(peak<55,"wrist acceleration "+peak);
    assert.ok(Math.sqrt(nearest)>.024,"glove crossed the 19 mm hose radius");
  });

  test("the reaching arm clears the visor and oxygen hose through a sprint interruption",()=>{
    const root=new Group(),move=aircrew(root),pos=new Vector3(),p=new Vector3();
    const hand=root.getObjectByName("right glove"),fingers=hand.getObjectByName("glove fingers");
    const moving=[hand.children[0],fingers,hand.parent.children[0],root.getObjectByName("right sleeve")];
    const helmet=root.getObjectByName("helmet");
    const obstacles=["visor","oxygen hose"].map(name=>root.getObjectByName(name));
    for(let i=0;i<155;i++){
      pos.z=-Math.max(i-135,0)*3.2/30;
      move(pos,1/30);
      if(i<103)continue;
      root.updateMatrixWorld(true);
      // Test in each obstacle's own space. Only compare nearby vertices.
      for(const obstacle of obstacles){
        const g=obstacle.geometry,vertices=g.attributes.position;
        g.computeBoundingBox();
        const inverse=obstacle.matrixWorld.clone().invert(),q=new Vector3();
        for(const item of moving){
          const transform=inverse.clone().multiply(item.matrixWorld);
          const a=item.geometry.attributes.position;
          for(let j=0;j<a.count;j++){
            p.fromBufferAttribute(a,j);
            if(item===fingers)fingers.applyBoneTransform(j,p);
            p.applyMatrix4(transform);
            if(g.boundingBox.distanceToPoint(p)>.008)continue;
            for(let k=0;k<vertices.count;k++){
              if(q.fromBufferAttribute(vertices,k).distanceToSquared(p)<.008**2)
                assert.fail("arm crowded the "+obstacle.name+" at "+i);
            }
          }
        }
      }
      const leather=hand.children[0],points=leather.geometry.attributes.position;
      const local=helmet.matrixWorld.clone().invert().multiply(leather.matrixWorld);
      for(let j=0;j<points.count;j++){
        p.fromBufferAttribute(points,j).applyMatrix4(local);
        const r=1-((p.y-.097)/.021)**2-((p.z+.008)/.023)**2;
        if(r>=0)assert.ok(p.x>.164+.003*Math.sqrt(r),"palm clipped headset button at "+i);
      }
    }
  });

  test("the glove meets the earpiece and breaks away on movement",()=>{
    const root=new Group(),move=aircrew(root);
    const ear=root.getObjectByName("helmet"),arm=root.getObjectByName("right forearm");
    const gap=()=>ear.localToWorld(new Vector3(.205,.075,.012))
      .distanceTo(arm.localToWorld(new Vector3(0,-.291,0)));
    for(let i=0;i<270;i++)move(new Vector3(),1/60);
    assert.ok(gap()<.01);
    for(let i=1;i<=24;i++)move(new Vector3(.024*i,0,0),1/60);
    assert.ok(gap()>.42);
  });

  test("cloth shading gathers at the bent elbow and stays fixed at the cuff",()=>{
    const root=new Group(),move=aircrew(root);
    const {color,cutPosition}=root.getObjectByName("right sleeve").geometry.attributes;
    const standing=new Vector3();
    move(standing,1/60);
    const before=color.array.slice();
    for(let frame=1;frame<270;frame++)move(standing,1/60);
    let gathered=0,opened=0;
    for(let i=0;i<color.count;i++){
      const y=cutPosition.getY(i),ratio=color.getY(i)/before[i*3+1];
      assert.ok(ratio>.05 && ratio<2,"finite fabric shading");
      if(Math.abs(y)>.21)assert.equal(ratio,1,"no creeping at the ends");
      if(Math.abs(y)<.12){
        if(ratio<.85)gathered++;
        if(ratio>1.035)opened++;
      }
    }
    assert.ok(gathered>30 && opened>10,"valleys close and ridges brighten on reach");
  });

  test("sleeve crowns stay under the harness while the elbows swing",()=>{
    const root=new Group(),move=aircrew(root),chest=root.getObjectByName("chest");
    const arms=["left","right"].map(side=>{
      const mesh=root.getObjectByName(side+" sleeve");
      const {position,cutPosition:cut,pattern}=mesh.geometry.attributes;
      const crown=Array.from({length:cut.count},(_,i)=>i)
        .find(i=>pattern.getX(i)===2&&cut.getY(i)>.375);
      assert.ok(crown!==undefined);
      return {mesh,position,crown,elbow:root.getObjectByName(side+" forearm"),lo:Infinity,hi:-Infinity};
    });
    const p=new Vector3();
    for(let i=0;i<360;i++){
      move(new Vector3(0,0,3.2*i/120),1/120,0);
      if(i<180)continue;
      for(const arm of arms){
        const {mesh,position,crown,elbow}=arm;
        chest.worldToLocal(mesh.localToWorld(p.fromBufferAttribute(position,crown)));
        assert.ok(Math.abs(p.x)>.145&&Math.abs(p.x)<.175&&p.y>.43&&p.y<.478&&Math.abs(p.z)<.013,
          "sleeve attachment in chest coordinates "+p.toArray());
        const z=chest.worldToLocal(elbow.getWorldPosition(p)).z;
        arm.lo=Math.min(arm.lo,z);
        arm.hi=Math.max(arm.hi,z);
      }
    }
    for(const arm of arms)assert.ok(arm.hi-arm.lo>.15,"free elbow excursion");
  });

  test("the visor meets the flight timer and the arm releases into a sprint",()=>{
    const root=new Group(),move=aircrew(root),pos=new Vector3();
    const [helmet,dial,hand,arm,fore,radius]=["helmet","flight timer","left glove",
      "left shoulder","left forearm","left radius"].map(name=>root.getObjectByName(name));
    let last,peak=0;
    for(let i=0;i<275;i++){
      pos.z=-(Math.min(i,60)+Math.max(0,i-225))*3.2/60;
      move(pos,1/60,Math.PI);
      if(i<145)continue;
      const wrist=hand.getWorldPosition(new Vector3()),elbow=fore.getWorldPosition(new Vector3());
      assert.ok(Math.abs(arm.getWorldPosition(new Vector3()).distanceTo(elbow)-.292)<1e-6);
      assert.ok(Math.abs(wrist.distanceTo(elbow)-.291)<1e-6);
      assert.ok(Math.abs(dial.rotation.x-(i+1)*2*Math.PI/3600)<1e-6);
      if(i>=210&&i<=225){
        const toward=helmet.getWorldPosition(new Vector3()).sub(dial.getWorldPosition(new Vector3())).normalize();
        assert.ok(helmet.getWorldDirection(new Vector3()).dot(toward)<-.94);
        assert.ok(new Vector3(-1,0,0).transformDirection(dial.matrixWorld).dot(toward)>.8);
        assert.ok(radius.rotation.y>1.2);
      }
      wrist.sub(pos);
      if(last&&i<=241)peak=Math.max(peak,wrist.distanceTo(last)*60);
      last=wrist;
    }
    assert.ok(peak<4.2,"wrist speed relative to the pilot during pickup and release "+peak);
    assert.ok(Math.abs(radius.rotation.y)<.3);
  });

  test("the shield stays sewn to the upper sleeve through running and a radio reach",()=>{
    const root=new Group(),move=aircrew(root);
    const sleeves=["left","right"].map(side=>{
      const {position,cutPosition:cut,pattern,color}=root.getObjectByName(side+" sleeve").geometry.attributes;
      // Track the top of the copper binding and the shell immediately
      // underneath it. The rest-pattern points remain fixed throughout.
      const indices=Array.from({length:cut.count},(_,i)=>i);
      const top=indices.filter(i=>pattern.getX(i)===0&&Math.abs(cut.getY(i)-.251)<1e-6&&color.getX(i)>.35);
      assert.ok(top.length>=3,"shield border");
      const badge=top[Math.floor(top.length/2)];
      const ref=new Vector3().fromBufferAttribute(cut,badge);
      const shell=indices.filter(i=>pattern.getX(i)===2);
      const distance=i=>new Vector3().fromBufferAttribute(cut,i).distanceToSquared(ref);
      const base=shell.reduce((a,b)=>distance(a)<distance(b)?a:b);
      return {position,badge,base,low:Infinity,high:-Infinity};
    });
    for(let i=0;i<222;i++){
      move(new Vector3(0,0,-3.2*Math.max(0,(i-156)/30)),1/30);
      for(const panel of sleeves){
        const {position,badge,base}=panel;
        const p=new Vector3().fromBufferAttribute(position,badge);
        const q=new Vector3().fromBufferAttribute(position,base);
        panel.low=Math.min(panel.low,p.y);
        panel.high=Math.max(panel.high,p.y);
        panel.offset??=p.clone().sub(q);
        assert.ok(p.sub(q).distanceTo(panel.offset)<.0025,"binding lifted away from the sleeve");
      }
    }
    for(const panel of sleeves)assert.ok(panel.high-panel.low>.0001,"binding remained rigid");
  });

  test("the checklist follows the stretching thigh without separating from its backing",()=>{
    const root=new Group(),move=aircrew(root);
    const {position,cutPosition:cut,color}=root.getObjectByName("right trouser").geometry.attributes;
    const center=Array.from({length:cut.count},(_,i)=>i).filter(i=>
      Math.abs(cut.getX(i))<1e-6 && cut.getZ(i)>0 && Math.abs(cut.getY(i)-.218)<.025);
    const paper=center.find(i=>color.getX(i)>.45 && Math.abs(cut.getY(i)-.218)<1e-6);
    assert.ok(paper!=null,"light card on the front panel");
    const backing=center.find(i=>color.getX(i)<.025 && Math.abs(cut.getY(i)-cut.getY(paper))<1e-6);
    assert.ok(backing!=null,"dark backing under the card");
    let min=Infinity,max=-Infinity;
    for(let i=0;i<75;i++){
      move(new Vector3(0,0,-3.2*Math.min(i,45)/30),1/30);
      const z=position.getZ(paper);
      min=Math.min(min,z);max=Math.max(max,z);
      assert.ok(Math.abs(z-position.getZ(backing)-.002)<1e-6);
      assert.ok(Math.abs(position.getY(paper)-position.getY(backing))<1e-6);
    }
    assert.ok(max-min>.002,"pocket responds to knee flexion");
  });

  test("the seat stays sewn between both thigh straps through a reversal and a cut",()=>{
    const root=new Group(),move=aircrew(root),pos=new Vector3();
    const seat=root.getObjectByName("suit seat"),g=seat.geometry;
    const {position:p,cutPosition:cut}=g.attributes;
    const index=g.index.array,edges=new Map();
    for(let j=0;j<index.length;j+=3){
      for(let k=0;k<3;k++){
        const a=index[j+k],b=index[j+(k+1)%3];
        const key=Math.min(a,b)*p.count+Math.max(a,b);
        edges.set(key,(edges.get(key)??0)+1);
      }
    }
    // Only the belt and the two harness straps may have open edges.
    for(const [key,count] of edges){
      if(count===2)continue;
      assert.equal(count,1);
      const a=Math.floor(key/p.count),b=key%p.count;
      assert.equal(cut.getY(a),cut.getY(b));
      assert.ok(cut.getY(a)===0||cut.getY(a)>.149);
    }
    const a=new Vector3(),b=new Vector3(),c=new Vector3(),normal=new Vector3();
    const before=[];
    let motion=0;
    for(let frame=0;frame<270;frame++){
      pos.z+=frame<100?-.05:frame<200?.05:0;
      if(frame>210)pos.x+=.05;
      move(pos,1/60);
      for(let j=0;j<p.count;j++){
        if(!frame)before.push(a.fromBufferAttribute(p,j).clone());
        const displacement=a.fromBufferAttribute(p,j).distanceTo(before[j]);
        if(cut.getY(j)>.149)assert.ok(displacement<1e-6,"seam shifted under belt");
        if(Math.abs(cut.getY(j)-.075)<.001)motion=Math.max(motion,displacement);
      }
      for(let j=0;j<index.length;j+=3){
        a.fromBufferAttribute(p,index[j]);
        b.fromBufferAttribute(p,index[j+1]).sub(a);
        c.fromBufferAttribute(p,index[j+2]).sub(a);
        normal.fromBufferAttribute(g.attributes.normal,index[j]);
        if(!(b.cross(c).dot(normal)>0))assert.fail("seat inverted at frame "+frame);
      }
    }
    assert.ok(motion>.025,"seat stayed rigid through the turn");
  });

  test("trouser folds move relative to the shin while the elastic stays pinned",()=>{
    function trace(hz){
      const root=new Group(),move=aircrew(root),pos=new Vector3(),samples=[];
      const legs=["left","right"].map(side=>{
        const leg=root.getObjectByName(side+" trouser"),shin=root.getObjectByName(side+" shin");
        const {position,cutPosition:cut,pattern}=leg.geometry.attributes;
        // Locate the front of the elastic and the loose calf in the cut.
        const front=y=>{
          let best=Infinity,index;
          for(let i=0;i<cut.count;i++){
            if(pattern.getX(i)!==1||cut.getZ(i)<=0)continue;
            const d=Math.hypot(cut.getX(i),cut.getY(i)-y);
            if(d<best){best=d;index=i;}
          }
          assert.ok(best<.01);
          return index;
        };
        const pin=front(-.316),fold=front(-.244);
        const read=i=>shin.worldToLocal(leg.localToWorld(new Vector3().fromBufferAttribute(position,i)))
          .sub(new Vector3().fromBufferAttribute(cut,i));
        return ()=>{
          assert.ok(read(pin).length()<1e-6,"hem slipped");
          return read(fold);
        };
      });
      for(let i=0;i<=3*hz;i++){
        pos.z=-3.2*Math.min(2,i/hz);
        move(pos,i===0?1/120:1/hz);
        if(i%(hz/30)===0)samples.push(legs.map(read=>read()));
      }
      for(const side of [0,1]){
        const travel=samples.slice(31,60).map(pair=>pair[side].y);
        assert.ok(Math.min(...travel)<-.003&&Math.max(...travel)>.001,"fabric stayed rigid");
        assert.ok(samples.every(pair=>pair[side].length()<.019),"loose cloth escaped");
        assert.ok(samples[90][side].length()<.0001,"fabric failed to settle");
      }
      return samples;
    }
    const reference=trace(120);
    for(const hz of [30,60])trace(hz).forEach((pair,i)=>pair.forEach((point,j)=>{
      assert.ok(point.distanceTo(reference[i][j])<1e-6,"cloth diverged at "+hz+" fps");
    }));
  });

  test("suit panels keep their winding through a jog and a full headset reach",()=>{
    const root=new Group(),move=aircrew(root);
    const panels=["left sleeve","right sleeve","left trouser","right trouser"]
      .map(name=>root.getObjectByName(name));
    const a=new Vector3(),b=new Vector3(),c=new Vector3(),normal=new Vector3();
    const rest=panels.map(m=>m.geometry.attributes.cutPosition.array.slice());
    for(let i=-200;i<300;i++){
      move(new Vector3(0,0,-3.2*Math.max(0,Math.min(i/30,4))),1/30);
      for(const mesh of panels){
        const {index,attributes:{position,normal:surface}}=mesh.geometry;
        for(let j=0;j<index.count;j+=3){
          const k=index.getX(j);
          a.fromBufferAttribute(position,k);
          b.fromBufferAttribute(position,index.getX(j+1)).sub(a);
          c.fromBufferAttribute(position,index.getX(j+2)).sub(a);
          // The last ring closes to a single point at the shoulder or hip.
          if(c.lengthSq()<1e-12 || b.distanceToSquared(c)<1e-12)continue;
          normal.fromBufferAttribute(surface,k);
          if(!(b.cross(c).dot(normal)>0))assert.fail(mesh.name+" folded over at "+i);
        }
      }
    }
    panels.forEach((m,i)=>assert.deepEqual(m.geometry.attributes.cutPosition.array,rest[i]));
  });

  test("the palms and fingers clear the sewn pockets when stopping and reaching",()=>{
    const root=new Group(),move=aircrew(root),pos=new Vector3(),input=new Vector3();
    const state={vx:0,vz:0},dt=1/30,point=new Vector3();
    const sides=["left","right"].map(side=>{
      const hand=root.getObjectByName(side+" glove");
      const links=hand.getObjectByName("glove fingers").skeleton.bones;
      const leg=root.getObjectByName(side+" trouser");
      const probes=[new Vector3(),new Vector3(0,-.033,0)];
      for(let i=0;i<links.length;i++)probes.push(new Vector3());
      return {hand,links,leg,probes};
    });
    for(let i=0;i<490;i++){
      input.set(i>=245&&i<302?1:0,0,i>=60&&i<245?-1:0);
      steer(state,input,i>=160,dt);
      pos.x+=state.vx*dt;pos.z+=state.vz*dt;
      move(pos,dt,state.facing,state.aim);
      if(i%3)continue;
      root.updateMatrixWorld(true);
      for(const {hand,links,leg,probes} of sides){
        const transform=hand.matrixWorld.clone().invert().multiply(leg.matrixWorld);
        for(let k=0;k<links.length;k++)probes[k+2].copy(links[k].position);
        const cloth=leg.geometry.attributes.position;
        for(let j=0;j<cloth.count;j++){
          point.fromBufferAttribute(cloth,j).applyMatrix4(transform);
          if(Math.abs(point.x)>.14||Math.abs(point.z)>.14||point.y>.08||point.y<-.23)continue;
          for(let k=0;k<probes.length;k++){
            const r=k===0?.042:k===1?.036:k<14?.013:.016;
            if(point.distanceToSquared(probes[k])<r*r)assert.fail(hand.name+" clips pocket at frame "+i);
          }
        }
      }
    }
  });

  test("a sustained bend loads the outside feet and banks the torso into the curve",()=>{
    for(const hz of [30,120])for(const sign of [-1,1])for(const speed of [1.65,3.2]){
      const root=new Group(),move=aircrew(root),pos=new Vector3(),side=new Vector3();
      const bones=["pelvis","left shoulder","right shoulder","left boot","right boot"]
        .map(name=>root.getObjectByName(name));
      let hip=0,chest=0,feet=0,count=0,exit=0,after=0,previous,slide=0;
      for(let i=0;i<3.6*hz;i++){
        const time=i/hz;
        const angle=Math.PI+sign*Math.max(0,Math.min(1.8,time-1));
        side.set(Math.cos(angle),0,-Math.sin(angle)).multiplyScalar(sign);
        pos.x+=speed*Math.sin(angle)/hz;
        pos.z+=speed*Math.cos(angle)/hz;
        move(pos,1/hz,angle);
        const [p,l,r,a,b]=bones.map(bone=>bone.getWorldPosition(new Vector3()).sub(pos).dot(side));
        const soles=bones.slice(3).flatMap(solePoints);
        if(time>1)soles.forEach((point,j)=>{
          const last=previous[j];
          if(Math.max(point.y,last.y)<.001)slide+=Math.hypot(point.x-last.x,point.z-last.z);
        });
        previous=soles;
        if(time>=1.6&&time<2.8){
          count++;hip+=p;chest+=(l+r)/2;feet+=(a+b)/2;
        }
        if(time>=3.4){exit+=(l+r)/2-p;after++;}
      }
      const run=speed>3;
      assert.ok(slide<(run?.005:.02),"sliding on curve "+slide+" m at "+hz+" fps");
      assert.ok(hip/count>(run?.05:.025)&&hip/count<.08,"pelvis should move inside");
      assert.ok((chest-hip)/count>(run?.06:.03)&&chest/count<.17,"shoulders lead pelvis");
      assert.ok(feet/count<-.015,"footprints should sit outside the path");
      assert.ok(Math.abs(exit/after)<.02,"pilot still banking on the straight");
    }
  });

  test("the helmet returns over the travel line as the runner drives out of a pivot",()=>{
    for(const [fps,degrees] of [[30,90],[60,180],[120,-135]]){
      const root=new Group(),move=aircrew(root),state={vx:0,vz:0};
      const pos=new Vector3(),input=new Vector3(0,0,-1),head=root.getObjectByName("helmet");
      const angle=degrees*Math.PI/180,dt=1/fps;
      let start=-1,offset=0,count=0;
      for(let i=-1.5*fps;i<fps;i++){
        if(i===0)input.set(Math.sin(angle),0,-Math.cos(angle));
        steer(state,input,true,dt);
        pos.x+=state.vx*dt;pos.z+=state.vz*dt;
        move(pos,dt,state.facing,state.aim);
        if(i<0)continue;
        if(start<0&&Math.abs(state.aim)<.001)start=i;
        if(start<0)continue;
        if(i-start>.25*fps)break;
        const side=new Vector3(Math.cos(state.facing),0,-Math.sin(state.facing));
        offset+=Math.abs(head.getWorldPosition(new Vector3()).sub(pos).dot(side));
        count++;
      }
      assert.ok(count>=.25*fps,"incomplete turn exit");
      assert.ok(offset/count<.14,"residual helmet offset "+offset/count+" m at "+degrees+" degrees");
    }
  });

  test("the visor leads the shoulders and settles into either turn",()=>{
    for(const fps of [30,120])for(const sign of [-1,1]){
      const root=new Group(),move=aircrew(root),pos=new Vector3(),input=new Vector3(0,0,-1);
      const state={vx:0,vz:0},dt=1/fps;
      const head=root.getObjectByName("helmet"),chest=root.getObjectByName("rib cage");
      const bearing=bone=>{
        const d=bone.getWorldDirection(new Vector3());
        return sign*Math.atan2(d.x,-d.z)*180/Math.PI;
      };
      let last=0,rate=0,lead=0,overshoot=0,acceleration=0;
      for(let i=-2*fps;i<fps;i++){
        if(i===0)input.set(sign,0,0);
        steer(state,input,true,dt);
        pos.x+=state.vx*dt;
        pos.z+=state.vz*dt;
        move(pos,dt,state.facing,state.aim);
        const yaw=bearing(head),velocity=(yaw-last)*fps;
        if(i>=0){
          lead=Math.max(lead,yaw-bearing(chest));
          overshoot=Math.max(overshoot,yaw-90);
          acceleration=Math.max(acceleration,Math.abs(velocity-rate)*fps);
          if(i>=.4*fps)assert.ok(Math.abs(yaw-90)<4,"settled yaw "+yaw);
        }
        last=yaw;
        rate=velocity;
      }
      assert.ok(lead>4&&lead<25,"visor lead "+lead);
      assert.ok(overshoot<4,"visor overshoot "+overshoot);
      assert.ok(acceleration<16000,"visor angular acceleration "+acceleration);
    }
  });

  test("shoulders follow independent running turns through five hip bearings",()=>{
    const dt=1/120,deg=Math.PI/180;
    for(const [index,sign] of [[0,-1],[1,1]]){
      const sums=Array(5).fill(0),counts=Array(5).fill(0);
      // Average four entry phases to separate arm swing from steering.
      for(const offset of [0,19,38,57]){
        const root=new Group(),move=aircrew(root),pos=new Vector3(),input=new Vector3(0,0,-1);
        const state={vx:0,vz:0};
        const line=name=>{
          const left=root.getObjectByName("left "+name),right=root.getObjectByName("right "+name);
          const axis=right.getWorldPosition(new Vector3()).sub(left.getWorldPosition(new Vector3()));
          return sign*Math.atan2(axis.z,-axis.x);
        };
        for(let i=-240-offset;i<38;i++){
          if(i===0)input.set(-sign,0,0);
          steer(state,input,true,dt);
          pos.x+=state.vx*dt;pos.z+=state.vz*dt;
          move(pos,dt,state.facing,state.aim,false);
          if(i<0)continue;
          const hip=line("thigh"),bin=Math.round(hip/(15*deg))-1;
          if(bin<0||bin>=5)continue;
          sums[bin]+=line("shoulder")-hip;
          counts[bin]++;
        }
      }
      const residuals=sums.map((sum,k)=>sum/counts[k]-turnReference[index][k]);
      const rms=Math.sqrt(residuals.reduce((a,x)=>a+x*x,0)/5)/deg;
      assert.ok(rms<(index===0?8:5.6),"turn "+sign+" shoulder twist RMS in degrees "+rms);
    }
  });

  test("the loaded shoulders carry momentum into a sharp turn",()=>{
    const root=new Group(),move=aircrew(root),pos=new Vector3(),input=new Vector3(0,0,-1);
    const state={vx:0,vz:0},dt=1/120;
    const hands=["left","right"].map(side=>({
      hand:root.getObjectByName(side+" glove"),last:new Vector3(),velocity:new Vector3()
    }));
    let peak=0;
    for(let i=0;i<300;i++){
      if(i===240)input.set(1,0,0);
      steer(state,input,true,dt);
      pos.x+=state.vx*dt;pos.z+=state.vz*dt;
      move(pos,dt,state.facing,state.aim);
      for(const {hand,last,velocity} of hands){
        const p=hand.getWorldPosition(new Vector3()).sub(pos);
        const next=p.clone().sub(last).divideScalar(dt);
        if(i>=240)peak=Math.max(peak,next.distanceTo(velocity)/dt);
        last.copy(p);velocity.copy(next);
      }
    }
    assert.ok(peak<180,"wrist acceleration at turn entry "+peak);
  });

  test("the gloved palm meets the earpiece and the fingers curl on the run",()=>{
    const root=new Group(),move=aircrew(root);
    const hand=root.getObjectByName("right glove"),helmet=root.getObjectByName("helmet");
    const links=hand.getObjectByName("glove fingers").skeleton.bones;
    assert.equal(links.length,14);
    const tip=i=>links[3*i+2].position.clone();
    for(let i=0;i<135;i++)move(new Vector3(),1/30);
    const openThumb=links[13].position.clone();
    const palm=helmet.worldToLocal(hand.localToWorld(new Vector3(0,-.033,0)));
    const dorsal=helmet.worldToLocal(hand.localToWorld(new Vector3(.03,-.033,0)));
    assert.ok(dorsal.x-palm.x>.025,"knuckles face away from the helmet");
    root.updateMatrixWorld(true);
    // Measure the leather against the outer ear cushion in helmet coordinates.
    const leather=hand.children[0],vertices=leather.geometry.attributes.position;
    let gap=Infinity;
    for(let j=0;j<vertices.count;j++){
      const p=helmet.worldToLocal(leather.localToWorld(new Vector3().fromBufferAttribute(vertices,j)));
      const r=1-((p.y-.099)/.061)**2-((p.z+.008)/.064)**2;
      if(r>=0)gap=Math.min(gap,p.x-.145-.018*Math.sqrt(r));
    }
    assert.ok(gap>-.003 && gap<.006,"palm touches the cushion without sinking through it");
    const mesh=hand.getObjectByName("glove fingers");
    const {position,skinWeight}=mesh.geometry.attributes;
    let blended=0;
    for(let j=0;j<position.count;j++){
      assert.ok(Math.abs(skinWeight.getX(j)+skinWeight.getY(j)-1)<1e-6);
      if(skinWeight.getY(j)>0)blended++;
      const p=new Vector3().fromBufferAttribute(position,j);
      mesh.applyBoneTransform(j,p);
      helmet.worldToLocal(mesh.localToWorld(p));
      assert.ok(p.x>.14,"finger surface outside the helmet");
      assert.ok(((p.x-.145)/.018)**2+((p.y-.099)/.061)**2+((p.z+.008)/.064)**2>=1,
        "finger surface outside ear cup");
    }
    assert.ok(blended>200,"joint rings share influence across hinges");
    assert.ok(palm.distanceTo(new Vector3(.164,.098,.012))<.05);
    for(let i=0;i<4;i++){
      assert.ok(tip(i).y<-.115,"fingers open");
      assert.ok(helmet.worldToLocal(hand.localToWorld(tip(i))).x>.14,"outside the shell");
    }
    for(let i=1;i<=60;i++)move(new Vector3(0,0,-3.2*i/30),1/30);
    const closedThumb=links[13].position.clone();
    assert.ok(openThumb.z-closedThumb.z>.015,"thumb opposes the fingers");
    for(let i=0;i<4;i++)assert.ok(tip(i).x<-.035 && tip(i).y>-.112,"loose fist");
  });

  test("the loaded vest moves against the straps and settles after the run",()=>{
    const root=new Group(),move=aircrew(root),suit=root.getObjectByName("flight suit");
    const pack=root.getObjectByName("vest load"),ribs=root.getObjectByName("rib cage");
    const {skinIndex,skinWeight,position}=suit.geometry.attributes;
    const bone=suit.skeleton.bones.indexOf(pack);
    const index=Array.from({length:position.count},(_,i)=>i).find(i=>
      skinIndex.getZ(i)===bone&&skinWeight.getZ(i)===1&&position.getZ(i)<-.16);
    assert.ok(index!=null,"the back panel must carry the load");
    const rest=new Vector3().fromBufferAttribute(position,index);
    let low=Infinity,high=-Infinity;
    for(let i=0;i<210;i++){
      move(new Vector3(0,0,-3.2*Math.min(4,i/30)),1/30);
      root.updateMatrixWorld(true);
      const point=suit.localToWorld(suit.applyBoneTransform(index,rest.clone()));
      const relative=ribs.worldToLocal(point);
      const displacement=relative.y-(rest.y-.18);
      assert.ok(Math.abs(displacement)<.0111,"load travel stays within the straps");
      if(i>60&&i<120){
        low=Math.min(low,displacement);high=Math.max(high,displacement);
      }
      if(i>180)assert.ok(Math.abs(displacement)<.001,"load settles under breathing");
    }
    assert.ok(low<-.004&&high>.004,"inertia through plant and recovery");
  });

  test("gear follows the same trajectory at 30, 60 and 120 fps",()=>{
    function trace(hz){
      const root=new Group(),move=aircrew(root),pos=new Vector3(),samples=[];
      const gear=["vest load","left webbing","right webbing"].map(n=>root.getObjectByName(n));
      move(pos,1/120);
      for(let i=1;i<=hz*2;i++){
        const t=i/hz;
        pos.set(3.2*Math.max(0,Math.min(.4,t-1)),0,-3.2*Math.min(1,t));
        move(pos,1/hz);
        if(i%(hz/30)===0)samples.push(gear.flatMap(b=>[...b.position.toArray(),...b.quaternion.toArray()]));
      }
      return samples;
    }
    const reference=trace(120);
    for(const hz of [30,60])trace(hz).forEach((sample,i)=>{
      sample.forEach((v,j)=>assert.ok(Math.abs(v-reference[i][j])<1e-8,
        "gear diverged at "+hz+" fps, sample "+i+", component "+j));
    });
  });

  test("vest and loose webbing react separately to a direction change and settle",()=>{
    const root=new Group(),move=aircrew(root),pos=new Vector3();
    const suit=root.getObjectByName("flight suit"),ribs=root.getObjectByName("rib cage");
    const lumbar=root.getObjectByName("lumbar");
    const {position,skinIndex,skinWeight}=suit.geometry.attributes;
    // Measure the actual skinned fabric with the parent motion removed.
    function marker(name,channel,parent,height){
      const bone=suit.skeleton.bones.indexOf(root.getObjectByName(name));
      const i=Array.from({length:position.count},(_,i)=>i).find(j=>
        skinIndex.getComponent(j,channel)===bone && skinWeight.getComponent(j,channel)>.999 &&
        position.getZ(j)<-.16);
      assert.ok(i!=null,name+" has no bound fabric");
      const rest=new Vector3().fromBufferAttribute(position,i);
      return ()=>{
        const point=suit.localToWorld(suit.applyBoneTransform(i,rest.clone()));
        const offset=parent.worldToLocal(point).sub(rest);
        offset.y+=height;
        return offset;
      };
    }
    const panel=marker("vest load",2,ribs,.18);
    const tails=["left","right"].map(side=>marker(side+" webbing",3,lumbar,.025));
    const peaks=[0,0,0],ticks=[0,0,0];
    for(let i=0;i<230;i++){
      if(i>0&&i<=100)pos.z-=3.2/60;
      if(i>100&&i<160)pos.x+=3.2/60;
      move(pos,1/60);
      root.updateMatrixWorld(true);
      for(const [j,read] of [panel,...tails].entries()){
        const offset=read();
        assert.ok(offset.length()<(j?.04:.023),"gear escaped its restraints");
        if(i>=101 && i<116 && offset.x>peaks[j]){
          peaks[j]=offset.x;ticks[j]=i;
        }
        if(i>195)assert.ok(offset.length()<.002,"gear still moving after stop");
      }
    }
    assert.ok(peaks[0]>.008,"load must lag into turn");
    for(let j=1;j<=2;j++){
      assert.ok(peaks[j]>.012,"loose end remained rigid");
      assert.ok(ticks[j]-ticks[0]>=2,"loose end must trail the panel");
    }
  });

  test("the harness follows both clavicles while the belt and gaze stay stable",()=>{
    const root=new Group(),move=aircrew(root);
    const suit=root.getObjectByName("flight suit"),ribs=root.getObjectByName("rib cage");
    const head=root.getObjectByName("helmet"),back=root.getObjectByName("lumbar");
    const {position,skinWeight}=suit.geometry.attributes;
    const shoulders=["left","right"].map(side=>[root.getObjectByName(side+" shoulder"),
      root.getObjectByName(side+" clavicle")]);
    let upper=0,lower=0,twist=0,headYaw=0,chestYaw=0;
    for(let i=0;i<position.count;i++){
      const sum=skinWeight.getX(i)+skinWeight.getY(i)+skinWeight.getZ(i)+skinWeight.getW(i);
      assert.ok(Math.abs(1-sum)<1e-6,"normalised skin weights");
      if(skinWeight.getW(i)>.9)upper++;
      if(position.getY(i)<-.02 && skinWeight.getX(i)===1)lower++;
    }
    assert.ok(upper>0 && lower>0);
    for(let i=0;i<150;i++){
      move(new Vector3(0,0,-3.2*i/60),1/60);
      if(i<30)continue;
      root.updateMatrixWorld(true);
      for(const [arm,bone] of shoulders){
        const a=arm.getWorldPosition(new Vector3()),b=bone.getWorldPosition(new Vector3());
        assert.ok(Math.abs(a.distanceTo(b)-.215)<1e-6,"clavicle follows sleeve");
      }
      const waistPoint=new Vector3().fromBufferAttribute(position,0);
      assert.ok(suit.applyBoneTransform(0,waistPoint.clone()).distanceTo(waistPoint)<1e-6);
      twist=Math.max(twist,Math.abs(ribs.rotation.y-back.rotation.y));
      headYaw+=head.getWorldDirection(new Vector3()).x**2;
      chestYaw+=ribs.getWorldDirection(new Vector3()).x**2;
    }
    assert.ok(twist>.02,"distinct spine segments");
    assert.ok(headYaw<chestYaw*.2,"neck counteracts torso rotation");
  });

  test("the same runner keeps a preferred arm and recovers gradually after stopping",()=>{
    function trial(speed){
      const root=new Group(),move=aircrew(root),pos=new Vector3();
      const ribs=root.getObjectByName("rib cage");
      const elbows=["left","right"].map(side=>root.getObjectByName(side+" forearm"));
      const breaths=[[],[],[]];
      const interval=speed>2?38:49; // Two complete cycles at 30 Hz.
      let difference=0;
      for(let i=0;i<780;i++){
        pos.z=-speed*Math.min(i/30,8);
        move(pos,1/30);
        if(i>=120&&i<120+2*interval)difference+=elbows[0].rotation.x-elbows[1].rotation.x;
        for(const [j,start] of [240,390,665].entries()){
          if(i>start&&i<start+90)breaths[j].push(ribs.position.y);
        }
      }
      return {bias:difference/(2*interval),ranges:breaths.map(x=>Math.max(...x)-Math.min(...x))};
    }
    const walk=trial(1.65),run=trial(3.2);
    assert.ok(walk.bias>.012&&walk.bias<.035,"walking elbow difference "+walk.bias);
    assert.ok(run.bias>.055&&run.bias<.095,"running elbow difference "+run.bias);
    const [early,middle,late]=run.ranges;
    assert.ok(early>walk.ranges[0]+.005&&early>middle&&middle>late);
    assert.ok(late<.009&&late>.005,"breathing settles without freezing");
  });

  test("a second stop changes the direction of the scan and keeps both feet planted",()=>{
    const root=new Group(),move=aircrew(root),pos=new Vector3();
    const head=root.getObjectByName("helmet");
    const feet=["left","right"].map(side=>root.getObjectByName(side+" boot"));
    const glances=[];
    for(let stop=0;stop<2;stop++){
      for(let i=0;i<60;i++){
        pos.z-=1.65/30;
        move(pos,1/30);
      }
      for(let i=0;i<30;i++)move(pos,1/30);
      glances.push(head.rotation.y);
      const plants=feet.map(foot=>foot.getWorldPosition(new Vector3()));
      for(let i=0;i<90;i++)move(pos,1/30);
      feet.forEach((foot,i)=>assert.ok(foot.getWorldPosition(new Vector3()).distanceTo(plants[i])<.001));
    }
    assert.ok(glances[0]*glances[1]<-.06,"opposite scans "+glances);
  });

  test("the visor follows a visible canopy on either side and ignores the one behind",()=>{
    for(const side of [-1,1]){
      const root=new Group(),target=new Vector3(side*9,3.1,-27);
      const move=aircrew(root,null,9.5,[new Vector3(0,2,4),target,new Vector3(-side*12,3,-34)]);
      const helmet=root.getObjectByName("helmet");
      for(let i=0;i<55;i++)move(new Vector3(),1/30);
      const toward=target.clone().sub(helmet.getWorldPosition(new Vector3()));
      const error=helmet.getWorldDirection(new Vector3()).angleTo(toward);
      assert.ok(error<.08,"visor direction error "+error);
    }
  });

  test("the resting pilot changes support leg without shuffling either boot",()=>{
    const root=new Group(),move=aircrew(root),origin=new Vector3();
    const waist=root.getObjectByName("pelvis");
    const legs=["left","right"].map(side=>({
      shin:root.getObjectByName(side+" shin"),boot:root.getObjectByName(side+" boot")
    }));
    const samples=[];
    for(let i=0;i<=240;i++){
      move(origin,1/30);
      if(i===0)for(const leg of legs)leg.plant=leg.boot.position.clone();
      for(const leg of legs)assert.ok(leg.boot.position.distanceTo(leg.plant)<1e-6);
      if(i===75 || i===240){
        const knees=legs.map(leg=>leg.shin.position.z);
        samples.push([waist.position.x,knees[1]-knees[0]]);
      }
    }
    for(const j of [0,1]){
      assert.ok(samples[0][j]*samples[1][j]<0,"opposite leg takes the weight");
      assert.ok(Math.abs(samples[1][j]-samples[0][j])>.07,"visible transfer");
    }
  });

  test("the breathing hose follows the mask and vest without kinking",()=>{
    const root=new Group(),move=aircrew(root),helmet=root.getObjectByName("helmet");
    const vest=root.getObjectByName("lumbar"),tube=root.getObjectByName("oxygen hose");
    const {index,attributes:{position,normal}}=tube.geometry;
    const a=new Vector3(),b=new Vector3(),c=new Vector3(),n=new Vector3();
    function center(offset){
      const p=new Vector3();
      for(let j=0;j<12;j++)p.add(a.fromBufferAttribute(position,offset+j));
      return tube.localToWorld(p.multiplyScalar(1/12));
    }
    for(let i=0;i<420;i++){
      move(new Vector3(0,0,-3.2*Math.min(i/30,2)),1/30);
      if(i%4)continue;
      const mask=helmet.localToWorld(new Vector3(0,-.012,.174));
      const socket=vest.localToWorld(new Vector3(.136,.106,.165));
      assert.ok(center(0).distanceTo(mask)<1e-5,"mask fitting");
      assert.ok(center(position.count-12).distanceTo(socket)<1e-5,"vest fitting");
      for(let j=0;j<index.count;j+=3){
        const k=index.getX(j);
        a.fromBufferAttribute(position,k);
        b.fromBufferAttribute(position,index.getX(j+1)).sub(a);
        c.fromBufferAttribute(position,index.getX(j+2)).sub(a);
        n.fromBufferAttribute(normal,k);
        if(!(b.cross(c).dot(n)>0))assert.fail("inverted hose at frame "+i);
      }
    }
  });
}
