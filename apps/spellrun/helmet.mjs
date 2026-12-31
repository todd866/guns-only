import * as T from "./three.module.js";

const rubber=0x171b1c,carbon=0x323938,ivory=0xc6c8bc,paint=0xd85826;
const alloy=0xa1a194,olive=0x50584b;
const {sin,cos,PI}=Math;

// A pair of parametric surfaces shares the same sampling for the laminate,
// its edge seal and paint. The lens is a separately shaded piece of glass.
function surface(cols,rows,point){
  const xyz=[],index=[];
  for(let i=0;i<=rows;i++)for(let j=0;j<=cols;j++){
    const k=xyz.length/3;
    xyz.push(...point(j/cols,i/rows));
    if(i && j)index.push(k-cols-2,k-cols-1,k-1,k-1,k-cols-1,k);
  }
  const g=new T.BufferGeometry();
  g.setAttribute("position",new T.Float32BufferAttribute(xyz,3));
  g.setIndex(index);g.computeVertexNormals();
  return g;
}

function crown(a,b,r=1){
  return [.137*r*sin(a),.133+.135*r*cos(a)*sin(b),-.009+.158*r*cos(a)*cos(b)];
}

function lens(u,v,margin=0){
  const t=(u-.5)*(2.61+margin*2),edge=Math.abs(t)/1.31;
  const brow=.199-.045*edge**3;
  const nose=.086+.026*Math.exp(-t*t*23)+.021*edge**5;
  const y=nose+(brow-nose)*v+.07*margin*(v-.5);
  const bulge=1-.088*(2*v-1)**2-.11*margin;
  return [.144*bulge*sin(t),y,.023+.162*bulge*cos(t)];
}

export function flightHelmet(hat,environment){
  hat.joint.name="helmet";
  hat.oval(rubber,0,.106,.006,.128,.131,.144);
  hat.cut(carbon,[[.013,.089,.099],[.032,.117,.122,-.009],[.08,.124,.134]]);
  hat.cut(rubber,[[.024,.105,.111,-.006],[.031,.119,.123,-.009],[.041,.121,.124,-.01]]);
  hat.panel(ivory,surface(40,36,(u,v)=>crown((u-.5)*PI,.413+v*3.47)));
  for(const b of [.406,3.866]){
    hat.panel(carbon,surface(40,2,(u,v)=>crown((u-.5)*PI,b+v*.071,1.009)));
  }
  for(const s of [-1,1]){
    // Follow the shell all the way over the crown without flat decals.
    const band=(a,w,color)=>hat.panel(color,surface(4,36,(u,v)=>
      crown(s*a+(u-.5)*w,.48+v*3.38,1.006)));
    band(.22,.144,paint);band(.33,.027,rubber);
    // Padded ear seal, moulded ear cup, retaining ring and fasteners.
    hat.oval(rubber,.127*s,.097,-.001,.025,.083,.084);
    hat.oval(carbon,.139*s,.095,-.004,.022,.069,.075);
    hat.oval(ivory,.145*s,.099,-.008,.018,.061,.064);
    hat.oval(rubber,.16*s,.097,-.008,.006,.032,.034);
    hat.oval(alloy,.164*s,.097,-.008,.004,.027,.029);
    hat.oval(carbon,.167*s,.097,-.008,.003,.021,.023);
    for(let i=0;i<5;i++){
      const a=i*2*PI/5;
      hat.oval(alloy,.158*s,.099+.048*cos(a),-.008+.05*sin(a),.003,.004,.004);
    }
    hat.tab(rubber,.13*s,.165,.034,.022,.021,.09,0,-.23);
    hat.oval(carbon,.14*s,.17,.024,.011,.026,.026);
    hat.oval(alloy,.149*s,.17,.024,.004,.016,.016);
    hat.tab(rubber,.153*s,.17,.024,.003,.004,.023,0,.57);
  }
  hat.panel(rubber,surface(44,14,(u,v)=>lens(u,v,.105)));
  const glass=surface(44,14,lens);
  const visor=new T.Mesh(glass,new T.MeshStandardMaterial({color:0x493d2b,metalness:.76,
    roughness:.125,envMap:environment,envMapIntensity:2.15}));
  visor.name="visor";
  hat.joint.add(visor);

  // A tapered nose bridge, cheek seals and the lower regulator housing.
  hat.cut(rubber,[[-.012,.035,.029,.133],[.011,.069,.048,.13],[.059,.089,.054,.123],
    [.089,.061,.048,.131],[.115,.024,.022,.153],[.119,0,0,.157]]);
  hat.cut(olive,[[-.006,.042,.03,.146],[.014,.06,.037,.146],[.048,.073,.047,.144],
    [.065,.067,.047,.143],[.088,.039,.033,.154],[.113,.017,.017,.164],[.115,0,0,.164]]);
  for(const s of [-1,1]){
    // Webbing wraps around the cheeks to the bayonet clips below the ears.
    hat.panel(carbon,surface(14,2,(u,v)=>{
      const a=s*.95+(u-.5)*.97;
      return [.132*sin(a),.035+.036*v+.012*cos(a),.175*cos(a)+.019];
    }));
    hat.tab(alloy,s*.119,.063,.085,.012,.025,.048,0,.17);
    hat.tab(rubber,s*.126,.063,.085,.005,.015,.029,0,.17);
    hat.tab(paint,s*.13,.066,.08,.003,.008,.014,0,.17);
    for(let i=0;i<3;i++)hat.tab(rubber,s*(.039+.003*i),.073-i*.008,.177,.018,.004,.006,-s*.29);
  }
  hat.oval(rubber,0,.041,.187,.038,.036,.016);
  hat.oval(alloy,0,.041,.199,.029,.029,.007);
  hat.oval(carbon,0,.041,.203,.024,.024,.006);
  for(let i=-2;i<=2;i++)hat.tab(rubber,0,.041+i*.007,.209,.036-.003*i*i,.004,.003);
  hat.cut(carbon,[[-.017,.023,.023,.174],[-.011,.028,.029,.174],[.016,.028,.027,.174]]);
  hat.cut(alloy,[[-.01,.029,.03,.174],[-.004,.029,.03,.174]]);
  return hat;
}

// Parallel transport the ring frame down the curved air line. Equal arc
// intervals let the bellows compress together as the endpoints move.
export function breathingHose(chest){
  const rings=96,sides=12;
  const geometry=new T.BufferGeometry();
  geometry.setAttribute("position",new T.BufferAttribute(new Float32Array((rings+1)*sides*3),3));
  const points=geometry.attributes.position.setUsage(T.DynamicDrawUsage);
  geometry.setAttribute("normal",new T.BufferAttribute(new Float32Array(points.array.length),3).setUsage(T.DynamicDrawUsage));
  const indices=[],colors=[];
  for(let i=0;i<=rings;i++)for(let j=0;j<sides;j++){
    const k=i*sides+j,next=i*sides+(j+1)%sides;
    const tone=[.021,.041,.043,.023][i%4];
    colors.push(tone*.86,tone,tone*.93);
    if(i)indices.push(k-sides,next-sides,k,k,next-sides,next);
  }
  geometry.setIndex(indices);
  geometry.setAttribute("color",new T.Float32BufferAttribute(colors,3));
  const tube=new T.Mesh(geometry,new T.MeshStandardMaterial({vertexColors:true,roughness:.58}));
  tube.name="oxygen hose";tube.castShadow=tube.receiveShadow=true;tube.frustumCulled=false;
  chest.add(tube);
  const line=new T.CubicBezierCurve3();
  line.arcLengthDivisions=48;
  const middle=new T.Vector3(),velocity=new T.Vector3(),target=new T.Vector3();
  const radial=new T.Vector3(),cross=new T.Vector3(),axis=new T.Vector3(),center=new T.Vector3();
  const circle=Array.from({length:sides},(_,j)=>[cos(2*PI*j/sides),sin(2*PI*j/sides)]);
  let ready=false;
  const previousMiddle=new T.Vector3();
  // Project the lower loop away from the glove in chest space.
  // Use the displayed finger joints, including fractional-frame poses.
  // Only the free control point moves, leaving both fittings anchored.
  const local=new T.Matrix4(),probe=new T.Vector3();
  const edge=new T.Vector3(),offset=new T.Vector3();
  const curve=Array.from({length:21},()=>new T.Vector3());
  function clearGlove({wrist,links}){
    wrist.updateWorldMatrix(true,false);
    local.copy(chest.matrixWorld).invert().multiply(wrist.matrixWorld);
    for(let i=0;i<curve.length;i++)line.getPoint(.3+i*.032,curve[i]);
    let pressure=0;
    for(let j=0;j<links.length;j++){
      probe.copy(links[j].position).applyMatrix4(local);
      let nearest=Infinity;
      for(let i=1;i<curve.length;i++){
        edge.subVectors(curve[i],curve[i-1]);
        offset.subVectors(probe,curve[i-1]);
        const u=T.MathUtils.clamp(offset.dot(edge)/Math.max(1e-10,edge.lengthSq()),0,1);
        nearest=Math.min(nearest,offset.addScaledVector(edge,-u).lengthSq());
      }
      const gap=Math.sqrt(nearest)-(j<12?.045:.049);
      // A compliant approach over 64 mm avoids a hard switch when
      // the nearest finger changes. Bound motion near the socket.
      const push=gap<-.032?-gap:gap<.032?(.032-gap)**2/.128:0;
      pressure+=push**6;
    }
    line.v2.x-=.105*Math.tanh(pressure**(1/6)/.029);
  }
  return (start,guide,socket,dt,sway,publish=true,alpha=1,glove)=>{
    target.copy(start);
    target.y-=.188;target.z=Math.max(.25,start.z+.059);target.x+=sway;
    if(!ready){middle.copy(target);ready=true;}
    if(dt>0)previousMiddle.copy(middle);
    // A small damped deflection carries through a change of direction.
    const steps=Math.max(1,Math.ceil(dt*120-1e-9)),h=dt/steps;
    for(let i=0;i<steps;i++){
      velocity.addScaledVector(axis.subVectors(target,middle),h*225).multiplyScalar(Math.exp(-h*21));
      middle.addScaledVector(velocity,h);
    }
    if(!publish)return;
    line.v0.copy(start);line.v1.lerpVectors(previousMiddle,middle,alpha);line.v2.copy(guide);line.v3.copy(socket);
    if(glove)clearGlove(glove);
    line.updateArcLengths();
    radial.set(1,0,0);
    for(let i=0;i<=rings;i++){
      const t=line.getUtoTmapping(i/rings);
      line.getPoint(t,center);
      line.getTangent(t,axis);
      radial.addScaledVector(axis,-radial.dot(axis)).normalize();
      cross.crossVectors(axis,radial);
      const r=[.015,.019,.019,.015][i%4];
      for(let j=0;j<sides;j++){
        const [x,y]=circle[j];
        points.setXYZ(i*sides+j,center.x+r*(radial.x*x+cross.x*y),
          center.y+r*(radial.y*x+cross.y*y),center.z+r*(radial.z*x+cross.z*y));
      }
    }
    points.needsUpdate=true;geometry.computeVertexNormals();
  };
}
