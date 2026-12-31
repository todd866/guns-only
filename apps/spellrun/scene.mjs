import * as T from "./three.module.js";
import {aircrew,walkApron} from "./pilot.mjs";
import {mod,clamp} from "./race.mjs";

const vec=(...args)=>new T.Vector3(...args);
const course=new T.CatmullRomCurve3([
  [0,0,65],[0,0,-20],[14,1,-82],[68,6,-117],[123,11,-79],[104,9,-22],
  [67,4,15],[105,2,49],[168,7,18],[219,10,43],[204,5,109],[126,0,129],
  [68,3,101],[16,2,109]
].map(p=>vec(...p)),true);
course.arcLengthDivisions=1400;
export const length=course.getLength();
const t=s=>mod(s,length)/length;
const tangent=s=>course.getTangentAt(t(s));
const right=d=>vec(-d.z,0,d.x).normalize();
function position(s,x=0,h=0){
  const p=course.getPointAt(t(s)).addScaledVector(right(tangent(s)),x);
  p.y+=h; return p;
}
export function curvature(s){return clamp(tangent(s+5).dot(right(tangent(s-5)))*4,-1,1);}
const scene=new T.Scene(), camera=new T.PerspectiveCamera(58,1,0.1,770);
const renderer=new T.WebGLRenderer({antialias:true,alpha:false});
document.body.prepend(renderer.domElement);
const resize=()=>{
  camera.aspect=innerWidth/innerHeight;
  renderer.setPixelRatio(Math.min(devicePixelRatio,1.6));
  renderer.setSize(innerWidth,innerHeight);
  camera.updateProjectionMatrix();
};
resize();addEventListener("resize",resize);
scene.background=new T.Color(0xffedc4);
scene.fog=new T.FogExp2(0xbfcfda,0.00265);
scene.add(new T.HemisphereLight(0xc6ddff,0x91877d,1.34));
const sun=new T.DirectionalLight(0xffebcb,3.15);
sun.position.set(-70,115,-45);scene.add(sun);
const sky=new T.Mesh(new T.SphereGeometry(620,32,24),new T.ShaderMaterial({
  side:T.BackSide,depthWrite:false,
  vertexShader:'varying vec3 v;void main(){v=position;gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);}',
  fragmentShader:`varying vec3 v;
  float hash(vec2 p){vec3 q=fract(p.xyx*vec3(.103,.113,.137));q+=dot(q,q.yzx+19.19);return fract((q.x+q.y)*q.z);}
  float noise(vec2 p){
    vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);
    return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+1.),f.x),f.y);
  }
  float cloud(vec2 p){
    float a=.53,sum=0.;
    for(int i=0;i<6;i++){sum+=a*noise(p);p=mat2(1.65,-1.24,1.24,1.65)*p+17.;a*=.5;}
    return sum;
  }
  void main(){
    vec3 d=normalize(v);float glow=max(dot(d,normalize(vec3(-.6,.36,-1.))),0.);
    vec3 c=mix(vec3(.68,.76,.82),vec3(.152,.32,.52),smoothstep(-.03,.43,d.y));
    c=mix(c,vec3(.028,.084,.21),smoothstep(.32,1.,d.y));
    vec2 p=d.xz*vec2(2.2,3.4)/max(.045,d.y);
    float density=cloud(p);
    float light=clamp(.65+(density-cloud(p+vec2(.05,.13)))*3.-density*.4,0.,1.);
    vec3 vapor=mix(vec3(.29,.35,.43),vec3(1.,.94,.83),light+.15);
    c=mix(c,vapor,smoothstep(.45,.68,density)*smoothstep(.045,.22,d.y));
    gl_FragColor=vec4(c+vec3(1.,.75,.39)*(.26*pow(glow,16.)+.68*pow(glow,286.)+1.5*pow(glow,6000.)),1.);
    #include <colorspace_fragment>
  }`}));
scene.add(sky);
const cube=new T.BoxGeometry(),rock=new T.DodecahedronGeometry(1);
const pipe=new T.CylinderGeometry(1,1,1,12),orb=new T.SphereGeometry(1,16,12);
const matte=new Map();
function material(color){
  if(!matte.has(color)) matte.set(color,new T.MeshStandardMaterial({color,roughness:.79}));
  return matte.get(color);
}
function mesh(group,geo,color,p,scale,roll=0){
  const m=new T.Mesh(geo,typeof color==="number"?material(color):color);
  m.position.copy(p);m.scale.set(...scale);m.rotation.z=roll;group.add(m);return m;
}
// Static geometry uses one instance batch per primitive.
const batches=new Map();
function prop(geo,color,p,scale,yaw=0,roll=0){
  if(!batches.has(geo)) batches.set(geo,[]);
  const obj=new T.Object3D();obj.position.copy(p);obj.scale.set(...scale);obj.rotation.set(0,yaw,roll);obj.updateMatrix();
  batches.get(geo).push([obj.matrix,color]);
}
let seed=717;
function random(){seed=(seed*16807)%2147483647;return seed/2147483647;}
const dark=0x24262a,ivory=0xe4e1ce,rose=0x975242;
const yaw=s=>Math.atan2(-tangent(s).x,-tangent(s).z);
function ribbon(x1,x2,y1,y2,colors,steps=480){
  const points=[],uv=[],cols=[],indices=[];
  for(let i=0;i<steps;i++){
    const c=new T.Color(colors[i%colors.length]);
    for(const p of [position(length*i/steps,x1,y1),position(length*i/steps,x2,y2),position(length*(i+1)/steps,x1,y1),position(length*(i+1)/steps,x2,y2)]){
      uv.push(p.x/4,p.z/4);points.push(...p.toArray());cols.push(...c.toArray());
    }
    const j=i*4;indices.push(j,j+1,j+2,j+2,j+1,j+3);
  }
  const g=new T.BufferGeometry();
  g.setAttribute("position",new T.Float32BufferAttribute(points,3));
  g.setAttribute("color",new T.Float32BufferAttribute(cols,3));
  g.setAttribute("uv",new T.Float32BufferAttribute(uv,2));
  g.setIndex(indices);g.computeVertexNormals();
  const strip=new T.Mesh(g,new T.MeshStandardMaterial({map:grit,bumpMap:grit,bumpScale:.018,roughness:.9,side:T.DoubleSide,vertexColors:true}));
  strip.receiveShadow=true;scene.add(strip);
}
// One static reflection probe above the concrete between hangars. Capture before
// adding parked aircraft and people so the canopy never reflects its own shell.
const probeTarget=new T.WebGLCubeRenderTarget(128,{generateMipmaps:true,minFilter:T.LinearMipmapLinearFilter});
const probe=new T.CubeCamera(.35,685,probeTarget);
const probeMaterials=[];
function airframeFinish(mat,part,skin){
  if(part==="canopy_glass"||part==="hud_glass"){
    const canopy=part==="canopy_glass";
    const pane=new T.MeshPhysicalMaterial({
      color:canopy?0x49351e:0x446e62,roughness:.085,metalness:.42,
      clearcoat:1,clearcoatRoughness:.06,transparent:true,opacity:canopy?.69:.2,
      depthWrite:false,envMapIntensity:1.6
    });
    probeMaterials.push(pane);
    return pane;
  }
  // The entire jet shares one atlas, including landing gear, radome and exhaust.
  // Its channels match guns-render's painted() shader. Preserve alpha as data.
  mat.color.setRGB(.94,.98,1);
  mat.map=skin;
  mat.normalMap=detail;
  mat.roughness=1;
  mat.onBeforeCompile=shader=>{
    shader.fragmentShader=shader.fragmentShader
      .replace("#include <roughnessmap_fragment>",`
        vec4 surface=texture2D(normalMap, vNormalMapUv);
        float roughnessFactor=clamp(sampledDiffuseColor.a,.15,1.);
        diffuseColor.rgb*=surface.b;
        diffuseColor.a=1.;`)
      .replace("#include <metalnessmap_fragment>","float metalnessFactor=surface.a;")
      .replace("#include <normal_fragment_maps>",`
        vec2 slope=surface.xy*2.-1.;
        normal=normalize(tbn*vec3(slope,sqrt(max(.02,1.-dot(slope,slope)))));`);
  };
  mat.envMapIntensity=.72;
  probeMaterials.push(mat);
  return mat;
}

// Both project GLBs use independent, uncompressed rigid parts with local pivots.
async function airfieldModel(url, skin){
  const data=await (await fetch(url)).arrayBuffer();
  const size=new DataView(data).getUint32(12,true);
  const info=JSON.parse(new TextDecoder().decode(new Uint8Array(data,20,size)));
  function attr(id){
    const a=info.accessors[id], b=info.bufferViews[a.bufferView];
    const ArrayType=a.componentType===5126?Float32Array:Uint16Array;
    const width={SCALAR:1,VEC2:2,VEC3:3}[a.type];
    return new T.BufferAttribute(new ArrayType(data,28+size+(b.byteOffset||0)+(a.byteOffset||0),a.count*width),width);
  }
  const materials=info.materials.map(m=>{
    const p=m.pbrMetallicRoughness;
    const mat=new T.MeshStandardMaterial({color:new T.Color().fromArray(p.baseColorFactor),
      roughness:p.roughnessFactor,metalness:p.metallicFactor,side:T.DoubleSide});
    return skin?airframeFinish(mat,m.name,skin):mat;
  });
  const group=new T.Group();
  for(const n of info.nodes){
    if(n.mesh===undefined)continue;
    const node=new T.Group();group.add(node);node.name=n.name;
    node.position.fromArray(n.translation||n.extras?.pivot||[0,0,0]);
    if(n.name.startsWith("gear_")&&n.extras?.axis){
      node.rotateOnAxis(vec(...n.extras.axis).normalize(),T.MathUtils.degToRad(n.extras.max_deg));
    }
    for(const part of info.meshes[n.mesh].primitives){
      const g=new T.BufferGeometry(),a=part.attributes;
      g.setAttribute("position",attr(a.POSITION));
      g.setAttribute("normal",attr(a.NORMAL));
      if(a.TEXCOORD_0!==undefined)g.setAttribute("uv",attr(a.TEXCOORD_0));
      g.setIndex(attr(part.indices));
      const piece=new T.Mesh(g,materials[part.material]);
      if(info.materials[part.material].name==="canopy_glass")piece.name="canopy glass";
      if(n.extras?.pivot)piece.position.copy(node.position).negate();
      piece.castShadow=!piece.material.transparent;piece.receiveShadow=true;node.add(piece);
    }
  }
  return group;
}
const loader=new T.TextureLoader();
const [skin,detail]=await Promise.all([loader.loadAsync("./f15_color.webp"),loader.loadAsync("./f15_detail.webp")]);
skin.flipY=detail.flipY=false;skin.colorSpace=T.SRGBColorSpace;
skin.anisotropy=detail.anisotropy=4;
const [pilot,jet]=await Promise.all([airfieldModel("./char_pilot.glb"),airfieldModel("./f15_lod1.glb",skin)]);
const foot=new T.Group();scene.add(foot);
// The flight harness moves with the torso. Sleeve and thigh pockets follow the limbs.
const webbing=0x363931;
for(const side of [-1,1]){
  mesh(pilot.children[1],cube,webbing,vec(.105*side,.23,-.107),[.047,.414,.027],side*-.13);
  mesh(pilot.children[1],cube,0x88887a,vec(.115*side,.245,-.124),[.052,.047,.013]);
  mesh(pilot.children[1],cube,0x31362c,vec(.115*side,.245,-.132),[.033,.029,.009]);
  const arm=pilot.children[side<0?4:6],leg=pilot.children[side<0?8:10];
  mesh(arm,cube,0x414538,vec(.081*side,-.125,0),[.032,.118,.10],side*.08);
  mesh(arm,cube,0x141b18,vec(.098*side,-.098,0),[.007,.043,.082]);
  mesh(leg,cube,0x343d3e,vec(.073*side,-.205,-.004),[.039,.17,.116]);
  mesh(leg,cube,0x474c46,vec(.086*side,-.148,-.004),[.033,.051,.121]);
}
mesh(pilot.children[1],cube,webbing,vec(0,.15,-.119),[.295,.044,.026]);
mesh(pilot.children[1],cube,0x202723,vec(0,.175,-.142),[.155,.21,.048]);
for(let j=0;j<4;j++)mesh(pilot.children[1],cube,0x42443b,vec(0,.10+.042*j,-.17),[.143,.018,.012]);
renderer.shadowMap.enabled=true;
renderer.shadowMap.type=T.PCFSoftShadowMap;
sun.castShadow=true;scene.add(sun.target);
sun.shadow.mapSize.set(2048,2048);
Object.assign(sun.shadow.camera,{left:-36,right:36,top:36,bottom:-36,near:.5,far:175});
sun.shadow.camera.updateProjectionMatrix();sun.shadow.normalBias=.022;sun.shadow.bias=-.00018;
function aggregate(){
  const c=document.createElement("canvas");c.width=c.height=512;
  const ctx=c.getContext("2d"), pixels=ctx.createImageData(512,512);
  for(let i=0;i<pixels.data.length;i+=4){
    const v=154+random()*80+random()*20;
    pixels.data.set([v,v,v,255],i);
  }
  ctx.putImageData(pixels,0,0);
  for(let j=0;j<1600;j++){
    ctx.fillStyle=random()<.5?"#241e1612":"#ffffff12";
    ctx.fillRect(random()*512,random()*512,random()*18,random()*4);
  }
  for(let i=0;i<44;i++){
    const x=random()*512,y=random()*512,r=12+random()*97;
    const stain=ctx.createRadialGradient(x,y,0,x,y,r);
    stain.addColorStop(0,"#23201e0a");stain.addColorStop(1,"#30291800");
    ctx.fillStyle=stain;ctx.fillRect(x-r,y-r,2*r,2*r);
  }
  const map=new T.CanvasTexture(c);map.wrapS=map.wrapT=T.RepeatWrapping;
  map.colorSpace=T.SRGBColorSpace;map.anisotropy=8;return map;
}
const grit=aggregate();
function slab(x,y,z,w,d,color){
  const map=grit.clone();map.repeat.set(w/5,d/5);
  const plane=new T.Mesh(new T.PlaneGeometry(w,d),new T.MeshStandardMaterial({map,color,roughness:.93}));
  plane.position.set(x,y,z);plane.rotation.x=-Math.PI/2;plane.receiveShadow=true;scene.add(plane);
}
slab(0,-.09,28,116,187,0x979790);
slab(0,-3.95,0,1160,1160,0x666242);
for(let z=-58;z<115;z+=6){
  prop(cube,0x414343,vec(-26,-.087,z),[42,.004,.028]);
  prop(cube,0xc78c2d,vec(-9,-.08,z),[.12,.006,5.98]);
}
for(let x=-48;x<0;x+=6)prop(cube,0x414343,vec(x,-.086,28),[.024,.004,176]);
const steel=0x424a50, siding=0x787d7b;
for(const z of [59,9,-41]){
  prop(cube,siding,vec(-50,6,z),[29,12,44]);
  prop(cube,steel,vec(-50,12.12,z),[31,.36,45]);
  const sign=document.createElement("canvas");sign.width=1024;sign.height=256;
  const pen=sign.getContext("2d");pen.fillStyle="#d2d0c0";pen.font="bold 194px sans-serif";
  pen.fillText("HGR   0"+(1+(59-z)/50),25,207);
  const map=new T.CanvasTexture(sign);map.colorSpace=T.SRGBColorSpace;
  const panel=new T.Mesh(new T.PlaneGeometry(7.6,1.9),new T.MeshLambertMaterial({map,transparent:true}));
  panel.position.set(-35.15,11.04,z+8);panel.rotation.y=Math.PI/2;scene.add(panel);
  for(const d of [-1,1]){
    for(let i=0;i<12;i++)prop(cube,i%2?0x232628:0xc49446,vec(-35.12,.14+i*.24,z+d*18.5),[.4,.24,.36]);
  }
  prop(cube,0x20282c,vec(-35.42,5.1,z),[.22,10.2,37]);
  for(let j=-17;j<=17;j++){
    prop(cube,0x5a6467,vec(-35.22,5,z+j),[.22,9.8,.93]);
    prop(cube,0x26333a,vec(-35.06,7.7,z+j),[.12,1.32,.92]);
  }
  for(let j=-21;j<=21;j++)prop(cube,steel,vec(-35.4,11.1,z+j),[.25,1.8,.08]);
}
for(const [y,w,h,color] of [[10,6,20,0x969488],[20,9,1.4,steel],[22,8,3,0x22323d],[24,10,.7,steel],[27,.14,6,steel]]){
  prop(cube,color,vec(-21,y,-49),[w,h,w]);
}
for(let i=0;i<5;i++){
  const z=72-i*31;
  prop(pipe,steel,vec(12,7,z),[.13,14,.13]);
  prop(cube,steel,vec(12,14,z),[3,.16,.24]);
  for(let j=-1;j<=1;j++)prop(cube,0xbbb9ae,vec(12+j,14.38,z),[.8,.66,.24]);
}
// Broken ridgelines, with snow accumulating on the upper slopes.
for(let layer=0;layer<3;layer++){
  const g=new T.PlaneGeometry(1,1,420,22), v=g.attributes.position, colors=[];
  for(let i=0;i<v.count;i++){
    const a=(v.getX(i)+.5)*Math.PI*2,t=v.getY(i)+.5;
    const r=270+layer*87+t*72;
    const h=58+layer*32+21*Math.sin(7*a+layer)+14*Math.sin(19*a)+7*Math.sin(49*a+layer);
    const y=t*h-22+random()*6;
    v.setXYZ(i,65+r*Math.cos(a),y,r*Math.sin(a));
    colors.push(...new T.Color(y>74+8*Math.sin(25*a)+random()*8?0xe4e9ea:layer?0x50595c:0x36423a).toArray());
  }
  g.setAttribute("color",new T.Float32BufferAttribute(colors,3));g.computeVertexNormals();
  scene.add(new T.Mesh(g,new T.MeshLambertMaterial({side:T.DoubleSide,vertexColors:true})));
}
ribbon(-7,7,0,0,[0x595c5d]);
// One branching crown instanced in different orientations and sizes.
const fir=new T.BufferGeometry(), needles=[];
for(let i=0;i<164;i++){
  const a=2.4*i,h=.16+i*.005, width=(1-h)*(.11+.16*random());
  const x=Math.cos(a)*width,z=Math.sin(a)*width;
  const dip=.034+random()*.057;
  needles.push(0,h+.065,0, x-z*.23,h-dip,z+x*.23, x+z*.23,h-dip,z-x*.23,
               0,h+.065,0, x,h+.018,z, x-z*.27,h-dip,z+x*.27,
               0,h+.065,0, x+z*.27,h-dip,z-x*.27, x,h+.018,z);
}
fir.setAttribute("position",new T.Float32BufferAttribute(needles,3));fir.computeVertexNormals();
for(const side of [-1,1]){
  ribbon(side*6.5,side*6.62,.012,.012,[ivory]);
  ribbon(side*7,side*8,0,-.055,[0x797874]);
  ribbon(side*8,side*24,-.1,-4.3,[0x666444]);
  for(let i=0;i<240;i++){
    const s=length*i/240, p=position(s,side*8.1);
    if(p.z>0&&p.x<10)continue;
    prop(cube,steel,position(s,side*8.1,.36),[.13,.92,.18],yaw(s));
    prop(cube,0x919692,position(s,side*8,.62),[.12,.29,length/240+.12],yaw(s));
    for(let j=0;j<3;j++){
      const base=position(s+random()*4,side*(12+random()*13),-4);
      if(base.x<17&&base.z>-60)continue;
      const h=6+random()*16;
      prop(pipe,0x403d30,base.clone().add(vec(0,h*.46,0)),[.14,h,.14]);
      prop(fir,[0x28382b,0x344738,0x36412d,0x2c3932][i%4],base,[h,h,h],random()*6,.04*random());
    }
    const distance=Math.hypot(p.x,p.z-65);
    if(distance>185 && i%4===0){
      const h=(distance-185)*.27;
      prop(rock,0x343841,position(s,side*14,h+5),[1+h*.14,h*.54,2],random()*3,.45);
    }
  }
}
for(let i=0;i<20;i++)for(let j=0;j<2;j++)prop(cube,(i+j)%2?ivory:dark,position(j*.56,i*.7-6.65,.012),[.7,.02,.56],yaw(0));
for(let s=-18;s<0;s+=5)for(const d of [-1,1]){
  prop(cube,ivory,position(s,2*d,.011),[2,.014,.09],yaw(s));
  for(const x of [-1,1])prop(cube,ivory,position(s-.43,2*d+x,.011),[.08,.014,.9],yaw(s));
}
for(const [geometry,items] of batches){
  const m=new T.InstancedMesh(geometry,new T.MeshLambertMaterial({side:geometry===fir?T.DoubleSide:T.FrontSide}),items.length);
  items.forEach(([matrix,color],i)=>{m.setMatrixAt(i,matrix);m.setColorAt(i,new T.Color(color));});
  m.castShadow=m.receiveShadow=true;scene.add(m);
}
foot.visible=false;
probe.position.set(-14,3.1,54);
sky.position.copy(probe.position);
probe.update(renderer,scene);
for(const mat of probeMaterials)mat.envMap=probeTarget.texture;
const floor=new T.Box3().setFromObject(jet,true).min.y;
const canopies=[];
for(const z of [69,39,9,-21]){
  const parked=jet.clone();parked.position.set(-17,-floor-.08,z);parked.rotation.y=1.12;scene.add(parked);
  parked.updateMatrixWorld(true);
  const glass=parked.getObjectByName("canopy glass");
  if(glass)canopies.push(new T.Box3().setFromObject(glass,true).getCenter(vec()));
}
const animatePilot=aircrew(foot,probeTarget.texture,undefined,canopies);
const colors=[0xa5341b,0x375549,0xc1912d,0x633735,0x344865,0xbebdb1];
const shadow=new T.MeshBasicMaterial({color:0x160c22,transparent:true,opacity:.38,depthWrite:false});
const ice=new T.MeshBasicMaterial({color:0x91cee5});
const sparks=new T.MeshBasicMaterial({color:0xffb52e});
// Reparent in bind pose so a bent knee carries its shin with it.
function rig(model){
  const bones=model.children.slice();
  for(const upper of [4,6,8,10])bones[upper].attach(bones[upper+1]);
  return bones;
}
const walker=rig(pilot);
const walking={x:-5,z:5,vx:0,vz:0,azimuth:0};
const vertical=vec(0,1,0);
let close=false,zoom=0;
export function closeView(){close=!close;}
export function look(angle){walking.azimuth+=angle;}
function posePilot(state,dt,publish,alpha){
  // Heading lives in the same curved apron coordinates as the input.
  const distance=-15-state.z,alongTrack=tangent(distance);
  const facing=(state.facing??Math.PI)+Math.atan2(-alongTrack.x,-alongTrack.z);
  animatePilot(position(distance,state.x,.005),dt,facing,state.aim,publish,alpha);
}
export function walk(x,z,dt,jog=false,turnRate=0){
  zoom+=(Number(close)-zoom)*(1-Math.exp(-dt*6));
  return walkApron(walking,x,z,dt,jog,turnRate,posePilot);
}

function kart(color){
  const root=new T.Group(),body=new T.Group(),wheels=[],flames=[];
  scene.add(root);root.add(body);
  mesh(root,orb,shadow,vec(0,.022,0),[.75,.016,1.01]);
  mesh(body,cube,dark,vec(0,.135,0),[.85,.06,1.48]);
  const rubber=0x171919, chrome=0x9a9a91;
  for(const side of [-1,1]){
    mesh(body,pipe,color,vec(side*.39,.17,0),[.033,1.53,.033]).rotation.x=Math.PI/2;
    mesh(body,cube,color,vec(side*.54,.225,0),[.22,.18,.68]);
    mesh(body,cube,ivory,vec(side*.55,.318,0),[.08,.007,.67]);
    for(const z of [-.56,.58]){
      const wheel=new T.Group();body.add(wheel);wheel.position.set(.58*side,.17,z);wheels.push(wheel);
      mesh(wheel,pipe,rubber,vec(),[.17,.215,.17],Math.PI/2);
      mesh(wheel,pipe,chrome,vec(side*.108,0,0),[.094,.018,.094],Math.PI/2);
      mesh(wheel,pipe,steel,vec(side*.122,0,0),[.068,.019,.068],Math.PI/2);
      mesh(wheel,pipe,chrome,vec(side*.135,0,0),[.027,.026,.027],Math.PI/2);
    }
    mesh(body,pipe,steel,vec(0,.17,side*.57),[.028,1.16,.028],Math.PI/2);
    mesh(body,cube,rubber,vec(0,.18,side*.82),[1.33,.13,.09]);
    mesh(body,cube,color,vec(0,.28,side*.8),[1.26,.083,.115]);
  }
  for(let j=0;j<8;j++)mesh(body,cube,steel,vec(.345,.27+j*.024,.46),[.22,.014,.24]);
  mesh(body,pipe,chrome,vec(.32,.27,.71),[.061,.52,.061],Math.PI/2);
  flames.push(mesh(body,orb,ice,vec(.58,.27,.82),[.04,.04,.26]));
  mesh(body,cube,color,vec(0,.32,-.65),[.51,.105,.48]).rotation.x=-.36;
  mesh(body,cube,rubber,vec(0,.44,.34),[.455,.48,.11]).rotation.x=.21;
  mesh(body,new T.TorusGeometry(.157,.019,8,26),rubber,vec(0,.59,-.29),[1,1,1]).rotation.x=-.68;
  const driver=pilot.clone();
  driver.position.set(0,-.61,.11);driver.rotation.set(0,Math.PI,0);body.add(driver);
  for(const j of [4,6,8,10]){
    const bone=driver.getObjectByName(walker[j].name);
    bone.rotation.x=j<8?-.67:-1.86;
    bone.children.find(child=>child.isGroup).rotation.x=j<8?-1.03:1.28;
  }
  const helmet=new T.Group();helmet.position.set(0,1,.11);body.add(helmet);
  mesh(helmet,orb,color,vec(),[.177,.186,.19]);
  mesh(helmet,orb,0x121920,vec(0,.01,-.065),[.18,.093,.172]);
  mesh(helmet,pipe,ivory,vec(0,-.063,0),[.178,.025,.178]);
  const bubble=mesh(body,orb,new T.MeshBasicMaterial({color:0xc4ebff,transparent:true,opacity:.13}),vec(0,.6,0),[1,1,1.15]);
  body.traverse(m=>{if(m.isMesh&&m!==bubble)m.castShadow=m.receiveShadow=true;});
  const rider=new T.Group();
  rider.position.set(0,.32,.11);body.add(rider);
  rider.attach(helmet);
  for(const j of [1,2,3,4,6])rider.attach(driver.getObjectByName(walker[j].name));
  return {root,body,wheels,driver,helmet,rider,bubble,flames};
}
const karts=colors.map(kart);
for(const [i,k] of karts.entries()){
  const c=document.createElement("canvas");c.width=256;c.height=144;
  const ctx=c.getContext("2d");ctx.fillStyle="#d1ba69";ctx.fillRect(0,0,256,144);
  ctx.font="italic 900 136px sans-serif";ctx.textAlign="center";ctx.fillStyle="#14171c";ctx.fillText(String(17+i*13),128,122);
  const map=new T.CanvasTexture(c);map.colorSpace=T.SRGBColorSpace;
  const sign=new T.Mesh(new T.PlaneGeometry(.28,.158),new T.MeshStandardMaterial({map}));
  sign.position.set(0,.275,.864);k.body.add(sign);
}
const stone=new T.OctahedronGeometry(1);
const gems=Array.from({length:21},()=>{
  const g=new T.Group();scene.add(g);
  mesh(g,stone,ice,vec(),[.55,.83,.55]);
  mesh(g,new T.TorusGeometry(.82,.075,6,14),sparks,vec(),[1,1,1]);
  return g;
});
const hazards=Array.from({length:30},()=>mesh(scene,stone,rose,vec(),[1,1,1]));
export function draw(race,time,preview,stripRight=0){
  foot.visible=preview;
  for(const c of race.cars){
    const {root,body,wheels,driver,helmet,rider,bubble,flames}=karts[c.i];
    root.position.copy(position(c.s,c.x));
    root.rotation.order="YXZ";
    root.rotation.y=yaw(c.s);
    root.rotation.x=Math.asin(tangent(c.s).y);
    body.rotation.y=c.spin*8.7266-c.turn*(c.drift?.48:.16);
    body.rotation.z=-c.turn*(c.drift?.13:.05);
    body.position.y=.32*Math.sin(c.hop/.32*Math.PI)+.015*Math.sin(time*18);
    driver.visible=rider.visible=!preview;
    const lean=c.turn*Math.min(1,c.v/14);
    rider.rotation.z=-lean*(c.drift?.235:.12);
    rider.rotation.x=-.055-.09*Math.min(1,c.boost*4)+.07*Math.sin(c.hop*19);
    helmet.rotation.y=-.32*lean;
    helmet.rotation.z=-.08*lean;
    helmet.position.y=.68+.012*Math.sin(c.s*.91+c.i)*Math.min(1,c.v/25);
    for(const wheel of wheels) wheel.rotation.x=-c.s/.17;
    bubble.visible=c.shield>0;
    for(const flame of flames){
      flame.visible=!!c.boost || c.charge>.35;
      flame.material=c.boost ? ice : sparks;
      flame.scale.z=(c.boost?.95:.39)+.16*Math.cos(time*52);
    }
  }
  gems.forEach((g,i)=>{
    const b=race.boxes[i];
    g.visible=!preview && b.ready<=0 && Math.abs(mod(b.s-race.you.s+length/2,length)-length/2)<82;
    g.position.copy(position(b.s,b.x,1+.12*Math.sin(time*3+i)));
    g.rotation.y=yaw(b.s)+time*1.7;
    g.rotation.z=.3;
  });
  hazards.forEach((m,i)=>{
    const h=race.hazards[i];m.visible=!!h;
    if(!h)return;
    m.material=h.target ? ice : material(0xe43176);
    m.position.copy(position(h.s,h.x,h.target?1.1:.42));
    m.rotation.set(.3,time*3,.45);
  });
  const c=race.you;
  for(let i=1;i<karts.length;i++) karts[i].root.visible=!preview && !race.cars[i].done;
  if(preview){
    const view=walking.azimuth-(walking.viewStep??0)*(walking.ahead??0);
    const arm=v=>v.applyAxisAngle(vertical,view);
    const narrow=camera.aspect<.75;
    const eye=narrow?vec(1.05,1.77,4.9):vec(1.65,1.6,3.26);
    const aim=narrow?vec(.72,.67,-4):vec(-.72,1.12,-4);
    eye.lerp(vec(.52,1.53,narrow?2.36:1.32),zoom);
    aim.lerp(vec(-.35,1.22,-1.8),zoom);
    camera.position.copy(foot.position).add(arm(eye));
    camera.lookAt(foot.position.clone().add(arm(aim)));
  }else{
    const back=camera.aspect<1?5.7:4.25;
    camera.position.copy(position(c.s-back,c.x*.88,2.27));
    camera.lookAt(position(c.s+5,c.x*.82,.84));
    camera.rotateZ(-c.turn*(c.drift?.046:.019));
  }
  const center=preview?foot.position:karts[0].root.position;
  sun.target.position.copy(center);
  sun.position.copy(center).add(vec(-41,46,-29));
  camera.fov=preview?(camera.aspect<1?69:49):(camera.aspect<1?78:60)+Math.min(1,c.boost*3)*9;
  camera.clearViewOffset(); // Also updates the projection after the field of view changes.
  if(preview && camera.aspect>1 && stripRight>0){
    // Keep the pilot clear of the launcher without turning the walking camera.
    // Allow room for the stride and cap the shift on very short screens.
    camera.updateMatrixWorld();
    const x=(1+foot.position.clone().project(camera).x)*innerWidth*.5;
    const clearance=innerHeight*(.14+.15*zoom);
    const shift=clamp(stripRight+clearance-x,0,innerHeight*.46);
    if(shift>0)camera.setViewOffset(innerWidth,innerHeight,-shift,0,innerWidth,innerHeight);
  }
  sky.position.copy(camera.position);
  renderer.render(scene,camera);
}
