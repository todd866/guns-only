// Distances follow the centre of a closed ribbon. The outside line costs time.
export const spells = ["Tailwind", "Briar", "Ward", "Frost"];
export const clamp = (v,a,b) => Math.max(a, Math.min(v,b));
export const mod = (v,n) => ((v%n)+n)%n;
export const names = ["You", "Fern", "Ember", "Pip", "Cloud", "Jade"];
export const laps = 3;
export class Race {
  constructor(length, curvature) {
    this.length = length;
    this.curvature = curvature;
    this.clock = -3;
    this.hazards = [];
    this.boxes = [];
    this.event = "";
    this.until = -4;
    this.finish = [];
    this.cars = names.map((name,i) => ({
      name, i, s: -15+Math.floor(i/2)*5, x:i%2 ? 2 : -2, v:0, slide:0, spin:0, shield:0, boost:0,
      charge:0, drift:false, spell:-1, picked:0, use:0, hop:0, bump:0, done:false, turn:0
    }));
    for (let i=0;i<7;i++) for(const x of [-4,0,4]) this.boxes.push({s:(0.14+i*0.108)*length,x,ready:0});
    this.you = this.cars[0];
  }
  say(text) { this.event=text; this.until=this.clock+1.2; }
  rank(car) {
    if(car.done) return this.finish.indexOf(car)+1;
    return 1+this.cars.filter(other=>other.done || other.s>car.s).length;
  }
  hit(car) {
    if(car.spin>0 || car.done) return;
    if(car.shield>0) {
      car.shield=0;
      if(!car.i) this.say("Ward held!");
    } else {
      car.spin=0.72; car.v*=0.43; car.boost=car.charge=0;
      if(!car.i) this.say("Spellbound!");
    }
  }
  cast(car) {
    const spell=car.spell;
    if(spell<0 || car.spin>0) return;
    if(spell===0) car.boost=1.75;
    if(spell===1) this.hazards.push({s:car.s-3,x:car.x,owner:car,life:9});
    if(spell===2) car.shield=6;
    if(spell===3) {
      const target=this.cars.filter(c=>!c.done && c.s>car.s).sort((a,b)=>a.s-b.s)[0];
      if(target) this.hazards.push({s:car.s+1,x:car.x,owner:car,target,life:3.5});
      else car.boost=1.2;
    }
    if(!car.i) this.say(spells[spell]);
    car.spell=-1;
  }
  ai(c) {
    const next=this.boxes.filter(b=>b.ready<=0 && mod(b.s-c.s,this.length)<36).sort((a,b)=>Math.abs(a.x-c.x)-Math.abs(b.x-c.x))[0];
    const bend=this.curvature(c.s+12);
    const aim=next && c.spell<0 ? next.x : 3*Math.sin(c.s*0.047+2*c.i)-bend*1.7;
    const steer=clamp((aim-c.x)*0.39-c.slide*0.09+bend*0.39,-1,1);
    return {gas:true, steer, drift:Math.abs(bend)>0.54 && c.i%2===0, cast:c.use<=0};
  }
  step(dt,input) {
    if(this.you.done) return;
    this.clock+=dt;
    if(this.clock<0) return;
    for(const b of this.boxes) b.ready-=dt;
    for(const c of this.cars) {
      if(c.done) continue;
      const hand=c.i ? this.ai(c) : input;
      for(const key of ["spin","shield","boost","use","hop","bump"]) c[key]=Math.max(0,c[key]-dt);
      if(hand.cast) this.cast(c);
      const steer=c.spin ? 0 : hand.steer;
      c.turn+= (steer-c.turn)*dt*9;
      const bend=this.curvature(c.s);
      const drift=hand.drift && c.v>11 && !c.spin;
      if(drift && !c.drift) c.hop=0.32;
      if(drift) c.charge=clamp(c.charge+Math.abs(steer)*dt,0,1.6);
      if(!drift && c.drift) {
        if(c.charge>0.35) {
          c.boost=Math.max(c.boost,0.38+c.charge*0.56);
          if(!c.i) this.say(c.charge>1 ? "Perfect drift" : "Drift boost");
        }
        c.charge=0;
      }
      c.drift=drift;
      // Steering changes lateral velocity. Cornering pulls toward the outside at speed.
      const top=c.i ? 30.5+c.i*0.49+clamp((this.you.s-c.s)/28,-1,3) : 35;
      const target=c.spin ? 6 : hand.brake ? 0 : c.boost ? 49 : hand.gas ? top : 0;
      c.v+=clamp(target-c.v,-dt*(hand.brake?32:11),dt*(c.boost?42:14));
      c.slide+=((c.turn*(drift?15:11)-bend*(c.v/35)**2*7.8)*Math.min(1,c.v/7)-c.slide)*dt*(drift?3.8:7.5);
      c.x+=c.slide*dt;
      if(Math.abs(c.x)>6.65) {
        c.x=Math.sign(c.x)*6.65; c.slide*=-0.48;
        if(!c.bump) { c.v*=0.67; c.bump=0.45; c.charge=0; }
      }
      const old=c.s;
      c.s+=c.v*dt*(1+0.025*bend*c.x)*(drift?0.96:1);
      if(c.s>=this.length*laps) {c.done=true;this.finish.push(c);continue;}
      for(const b of this.boxes) {
        if(b.ready>0 || c.spell>=0 || Math.abs(c.x-b.x)>1.55 || mod(b.s-old,this.length)>c.s-old) continue;
        b.ready=2.25;
        c.spell=(c.picked++ + (b.x+4)/4+c.i)%4;
        if(this.rank(c)===6 && c.spell===1) c.spell=0;
        c.use=0.9+0.15*c.i;
        if(!c.i) this.say(spells[c.spell]+" ready");
      }
    }
    for(const c of this.cars) for(const d of this.cars.slice(c.i+1)) {
      if(c.done||d.done||Math.abs(c.s-d.s)>2.25||Math.abs(c.x-d.x)>1.68) continue;
      const side=c.x<d.x?-1:1;
      c.slide=side*5; d.slide=-c.slide;
      const behind=c.s<d.s?c:d;
      behind.v=Math.min(behind.v,(c.v+d.v)/2);
    }
    for(const h of this.hazards) {
      h.life-=dt;
      if(h.target) {
        h.s+=dt*62;
        h.x+=clamp(h.target.x-h.x,-dt*14,dt*14);
      }
      for(const c of this.cars) {
        if(c===h.owner || c.done || c.hop>0 || Math.abs(mod(c.s-h.s+this.length/2,this.length)-this.length/2)>1.8 || Math.abs(c.x-h.x)>1.6) continue;
        this.hit(c); h.life=0; break;
      }
    }
    this.hazards=this.hazards.filter(h=>h.life>0);
  }
}
