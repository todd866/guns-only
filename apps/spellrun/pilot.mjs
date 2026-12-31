import {flightHelmet,breathingHose} from "./helmet.mjs";
import {footTravel,walk,slowWalk,runSway,jog,walkA,walkB,runBias,braking,cornering,turnTwist} from "./stride.mjs";
import * as T from "./three.module.js";

const v=(...args)=>new T.Vector3(...args);
const up=v(0,1,0), down=v(0,-1,0);
const tau=2*Math.PI;
const clamp=(a,b,c)=>Math.max(b,Math.min(a,c));
const ease=x=>x*x*(3-2*x);
const arc=a=>Math.atan2(Math.sin(a),Math.cos(a));
const suit=0x757b5d, fold=0x515d4c, seam=0x9b9c7f, belt=0x30372e, black=0x202425;
const metal=0xb5aea0, orange=0xda5929;
const fabric=new T.MeshStandardMaterial({vertexColors:true,roughness:.78});
// Shade the weave in joint space so it stays attached through a turn.
// Filter the fine threads out as they approach a pixel at normal play distance.
const tailored=fabric.clone();
tailored.onBeforeCompile=shader=>{
  shader.vertexShader="varying vec3 clothPos;\n"+shader.vertexShader.replace("#include <begin_vertex>",
    "#include <begin_vertex>\nclothPos=position;");
  shader.fragmentShader="varying vec3 clothPos;\n"+shader.fragmentShader.replace("#include <color_fragment>",`
    #include <color_fragment>
    float cloth=smoothstep(.012,.032,diffuseColor.g-diffuseColor.b);
    vec2 uv=vec2(clothPos.x+clothPos.z*.71,clothPos.y+clothPos.z*.49);
    vec2 tile=uv*198.;
    float detail=1.-smoothstep(.24,.73,length(fwidth(tile)));
    float fiber=sin(tile.x*6.283)*sin(tile.y*6.283);
    float dye=sin(uv.x*107.+sin(uv.y*58.))*sin(uv.y*197.+uv.x*53.);
    diffuseColor.rgb*=1.+cloth*(.043*dye+.115*detail*fiber);
  `);
};
const webbing=new T.BoxGeometry(1,1,1,1,16,1);
const eyelet=new T.SphereGeometry(1,10,6);
const sphere=new T.SphereGeometry(1,20,14),box=new T.BoxGeometry();

// Bake cloth, fittings and seams into one draw per moving part.
function part(parent,x=0,y=0,z=0,sections=null){
  const joint=new T.Group();parent.add(joint);joint.position.set(x,y,z);
  const positions=[],colors=[],indices=[],normals=[];
  function add(geometry,color,x,y,z,w,h,d,roll=0,pitch=0){
    const g=geometry.clone().scale(w,h,d).rotateX(pitch).rotateZ(roll).translate(x,y,z);
    const base=positions.length/3,ink=new T.Color(color);
    if(sections)sections.push({base,count:g.attributes.position.count,x,y,
      alloy:color===metal||color===0x918976,rigid:geometry===sphere||geometry===eyelet||geometry===box});
    positions.push(...g.attributes.position.array);
    normals.push(...g.attributes.normal.array);
    for(const index of g.index.array)indices.push(base+index);
    // Bake a little occlusion into inward-facing hems and folded fabric.
    for(let i=0;i<g.attributes.position.count;i++){
      const light=(.84+.16*g.attributes.normal.getY(i))*(g.attributes.shade?.getX(i)??1);
      colors.push(ink.r*light,ink.g*light,ink.b*light);
    }
    g.dispose();
  }
  // Elliptical sections from the bottom up, in metres.
  function cut(color,rows,armhole=false){
    const g=new T.BufferGeometry(),p=[],ix=[],n=28;
    const cloth=color===suit||color===fold;
    for(const [y,w,d,z=0,x=0] of rows){
      const base=p.length/3;
      for(let i=0;i<n;i++){
        const a=tau*i/n,j=base+i,k=base+(i+1)%n;
        // Stagger the creases around each elbow and knee rather than
        // cutting a symmetrical ring into the fabric all the way around.
        const crease=cloth && w>0?.005*Math.sin(3*a+14*y)+.003*Math.cos(7*a-11*y):0;
        const wrinkle=cloth?.007*Math.sin(2*a+7*y)+.005*Math.cos(a-13*y):0;
        // Fill the jacket out under the armholes. Keep the centre
        // front, collar and the vest attachment in the original plane.
        const chest=armhole?ease(clamp((y-.15)/.14,0,1))*ease(clamp((.46-y)/.084,0,1)):0;
        const across=Math.sin(a),along=Math.cos(a);
        const bias=chest*across*across;
        p.push(x+(w+crease+.013*bias)*across,y+wrinkle,
          z+(d+crease+.061*bias)*along);
        if(base)ix.push(j-n,k-n,j,j,k-n,k);
      }
    }
    g.setAttribute("position",new T.Float32BufferAttribute(p,3));
    g.setIndex(ix);g.computeVertexNormals();add(g,color,0,0,0,1,1,1);g.dispose();
  }
  function bake(){
    const g=new T.BufferGeometry();
    for(const [key,data] of [["position",positions],["color",colors],["normal",normals]]){
      g.setAttribute(key,new T.Float32BufferAttribute(data,3));
    }
    g.setIndex(indices);
    return g;
  }
  function finish(){
    const mesh=new T.Mesh(bake(),tailored);mesh.castShadow=mesh.receiveShadow=true;joint.add(mesh);
    return joint;
  }
  return {joint,cut,bake,finish,sections,
    panel(color,g){add(g,color,0,0,0,1,1,1);g.dispose();},
    eyelet:(...a)=>add(eyelet,...a),
    strap:(...a)=>add(webbing,...a),oval:(...a)=>add(sphere,...a),tab:(...a)=>add(box,...a)};
}

// Attach the pocket lining, raised binding and checklist to the same
// four cloth vertices throughout a stride. Distances run along the cut
// in metres, with zero at the front crease above the knee.
function sewnKit(s,rows,n,rest,index,colors,knee){
  const stitches=[];
  const side=s*Math.PI/2;
  function strip(angle,y,w,h,rise,color,profile=null){
    const across=Math.max(2,Math.ceil(w/.012)),along=h<.014?1:2*Math.ceil(h/.028);
    const ink=new T.Color(color);
    for(let j=0;j<=along;j++){
      const v=j/along*2-1,level=y+v*h/2;
      const row=rows.findIndex(r=>r[0]>=level)-1;
      const t=(level-rows[row][0])/(rows[row+1][0]-rows[row][0]);
      for(let i=0;i<=across;i++){
        const u=i/across*2-1;
        const radius=knee?.1:.081;
        const a=angle+u*w/(2*radius)*(profile?profile(v):1);
        const col=(1+a/tau)*n,lo=Math.floor(col),f=col-lo;
        const left=row*n+lo%n,right=row*n+(lo+1)%n;
        const k=rest.length/3;
        // Share the same gusset across layers. A zipper or a printed
        // rule must follow the underlying pocket, including its edges.
        const outer=angle===side;
        const x=(a-(outer?side:0))/.8,dy=(level-(outer?.213:.218))/.094;
        const crown=Math.max(0,1-x*x)*Math.max(0,1-dy*dy);
        const crownSleeve=Math.max(0,1-((a-side)/1.05)**2)*Math.max(0,1-((level-.199)/.086)**2);
        const r=rise+(knee?(outer?.016:.012)*crown:.008*crownSleeve);
        const dx=Math.sin(a)*r,dz=Math.cos(a)*r;
        stitches.push(left,right,f,t,dx,dz);
        rest.push(radius*Math.sin(a)+dx,level,radius*Math.cos(a)+dz);
        const light=.92+.08*v-.13*Math.abs(u)**8;
        colors.push(ink.r*light,ink.g*light,ink.b*light);
        if(i&&j)index.push(k-across-2,k-across-1,k-1,k-1,k-across-1,k);
      }
    }
  }
  if(!knee){
    // A bellows pocket with a bound edge and a zip towards the front.
    // The shield and its embroidery use the same curved sleeve surface.
    const panel=v=>1-.09*v**6;
    strip(side,.199,.158,.156,.0015,fold,panel);
    strip(side,.199,.149,.147,.004,suit,panel);
    strip(side,.256,.142,.005,.0055,seam);
    const zip=side-s*.775;
    strip(zip,.196,.014,.115,.006,belt);
    strip(zip,.196,.004,.109,.008,0x9b9580);
    strip(zip,.238,.011,.017,.010,metal);
    strip(zip,.222,.009,.032,.012,black);
    strip(zip,.211,.01,.006,.013,orange);
    const center=side+s*.065;
    const shield=v=>1-.72*Math.max(0,-v)**2-.09*Math.max(0,v)**4;
    strip(center,.198,.102,.113,.006,black,shield);
    strip(center,.198,.095,.106,.008,0xc97840,shield);
    strip(center,.198,.086,.097,.010,0x263536,shield);
    const thread=0xe0ce9e;
    for(let i=0;i<3;i++)strip(center,.218-i*.009,.071-i*.015,.005,.0115,thread);
    strip(center,.192,.018,.047,.013,orange,v=>.18+.82*(1-Math.abs(v)));
    strip(center,.178,.007,.011,.014,thread);
  }else{
    strip(side,.213,.159,.178,.0015,fold);
    strip(side,.212,.146,.163,.004,suit);
    strip(side,.267,.152,.047,.0065,fold);
    strip(side,.248,.144,.003,.008,seam);
    strip(side,.255,.022,.032,.01,belt);
    strip(side,.257,.012,.012,.012,metal);
    strip(0,.218,.16,.187,.002,belt);
    if(s>0){
      strip(0,.218,.142,.172,.004,black);
      strip(0,.218,.12,.15,.006,0xc8c1a1);
      strip(0,.279,.091,.012,.008,belt);
      for(let j=0;j<7;j++){
        strip(-.11,.261-j*.019,.066,.003,.008,0x666859);
        strip(.36,.261-j*.019,.013,.004,.008,j===2?orange:0x666859);
      }
    }else{
      strip(0,.218,.149,.175,.004,fold);
      strip(0,.266,.14,.015,.006,black);
      strip(0,.266,.133,.004,.008,seam);
      strip(-.54,.253,.014,.032,.011,metal);
      strip(-.54,.241,.019,.02,.013,belt);
    }
  }
  const offset=rest.length-stitches.length/6*3;
  return xyz=>{
    let out=offset;
    for(let j=0;j<stitches.length;j+=6){
      const l=3*stitches[j],r=3*stitches[j+1],f=stitches[j+2],t=stitches[j+3];
      for(let d=0;d<3;d++){
        const a=l+d,b=r+d;
        const low=xyz[a]+f*(xyz[b]-xyz[a]);
        const high=xyz[a+n*3]+f*(xyz[b+n*3]-xyz[a+n*3]);
        xyz[out++]=low+t*(high-low)+(d===1?0:stitches[j+4+d/2]);
      }
    }
  };
}

// The loose material above the boot keeps its momentum during heel
// strike and toe-off. Integrate once per rig tick in world coordinates,
// then measure the response along and across the moving shin.
function blousing(){
  const point=v(),previous=v(),velocity=v(),rate=v(),lag=v(),local=v();
  const inverse=new T.Quaternion();
  let ready=false;
  function advance(shin,position,dt){
    if(dt<=0)return;
    point.set(0,-.254,0).applyQuaternion(shin.quaternion).add(shin.position).add(position);
    if(!ready){previous.copy(point);ready=true;return;}
    point.sub(previous);
    previous.add(point);
    point.multiplyScalar(1/dt);
    rate.add(velocity).sub(point);
    velocity.copy(point);
    const frequency=48,decay=Math.exp(-frequency*dt);
    point.copy(rate).addScaledVector(lag,frequency);
    lag.addScaledVector(point,dt).multiplyScalar(decay);
    rate.addScaledVector(point,-frequency*dt).multiplyScalar(decay);
    local.copy(lag).applyQuaternion(inverse.copy(shin.quaternion).invert());
    local.set(.004*Math.tanh(local.x/.014),.011*Math.tanh(local.y/.022),.006*Math.tanh(local.z/.02));
  }
  return {local,advance};
}

// Cut a continuous panel from the shoulder to the cuff, or hip to boot.
// The section centres follow the skeleton. Rotate the section frames
// gradually through the bend so the outside of the joint keeps its volume.
function garment(upper,lower,s,knee,radiusBone,cuffMotion){
  const depth=knee?.425:.292,span=knee?.168:.205;
  const rows=knee?
    [[-.316,.061,.066],[-.311,.066,.071],[-.306,.068,.073],[-.303,.071,.076],
      [-.298,.079,.083],[-.291,.087,.089],[-.281,.088,.091],[-.271,.084,.088],
      [-.262,.079,.084],[-.254,.081,.087],[-.244,.085,.089],[-.232,.083,.087],
      [-.221,.079,.084],[-.211,.081,.086],[-.197,.082,.088],[-.183,.082,.089],[-span,.082,.09]]:
    [[-.245,.05,.054],[-.225,.06,.063],[-span,.069,.072]];
  const first=rows.length-1,n=28,steps=36;
  for(let j=1;j<=steps;j++){
    const t=j/steps;
    const y=(2*t-1)*span;
    const calf=Math.exp(-(((y+.14)/.089)**2)),quad=ease(clamp((y-.045)/.18,0,1));
    if(knee)rows.push([y,.074+.008*calf+.022*quad,.078+.012*calf+.031*quad]);
    else rows.push([y,.069+t*.008,.072+t*.009]);
  }
  if(knee)rows.push([.186,.094,.107],[.204,.096,.111],[.228,.098,.113],
      [.251,.099,.114],[.275,.1,.115],[.305,.101,.116],[.329,.104,.116],
      [.348,.099,.11]);
  else rows.push([.218,.08,.086],[.233,.083,.088],[.246,.081,.086],[.258,.086,.092],
    [.268,.087,.094],[.278,.088,.096],[.289,.089,.098],[.301,.089,.1],
    [.313,.09,.101],[.325,.089,.101],[.336,.086,.098],[.346,.082,.093],
    [.355,.074,.085],[.363,.062,.074],[.369,.047,.057],[.374,.028,.035],[.376,0,0]);
  // Each tuck crosses only part of the panel. A narrow valley with a
  // broader lip gives the sleeve a folded edge in silhouette and in shade.
  // Locations are in the unbent pattern, so they never scroll over the arm.
  const tucks=[
    [-.184,-.019,.6,.011],[-.143,.024,-.85,.014],[-.092,-.03,.18,.012],
    [-.048,.018,1.6,.013],[.012,-.022,-.48,.015],[.057,.031,.74,.013],
    [.112,-.021,-1.1,.014],[.158,.024,.68,.011]
  ];
  const rest=[],index=[],colors=[],folds=[],rays=[];
  const dye=new T.Color(suit),shade=new T.Color(fold);
  for(const [y,w,d] of rows){
    const base=rest.length/3;
    for(let i=0;i<n;i++){
      const a=tau*i/n,j=base+i,k=base+(i+1)%n;
      const x=Math.sin(a),z=Math.cos(a);
      const seamLine=Math.pow(Math.max(0,x*s),100);
      const panel=.003*Math.sin(3*a+14*y)+.002*Math.cos(7*a-11*y)+.0018*seamLine;
      let crease=0;
      for(const [centre,slope,angle,width] of tucks){
        const u=a*s-angle+(knee?2.6:0)+s*.19;
        const h=(y-centre*(span/.205)-slope*Math.sin(u)-.007*Math.sin(2*u+s))/width;
        crease+=(.55*Math.exp(-.55*(h-1.45)**2)-Math.exp(-h*h))*
          Math.max(0,.38+.62*Math.cos(u));
      }
      // A quilted facing spans the kneecap and folds with the suit.
      // The binding follows the edge of the reinforcement on the cut.
      const edge=knee?1-(y/.112)**4-((1-z)/.62)**2:-1;
      const facing=ease(clamp(2.7*edge,0,1));
      const binding=Math.exp(-((edge-.23)**2)/.023);
      const padding=facing*(.009+.0015*Math.cos(y*94))+.002*binding;
      // Diagonal pinches run out from the elastic. Fade them before
      // the knee, where the joint fillet takes over.
      const tuck=knee?Math.exp(-(((y+.276)/.042)**2)):0;
      const flute=Math.sin(6*a+42*y+s)+.45*Math.sin(9*a-49*y);
      const radius=w?panel+.006*crease+padding+.004*tuck*flute:0;
      // The calf projects behind the tibia. Gather the cuff over the boot.
      const calf=knee?.012*Math.exp(-(((y+.157)/.087)**2)):0;
      const cuff=tuck*(.009*Math.sin(2*a+14*y+s)+.004*Math.sin(4*a-23*y));
      rest.push((w+radius)*x,y+cuff,(d+radius)*z-calf);
      folds.push(crease);rays.push(x,z);
      // Sew the elbow reinforcement into the panel so it cannot
      // separate from the sleeve when the hand reaches the headset.
      const patch=ease(clamp((1-(y/.105)**2-(1+z)*1.8)*6,0,1));
      const ink=dye.clone().lerp(shade,knee?.6*ease(clamp(.5-4*y,0,1)):.85*patch);
      ink.lerp(shade,.87*facing).lerp(dye,.67*binding);
      const hem=knee?-.267:-.212;
      const light=(.92+.34*crease+.13*seamLine)*(1-.32*Math.exp(-(((y-hem)/.023)**2)));
      const shadeHem=knee&&y<-.3?.44:1+tuck*(.13*flute-.27*Math.exp(-(((y+.262)/.009)**2)));
      colors.push(ink.r*light*shadeHem,ink.g*light*shadeHem,ink.b*light*shadeHem);
      if(base)index.push(j-n,k-n,j,j,k-n,k);
    }
  }
  const shellCount=rest.length/3;
  const kit=sewnKit(s,rows,n,rest,index,colors,knee);
  const g=new T.BufferGeometry(),p=new T.Float32BufferAttribute(rest,3);
  g.setAttribute("position",p.setUsage(T.DynamicDrawUsage));
  g.setAttribute("cutPosition",new T.Float32BufferAttribute(rest,3));
  // The shoulder and trouser seams belong beneath the sewn-on layers.
  const pattern=new Uint8Array(p.count);
  pattern.fill(knee?1:2,0,shellCount);
  g.setAttribute("pattern",new T.BufferAttribute(pattern,1));
  g.setAttribute("color",new T.Float32BufferAttribute(colors,3));
  const tint=g.attributes.color.setUsage(T.DynamicDrawUsage);
  g.setIndex(index);
  const mesh=new T.Mesh(g,flexCloth);
  mesh.name=(s<0?"left ":"right ")+(knee?"trouser":"sleeve");
  mesh.position.y=-depth;mesh.castShadow=mesh.receiveShadow=true;
  g.boundingSphere=new T.Sphere(v(),depth+.1);
  upper.add(mesh);
  const relaxed=new Float32Array(p.array.length);
  const identity=new T.Quaternion(),bend=identity.clone(),frame=identity.clone();
  const point=v(),axis=v(),inner=v(),bridge=v(),endPoint=v();
  const tangent=new T.Quaternion(),hinge=new T.Quaternion();

  return ()=>{
    if(knee)bend.copy(upper.quaternion).invert().multiply(lower.quaternion);
    else bend.copy(lower.quaternion);

    axis.copy(down).applyQuaternion(bend);
    inner.copy(axis);inner.y=0;
    const flex=Math.sqrt(Math.max(0,(1+axis.y)*.5));
    inner.normalize();
    // The inside seam follows a circular fillet tangent to both bones.
    // Its radius is span / tan(half the bend angle). When it becomes
    // smaller than the sleeve width, flatten the cloth inside the fold.
    const radius=span*Math.sqrt(Math.max(0,1-flex*flex))/Math.max(1e-6,flex);
    const squeeze=clamp(1-(radius-.028)/.098,0,.83);
    hinge.setFromUnitVectors(down,axis);
    for(let row=0;row<=first+steps;row++){
      const t=clamp((row-first)/steps,0,1),y=rows[row][0];
      // The cuff turns with the radius. Ease the seam back to its fixed
      // attachment near the elbow before bending the panel around the joint.
      const roll=knee?0:radiusBone.rotation.y*ease(clamp((-y-.032)/.19,0,1));
      const sin=Math.sin(roll),cos=Math.cos(roll);
      frame.slerpQuaternions(bend,identity,t);
      tangent.slerpQuaternions(hinge,identity,t);
      bridge.copy(inner).multiplyScalar(-radius).applyQuaternion(tangent).addScaledVector(inner,radius);
      bridge.y+=span;
      const weight=Math.sin(Math.PI*t)**2*flex;
      const slack=knee&&row<first?Math.sin(Math.PI*(y+.316)/(.316-span))**2:0;
      for(let i=0;i<n;i++){
        const j=row*n+i;
        point.fromArray(rest,3*j);point.y=0;
        const x=cos*point.x+sin*point.z,z=cos*point.z-sin*point.x;
        point.set(x,0,z);
        const facing=(inner.x*cos-inner.z*sin)*rays[2*j]+(inner.z*cos+inner.x*sin)*rays[2*j+1];
        const compression=Math.max(0,facing);
        // Gather slack at the flanks of a flexed joint, pull the opposite
        // panel smooth. Attenuate ridges where the inner faces nearly touch.
        const gather=weight*(1+1.7*facing)*(1-.95*compression*compression);
        const relief=gather*folds[j];
        const occlusion=1+.37*relief-.29*weight*compression;
        tint.setXYZ(j,colors[3*j]*occlusion,colors[3*j+1]*occlusion,colors[3*j+2]*occlusion);
        point.multiplyScalar(1+.108*relief-.04*weight*compression).applyQuaternion(frame);
        if(knee&&row<first){
          const lag=cuffMotion.local;
          // Elastic and calf are pinned. Compress the ridge below the
          // loose mass on impact and open it during recovery.
          const ridge=-lag.y*.46*Math.sin((y+.302)*109)*slack;
          endPoint.set(slack*lag.x+ridge*rays[2*j],rest[3*j+1]+slack*lag.y,
            slack*lag.z+ridge*rays[2*j+1]);
          point.add(endPoint.applyQuaternion(bend));
        }else if(y<0)point.addScaledVector(axis,-y);
        else point.y+=y;
        // In a deep bend the two inside surfaces meet. Gather that cloth
        // between the last free rings, keeping the elbow or knee cap taut.
        if(row>=first){
          endPoint.set(x,0,z);
          endPoint.multiplyScalar(1+.108*relief);
          const lateral=endPoint.dot(inner);
          endPoint.addScaledVector(inner,-squeeze*Math.max(0,lateral));
          endPoint.applyQuaternion(frame).add(bridge);
          // Follow the bending arc across the flanks as well. Blend
          // by the cut angle, independent of the depth of each wrinkle.
          // A tight elbow otherwise leaves a sharp point where the two
          // straight seams meet. Round the outer panel over the joint.
          const outside=knee?.25:.25+.46*ease(clamp((flex-.60)/.33,0,1));
          const wrap=outside+(1-outside)*ease(clamp((facing+.79)*1.08,0,1));
          point.lerp(endPoint,wrap*ease(Math.min(1,flex*1.85)));
        }
        p.setXYZ(j,point.x,point.y,point.z);
      }
    }
    // Relax compressed seams and round the outside of the elbow.
    // The end rings stay pinned to the straight parts of the limb.
    if(flex>.52){
      const amount=.46*ease(clamp((flex-.52)/.37,0,1));
      const xyz=p.array;
      for(let pass=0;pass<2;pass++){
        relaxed.set(xyz);
        for(let i=0;i<n;i++){
          const facing=inner.x*rays[2*i]+inner.z*rays[2*i+1];
          const strength=amount*(.66+.34*ease(clamp((facing+.15)*1.5,0,1)));
          for(let row=first+1;row<first+steps;row++){
            const base=3*(row*n+i);
            for(let k=base;k<base+3;k++){
              xyz[k]+=strength*(relaxed[k-3*n]+relaxed[k+3*n]-2*relaxed[k]);
            }
          }
        }
      }
    }
    if(knee){
      // Take up slack across the front of the thigh as the knee flexes.
      // Leave both the hip strap and the last ring at the knee pinned.
      for(let row=first+steps+1;rows[row][0]<.348;row++){
        const t=(rows[row][0]-span)/(.348-span);
        const tension=Math.sin(Math.PI*t)**2*flex;
        for(let i=0;i<n;i++){
          const j=row*n+i,front=Math.max(0,rays[2*j+1]);
          p.setZ(j,rest[3*j+2]+.007*tension*front*front);
          p.setY(j,rest[3*j+1]+.003*tension*front);
        }
      }
    }else{
      // Draw diagonal folds from the armpit as the upper arm swings.
      // Taper the displacement to zero at the elbow panel and shoulder.
      const reach=clamp(upper.rotation.x,-1,1);
      // Anchor the crown beneath the outer edge of the harness.
      // In sleeve coordinates it travels against the humerus. Keep
      // some give in the seam during an overhead radio reach.
      const crown=point.set(-.055*s,.094,-.65*upper.position.z)
        .applyQuaternion(frame.copy(upper.quaternion).invert());
      crown.y=clamp(crown.y,.041,.102)-.084;
      crown.z=.075*Math.tanh(crown.z/.075);
      for(let row=first+steps+1;row<rows.length;row++){
        const y=rows[row][0],t=(y-span)/(.376-span);
        const strain=Math.sin(Math.PI*t)**2;
        const cap=ease(clamp((y-.26)/.116,0,1));
        for(let i=0;i<n;i++){
          const j=row*n+i,x=rays[2*j],z=rays[2*j+1];
          const diagonal=(y-.278+.032*z+.012*reach)/.012;
          const ridge=Math.exp(-((diagonal-1.3)**2))-Math.exp(-diagonal*diagonal);
          const pull=strain*(.006*reach*z+.004*flex*x*s+.005*ridge*(.5+.5*flex));
          // Bias the cross-section towards the outer deltoid before
          // the cloth turns up and in toward the shoulder strap.
          const fullness=.009*strain*Math.max(0,x*s);
          p.setXYZ(j,rest[3*j]+x*(pull+fullness)+cap*crown.x,
            y-.005*strain*reach*z+cap*crown.y,rest[3*j+2]+z*pull+cap*crown.z);
        }
      }
    }
    kit(p.array);
    tint.needsUpdate=true;p.needsUpdate=true;g.computeVertexNormals();
  };
}

// Sample the weave in the flat pattern so threads follow the cloth.
const flexCloth=tailored.clone();
flexCloth.onBeforeCompile=shader=>{
  tailored.onBeforeCompile(shader);
  // Double topstitch on the side seams. Integrate the thin lines across
  // the pixel footprint to avoid flicker as the pilot recedes.
  shader.fragmentShader=shader.fragmentShader.replace("#include <roughnessmap_fragment>",`
    #include <roughnessmap_fragment>
    float cap=abs(clothPos.y-.335+5.6*clothPos.z*clothPos.z);
    float edge=tailoring>1.5?min(abs(clothPos.z),cap):abs(clothPos.z);
    // Oval binding on the rear elbow reinforcement, in the cut pattern.
    float elbow=length(clothPos.xy/vec2(.063,.103));
    if(tailoring>1.5 && clothPos.z<-.025){
      edge=min(edge,.079*abs(elbow-1.));
      diffuseColor.rgb*=1.-.18*(1.-smoothstep(.89,1.,elbow));
    }
    if(tailoring>2.5){
      // The back yoke runs from the side seam up to the belt.
      float side=clothPos.x;
      float yoke=abs(clothPos.y-.102-.56*side*side);
      edge=side>0.?min(side,yoke):abs(side);
      diffuseColor.rgb*=1.-.12*smoothstep(.099,.115,clothPos.y-.56*side*side);
    }
    float pixel=max(.0005,fwidth(edge));
    float seam=1.-smoothstep(.004,.004+pixel,edge);
    float thread=1.-smoothstep(0.,pixel,abs(edge-.006));
    float stitch=.65+.35*cos(clothPos.y*930.)*(1.-smoothstep(.001,.004,fwidth(clothPos.y)));
    diffuseColor.rgb*=1.+min(1.,tailoring)*(.68*thread*stitch-.26*seam)*min(1.,.002/pixel);
  `);
  shader.fragmentShader="varying float tailoring;\n"+shader.fragmentShader;
  shader.vertexShader="attribute vec3 cutPosition; attribute float pattern; varying float tailoring;\n"+
    shader.vertexShader.replace("clothPos=position;","clothPos=cutPosition; tailoring=pattern;");
};

// Each finger is one tube with common rings across its hinges. Bind
// straight down, then place the bone centres directly in wrist space.
// The collision probes use those same centres after the fingers close.
const fingerSizes=[.93,1,.95,.79];
const phalanges=[.037,.025,.019];
function gloveFingers(wrist,s){
  const geometry=new T.BufferGeometry(),bones=[],points=[],triangles=[],colors=[],indices=[],weights=[];
  const sides=12;
  for(let finger=0;finger<5;finger++){
    const thumb=finger===4;
    const lengths=thumb?[.033,.026]:phalanges.map(x=>x*fingerSizes[finger]);
    const width=thumb?.0145:.011*(.82+.18*fingerSizes[finger]);
    let last=-1,y=0;
    function ring(level,radius,link,other,mix,light){
      const start=points.length/3;
      for(let i=0;i<sides;i++){
        const a=i*tau/sides,x=Math.sin(a),z=Math.cos(a);
        const r=width*radius;
        points.push(1.12*r*x,level,r*z);
        // Suede palm, reinforced knuckles and a welt along each side.
        const ink=new T.Color(x*s>.35?fold:x*s<-.35?0x343634:black);
        const shade=light*(Math.abs(z)>.99?1.55:1);
        colors.push(ink.r*shade,ink.g*shade,ink.b*shade);
        indices.push(link,other,0,0);weights.push(1-mix,mix,0,0);
        if(last>=0){
          const k=(i+1)%sides;
          triangles.push(last+i,start+i,last+k,last+k,start+i,start+k);
        }
      }
      last=start;
    }
    for(let j=0;j<lengths.length;j++){
      const length=lengths[j],id=bones.length,bone=new T.Bone();
      bone.name=["index","middle","ring","little","thumb"][finger]+" "+(j+1);
      bone.position.y=y-length*.5;
      bones.push(bone);
      const r=1-.055*j;
      if(!j)ring(y+.006,.88,id,id,0,.62);
      ring(y-length*.24,r,id,Math.max(0,id-1),j?.09:0,.88);
      ring(y-length*.54,r*1.02,id,id,0,1);
      y-=length;
      if(j<lengths.length-1){
        ring(y+.005,r,id,id+1,.17,.85);
        ring(y,r*.97,id,id+1,.5,.53);
      }else{
        ring(y,r*.83,id,id,0,.84);
        ring(y-.004,r*.58,id,id,0,.76);
        ring(y-.006,0,id,id,0,.6);
      }
    }
  }
  geometry.setAttribute("position",new T.Float32BufferAttribute(points,3));
  geometry.setAttribute("color",new T.Float32BufferAttribute(colors,3));
  geometry.setAttribute("skinIndex",new T.Uint16BufferAttribute(indices,4));
  geometry.setAttribute("skinWeight",new T.Float32BufferAttribute(weights,4));
  geometry.setIndex(triangles);
  geometry.computeVertexNormals();
  const mesh=new T.SkinnedMesh(geometry,tailored);
  mesh.name="glove fingers";
  mesh.castShadow=mesh.receiveShadow=true;
  mesh.boundingSphere=new T.Sphere(v(0,-.07,0),.13);
  mesh.add(...bones);
  mesh.updateMatrixWorld(true);
  mesh.bind(new T.Skeleton(bones));
  wrist.add(mesh);
  return bones;
}

function glove(radius,s){
  const palm=part(radius,0,-.291,0);
  palm.joint.name=s<0?"left glove":"right glove";
  palm.cut(black,[[-.081,.012,.033],[-.071,.022,.046],[-.059,.028,.05],
    [-.036,.032,.048],[-.014,.032,.044],[.006,.035,.042],[.032,.038,.043]]);
  palm.cut(belt,[[-.017,.034,.045],[-.013,.036,.046],[.001,.037,.046],[.005,.036,.045]]);
  palm.tab(black,.034*s,-.006,.004,.006,.019,.046);
  palm.tab(fold,.038*s,-.006,.008,.003,.012,.029);
  palm.tab(0xb29560,.04*s,-.006,.017,.002,.008,.004);
  for(let i=0;i<4;i++){
    const z=(1.5-i)*.021;
    palm.oval(belt,.027*s,-.04,z*.85,.006,.024,.011);
    palm.oval(fold,.031*s,-.04,z*.85,.003,.019,.007);
  }
  palm.oval(black,-.021*s,-.028,.04,.018,.034,.018,-s*.48);
  // Reinforcement across the metacarpals. Keep the fingertips free.
  for(let i=0;i<4;i++){
    const z=(1.5-i)*.021;
    palm.oval(black,.026*s,-.061+.002*i,z,.011,.015,.011);
    palm.oval(fold,.034*s,-.061+.002*i,z,.004,.01,.008);
  }
  const wrist=palm.finish();
  const links=gloveFingers(wrist,s);
  const base=v(),direction=v();
  const grips=new Float64Array(4),rates=new Float64Array(4);
  function thumb(i,x,y,z,length){
    const bone=links[i];
    direction.set(s*x,y,z).normalize();
    bone.position.copy(base).addScaledVector(direction,length*.5);
    bone.quaternion.setFromUnitVectors(down,direction);
    base.addScaledVector(direction,length);
  }
  const axial=new T.Quaternion();
  // Track the unloaded centre of the glove in world space. Its
  // acceleration includes the elbow swing, body roll and braking.
  // Use the uncorrected arm so pocket avoidance cannot feed back
  // into the next tick. A stiff damped wrist yields across the
  // forearm, with less freedom across the cuff than along the palm.
  const point=v(),last=v(),speed=v(),delta=v(),force=v(),inverse=new T.Quaternion();
  const offset=v(),rate=v();
  let samples=0,previousDt=0;
  function carry(elbow,dt,radio){
    if(dt<=0)return;
    elbow.getWorldQuaternion(inverse).invert();
    point.set(0,-.365,0).applyMatrix4(elbow.matrixWorld);
    delta.subVectors(point,last).multiplyScalar(1/dt);
    if(samples>=2){
      force.subVectors(speed,delta).multiplyScalar(2/(dt+previousDt)).applyQuaternion(inverse);
      const omega=42,decay=Math.exp(-omega*dt);
      for(const k of ["x","z"]){
        const limit=k==="x"?.10:.15;
        // Effective stiffness per unit mass and lever arm, m/s² per radian.
        const stiffness=k==="x"?175:330;
        const target=limit*Math.tanh(force[k]/(limit*stiffness))*(1-radio);
        const error=offset[k]-target,impulse=rate[k]+omega*error;
        offset[k]=target+(error+impulse*dt)*decay;
        rate[k]=(rate[k]-omega*impulse*dt)*decay;
      }
    }
    if(samples>0)speed.copy(delta);
    last.copy(point);
    previousDt=dt;
    samples++;
  }
  function curl(run,swing,radio,dt,contact){
    // Straighten the wrist as the fist closes. Keeping the relaxed
    // inward bend drives the curled fingers through the waist pouch.
    wrist.rotation.set(-offset.z,-s*.12,offset.x-s*(.09-.13*run),"XZY");
    if(radio>0)wrist.quaternion.slerp(contact,radio);
    // Split the shortest rotation into forearm pronation and wrist bend.
    // Removing the axial component leaves the palm orientation unchanged
    // in chest space while the strap and sleeve follow the radius.
    const q=wrist.quaternion;
    radius.rotation.y=2*Math.atan2(q.y,q.w);
    q.premultiply(axial.setFromAxisAngle(up,-radius.rotation.y));
    for(let i=0;i<4;i++){
      const size=fingerSizes[i];
      // Let the smaller fingers take up the grip first. Each hinge
      // retains its closing velocity when the pilot changes pace.
      const target=.32+.095*i+.49*run+.045*swing;
      const omega=21+3*i,decay=Math.exp(-omega*dt);
      const error=grips[i]-target,impulse=rates[i]+omega*error;
      const grip=grips[i]=target+(error+impulse*dt)*decay;
      rates[i]=(rates[i]-omega*impulse*dt)*decay;
      const fan=(1.5-i)*(.027+.038*radio)*(1-.85*run);
      let x=0,y=-.068+.009*(1-size),z=(1.5-i)*.022,angle=0;
      for(let j=0;j<3;j++){
        const bone=links[i*3+j],length=phalanges[j]*size;
        angle+=s*(-grip*[.79,1.18,.62][j]*(1-radio)+radio*(.052-.009*i));
        bone.rotation.set(-fan,0,angle,"ZXY");
        direction.copy(down).applyQuaternion(bone.quaternion).multiplyScalar(length);
        bone.position.set(x+direction.x*.5,y+direction.y*.5,z+direction.z*.5);
        x+=direction.x;y+=direction.y;z+=direction.z;
      }
    }
    // Oppose the thumb as the fingers close. Abduct it for the headset
    // reach. Both phalanges pivot from their proximal joint.
    const grip=clamp(run+.08*swing,0,1)*(1-radio);
    base.set(-s*(.024-.011*radio),-.031,.042);
    thumb(12,-.56-.29*grip+.72*radio,-.81+.25*grip,.19+.34*radio,.033);
    thumb(13,-.18-.14*grip+.21*radio,-.94+.58*grip,-.28-.63*grip+.55*radio,.026);
  }
  return {wrist,links,curl,carry};
}

// The cuff carries an elapsed-time dial. Bake the bezel and luminous
// indices into the sleeve draw, with one independent sweep hand.
function fieldWatch(cuff){
  const silver=0x85877d,lume=0xe2dcb1;
  function disk(color,radius,depth,x){
    cuff.panel(color,new T.CylinderGeometry(radius,radius,depth,32)
      .rotateZ(Math.PI/2).translate(x,-.24,0));
  }
  cuff.tab(black,-.065,-.24,0,.012,.042,.048,.216);
  disk(black,.031,.011,-.071);
  disk(silver,.029,.004,-.078);
  disk(black,.026,.002,-.081);
  for(let i=0;i<12;i++){
    const a=tau*i/12;
    cuff.tab(lume,-.0825,-.24+.021*Math.cos(a),.021*Math.sin(a),
      .001,i%3?.004:.007,.002,0,a);
  }
  cuff.tab(orange,-.076,-.24,.031,.007,.009,.006);
}
function sweepHand(radius){
  const dial=part(radius,-.084,-.24,0);
  dial.joint.name="flight timer";
  dial.tab(orange,0,.007,0,.0015,.026,.002);
  dial.oval(metal,-.001,0,0,.002,.003,.003);
  return dial.finish();
}

// The belt, lumbar region, ribs and two clavicles share one skinned draw.
// Interpolate along the webbing, but bind each rigid fitting as a unit.
function flightSuit(waist,jacket,environment){
  const chest=jacket.joint,geometry=jacket.bake();
  // Separate buckle reflections from the matte fabric without splitting
  // the skinned draw. Reuse the same apron probe as the visor.
  const surface=tailored.clone();
  surface.envMap=environment;
  surface.envMapIntensity=.42;
  surface.onBeforeCompile=shader=>{
    tailored.onBeforeCompile(shader);
    shader.vertexShader="attribute float alloy; varying float hardware;\n"+shader.vertexShader
      .replace("clothPos=position;","clothPos=position; hardware=alloy;");
    shader.fragmentShader="varying float hardware;\n"+shader.fragmentShader
      .replace("#include <roughnessmap_fragment>",
        "#include <roughnessmap_fragment>\nroughnessFactor=mix(roughnessFactor,.32,hardware);")
      .replace("#include <metalnessmap_fragment>",
        "#include <metalnessmap_fragment>\nmetalnessFactor=.72*hardware;");
  };
  const mesh=new T.SkinnedMesh(geometry,surface);
  mesh.name="flight suit";
  mesh.castShadow=mesh.receiveShadow=true;
  mesh.boundingSphere=new T.Sphere(v(0,.23,0),.47);
  const bones=[];
  function bone(name,parent,y){
    const b=new T.Bone();b.name=name;b.position.y=y;
    parent.add(b);bones.push(b);return b;
  }
  const belt=bone("belt anchor",mesh,0),lumbar=bone("lumbar",belt,.025);
  const ribs=bone("rib cage",lumbar,.155);
  const clavicles=["left","right"].map(side=>bone(side+" clavicle",ribs,.175));
  const load=bone("vest load",ribs,.05);
  load.position.z=-.17;
  const tails=[-1,1].map(s=>{
    const b=bone(s<0?"left webbing":"right webbing",lumbar,.128);
    b.position.set(s*.089,.128,-.186);
    return b;
  });
  const index=[],weight=[],finish=[];
  for(const {base,count,rigid,x,y,back,alloy,tail} of jacket.sections){
    for(let i=base;i<base+count;i++){
      const px=rigid?x:geometry.attributes.position.getX(i);
      const py=rigid?y:geometry.attributes.position.getY(i);
      const low=ease(clamp((py-.008)/.119,0,1));
      const high=ease(clamp((py-.13)/.146,0,1));
      const shoulder=ease(clamp((Math.abs(px)-.065)/.13,0,1))*ease(clamp((py-.26)/.1,0,1));
      const free=tail?ease(clamp((.148-py)/.077,0,1)):0;
      index.push(0,1,back?5:2,tail?(tail<0?6:7):(px<0?3:4));
      finish.push(alloy?1:0);
      weight.push((1-low)*(1-free),(low-high)*(1-free),high*(1-shoulder)*(1-free),
        tail?free:high*shoulder);
    }
  }
  geometry.setAttribute("alloy",new T.Float32BufferAttribute(finish,1));
  geometry.setAttribute("skinIndex",new T.Uint16BufferAttribute(index,4));
  geometry.setAttribute("skinWeight",new T.Float32BufferAttribute(weight,4));
  mesh.bind(new T.Skeleton(bones));
  mesh.position.y=.086;
  waist.add(mesh);
  // Helmet, arms and radio IK retain their common chest coordinates.
  ribs.add(chest);chest.position.y=-.18;chest.name="chest";
  return {lumbar,ribs,clavicles,pack:load,tails};
}

// Track the centre of the load in world space. A constant ground speed
// gives no forcing. A footfall or turn changes the support velocity and
// leaves the load moving relative to its attachment on the back.
function vestMotion(waist,lumbar,ribs,pack,tails,load){
  const previous=v(),velocity=v(),point=v(),delta=v(),lag=v(),rate=v();
  const frame=new T.Quaternion(),local=v();
  const straps=tails.map((bone,i)=>({bone,side:2*i-1,x:0,z:0,vx:0,vz:0}));
  let ready=false;
  return (position,dt)=>{
    if(dt<=0)return;
    point.set(0,.05,-.17).applyQuaternion(ribs.quaternion).add(ribs.position)
      .applyQuaternion(lumbar.quaternion).add(lumbar.position);
    point.y+=.086;
    point.applyQuaternion(waist.quaternion).add(waist.position).add(position);
    if(!ready){previous.copy(point);ready=true;return;}
    delta.subVectors(point,previous).multiplyScalar(1/dt);
    previous.copy(point);
    rate.add(velocity).sub(delta);
    velocity.copy(delta);
    // Exact critically damped response between the 120 Hz rig ticks.
    const omega=37/Math.sqrt(1+load),decay=Math.exp(-omega*dt);
    delta.copy(rate).addScaledVector(lag,omega);
    lag.addScaledVector(delta,dt).multiplyScalar(decay);
    rate.addScaledVector(delta,-omega*dt).multiplyScalar(decay);
    frame.copy(waist.quaternion).multiply(lumbar.quaternion).multiply(ribs.quaternion);
    local.copy(lag).applyQuaternion(frame.invert());
    const across=Math.tanh(local.x/.012),out=Math.tanh(-local.z/.012);
    pack.position.x=.012*across;
    pack.position.z=-.17-.007*out;
    pack.rotation.y=.047*across;
    // The tails hinge below the keepers. A short unrestricted length
    // gives the left and right webbing slightly different return times.
    for(const t of straps){
      const k=25+1.4*t.side;
      const lift=Math.max(0,.24*out+.16*Math.tanh(local.y/.019)+.065*t.side*across);
      t.vx+=(k*k*(lift-t.x)-1.16*k*t.vx)*dt;
      t.vz+=(k*k*(.24*across-t.z)-1.1*k*t.vz)*dt;
      t.x+=t.vx*dt;
      t.z+=t.vz*dt;
      t.bone.rotation.set(Math.max(0,t.x),0,t.z,"ZXY");
    }
  };
}

// Shape the back of the survival vest in the jacket's bind pose. The
// padding, edging and load straps share a curved surface and skin weights.
function backPanel(jacket){
  const first=jacket.sections.length;
  function patch(color,cols,rows,point){
    const p=[],idx=[],shade=[];
    for(let j=0;j<=rows;j++)for(let i=0;i<=cols;i++){
      const k=p.length/3;
      const [x,y,z,light=1]=point(2*i/cols-1,j/rows);
      p.push(x,y,-z);shade.push(light);
      if(i&&j)idx.push(k-cols-2,k-1,k-cols-1,k-1,k,k-cols-1);
    }
    const g=new T.BufferGeometry();
    g.setAttribute("position",new T.Float32BufferAttribute(p,3));
    g.setAttribute("shade",new T.Float32BufferAttribute(shade,1));
    g.setIndex(idx);g.computeVertexNormals();
    jacket.panel(color,g);
  }
  const width=y=>.161+.026*Math.sin((y-.055)*8)-.034*ease(clamp((y-.327)/.092,0,1));
  const path=y=>.068+.078*ease(clamp((y-.035)/.35,0,1));
  const depth=(x,y)=>.178-.036*(x/.173)**2-.024*((y-.25)/.22)**2;
  const tuck=(x,y)=>Math.exp(-(((Math.abs(x)-path(y))/.034)**2));
  // Bound edges, a recessed spine channel and diagonal compression folds.
  patch(0x657257,48,48,(u,t)=>{
    const y=.047+.376*t+.019*u*u*(1-2*t);
    const x=u*width(y),edge=Math.min(1-Math.abs(u),2*t,2-2*t);
    const lip=ease(clamp(edge/.12,0,1));
    const channel=Math.exp(-((x/.014)**2));
    const tension=tuck(x,y);
    const fold=.54*Math.sin(109*y+Math.abs(x)*45+1.6*Math.sin(34*x-17*y))
      +.31*Math.cos(173*y-25*x)+.15*Math.sin(269*y+43*x);
    const lace=clamp((y-.102)/.049,0,3);
    const cord=Math.abs((lace%1)*2-1)*(.045+.007*lace);
    const shadow=Math.exp(-(((Math.abs(x)-cord)/.013)**2))*ease(clamp((y-.08)/.025,0,1))
      *ease(clamp((.27-y)/.024,0,1));
    const h=.004*fold*(1-tension)-.007*channel-.006*tension;
    return [x,y,depth(x,y)+h*lip-.04*(1-lip),
      (.46+.54*lip)*(1+.13*fold-.31*channel-.46*tension-.36*shadow)];
  });
  function strapSurface(x,y){
    const d=depth(x,y)+.011;
    const end=ease(clamp((y-.306)/.084,0,1));
    const waist=ease(clamp((.09-y)/.106,0,1));
    return d+end*(.173-d)+waist*(.132-d);
  }
  for(const s of [-1,1]){
    // Wrap the edge around the flank instead of leaving an open shell.
    patch(0x3e493a,6,30,(u,t)=>{
      const y=.072+t*.306,w=width(y),a=(u*s+1)*.5;
      return [s*(w-.052*(1-a)**2),y,depth(w,y)-.04-.079*(1-a),.62+.32*a];
    });
    // Rounded welts, selvedge and two rows of lockstitch.
    patch(belt,5,36,(u,t)=>{
      const y=.072+t*.306,x=s*(width(y)-.011)+u*.006;
      return [x,y,depth(x,y)+.004*(1-u*u)-.009];
    });
    patch(0x535b44,14,44,(u,t)=>{
      const y=-.018+.408*t,x=s*path(y)+u*.032;
      const light=Math.abs(u)>.91?.37:Math.abs(u)>.8?1.48:1+.06*Math.cos(y*367);
      return [x,y,strapSurface(x,y)-.007*u**6,light];
    });
    for(const edge of [-1,1])patch(0xb4ac86,1,34,(u,t)=>{
      const y=-.016+.406*t,x=s*path(y)+edge*.023+u*.0009;
      return [x,y,strapSurface(x,y)+.0006];
    });
    jacket.tab(belt,s*.146,.383,-.171,.07,.016,.014);
    jacket.tab(black,s*.068,.007,-.135,.069,.028,.018);
    jacket.tab(fold,s*.068,.007,-.146,.055,.017,.006);
    // A metal friction buckle and the doubled webbing returning under it.
    const x=s*path(.235),z=-depth(x,.235),angle=-s*.31;
    jacket.tab(black,x,.235,z-.016,.079,.059,.012,angle);
    jacket.tab(metal,x,.235,z-.023,.072,.052,.008,angle);
    jacket.tab(belt,x,.235,z-.028,.059,.04,.006,angle);
    jacket.tab(metal,x,.235,z-.032,.06,.007,.005,angle);
    // Free webbing leaves the buckle through a keeper. The turned hem,
    // edge binding and stitches use the same weights as the strap.
    const tailStart=jacket.sections.length;
    function web(u,t){
      const y=.056+.168*t,x=s*(path(y)+.011*(1-t)**2)+u*.022;
      const h=.018+.01*t+.005*Math.sin(6*t)+.009*(1-t)**4;
      return [x,y,depth(x,y)+h-.002*u*u];
    }
    patch(0x52563f,12,26,(u,t)=>[...web(u,t),Math.abs(u)>.9?.45:.9+.09*Math.cos(119*t)]);
    for(const edge of [-1,1])patch(0xaaa17c,1,26,(u,t)=>{
      const [x,y,z]=web(.81*edge+.034*u,t);
      return [x,y,z+.0006];
    });
    patch(0x292c23,8,5,(u,t)=>{
      const [x,y,z]=web(u,t*.085);
      return [x,y,z+.001+.003*Math.sin(t*Math.PI)];
    });
    for(let i=tailStart;i<jacket.sections.length;i++)jacket.sections[i].tail=s;
    jacket.tab(black,s*path(.153),.153,-depth(path(.153),.153)-.024,.065,.019,.009,angle);
  }
  // Elastic lacing across the lumbar panel. Tie each crossing to the
  // same deformed surface as its fabric loops.
  for(const s of [-1,1]){
    const points=[];
    for(let i=0;i<=3;i++){
      const y=.102+.049*i,x=s*(i%2?-1:1)*(.045+.007*i);
      jacket.tab(belt,x,y,-depth(x,y)-.007,.021,.028,.017,-s*.14);
      jacket.eyelet(0x918976,x,y,-depth(x,y)-.016,.009,.009,.003);
      jacket.eyelet(black,x,y,-depth(x,y)-.019,.005,.005,.003);
      if(i)points.push(v(0,y-.0245,-depth(0,y-.0245)-.01-.004*s));
      points.push(v(x,y,-depth(x,y)-.021));
    }
    jacket.panel(0x353a2e,new T.TubeGeometry(new T.CatmullRomCurve3(points),48,.0038,7,false));
  }
  // Embroidered wings below the folded rescue handle.
  jacket.tab(belt,0,.326,-.182,.152,.061,.013);
  jacket.tab(0x363e32,0,.326,-.19,.142,.051,.005);
  for(const s of [-1,1])for(let i=0;i<3;i++){
    jacket.tab(0xd9c799,s*(.035-.005*i),.336-i*.008,-.194,.054-.011*i,.005,.004,s*.18);
  }
  jacket.oval(0xb6a57c,0,.326,-.195,.013,.014,.005);
  const handle=new T.CatmullRomCurve3([v(-.06,.375,-.158),v(-.047,.397,-.18),
    v(0,.4,-.186),v(.047,.397,-.18),v(.06,.375,-.158)]);
  jacket.panel(0xb45a2d,new T.TubeGeometry(handle,20,.008,8,false));
  for(const s of [-1,1])jacket.tab(belt,.057*s,.375,-.174,.026,.028,.017,s*.19);
  for(let i=first;i<jacket.sections.length;i++)jacket.sections[i].back=true;
}

// Wrap the webbing around the padded yoke rather than terminating the
// front and back straps on the shoulder. All rows inherit the suit weights.
function shoulderStrap(jacket,s){
  function arcStrip(color,offset,width,rise){
    const p=[],indices=[];
    for(let i=0;i<=20;i++){
      const t=i/20,b=Math.PI*t,base=p.length/3;
      for(const edge of [-1,1]){
        const x=s*(.135+.014*t+offset)+edge*width*.5;
        p.push(x,.39+(.08+rise)*Math.sin(b),-.01+(.159+rise)*Math.cos(b));
      }
      if(i)indices.push(base-2,base-1,base,base,base-1,base+1);
    }
    const g=new T.BufferGeometry();
    g.setAttribute("position",new T.Float32BufferAttribute(p,3));
    g.setIndex(indices);g.computeVertexNormals();
    jacket.panel(color,g);
  }
  arcStrip(belt,0,.067,.001);
  arcStrip(fold,0,.045,.003);
  for(const edge of [-1,1])arcStrip(seam,edge*.022,.002,.004);
  // Friction bar, recessed latch and a folded pull loop.
  jacket.tab(black,.131*s,.37,.15,.068,.057,.015,-s*.15);
  jacket.tab(metal,.131*s,.37,.159,.057,.046,.008,-s*.15);
  jacket.tab(belt,.131*s,.37,.165,.044,.033,.009,-s*.15);
  jacket.tab(metal,.131*s,.374,.171,.049,.007,.006,-s*.15);
  jacket.tab(fold,.13*s,.346,.169,.034,.035,.009,-s*.15);
  jacket.tab(0xb26737,.129*s,.338,.175,.034,.009,.005,-s*.15);
  jacket.tab(black,.115*s,.259,.157,.075,.063,.023,-s*.17);
  jacket.tab(metal,.115*s,.259,.17,.066,.054,.011,-s*.17);
  jacket.tab(belt,.115*s,.259,.177,.049,.042,.009,-s*.17);
  jacket.tab(metal,.115*s,.259,.183,.054,.007,.005,-s*.17);
  jacket.tab(fold,.109*s,.217,.181,.038,.068,.007,-s*.17);
  jacket.tab(belt,.106*s,.201,.186,.044,.014,.006,-s*.17);
}

// Cut the boot across its length. The heel, instep and toe box have
// independent widths and heights. All layers share the same flex line.
function flightBoot(boot,side){
  // Longitudinal position, half width, upper height and arch relief (mm).
  const last=[[-90,20,-34,0],[-86,44,8,0],[-73,58,31,0],[-55,62,42,0],
    [-24,64,48,0],[0,62,49,3],[27,59,46,9],[49,60,38,6],[68,64,27,2],
    [87,68,14,0],[103,70,4,0],[116,71,0,0],[126,72,-5,0],[135,72,-4,0],
    [144,71,-7,0],[153,70,-5,0],[168,66,-7,0],[180,57,-11,0],
    [189,43,-17,0],[194,27,-26,0],[196,14,-41,0]];
  function layer(ink,width,lo,hi,power,sections=last){
    const xyz=[],ix=[],g=new T.BufferGeometry(),n=20;
    const round=x=>Math.sign(x)*Math.abs(x)**power;
    for(const [z,w,top,arch] of sections){
      const base=xyz.length/3;
      const floor=lo+arch,ceiling=hi==null?top:hi+arch;
      for(let i=0;i<n;i++){
        const angle=i*tau/n,h=round(Math.sin(angle));
        const x=(w+width)*round(Math.cos(angle))-.055*side*Math.max(0,z-90);
        xyz.push(x*.001,(floor+(ceiling-floor)*(.5+.5*h))*.001,z*.001);
        const j=base+i,k=base+(i+1)%n;
        if(base)ix.push(j-n,k-n,j,j,k-n,k);
      }
    }
    const end=xyz.length/3-n;
    for(let i=1;i<n-1;i++)ix.push(0,i+1,i,end,end+i,end+i+1);
    g.setAttribute("position",new T.Float32BufferAttribute(xyz,3));
    g.setIndex(ix);g.computeVertexNormals();
    boot.panel(ink,g);
  }
  layer(0x181a1b,1,-84,-64,.30);
  layer(0x544d40,1,-67,-61,.30);
  layer(0x232525,0,-62,-56,.30);
  layer(0x463f34,-4,-59,null,.66);
  // Broken tread under the heel and ball, with a recessed waist.
  for(const [z,w,d] of [[-82,39,16],[-62,55,16],[-41,57,16],[-20,55,15],
    [68,53,14],[88,61,15],[109,63,16],[129,65,12],[146,64,14],
    [165,60,15],[181,44,11],[192,17,8]]){
    for(const sign of [-1,1])boot.tab(0x121414,sign*(w+3)*.0005,-.087,z*.001,(w-3)*.001,.010,d*.001);
  }
  // Rubber rand over the toe, a reinforced heel counter and padded collar.
  layer(0x282723,-2,-59,null,.59,[
    [146,70,-32,0],[153,70,-26,0],[168,66,-19,0],[180,57,-16,0],
    [189,43,-17,0],[194,27,-25,0],[196,14,-40,0]]);
  layer(0x332f29,-1,-59,null,.55,[
    [-90,20,-31,0],[-86,44,12,0],[-73,58,14,0],[-55,62,5,0],[-24,64,-24,0]]);
  boot.cut(0x34302a,[[-.026,.063,.075],[.001,.065,.079],[.025,.067,.078],[.054,.065,.076]]);
  boot.cut(0x262624,[[.028,.067,.077],[.033,.068,.079],[.038,.066,.078]]);
  // Thread the laces across the raised tongue between successive eyelets.
  function eye(i,sign){
    return v(.036*sign,.034-.011*i,.06+.012*i);
  }
  for(let i=0;i<5;i++){
    for(const sign of [-1,1]){
      const a=eye(i,sign);
      boot.oval(0x947f5b,a.x,a.y,a.z,.006,.005,.006);
      if(!i)continue;
      const b=eye(i-1,-sign),mid=a.clone().lerp(b,.5);
      mid.y+=.008;mid.z+=.008+sign*.002;
      const path=new T.CatmullRomCurve3([a,mid,b]);
      boot.panel(0x242420,new T.TubeGeometry(path,6,.0028,6,false));
    }
  }
  const joint=boot.finish(),shell=joint.children[0],g=shell.geometry;
  shell.name="boot leather and tread";
  const p=g.attributes.position.setUsage(T.DynamicDrawUsage),rest=p.array.slice();
  const normals=g.attributes.normal.setUsage(T.DynamicDrawUsage),base=normals.array.slice();
  const toe=new T.Group();
  toe.name="forefoot";toe.position.set(0,-depth,ball);joint.add(toe);
  const contact=new T.Group();contact.name="toe tread";
  contact.position.z=tip-ball;toe.add(contact);
  let previous=0;
  function deform(){
    const angle=toe.rotation.x;
    if(angle===previous)return;
    previous=angle;
    const c=Math.cos(angle),s=Math.sin(angle);
    for(let i=0;i<rest.length;i+=3){
      const y=rest[i+1]+depth,z=rest[i+2]-ball;
      // Rigid tread blocks, spreading the bend through the upper leather.
      const span=Math.max(.001,y*.59);
      if(z<=-span)continue;
      const t=ease(clamp(.5+.5*z/span,0,1));
      p.array[i+1]=rest[i+1]+t*((c-1)*y-s*z);
      p.array[i+2]=rest[i+2]+t*(s*y+(c-1)*z);
      const ny=base[i+1],nz=base[i+2];
      normals.array[i+1]=ny+t*((c-1)*ny-s*nz);
      normals.array[i+2]=nz+t*(s*ny+(c-1)*nz);
    }
    p.needsUpdate=normals.needsUpdate=true;
  }
  return {boot:joint,toe,deform};
}

// A continuous seat between the two thigh straps and the waist belt.
// Both legs share the same centre seam, including the underside.
function seatPanel(waist,legs){
  const g=new T.BufferGeometry(),n=48,outer=32,rows=16;
  const indices=[],color=[],cut=[],loops=[],seamIndex=[];
  for(const {s,thigh} of legs){
    const columns=[];
    for(let i=0;i<n;i++){
      const a=i*tau/n-Math.PI/6,x=s*Math.sin(a),z=Math.cos(a);
      const u=Math.min(i/outer,1)*Math.PI;
      const crotch=i>outer?(i-outer)*Math.PI/(n-outer):0;
      const end=i>outer?v(0,.059-.117*Math.sin(crotch),-.13*Math.cos(crotch)):
        v(s*.182*Math.sin(u),.059,.13*Math.cos(u));
      const anchor=v((s*x<0?.088:.103)*x,-.089,.117*z);
      const ids=[];
      for(let j=0;j<=rows;j++){
        const t=j/rows;
        const shared=j===rows && (i===0||i>=outer);
        if(shared && seamIndex[i]!=null){ids.push(seamIndex[i]);continue;}
        const id=color.length/3;
        ids.push(id);
        if(shared)seamIndex[i]=id;
        const ink=new T.Color(suit);
        const hem=j===rows-2||j===1;
        const light=(.68+.32*ease(clamp((s*x+.9)*1.6,0,1)))*(.73+.27*Math.sin(t*Math.PI))
          *(hem?1.12:1)*(shared?.72:1);
        color.push(ink.r*light,ink.g*light,ink.b*light);
        cut.push((i-16)*.013,t*.15,0);
      }
      columns.push({ids,anchor,end,x,z,sharedEdge:i===0||i>=outer});
    }
    for(let i=0;i<n;i++){
      const a=columns[i].ids,b=columns[(i+1)%n].ids;
      const [l,r]=s>0?[a,b]:[b,a];
      for(let j=0;j<rows;j++)indices.push(l[j],r[j],l[j+1],l[j+1],r[j],r[j+1]);
    }
    loops.push({columns,thigh,s});
  }
  const p=new T.BufferAttribute(new Float32Array(color.length),3).setUsage(T.DynamicDrawUsage);
  g.setAttribute("position",p);
  g.setAttribute("color",new T.Float32BufferAttribute(color,3));
  g.setAttribute("cutPosition",new T.Float32BufferAttribute(cut,3));
  g.setAttribute("pattern",new T.BufferAttribute(new Float32Array(p.count).fill(3),1));
  g.setIndex(indices);
  g.boundingSphere=new T.Sphere(v(),.33);
  const mesh=new T.Mesh(g,flexCloth);
  mesh.name="suit seat";mesh.receiveShadow=mesh.castShadow=true;
  waist.add(mesh);
  const q=new T.Quaternion(),base=v(),axis=v();
  return ()=>{
    for(const {columns,thigh,s} of loops){
      q.copy(waist.quaternion).invert().multiply(thigh.quaternion);
      axis.copy(up).applyQuaternion(q);
      // Fabric slips around the circular strap in a pivot. Limit how far
      // the inside of the panel can be dragged across the opposite leg.
      axis.x=s*clamp(s*axis.x,-.58,.17);
      axis.z=clamp(axis.z,-.66,.55);
      axis.y=Math.sqrt(1-axis.x*axis.x-axis.z*axis.z);
      q.setFromUnitVectors(up,axis);
      for(const {ids,anchor,end,x,z,sharedEdge} of columns){
        base.copy(anchor).applyQuaternion(q);
        base.x+=s*.098;
        const rear=Math.max(0,-z),front=Math.max(0,z);
        const inner=ease(clamp((-s*x-.23)/.65,0,1));
        if(sharedEdge){
          const allowance=.009+.022*(1+s*x);
          const slack=s*base.x-allowance;
          base.x=s*(allowance+.5*(slack+Math.hypot(slack,.022)));
          // Round the gusset instead of shearing it to a sharp ridge.
          const reserve=end.y-.023-base.y;
          base.y+=.5*(reserve-Math.hypot(reserve,.029));
          base.z+=inner*.38*(anchor.z-base.z);
        }
        const clearance=clamp((end.y-base.y)/.15,0,1);
        const strength=clearance*(1-inner);
        const height=Math.min(.042,Math.max(0,(end.y-base.y)*.28));
        for(let j=0;j<=rows;j++){
          const t=j/rows,f=1-t,w=ease(t),arch=4*f*t;
          const pull=height*3*f*f*t*(1-inner);
          const tension=front*axis.z;
          const crease=(t-.37+.18*z+.09*x*s+.11*tension)/.085;
          const fold=.006*(Math.exp(-((crease-1.5)**2))-Math.exp(-crease*crease));
          const puff=strength*arch*(.012+.011*rear+.006*rear*axis.z+fold);
          p.setXYZ(ids[j],base.x*(1-w)+w*end.x+axis.x*pull+x*puff+(sharedEdge?s*.026*f*t*t:0),
            base.y*(1-w)+w*end.y+axis.y*pull-(sharedEdge?0:height*3*f*t*t),
            base.z*(1-w)+w*end.z+axis.z*pull+z*puff);
        }
      }
    }
    p.needsUpdate=true;
    g.computeVertexNormals();
  };
}

function uniform(root,environment){
  const waist=part(root);
  waist.joint.name="pelvis";
  waist.cut(belt,[[.041,.181,.132],[.045,.194,.141],[.094,.187,.139],[.105,.179,.132]]);
  for(const side of [-1,1]){
    waist.strap(fold,side*.097,.07,.122,.024,.069,.016,-side*.05);
    waist.strap(fold,side*.069,.07,-.132,.024,.069,.017,side*.05);
  }
  waist.tab(metal,0,.077,.142,.064,.043,.012);
  const jacket=part(waist.finish(),0,.086,0,[]);
  jacket.cut(suit,[[-.035,.155,.117],[.024,.184,.137],[.054,.163,.119],[.077,.18,.13],
    [.111,.187,.137],[.142,.178,.128],[.158,.19,.141],[.19,.194,.14],
    [.225,.202,.143],[.266,.207,.142],[.308,.213,.137],[.347,.219,.132],[.385,.227,.119],
    [.422,.184,.097],[.46,.077,.076],[.49,.07,.066]],true);
  jacket.cut(fold,[[.412,.122,.109],[.49,.099,.101],[.497,.067,.079]]);
  jacket.cut(belt,[[.414,.128,.115],[.433,.13,.119],[.44,.127,.114]]);
  jacket.strap(black,0,.196,.14,.011,.387,.009);
  backPanel(jacket);
  jacket.tab(black,-.057,.304,.142,.084,.034,.016);
  for(const s of [-1,1]){
    for(let j=0;j<3;j++)jacket.tab(0xcca875,-.057+s*(.019-.003*j),.312-.005*j,.151,
      .031-.007*j,.003,.004,s*.18);
    jacket.strap(fold,.012*s,.21,.138,.009,.34,.011);
  }
  jacket.oval(metal,-.057,.306,.153,.007,.009,.003);
  jacket.tab(black,-.053,.217,.143,.076,.082,.012,-.055);
  jacket.tab(fold,-.053,.211,.152,.069,.065,.008,-.055);
  jacket.tab(seam,-.053,.237,.158,.066,.006,.005,-.055);
  jacket.tab(belt,-.049,.201,.159,.039,.043,.005);
  for(let i=0;i<3;i++)jacket.tab(seam,-.05,.212-i*.009,.163,.027,.003,.004);
  jacket.tab(orange,-.079,.228,.162,.008,.026,.007,-.19);
  for(let i=0;i<20;i++)jacket.tab(metal,0,.06+i*.016,.146,.006,.006,.003);
  jacket.tab(metal,0,.366,.153,.014,.034,.006);
  const hat=flightHelmet(part(jacket.joint,0,.463,.01),environment);
  // The mask hose flexes between the helmet and the vest when looking around.
  const hose=breathingHose(jacket.joint);
  jacket.oval(black,.136,.131,.132,.042,.039,.027);
  jacket.oval(metal,.136,.131,.15,.031,.03,.018);
  jacket.oval(belt,.136,.131,.16,.024,.026,.017);
  const arms=[],legs=[],panels=[];
  for(const s of [-1,1]){
    // Narrow stitched edge binding, with the buckle raised above the webbing.
    jacket.strap(belt,.111*s,.225,.132,.061,.399,.029,-s*.15);
    jacket.strap(fold,.111*s,.225,.148,.043,.397,.006,-s*.15);
    for(let k=0;k<28;k++){
      const y=.044+.013*k;
      jacket.tab(seam,(.126+.15*(y-.225))*s,y,.152,.003,.007,.003,-s*.15);
    }
    shoulderStrap(jacket,s);
    jacket.oval(fold,.136*s,.392,0,.057,.066,.15);
    jacket.tab(belt,.146*s,.053,.084,.084,.143,.087,-s*.13);
    jacket.tab(suit,.146*s,.078,.131,.08,.055,.012,-s*.13);
    jacket.tab(fold,.146*s,.046,.134,.083,.009,.009,-s*.13);
    jacket.oval(metal,.146*s,.065,.139,.008,.008,.004);
    jacket.tab(belt,.146*s,.008,.13,.026,.063,.012,-s*.13);
    const arm=new T.Group();
    arm.position.set(.215*s,.355,0);
    jacket.joint.add(arm);
    const elbow=new T.Group();
    elbow.position.y=-.292;arm.add(elbow);
    const cuff=part(elbow);
    cuff.joint.name=s<0?"left radius":"right radius";
    elbow.name=s<0?"left forearm":"right forearm";
    arm.name=s<0?"left shoulder":"right shoulder";
    cuff.cut(black,[[-.281,.052,.056],[-.265,.058,.062],[-.221,.069,.071],[-.21,.071,.073]]);
    // Raised binding on both edges of the strap. The clasp follows
    // the taper of the cuff so the strap cannot cut through its face.
    cuff.cut(belt,[[-.253,.0615,.065],[-.252,.065,.068],[-.249,.065,.068],
      [-.247,.0645,.0675],[-.232,.0685,.0715],[-.23,.07,.073],
      [-.228,.07,.073],[-.227,.068,.071]]);
    if(s<0)fieldWatch(cuff);
    else{
      const tilt=-s*.216;
      cuff.tab(black,.066*s,-.24,0,.005,.024,.036,tilt);
      for(const edge of [-1,1]){
        cuff.tab(0x918976,(.069+.0022*edge)*s,-.24+.010*edge,0,.004,.003,.034,tilt);
        cuff.tab(0x918976,.069*s,-.24,.0155*edge,.004,.019,.003,tilt);
      }
      cuff.tab(fold,.069*s,-.24,-.004,.003,.015,.022,tilt);
      cuff.tab(black,.071*s,-.24,.006,.003,.015,.004,tilt);
      cuff.tab(orange,.071*s,-.24,-.008,.0015,.011,.0025,tilt);
    }
    const radius=cuff.finish(),hand=glove(radius,s);
    arms.push({arm,elbow,radius,timer:s<0?sweepHand(radius):null,contact:new T.Quaternion(),...hand});
    const thigh=part(root);
    thigh.joint.name=s<0?"left thigh":"right thigh";
    // Close the seat under the webbing. Its lining can show between
    // the inner thighs as one leg swings away from the other.
    thigh.cut(belt,[[-.107,.108,.122],[-.071,.112,.123],[-.071,0,0]]);
    thigh.cut(fold,[[-.102,.11,.124],[-.076,.114,.125]]);
    thigh.tab(black,.111*s,-.089,0,.012,.043,.053);
    thigh.tab(metal,.118*s,-.089,0,.005,.03,.039);
    thigh.tab(belt,.122*s,-.089,0,.004,.021,.03);
    const shin=part(root);
    shin.joint.name=s<0?"left shin":"right shin";
    shin.cut(black,[[-.44,.061,.072],[-.371,.063,.072],[-.346,.068,.073],
      [-.332,.064,.072],[-.311,.066,.071],[-.294,.055,.06],[-.27,.052,.055]]);
    shin.cut(0x42423c,[[-.324,.067,.074],[-.31,.066,.072]]);
    shin.tab(0x30312d,0,-.351,-.072,.037,.081,.009);
    shin.tab(0x666655,0,-.345,-.077,.023,.054,.004);
    const boot=part(root);
    boot.joint.name=s<0?"left boot":"right boot";
    // Interpolate heel, ball and toe clearance independently so a bent
    // forefoot still casts a contact shadow under the tread.
    const shadow=new T.Mesh(new T.PlaneGeometry(.34,.64),new T.ShaderMaterial({
      transparent:true,depthWrite:false,uniforms:{sole:{value:new T.Vector4()},pivot:{value:new T.Vector2()}},
      vertexShader:`varying vec2 p;
        void main(){p=(uv-.5)*vec2(.34,.64);gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);}`,
      fragmentShader:`varying vec2 p;uniform vec4 sole;uniform vec2 pivot;
        void main(){
          float t=clamp((-p.y-sole.x)/max(.001,sole.y-sole.x),0.,1.);
          float z=mix(sole.x,sole.y,t)+p.y;
          float height=-p.y<pivot.x
            ?mix(sole.z,pivot.y,clamp((-p.y-sole.x)/max(.001,pivot.x-sole.x),0.,1.))
            :mix(pivot.y,sole.w,clamp((-p.y-pivot.x)/max(.001,sole.y-pivot.x),0.,1.));
          float r=dot(vec2(p.x,z),vec2(p.x,z));
          float opacity=.78*exp(-r*194.-max(0.,height)*23.);
          gl_FragColor=vec4(.03,.024,.019,opacity);
        }`
    }));
    shadow.rotation.order="YXZ";shadow.rotation.x=-Math.PI/2;
    const shoe=flightBoot(boot,s),cuffMotion=blousing();
    panels.push(garment(arm,elbow,s,false,radius),garment(thigh.joint,shin.joint,s,true,null,cuffMotion),shoe.deform);
    legs.push({s,cuffMotion,shadow,thigh:thigh.finish(),shin:shin.finish(),boot:shoe.boot,toe:shoe.toe});
  }
  panels.push(seatPanel(waist.joint,legs));
  for(const leg of legs)root.add(leg.shadow);
  return {panels,hose,waist:waist.joint,...flightSuit(waist.joint,jacket,environment),head:hat.finish(),arms,legs};
}

// The planted ankle stays in world space. Solve back to the moving hip with
// a forward knee pole, keeping the boot free to roll independently of the shin.
function solve(leg,hip,ankle,heading,roll=leg.roll,bearing=leg.heading,swing=null,free=0){
  const direction=ankle.clone().sub(hip),span=direction.length();
  direction.normalize();
  // Share the turn across the hip and shin while the boot bears weight.
  const swivel=arc(bearing-heading);
  const kneeYaw=heading+.48*swivel;
  const facing=new T.Quaternion().setFromAxisAngle(up,kneeYaw);
  const pole=v(0,0,1).applyAxisAngle(up,kneeYaw+leg.s*.09);
  pole.addScaledVector(direction,-pole.dot(direction)).normalize();
  const knee=hip.clone().lerp(ankle,.5).addScaledVector(pole,Math.sqrt(Math.max(0,.425**2-span**2/4)));
  for(const [bone,start,end] of [[leg.thigh,hip,knee],[leg.shin,knee,ankle]]){
    bone.position.copy(start);
    if(bone===leg.shin)facing.setFromAxisAngle(up,heading+.8*swivel);
    bone.quaternion.setFromUnitVectors(down,end.clone().sub(start).normalize()).multiply(facing);
  }
  const yaw=bearing+leg.s*.073;
  if(free>0){
    // Measure the ankle angle against the shin after the leg has taken
    // the weight of the gear. The support rocker ends at 1.12 radians,
    // but the unloaded toe can approach vertical as the heel folds up.
    const shin=Math.atan2((ankle.z-knee.z)*Math.cos(yaw)+(ankle.x-knee.x)*Math.sin(yaw),knee.y-ankle.y);
    const anklePitch=swing.pitch-.4+swing.thigh-swing.knee;
    // Round the last part of the motion before the toe box rotates
    // below the tread. This also keeps pitch on one Euler branch.
    const target=anklePitch-shin;
    const pitch=target<1.38?target:1.38+.18*Math.tanh((target-1.38)/.18);
    roll+=free*(pitch-roll);
  }
  const c=Math.cos(roll),s=Math.sin(roll);
  // The sole springs straight after toe-off. Leave more clearance than
  // the tip's maximum travel so it cannot catch the ground on the way out.
  const air=ease(clamp((ankle.y-soleHeight(roll)-.002)/.043,0,1));
  const bend=toeBend(roll)*(1-air),front=roll-bend;
  const backZ=heel*c-depth*s,ballZ=ball*c-depth*s;
  const toeZ=ballZ+(tip-ball)*Math.cos(front);
  const mid=(backZ+toeZ)*.5,base=ankle.y-depth*c;
  leg.toe.rotation.x=-bend;
  leg.shadow.position.set(mid*Math.sin(yaw)+ankle.x,.003,mid*Math.cos(yaw)+ankle.z);
  leg.shadow.rotation.y=yaw;
  leg.shadow.material.uniforms.pivot.value.set(ballZ-mid,base-ball*s);
  leg.shadow.material.uniforms.sole.value.set(backZ-mid,toeZ-mid,base-heel*s,base-ball*s-(tip-ball)*Math.sin(front));
  leg.boot.position.copy(ankle);
  leg.boot.rotation.set(roll,bearing+leg.s*.073,0,"YXZ");
}

// Resolve clearance in the shoulder's parent space, so an identical pose
// works with the pilot placed anywhere in the scene. The loaded pockets
// form a capsule along the thigh. Follow its contour with the whole arm,
// preserving the captured elbow angle and the lengths of both bones.
function clearPocket(limb,{thigh,s},dt){
  const {arm,elbow,wrist,links}=limb;
  arm.parent.updateWorldMatrix(true,false);
  thigh.updateWorldMatrix(true,false);
  const local=new T.Matrix4().copy(arm.parent.matrixWorld).invert().multiply(thigh.matrixWorld);
  const origin=v().setFromMatrixPosition(local).sub(arm.position);
  const axis=v(0,-1,0).transformDirection(local);
  const out=v(s,0,0).transformDirection(local);
  const forearm=arm.quaternion.clone().multiply(elbow.quaternion);
  const hand=elbow.position.clone().applyQuaternion(arm.quaternion)
    .add(wrist.position.clone().applyQuaternion(forearm));
  const rotation=forearm.multiply(limb.radius.quaternion).multiply(wrist.quaternion);
  const joint=v(),delta=v(),normal=v(),pivot=v().crossVectors(hand,out).normalize();
  let angle=0;
  function sample(radius){
    joint.applyQuaternion(rotation).add(hand);
    delta.subVectors(joint,origin);
    const along=clamp(delta.dot(axis),.115,.30);
    delta.addScaledVector(axis,-along);
    const clearance=.129+radius;
    const distance=delta.length();
    const slack=.028;
    if(distance>=clearance+slack)return;
    // Project the shoulder's angular motion onto the contact normal.
    // Ease into contact before the glove meets the pocket. All probes
    // share one axis so switching from thumb to palm cannot flip it.
    const lever=normal.crossVectors(pivot,joint).dot(delta)/Math.max(.001,distance);
    const d=clearance-distance;
    const push=d>slack?d:(slack+d)**2/(4*slack);
    const tilt=push/Math.max(.31,lever);
    angle+=tilt**8;
  }
  joint.set(0,0,0);sample(.044);
  joint.set(0,-.042,0);sample(.043);
  for(let i=0;i<links.length;i++){
    joint.copy(links[i].position);
    sample(i<12?.018:.022);
  }
  // The eighth norm rounds the maximum across adjacent finger probes.
  // Ease out of the avoidance pose as the hand accelerates past the leg.
  const target=angle**.125;
  limb.clearance=target+((limb.clearance??target)-target)*Math.exp(-dt*(target>limb.clearance?75:32));
  if(limb.clearance>1e-6)arm.quaternion.premultiply(new T.Quaternion().setFromAxisAngle(pivot,limb.clearance));
}

// Solve the earpiece gesture in chest coordinates. Both joints blend from
// their current swing so a new movement command can interrupt the gesture.
function checkRadio({arm,elbow,wrist,contact},head,amount){
  // Approach the ear from outside. The last part of the reach seats
  // the leather against the cup once the fingers are clear of its rim.
  const clearance=.055*(1-Math.exp(-16*(1-amount)));
  const target=v(.205+clearance,.075,.012).applyQuaternion(head.quaternion).add(head.position);
  const q=reachWrist({arm,elbow,wrist},target,v(.42,-.32,.94),amount);
  // Aim diagonally back along the helmet. Express that orientation
  // relative to the solved forearm before splitting out its axial roll.
  contact.setFromEuler(new T.Euler(Math.PI-.9,0,-.07,"XYZ"));
  contact.premultiply(head.quaternion);
  contact.premultiply(q.invert());
}

// Solve both fixed-length links with a gesture-specific elbow pole.
function reachWrist({arm,elbow,wrist},target,side,amount){
  const reach=target.sub(arm.position),d=reach.length();
  const along=reach.normalize();
  side.addScaledVector(along,-side.dot(along)).normalize();
  const upperLength=elbow.position.length();
  const projection=(d*d+upperLength**2-wrist.position.lengthSq())/(2*d);
  const upper=along.clone().multiplyScalar(projection)
    .addScaledVector(side,Math.sqrt(Math.max(0,upperLength**2-projection**2)));
  const lower=along.multiplyScalar(d).sub(upper).normalize();
  const q=new T.Quaternion().setFromUnitVectors(down,upper.normalize());
  // Align the upper arm's +Z with the direction of elbow flexion.
  // The elbow can now stay on its local X hinge for the entire reach.
  lower.applyQuaternion(q.clone().invert());
  const plane=Math.atan2(lower.x,lower.z);
  q.multiply(new T.Quaternion().setFromAxisAngle(up,plane));
  arm.quaternion.slerp(q,amount);
  const bend=-Math.acos(clamp(-lower.y,-1,1));
  elbow.rotation.x+=amount*(bend-elbow.rotation.x);
  return q.multiply(new T.Quaternion().setFromAxisAngle(v(1,0,0),bend));
}

// An eye movement, a short hold, then a slower return. Different beats for
// the flight line, a glance at the ground and a look across the taxiway.
function glance(t,visit,winded,focus){
  const beat=(a,b,c,d)=>ease(clamp((t-a)/(b-a),0,1))*(1-ease(clamp((t-c)/(d-c),0,1)));
  if(visit){
    // After a run, catch a breath before scanning across the apron.
    // Vary which shoulder leads and how long the gaze holds on a stop.
    const side=visit%2?1:-1,hold=(visit*.61803398875)%1;
    const near=beat(.15,.71,1.12+hold,1.96+hold);
    const far=beat(2.42+hold,3.28+hold,4.72+hold,5.73+hold);
    const check=beat(7.4,8.25,9.15+hold,10.55);
    const stance=beat(.48,1.72,4.8,6.1)-beat(5.7,7.38,10.1,11.65);
    const timer=visit%4===1?beat(1.68,2.38,3.12,3.84):0;
    return {timer,stance:side*stance,yaw:side*(.48*near+.69*check)+(focus?.yaw??(-side*.99))*far,
      pitch:(.07+.24*winded)*near+(focus?.pitch??-.11)*far+.09*check,
      radio:visit%4===3?beat(7.25,7.99,9.21,10.07):0};
  }
  const left=beat(.65,1.17,2.55,3.3),right=beat(6.35,6.93,8.18,9.26),low=beat(10,10.55,11.1,12);
  // Shift onto the standing leg before reaching for the radio. Keep the
  // feet quiet and let the other knee soften under the tilted belt.
  const stance=beat(.46,1.58,5.4,6.38)-beat(6.05,7.12,10.36,11.52);
  return {timer:beat(9.52,10.23,11.25,12.12),stance,yaw:(focus?.yaw??.94)*left-.79*right+.22*low,
    pitch:(focus?.pitch??-.085)*left+.23*low,radio:beat(3.45,4.08,5.32,6.03)};
}

// Reconstruct the phase of a stride from the two ankles. A quarter stride
// separates advancing and retreating poses that have the same foot spacing.
// Learn a short forward estimate against the observation that actually arrives
// 50 ms later. The readout belongs to this pilot and is never persisted.
export class StrideMemory {
  constructor(){
    this.clock=0;
    this.samples=[];
    this.pending=[];
    this.readout=[new Float64Array(9),new Float64Array(9)];
    this.pose=new Float64Array(4);
    this.rate=new Float64Array(4);
  }

  observe(dt,period,separation,load,effort){
    this.clock+=dt;
    const history=this.samples;
    history.push({time:this.clock,separation,load});
    while(history.length>2 && history[1].time<this.clock-.5)history.shift();
    const features=new Float64Array(9);
    let cursor=history.length-1;
    for(let i=0;i<4;i++){
      const time=this.clock-i*period/8;
      while(cursor>0 && history[cursor-1].time>time)cursor--;
      const b=history[cursor],a=history[Math.max(0,cursor-1)];
      const mix=a===b?1:clamp((time-a.time)/(b.time-a.time),0,1);
      features[2*i]=a.separation+(b.separation-a.separation)*mix;
      features[2*i+1]=a.load+(b.load-a.load)*mix;
    }
    features[8]=separation*load;
    const now=[separation,load];
    while(this.pending.length && this.pending[0].due<=this.clock+1e-9){
      const past=this.pending.shift();
      const power=past.features.reduce((sum,x)=>sum+x*x,.15);
      for(let k=0;k<2;k++){
        const error=now[k]-past.forecast[k];
        if(Math.abs(error)<.015)continue;
        const gain=.16*(120*dt)*effort*clamp(error,-.5,.5)/power;
        const row=this.readout[k];
        for(let i=0;i<row.length;i++)row[i]=clamp(row[i]+gain*past.features[i],-.8,.8);
      }
    }
    const forecast=this.readout.map((row,k)=>{
      const correction=row.reduce((sum,w,i)=>sum+w*features[i],0);
      return clamp(now[k]+clamp(correction,-.6,.6),-1,1);
    });
    this.pending.push({due:this.clock+.05,features,forecast});
    return forecast;
  }

  // Coupled, damped tracking of pelvis twist, lateral balance, shoulder
  // counter-rotation and arm drive. Feet remain constrained by ground contact.
  advance(dt,period,separation,load,effort){
    const [ahead,support]=this.observe(dt,period,separation,load,effort);
    const q=this.pose,v=this.rate;
    const targets=[.35*separation+.65*ahead,support,.73*ahead+.27*q[0],.85*ahead+.15*q[2]];
    const rates=[40,38,33,26];
    for(let i=0;i<q.length;i++){
      const w=rates[i];
      v[i]+=dt*(w*w*(targets[i]-q[i])-1.66*w*v[i]);
      q[i]+=dt*v[i];
    }
    return q;
  }
}

// Evaluate the fitted bilateral gait in contact time. The opposite half
// cycle negates the odd harmonics. Both legs therefore share a phase clock.
const channels=Object.keys(walk);
export function reference(phase,run,slow=0){
  return fitted(phase,run,slow,channels);
}

function fitted(phase,run,slow,keys){
  const left={},right={};
  const basis=[1];
  for(let k=1;k<=6;k++)basis.push(Math.cos(tau*k*phase),Math.sin(tau*k*phase));
  for(const key of keys){
    const a=walk[key],b=jog[key],c=slow&&slowWalk[key];
    let even=0,odd=0;
    for(let j=0;j<a.length;j++){
      const base=c&&j?a[j]+slow*(1.4*(c[j]??0)-a[j]):a[j];
      const value=basis[j]*(base+run*(b[j]-base));
      if(((j+1)>>1)%2)odd+=value;
      else even+=value;
    }
    left[key]=even+odd;
    right[key]=even-odd;
  }
  return [left,right];
}

// Restore the part lost when mirroring the two arms into one cycle.
// Opposite-phase subtraction leaves the mean bilateral fit intact.
// The two consecutive walks share one blend so the joints vary together.
const swingKeys=["arm","spread","elbow"],lateralKeys=["forearm"];
function armPose(phase,run,mix,slow,keys){
  const arms=fitted(phase,run,slow,keys);
  const a=tau*phase,basis=[1,Math.cos(a),Math.sin(a),Math.cos(2*a),Math.sin(2*a)];
  for(const key of keys){
    let even=0,odd=0;
    for(let i=0;i<5;i++){
      const walk=walkA[key][i]+mix*(walkB[key][i]-walkA[key][i]);
      const residual=.42*basis[i]*(walk+run*(runBias[key][i]-walk));
      if(i===1||i===2)odd+=residual;
      else even+=residual;
    }
    arms[0][key]+=even+odd;
    arms[1][key]+=odd-even;
  }
  return arms;
}

// The sole rolls over the ball before leaving the toe. Release the
// bend at high pitch so the boot can straighten during recovery.
const ball=.135,tip=.196,heel=-.09,depth=.092;
function toeBend(angle){
  const rise=Math.max(0,angle);
  return .36*Math.tanh(rise/.36)*(1-ease(clamp((rise-.30)/.82,0,1)));
}
function soleHeight(angle){
  const front=ball*Math.sin(angle)+(tip-ball)*Math.sin(angle-toeBend(angle));
  return depth*Math.cos(angle)+Math.max(front,heel*Math.sin(angle));
}

// Horizontal travel of the ankle about the same loaded tread point.
function rocker(angle){
  const front=ball*(1-Math.cos(angle))+(tip-ball)*(1-Math.cos(angle-toeBend(angle)));
  return (angle<0?heel*(1-Math.cos(angle)):front)+depth*Math.sin(angle);
}

// Cubic interpolation of the measured world-space ankle travel.
// Set the two endpoint speeds to zero for a stationary footprint.
function walkingTravel(t){
  const u=10*clamp(t,0,1),i=Math.min(9,Math.floor(u)),f=u-i;
  const a=footTravel[i],b=footTravel[i+1];
  const left=i?(b-footTravel[i-1])*.5:0;
  const right=i<9?(footTravel[i+2]-a)*.5:0;
  return a+(b-a)*ease(f)+f*(1-f)*((1-f)*left-f*right);
}

// Signed fraction of a step remaining until heel contact. The two
// halves meet with equal angular velocity at the support exchange.
function heelRocker(remaining){
  return 2*ease(clamp(.5+.5*remaining/.075,0,1));
}

function rollAbout(leg,travel){
  const yaw=leg.heading+leg.s*.073;
  leg.contact.x+=Math.sin(yaw)*travel;
  leg.contact.z+=Math.cos(yaw)*travel;
}

// Resolve the intended heading before advancing across the apron. Slow down
// for a pivot so a reversal has time for two weight transfers. Keep carrying
// momentum along the entry direction until the pilot can push off again.
export function steer(state,input,jog,dt){
  const amount=Math.hypot(input.x,input.z);
  state.facing??=Math.PI;
  // Integrate the turn on the same clock as the rig. The apron uses
  // vx and vz for displacement, so expose the frame average while
  // preserving the final velocity for the next input sample.
  // Subtracting RAF timestamps can put an exact 60 Hz frame a few
  // ulps above two ticks. Ignore the rounding residue when counting.
  const count=Math.max(1,Math.ceil(dt*120-1e-9));
  const tick=dt/count;
  let vx=state.endX??state.vx,vz=state.endZ??state.vz;
  let sumX=0,sumZ=0;
  for(let i=0;i<count;i++){
    const angle=amount>.001?arc(Math.atan2(input.x,input.z)-state.facing):0;
    // Braking removes one step of angular speed per tick. For n
    // remaining ticks, angle/tick = n*w - step*n*(n-1)/2.
    // Solve the discrete sum so a short turn finishes without overshoot.
    const step=84*tick,previous=state.yawSpeed??0;
    const distance=Math.abs(angle);
    const n=tick>0?Math.max(1,Math.ceil(Math.sqrt(.25+2*distance/(step*tick))-.5)):1;
    const stop=tick>0?distance/(n*tick)+.5*step*(n-1):0;
    const target=Math.sign(angle)*Math.min(6.4,stop);
    state.yawSpeed=clamp(target,previous-step,previous+step);
    const rotate=state.yawSpeed*tick;
    state.facing+=rotate;
    const corner=ease(clamp((Math.abs(angle)-.12)/1.75,0,1));
    const speed=amount*(jog?3.2:1.65)*(1-.98*corner);
    const response=1-Math.exp(-tick*(corner*7+(jog?7.5:10)));
    // Limit the horizontal impulse during braking and redirection.
    const dx=(Math.sin(state.facing)*speed-vx)*response;
    const dz=(Math.cos(state.facing)*speed-vz)*response;
    const gain=Math.min(1,14*tick/Math.max(1e-8,Math.hypot(dx,dz)));
    vx+=dx*gain;
    vz+=dz*gain;
    state.aim=angle-rotate;
    sumX+=vx;sumZ+=vz;
  }
  state.endX=vx;state.endZ=vz;
  state.vx=sumX/count;state.vz=sumZ/count;
}

// Deliver every steering sample to the rig. Reconstructing a turn
// from the frame's endpoint loses its acceleration and can put heel
// strike on the wrong side of an obstacle. Publish geometry only once.
export function walkApron(state,x,z,dt,jog,turnRate,pose){
  // Integrate through the next 120 Hz boundary and remember how much
  // of that tick is still ahead of the display. A very short frame
  // can fall entirely between two poses we already have.
  const ticks=dt*120-(state.ahead??0);
  const count=Math.max(0,Math.ceil(ticks-1e-9)),tick=1/120;
  state.ahead=count-ticks>1e-9?count-ticks:0;
  if(!count)pose(state,0,true,1-state.ahead);
  const stick=v(x,0,z).clampLength(0,1),input=v();
  if(stick.length()<.1)stick.set(0,0,0);
  for(let i=0;i<count;i++){
    state.azimuth+=turnRate*tick;
    input.copy(stick).applyAxisAngle(up,state.azimuth);
    steer(state,input,jog,tick);
    const across=clamp(state.x+state.vx*tick,-7.5,6);
    const along=clamp(state.z+state.vz*tick,-109,8);
    if(Math.abs(across+2)>1.05||Math.abs(along)>1.26){
      state.x=across;state.z=along;
    }
    state.viewStep=turnRate*tick;
    pose(state,tick,i===count-1,i===count-1?1-state.ahead:1);
  }
  return Math.hypot(state.x+2,state.z)<2.6;
}

// A stride can slow down for a turn or for a stop. The feet do nearly the
// same thing in both cases, but the arms have different jobs. Select a
// non-periodic motion at entry, while retaining the ongoing stride beneath.
class ArmRecovery {
  constructor(){
    this.pose=[new Float64Array([.13,.139,.32,.03]),new Float64Array([.13,.139,.32,.03])];
    this.rate=[new Float64Array(4),new Float64Array(4)];
    this.age=0;
    this.track=null;
    this.carry=0;
    this.speed=0;
  }
  advance(dt,speed,run,aim){
    const slowing=this.speed>=2.55 && speed<2.55;
    this.speed=speed;
    this.carry=Math.max(run,this.carry-dt*1.2);
    if(Math.abs(aim)>.45 && this.carry>.45 &&
        (this.track!==cornering || this.first!==Math.sign(aim))){
      this.track=cornering;
      this.first=Math.sign(aim);
      this.age=0;
      this.angle=Math.abs(aim);
      this.length=.23+this.angle/6.4;
      this.strength=this.carry;
    }else if(slowing && this.carry>.5 && this.track!==cornering){
      this.track=braking;
      this.first=this.pose[0][0]<this.pose[1][0]?-1:1;
      this.age=0;this.length=1.2;this.strength=this.carry;
    }
    if(!this.track)return;
    this.age+=dt;
    const u=clamp(this.age/this.length,0,1);
    const stop=this.track===braking;
    // Releasing the controls during a turn or moving again during a stop
    // fades the transient early. Never lock player input to clip duration.
    if((stop && this.age>.18 && speed>1.3) || (!stop && Math.abs(aim)<.08 && speed<.24)){
      this.strength=Math.max(0,this.strength-dt*5);
    }
    this.mix=this.strength*ease(clamp(this.age/.07,0,1))*ease(clamp((1-u)/(stop?.4:.32),0,1));
    if(u===1 || !this.strength)this.track=null;
  }
  shoulderLead(remaining,change,response){
    if(this.track!==cornering || response<=0)return 0;
    // Follow the fraction of the turn actually completed. Look ahead
    // one spring time constant so the chest catches up before the exit.
    const distance=Math.abs(remaining)-Math.abs(change)/response;
    const phase=Math.PI*clamp(1-distance/this.angle,0,1);
    const scale=this.strength*ease(clamp((this.angle-.55)/.9,0,1));
    return this.first*scale*(turnTwist[0]*Math.sin(phase)+turnTwist[1]*Math.sin(2*phase));
  }
  apply(i,dt,sweep,spread,bend,across,pitch){
    const s=i?1:-1,q=this.pose[i],rate=this.rate[i];
    if(this.track){
      const t=this.age/this.length*(this.track.length-1),j=Math.floor(t);
      const a=this.track[j],b=this.track[j+1],k=this.first===s?0:3;
      const sample=c=>a[k+c]+(t-j)*(b[k+c]-a[k+c]);
      sweep+=(sample(0)-pitch+.07-sweep)*this.mix;
      spread+=(.17+.65*sample(1)-spread)*this.mix;
      bend+=(.96*sample(2)-bend)*this.mix;
      across+=(-.08-across)*this.mix;
    }
    // Carry angular velocity through changes of target, including when
    // a run resumes halfway through the recovery. Radians and seconds.
    const goal=[sweep,spread,bend,across];
    for(let k=0;k<goal.length;k++){
      const w=k===2?29:38;
      rate[k]+=dt*(w*w*(goal[k]-q[k])-1.72*w*rate[k]);
      if(k===2)rate[k]=clamp(rate[k],-6.7,6.7);
      q[k]+=dt*rate[k];
    }
    return q;
  }
}

// Vertical spring-mass orbit for the running gait. Solve the contact
// duration once. During support m*y'' = -k*y - m*g (y=0 at touchdown).
// In flight y'' = -g. Match position and velocity at both boundaries.
const runningStep=38/120,gravity=9.81;
export function runningOrbit(gear=9.5){
  const body=76,mass=body+gear,load=gear/body;
  // Calibrated against the contact times and peak forces in Silder et al.
  // (2015), table 1. The spring preserves impulse over the entire stride.
  const stiffness=32900*(1+.72*load),omega=Math.sqrt(stiffness/mass);
  const period=runningStep;
  let lo=Math.PI/2,hi=Math.PI;
  for(let i=0;i<36;i++){
    const x=(lo+hi)*.5;
    if(x-Math.tan(x)>omega*period*.5)lo=x;
    else hi=x;
  }
  const contact=(lo+hi)/omega,flight=period-contact;
  const sag=gravity/(omega*omega),amplitude=sag/Math.cos(omega*contact*.5);
  function sample(u){
    const t=u*period;
    if(t>=contact){
      const free=t-contact;
      return {y:.5*gravity*free*(flight-free),velocity:gravity*(flight*.5-free),force:0};
    }
    const angle=omega*(t-contact*.5);
    const y=amplitude*Math.cos(angle)-sag;
    return {y,velocity:-omega*amplitude*Math.sin(angle),force:Math.max(0,-stiffness*y)};
  }
  return {body,gear,mass,load,stiffness,period,contact,sample};
}

export function aircrew(root,environment=null,gear=9.5,targets=[]){
  const orbit=runningOrbit(gear),release=orbit.contact/orbit.period;
  // Keep enough knee flexion to receive the forward heel even without
  // the vest. Use the same landing height when rebuilding the swing leg.
  const touchdown=.913-.022*orbit.load;
  // As support lengthens under heavy gear, share the heel offset
  // between vertical hip extension and a longer forward footprint.
  // The cubic blend reaches the long step at 30% added body mass.
  const kitReach=clamp(orbit.load/.30,0,1)**3;
  const carried=(body,kit)=>(body*orbit.body+kit*orbit.gear)/orbit.mass;
  const {panels,hose,waist,lumbar,ribs,clavicles,pack,tails,head,arms,legs}=uniform(root,environment);
  const settleVest=vestMotion(waist,lumbar,ribs,pack,tails,orbit.load);
  let focus=null;
  let walkDrive=0,walking=0,slowBody=0,balance=0,departure=0;
  let exertion=0,breath=0,visit=0,travelling=false;
  let packHeight,packSpeed=0;
  let verticalRate=0,lastOrbit;
  let lastX=0,lastZ=0,sideImpulse=0,incline=0,inclineRate=0;
  let bankDrive=0,bankRate=0;
  let steeringYaw=0,yawRate=0,gaze=0,gazeRate=0;
  let brace=0,previousHeight,phase=0,previous,heading=Math.PI,time=0,next=0,step=null,effort=0,turn=0;
  let timer=0,timerRate=0;
  let releaseTime=0,releaseGrip=0,transfer=0;
  let releaseRate=0;
  let stance=0,run=0,lean=0,rest=0,look=0,nod=0,radio=0;
  // Rejoin the loaded swing 13% of a stride after toe-off. Compute
  // the target and its derivative in stride phase once per rig.
  const join=release*.5+.13;
  function swingShin(pose,cycle){
    const fold=ease(clamp((cycle-.44)/.17,0,1))*(1-ease(clamp((cycle-.68)/.09,0,1)));
    return pose.thigh-(pose.knee-(.055+.41*orbit.load)*fold);
  }
  const swingEnd=legs.map((leg,i)=>{
    function endpoint(cycle){
      const pose=reference(cycle+.5*i,1)[i];
      const shin=swingShin(pose,cycle);
      return v(0,-.425*(Math.cos(pose.thigh)+Math.cos(shin)),
        .425*(Math.sin(pose.thigh)+Math.sin(shin)));
    }
    const tangent=endpoint(join+.001).sub(endpoint(join-.001)).multiplyScalar(1/.002);
    leg.takeoff={phase:-1,ready:false};
    return {point:endpoint(join),tangent};
  });
  const memory=new StrideMemory(),recovery=new ArmRecovery();
  const velocity=v();
  const offset=(leg,a)=>v(.108*leg.s,.092,0).applyAxisAngle(up,a);
  function tick(position,dt,desired,anticipate,remaining){
    if(!previous){
      previous=position.clone();
      for(const leg of legs){
        leg.contact=offset(leg,heading).add(position);leg.heading=heading;leg.roll=0;
      }
    }
    time+=dt;
    const delta=position.clone().sub(previous);previous.copy(position);
    const speed=Math.hypot(delta.x,delta.z)/Math.max(dt,1e-6);
    const moving=speed>.065;
    const acceleration=clamp((speed-velocity.length())*1.45,-1,1);
    velocity.lerp(delta.multiplyScalar(1/Math.max(dt,1e-6)),1-Math.exp(-dt*19));
    const aim=desired==null?(moving?arc(Math.atan2(delta.x,delta.z)-heading):0):arc(desired-heading);
    const redirect=clamp(aim+anticipate,-1,1);
    const pivot=Math.abs(turn);
    const change=clamp(aim,-dt*6.4,dt*6.4);
    heading+=change;
    // Integrate changes in travel direction on the physics clock.
    // Spread the impulse across a fixed response time before limiting
    // the bank, including when a coarse input changes velocity in one tick.
    const prior=Math.hypot(lastX,lastZ);
    const lateral=(lastZ*delta.x-lastX*delta.z)/Math.max(.3,prior,speed);
    lastX=delta.x;lastZ=delta.z;
    const response=47;
    // Do not carry a discontinuous velocity jump into later steps.
    // Keep at most one tick of the steering acceleration in reserve.
    const capacity=14/120;
    sideImpulse=clamp(sideImpulse+lateral,-capacity,capacity);
    const released=-Math.expm1(-response*dt)*sideImpulse;
    sideImpulse-=released;
    const curve=dt>0?.31*Math.tanh(released/(dt*gravity*.31)):0;
    // Only the part of the turning force across the body drives
    // bank. During a pivot the boots are braking and redirecting
    // while the torso is already turning toward the next stride.
    const alignment=(delta.x*Math.sin(heading)+delta.z*Math.cos(heading))/Math.max(.3,speed);
    const targetBank=curve*alignment*(1-.68*brace);
    const natural=21/Math.sqrt(1+orbit.load),fade=Math.exp(-natural*dt);
    const bankOffset=incline-targetBank;
    const bendRate=inclineRate+natural*bankOffset;
    incline=targetBank+(bankOffset+dt*bendRate)*fade;
    inclineRate=(inclineRate-natural*dt*bendRate)*fade;
    const corner=incline;
    const smooth=1-Math.exp(-dt*11);
    turn+=(redirect-turn)*smooth;
    // Let the foot planner see the steering command immediately.
    // The loaded hips and spine need continuous lateral velocity.
    // Match the old response time with two damped stages in series.
    const bankFrequency=22/Math.sqrt(1+orbit.load);
    const bankError=bankDrive-redirect,bankImpulse=bankRate+bankFrequency*bankError;
    const bankDecay=Math.exp(-bankFrequency*dt);
    bankDrive=redirect+(bankError+bankImpulse*dt)*bankDecay;
    bankRate=(bankRate-bankFrequency*bankImpulse*dt)*bankDecay;
    effort+=(Math.min(1,speed/1.65)-effort)*smooth;
    // Retain the spring a little longer through a cut. The hips need time
    // to settle from the flight phase into the lower turning stance.
    const gait=ease(clamp((speed-1.7)/1.45,0,1));
    run+=(gait-run)*(gait<run?1-Math.exp(-dt*(9-3*Math.abs(redirect))):smooth);
    lean+=(acceleration-lean)*(1-Math.exp(-dt*7));
    // Exertion persists through a stop. Integrate phase rather than
    // multiplying elapsed time by a changing respiratory frequency.
    const work=clamp((speed/3.2)**2*(1+orbit.load),0,1);
    exertion+=(work-exertion)*(1-Math.exp(-dt/(work>exertion?3.8:8)));
    breath=(breath+dt*(1.63+2.23*exertion))%tau;
    const idle=Math.sin(breath)+.11*Math.sin(2*breath);
    const starting=moving&&!travelling&&!step&&effort<.14&&pivot<.05;
    if(moving){
      rest=0;travelling=true;
    }else{
      if(travelling){visit++;travelling=false;}
      rest+=dt;
      if(rest>=14){rest-=14;visit++;}
    }
    // Acquire once per pause so two nearby aircraft cannot fight for
    // attention. Ignore anything that would require turning the feet.
    if(rest>0&&rest<=dt){
      focus=null;
      let nearest=40;
      for(const target of targets){
        const dx=target.x-position.x,dz=target.z-position.z;
        const distance=Math.hypot(dx,dz);
        const yaw=arc(Math.atan2(dx,dz)-heading);
        if(distance<2||distance>=nearest||Math.abs(yaw)>1.19)continue;
        // The chest contributes .18 of the gaze angle and the neck .78.
        focus={yaw:yaw/.96,pitch:clamp(-Math.atan2(target.y-position.y-1.65,distance),-.32,.26)};
        nearest=distance;
      }
    }
    const attention=glance(rest,visit,exertion,focus);
    // Leave a resting hip with zero initial lateral speed. Raise the
    // release rate as the first support knee accepts the load.
    transfer=moving?Math.min(.14,transfer+dt):0;
    const unload=moving?19*ease(transfer/.14):7;
    stance+=(attention.stance-stance)*(1-Math.exp(-dt*unload));
    // Bring up the cuff before the visor settles. Preserve velocity
    // on interruption and roll the wrist back as the arm drops.
    const requested=attention.timer;
    const timerFrequency=moving?10:24,fadeTimer=Math.exp(-timerFrequency*dt);
    const offsetTimer=timer-requested,impulseTimer=timerRate+timerFrequency*offsetTimer;
    timer=requested+(offsetTimer+dt*impulseTimer)*fadeTimer;
    timerRate=(timerRate-timerFrequency*dt*impulseTimer)*fadeTimer;
    const read=ease(clamp((timer-.15)/.82,0,1));
    look+=(attention.yaw*(1-read)-.39*read-look)*smooth;
    nod+=(attention.pitch*(1-read)+.55*read-nod)*smooth;
    arms[0].timer.rotation.x=time*tau/60;
    // Starting to move cancels the gesture. Keep the hand's first few
    // centimetres off the headset slow while the legs accelerate at once.
    if(moving && !releaseTime && radio>.001){
      releaseGrip=radio;
      releaseTime=.4;
    }
    if(releaseTime){
      releaseTime=Math.max(0,releaseTime-dt);
      radio=releaseGrip*ease(releaseTime/.4);
    }else{
      radio+=(attention.radio-radio)*smooth;
      if(!attention.radio && radio<.0001)radio=0;
    }
    // At a fast walk shorten the time between contacts before asking
    // for more reach. End each steady step on a 120 Hz simulation tick.
    const blend=4*run*(1-run);
    const strideLimit=1-1.65/Math.max(1.65,speed);
    // A short footprint can be an established slow walk. Let the first
    // weight transfer finish before slowing the cadence on the next one.
    walking=moving&&speed<1.65&&pivot<.14&&run<.05?Math.min(.5,walking+dt):0;
    const steady=ease(clamp((walking-.12)/.25,0,1));
    const careful=steady*ease(clamp((1.65-speed)/.55,0,1));
    // Smooth the change in timing across the belt, shoulders and elbows.
    // Preserve some swing under load as the speed gain falls below one.
    slowBody+=(careful-slowBody)*smooth;
    departure=Math.max(careful,departure-dt*1.15);
    const interval=.408+.47*steady*(1-Math.min(1,speed/1.65))**1.7;
    const duration=Math.round(120*(interval*(1-strideLimit)*(1-run)+runningStep*run))/120;
    let supportShift=0;
    let curves;
    let bounce=orbit.sample(0);
    if(!step){
      const error=legs.map(l=>offset(l,heading).add(position).distanceTo(l.contact));
      // The steering filter coasts a few millimetres after braking.
      // If both soles already bracket the predicted stop, let the
      // pelvis settle over them instead of taking a tiny extra step.
      const braking=speed<.25&&velocity.length()>1.2*speed;
      const stopping=braking&&legs.every(l=>offset(l,heading).add(position)
        .addScaledVector(delta,.13).distanceTo(l.contact)<=.048);
      if((moving&&!stopping)||pivot>.05||Math.max(...error)>.048||legs.some(l=>Math.abs(arc(l.heading-heading))>.15)){
        if(!moving)next=error[1]>error[0]?1:0;
        // On departure the previous scan or radio reach may have put
        // the pelvis over either foot. Leave the loaded boot planted.
        const bias=waist.position.x*Math.cos(heading)-waist.position.z*Math.sin(heading);
        if(starting&&Math.abs(bias)>.019)next=bias>0?0:1;
        const leg=legs[next];
        const launching=leg.contact.distanceTo(legs[1-next].contact)<.27;
        step={leg,releaseRate,elapsed:0,starting:starting&&launching,start:leg.contact.clone(),roll:leg.roll,from:leg.heading,age:0,careful,duration:moving&&(!launching||careful>.1)?duration:.28};
        next=1-next;
      }
    }
    releaseRate=0;
    // At a brisk walk the supporting heel is already lifting when
    // the other heel arrives. Fade the double support correction
    // over speed changes so the belt cannot jump when input stops.
    const rollTarget=ease(clamp((speed-1.42)/.23,0,1))*(1-ease(clamp((speed-1.65)/.33,0,1)))*(1-pivot)*effort;
    walkDrive+=(rollTarget-walkDrive)*(1-Math.exp(-dt*20));
    // End the roll completely before the planner can settle at rest.
    const rollWalk=walkDrive*ease(clamp((speed-.25)/.8,0,1));
    const activeStep=step;
    if(step){
      const {leg,start,from,duration}=step;
      // Shorten the transfer if the supporting leg is nearing full reach.
      // This is the first half-step from rest or a sudden reversal.
      const support=legs[next].contact;
      const extension=Math.hypot(position.x-support.x,position.z-support.z);
      const catchUp=ease(clamp((extension-.28)/.12,0,1))*Math.max(0,1-2*run);
      // A long swing would strand the support leg during acceleration.
      // Retain the fastest requested rate until this boot is down.
      const urgency=departure*ease(clamp((speed+Math.max(0,acceleration)*1.5-1.65)/.72,0,1));
      step.hurry=Math.max(step.hurry??0,urgency,step.careful*ease(clamp((speed*duration-.58)/.19,0,1)));
      const rate=1+step.hurry*Math.max(0,duration/(.25+.10*pivot)-1)+4*catchUp*(1-step.age/duration)+.88*pivot;
      if(duration-step.age<0.06&&dt>0)
        step.finish??=(duration-step.age)/(dt*Math.max(1,Math.round((duration-step.age)/(dt*rate))));
      step.age+=dt*(step.finish??rate);
      if(step.age>=duration-1e-8)step.age=duration;
      const u=Math.min(1,step.age/duration),mix=ease(u);
      bounce=orbit.sample(u);
      phase=(leg.s<0?.5:0)+.5*u;
      curves=reference(phase,run,slowBody);
      const movingFoot=curves[1-next],supportFoot=curves[next];
      const landing=heading+turn*Math.min(.65,5*(duration-step.age));
      const goal=offset(leg,landing).add(position);
      // Bring successive footprints towards the line of travel. Widen
      // the base again when braking into a pivot or settling to a stop.
      const narrow=effort*(1-pivot)*(.020+.023*run);
      goal.addScaledVector(v(Math.cos(landing),0,-Math.sin(landing)),-leg.s*narrow-.17*corner);
      // Predict half a stance ahead. Adapt the landing during braking and turns.
      const slow=step.careful*(1-step.hurry)*(1-run)*(1-pivot);
      // Allow for the ankle sitting behind the heel contact target.
      // A hurried launch or pivot needs the shorter flat placement.
      const heelStrike=ease(clamp((run-.76)/.24,0,1))*(1-pivot)*(1-step.hurry);
      const lead=(.191+.001*rollWalk+slow*(duration*.46-.191))*(1-.65*strideLimit)*(1-run)
        +.065*run+(.0005+.012*orbit.load+.0075*kitReach)*heelStrike;
      const limit=.305-.105*Math.max(0,acceleration);
      const landingLead=lead+departure*(Math.min(lead,limit/Math.max(.1,velocity.length()))-lead);
      goal.addScaledVector(velocity,(landingLead+(duration-step.age)/rate)*(1-.8*pivot));
      // Follow the captured swing arc relative to the two live footprints.
      // A contact stays in world coordinates even if the player steers.
      const forward=v(0,0,1).applyAxisAngle(up,heading);
      const lift=Math.sin(Math.PI*u);
      const swingMix=ease(clamp((u-.16*(1-run))/(.84+.16*run),0,1));
      // Commit to the predicted footprint before the sole touches down.
      // At a changing speed, tracking the goal to the last frame drags the heel.
      const walkingSwing=step.starting?0:effort*(1-run)*(1-slow)*(1-pivot);
      const strike=.93+.055*run-.03*slow+.038*walkingSwing;
      if(u>=strike-.004*walkingSwing){
        step.landing??=goal.clone();
        step.yaw??=from+arc(landing-from)*mix;
        goal.copy(step.landing);
      }
      const brake=.12+.08*run;
      const plant=ease(clamp((u-strike+brake)/brake,0,1));
      leg.contact.copy(start).lerp(goal,swingMix+(1-swingMix)*plant);
      leg.heading=step.yaw??(from+arc(landing-from)*mix);
      const residual=movingFoot.reach-(swingMix-.5)*.61;
      leg.contact.addScaledVector(forward,.75*lift*effort*residual*(1-plant));
      // Remove the angle of the source foot's toe bone in flat stance.
      // Pitch the longer flight boot within the available sole clearance.
      const rear=legs[next];
      // Extra load lengthens support. Begin rolling before the hip runs
      // out of reach, while keeping the toe planted until actual release.
      const toe=ease(clamp((u-.39)/.57,0,1))*run;
      const previousRoll=rear.roll;
      rear.roll=clamp(supportFoot.pitch-.43,0,1.12)*toe;
      // Carry the pelvis forward over the planted toe as the knee opens.
      rear.roll+=run*(.16-.067*kitReach*heelStrike)*ease(clamp((u-.45)/.17,0,1))*(1-ease(clamp((u-.76)/.2,0,1)));
      rear.roll+=run*(.13-.055*kitReach*heelStrike)*ease(clamp((u-.73)/.17,0,1))*(1-ease(clamp((u-.9)/.1,0,1)));
      // In a settled run, use one heel lift timed to the actual
      // support interval. Keep the shorter corrections during pivots.
      // The earlier rise needs the ankle to roll before the trailing
      // leg reaches extension. Keep the toe at the same ground point.
      const advance=.011+.01*kitReach;
      const drive=1.12*ease(clamp((u-.54*release+advance)/(.46*release+.11),0,1));
      rear.roll+=heelStrike*(drive-rear.roll);
      // Roll onto the toe early if the trailing hip is outrunning the
      // captured stride. Measure from the footprint before its ankle roll.
      const trail=forward.dot(position)-forward.dot(rear.contact)+rocker(previousRoll);
      // Raise the heel progressively under braking. A hard plateau
      // reverses the knee velocity while the toe is still pinned.
      const assist=run*Math.tanh(4.2*(brace+Math.abs(lean)));
      // A flexed toe shortens the lever during a hard stop. Raise the
      // heel farther while the rear leg is still in a running stride.
      const leverage=.36+.31*ease(clamp((run-.22)/.24,0,1));
      const pushOff=leverage*assist*ease(clamp((trail-.26)/.13,0,1));
      // A cut can leave the hip outside the normal running path.
      // Raise the heel before the reach limit pulls the toe along.
      const turnOff=.4*Math.min(1,brace*5)*ease(clamp((trail-.28)/.20,0,1));
      // A hard cap stops ankle travel instantly while the toe is
      // loaded. Round the top of the roll as the pilot leans into a cut.
      const rawRoll=Math.hypot(rear.roll,pushOff,turnOff);
      const round=.32*ease(clamp(brace/.19,0,1));
      const excess=Math.max(0,rawRoll-(1.12-round));
      rear.roll=rawRoll>=1.12+round?1.12:round>0?rawRoll-excess*excess/(4*round):rawRoll;
      // Carry the second half of the heel rocker across the step
      // boundary. Use the angle that actually arrived, even in a turn.
      step.heel??=Math.min(0,previousRoll);
      const landingRoll=heelRocker(-u);
      rear.roll+=step.heel*(landingRoll+rollWalk*(1-ease(clamp(u/.165,0,1))-landingRoll));
      rear.roll+=.17*rollWalk*ease(clamp((u-.68)/.32,0,1));
      // Only the immediately following swing inherits the heel speed.
      if(u===1)releaseRate=clamp((rear.roll-previousRoll)/dt,0,12)*ease(clamp(brace/.35,0,1));
      // The loaded foot persists across ticks. Apply just the change in
      // rotation here so the toe never accumulates the same offset twice.
      rollAbout(rear,rocker(rear.roll)-rocker(previousRoll));
      const releaseMix=ease(clamp((u-release)/(1-release),0,1));
      const riseOff=Math.max(0,.092+clamp(supportFoot.lift,0,.35)-soleHeight(rear.roll));
      rear.contact.y=position.y+soleHeight(rear.roll)+run*releaseMix*riseOff;
      const envelope=ease(clamp((1-u)*6,0,1))*(run+(1-run)*ease(clamp(u*6,0,1)));
      // Round the upper pitch limit so the boot can unwind continuously
      // as the shin swings past vertical.
      const width=.32;
      const pitch=movingFoot.pitch-.38;
      const rounding=clamp((pitch-1.12+width)/(2*width),0,1);
      const limited=pitch<1.12+width?pitch-width*rounding**2:1.12;
      leg.roll=Math.max(-.29,limited)*envelope*effort;
      const scoop=heelStrike*ease(clamp((u-.67)/.19,0,1));
      leg.roll+=scoop*(-.09*heelRocker(1-u)-leg.roll);
      // Land heel first. Keep the toe raised across the step boundary
      // and let the new support roll down around the planted heel.
      leg.roll+=rollWalk*ease(clamp((u-.79)/.13,0,1))*(-.155-leg.roll);
      const sole=soleHeight(leg.roll);
      const clearance=Math.max(.092,sole,.092+movingFoot.lift*envelope*effort);
      leg.contact.y=position.y+clearance+lift*(.043*(1-effort)+.038*pivot);
      // Reconstruct the airborne leg from the captured hip and knee.
      // Fade back to the predicted footprint before heel strike.
      const runningArc=ease(clamp(u/.16,0,1))*(1-ease(clamp((u-.60)/.32,0,1)));
      const walkingArc=ease(clamp((u-.20)/.22,0,1))*(1-ease(clamp((u-.62)/.26,0,1)));
      const swingArc=effort*(1-pivot)*(runningArc*run+walkingArc*(1-run));
      if(swingArc>0){
        const thigh=movingFoot.thigh,shin=thigh-movingFoot.knee;
        const reach=.425*(Math.sin(thigh)+Math.sin(shin))+.022*(1-run);
        const ankle=leg.contact.clone().sub(position);
        leg.contact.addScaledVector(forward,swingArc*(reach-forward.dot(ankle)));
        const lateral=v(Math.cos(heading),0,-Math.sin(heading));
        const lane=leg.s*(.098+clamp(movingFoot.track,-.042,.04));
        leg.contact.addScaledVector(lateral,swingArc*(lane-lateral.dot(ankle)));
        const hipY=(touchdown+bounce.y)*run+(.857+.061*(.5-.5*Math.cos(u*tau)))*(1-run);
        const high=hipY-.425*(Math.cos(thigh)+Math.cos(shin));
        leg.contact.y+=swingArc*(position.y+Math.max(sole+.018,high)-leg.contact.y);
      }
      // Keep the heel clear until the swing has finished braking.
      const approach=ease(clamp((strike-u)/.12,0,1))*ease(clamp((u-.55)/.15,0,1));
      leg.contact.y=Math.max(leg.contact.y,position.y+sole+.027*approach*(1-run)*(1-.75*walkingSwing*ease(clamp((u-.7)/.13,0,1))));
      // Keep a descending heel above the ground until the horizontal
      // swing is finished. Follow the tread down as it rolls to flat.
      const heelDrop=.006*clamp((strike-u)/(.042-.017*rollWalk),0,1)*ease(clamp((u-.76)/.08,0,1));
      leg.contact.y=Math.max(leg.contact.y,position.y+sole+walkingSwing*heelDrop);
      // Guide the heel down to the shorter running footprint without
      // reaching with a straight knee before touchdown.
      const descent=ease(clamp((u-.51)/.20,0,1))*run;
      const ground=position.y+.092+.085*Math.sin(Math.PI*clamp((1-u)/.65,0,.5));
      leg.contact.y+=descent*(Math.max(position.y+sole,ground)-leg.contact.y);
      // Brake horizontal reach before dropping onto the heel. The
      // clearance above the rotating sole and its slope vanish together
      // so the knee does not reverse direction in a single tick.
      const close=heelStrike*ease(clamp((u-.66)/.2,0,1));
      leg.contact.y+=close*(position.y+sole+.36*(1-u)**2/(1.075-u)-leg.contact.y);
      const brakeReach=ease(clamp((u-.65)/.22,0,1))*ease(clamp((1-u)/.14,0,1));
      leg.contact.addScaledVector(forward,-heelStrike*(.032+.022*kitReach)*brakeReach);
      // Roll the heel down to the flat target footprint.
      if(leg.roll<0)rollAbout(leg,plant*rocker(leg.roll));
      // A walking boot rolls over its toe during the double support
      // period. Keep that point fixed as the ankle rises and moves ahead.
      const initialToe=Math.max(0,step.roll);
      const toeRoll=clamp(movingFoot.pitch-.48,0,.66)*effort
        +initialToe*(1-ease(clamp((u-.11)/.2,0,1)))*(1-run);
      // A stride that started in flight cannot push against the old
      // toe print when the player brakes midway through that stride.
      const grounded=1-ease(clamp((start.y-position.y-soleHeight(step.roll))/.045,0,1));
      const push=grounded*(effort+(1-effort)*careful)*(1-run)*(1-ease(clamp((u-.238)/.135,0,1)))*(1-pivot);
      if(push>0){
        const travel=rocker(toeRoll)-rocker(step.roll);
        const line=v(Math.sin(from+leg.s*.073),0,Math.cos(from+leg.s*.073));
        leg.roll+=(toeRoll-leg.roll)*push;
        // Turning the ankle before toe-off scrubs the planted tread.
        leg.heading+=arc(from-leg.heading)*push;
        leg.contact.x+=(start.x+line.x*travel-leg.contact.x)*push;
        leg.contact.z+=(start.z+line.z*travel-leg.contact.z)*push;
        const onToe=position.y+soleHeight(leg.roll);
        const toeClearance=.007*ease(clamp((u-.19)/.055,0,1))*push;
        leg.contact.y=onToe+toeClearance+(1-push)*Math.max(0,leg.contact.y-onToe);
      }
      // Keep the rear boot's pose through the exchange of support.
      const carry=ease(clamp(blend/.36,0,1));
      const follow=carry*(1-ease(clamp(u/.22,0,1)));
      if(follow>0){
        const pitch=leg.roll+(step.roll-leg.roll)*follow;
        const clearance=Math.max(0,start.y-position.y-soleHeight(step.roll));
        leg.contact.y=Math.max(leg.contact.y,position.y+soleHeight(pitch)+clearance*follow);
        leg.roll=pitch;
      }
      // A mixed walk/run can hand off a boot that's already pitched
      // and airborne. Carry the outgoing footprint into early swing.
      if(u<.20&&blend>0&&!step.starting){
        const keep=carry*(1-ease(u/.20));
        const travel=rocker(leg.roll)-rocker(step.roll);
        const yaw=from+leg.s*.073;
        leg.contact.x+=keep*(start.x+travel*Math.sin(yaw)-leg.contact.x);
        leg.contact.z+=keep*(start.z+travel*Math.cos(yaw)-leg.contact.z);
      }
      if(slow>0){
        // Rock about the rear toe and front heel while both soles bear
        // weight. Interpolate the two contact points only during swing.
        const leave=.16+.12*(1-effort);
        const t=clamp((u-leave)/(.9-leave),0,1);
        const lift=Math.sin(Math.PI*t);
        const advance=ease(clamp((t-.08)/.84,0,1));
        const push=initialToe+(.56*effort-initialToe)*ease(clamp(u/leave,0,1));
        const heel=-.16*effort*(1-ease(clamp((u-.9)/.1,0,1)));
        const pitch=push+(heel-push)*advance;
        const foot=start.clone().lerp(goal,advance);
        const yaw=from+arc(landing-from)*advance;
        const travel=rocker(push)+(rocker(heel)-rocker(push))*advance-(1-advance)*rocker(step.roll);
        foot.x+=Math.sin(yaw+leg.s*.073)*travel;
        foot.z+=Math.cos(yaw+leg.s*.073)*travel;
        foot.y=position.y+soleHeight(push)*(1-advance)+soleHeight(heel)*advance+.022*lift**1.6;
        leg.contact.lerp(foot,slow);
        leg.roll+=slow*(pitch-leg.roll);
        // Sole height is nonlinear in pitch. Recheck the blended angle.
        leg.contact.y=Math.max(leg.contact.y,position.y+soleHeight(leg.roll));
        leg.heading+=slow*arc(yaw-leg.heading);
        // The interpolated angles share a toe anchor. Rebuild that
        // anchor after blending because rocker travel is nonlinear.
        if(u<.26&&run<.01&&pivot<.01){
          const keep=1-ease(clamp((u-.19)/.07,0,1));
          const travel=rocker(leg.roll)-rocker(step.roll);
          leg.contact.x+=keep*(start.x+travel*Math.sin(from+leg.s*.073)-leg.contact.x);
          leg.contact.z+=keep*(start.z+travel*Math.cos(from+leg.s*.073)-leg.contact.z);
        }
        supportShift=-leg.s*slow*(.064-.037*effort)*Math.sin(Math.PI*(u-.08));
      }
      // Place the captured swing between the actual boot prints.
      // Keep the loaded toe pivot, then finish travel at heel strike.
      if(walkingSwing>0){
        const timing=1-.32*rollWalk*ease(clamp((strike-u)/.085,0,1));
        const progress=walkingTravel(u+(1-strike)*timing*ease(clamp((u-.50)/.405,0,1)));
        const line=start.clone().lerp(goal,progress);
        if(leg.roll<0)line.addScaledVector(v(Math.sin(leg.heading+leg.s*.073),0,
          Math.cos(leg.heading+leg.s*.073)),plant*rocker(leg.roll));
        const blend=walkingSwing*ease(clamp((u-.195)/.075,0,1));
        leg.contact.addScaledVector(forward,blend*forward.dot(line.sub(leg.contact)));
      }
      // Restore clearance if the slow-step blend lowered the heel
      // before the horizontal swing finished.
      if(walkingSwing>0&&u>.80){
        const gap=.005*walkingSwing*ease(clamp((strike-u)/.017,0,1))*ease(clamp((u-.8)/.06,0,1));
        leg.contact.y=Math.max(leg.contact.y,position.y+soleHeight(leg.roll)+gap);
      }
      if(step.starting){
        // With the boots side by side there is no trailing stride to
        // recover. Roll off the toe and swing directly to the predicted
        // footprint, then lower the heel around its contact point.
        const t=clamp((u-.12)/(strike-.12),0,1),advance=ease(t);
        const push=.25*ease(clamp(u/.24,0,1));
        const pitch=push*(1-advance)-.145*advance*(1-ease(clamp((u-strike)/(1-strike),0,1)));
        const travel=rocker(pitch);
        const yaw=from+arc(leg.heading-from)*advance;
        const foot=start.clone().lerp(goal,advance);
        foot.x+=Math.sin(yaw+leg.s*.073)*travel;
        foot.z+=Math.cos(yaw+leg.s*.073)*travel;
        foot.y=position.y+soleHeight(pitch)+(.045+.035*run)*Math.sin(Math.PI*t)**2;
        const direct=1-ease(clamp(pivot/.65,0,1));
        leg.contact.lerp(foot,direct);
        leg.roll+=direct*(pitch-leg.roll);
        leg.heading+=direct*arc(yaw-leg.heading);
        leg.contact.y=Math.max(leg.contact.y,position.y+soleHeight(leg.roll));
        supportShift=-leg.s*.034*(1-Math.abs(stance))*direct*Math.sin(Math.PI*u)**2;
      }
      // A pivot can end mid push-off. Continue the departing boot
      // around its toe, matching the outgoing angular velocity and
      // blending back to the free swing with zero terminal slope.
      if(u<.26&&step.releaseRate&&!step.starting){
        step.elapsed+=dt;
        const t=u/.26;
        const pitch=Math.min(1.12,step.roll+step.releaseRate*step.elapsed);
        const travel=rocker(pitch)-rocker(step.roll);
        const yaw=from+leg.s*.073;
        const keep=(1-ease(t))*ease(clamp(step.releaseRate/2,0,1));
        leg.contact.x+=keep*(start.x+travel*Math.sin(yaw)-leg.contact.x);
        leg.contact.z+=keep*(start.z+travel*Math.cos(yaw)-leg.contact.z);
        const air=Math.max(0,leg.contact.y-position.y-soleHeight(leg.roll));
        leg.roll+=keep*(pitch-leg.roll);
        leg.contact.y=position.y+soleHeight(leg.roll)+Math.max(0,start.y-position.y-soleHeight(step.roll))*keep
          +air*(1-keep);
      }
      if(u===1)step=null;
    }
    // A sharp cut can put the old footprint ahead of the knee in
    // boot coordinates. Then rolling over the toe carries the ankle
    // away from the hip. Unload it early and carry the new footprint
    // into the next swing so the knee never snaps back at handoff.
    if(run>.5){
      const rear=legs[next],a=rear.contact;
      const d=offset(rear,heading).add(position).sub(a);
      const yaw=rear.heading+rear.s*.073;
      const reach=Math.hypot(d.x,d.z);
      const trail=d.x*Math.sin(yaw)+d.z*Math.cos(yaw);
      const wrongWay=ease(clamp((reach-trail-.08)/.21,0,1));
      const lift=ease(clamp((reach-.26)/.14,0,1))*wrongWay*ease(2*run-1);
      if(lift>0){
        const travel=lift*Math.min(5.8*dt,reach-.26);
        a.x+=d.x*travel/reach;
        a.z+=d.z*travel/reach;
        a.y+=.035*lift;
      }
    }
    // When changing direction faster than a foot can lift, pivot the sole
    // into reach instead of collapsing the knee or stretching the lower leg.
    for(const leg of legs){
      const hip=offset(leg,heading).add(position);
      const d=leg.contact.clone().sub(hip);d.y=0;
      const reach=.406+clamp(leg.contact.y-hip.y,0,.096+.078*run);
      if(d.length()>reach)leg.contact.addScaledVector(d,reach/d.length()-1);
    }
    curves??=reference(phase,run,slowBody);
    const [left,right]=curves;
    const span=legs[1].contact.clone().sub(legs[0].contact);
    const reach=span.x*Math.sin(heading)+span.z*Math.cos(heading);
    const separation=clamp(reach/.61,-1,1)*effort;
    const load=clamp(-span.y/(.105+.25*run),-1,1)*effort;
    const [swing,weight,shoulders,armBeat]=memory.advance(dt,2*duration,separation,load,effort);
    // Subtract the moving mass of the limbs, pack, boots and helmet
    // from the centre-of-mass path before solving the suit's hip joints.
    const massY=carried(left.bodyY+right.bodyY,left.kitY+right.kitY)*.5;
    const massX=carried(right.bodyX-left.bodyX,right.kitX-left.kitX)*.5;
    const massZ=carried(left.bodyZ+right.bodyZ,left.kitZ+right.kitZ)*.5;
    balance+=(supportShift-balance)*(1-Math.exp(-dt*19));
    // The capture already includes the unloaded runner's mass transfer.
    // Only the additional equipment offset belongs on top of this path.
    let path=0,shoulderPath=0,surge=0,back=0,compressionShift=0;
    if(run>0){
      const a=tau*phase,c=Math.cos(a),s=Math.sin(a),c3=Math.cos(3*a),s3=Math.sin(3*a);
      const lateral=row=>row[0]*c+row[1]*s+row[2]*c3+row[3]*s3;
      path=lateral(runSway.pelvis);
      shoulderPath=lateral(runSway.shoulders);
      const c2=Math.cos(2*a),s2=Math.sin(2*a),c4=Math.cos(4*a),s4=Math.sin(4*a);
      const forward=row=>row[0]*c2+row[1]*s2+row[2]*c4+row[3]*s4;
      // Both feet brake and drive in the same direction. Use the even
      // modes and subtract the body correction already in the capture.
      const hip=forward(runSway.pelvisForward);
      surge=run*(1-brace)*(hip+.5*(left.bodyZ+right.bodyZ)-jog.bodyZ[0]);
      back=forward(runSway.shouldersForward)-hip;
      // Match the dominant vertical mode of the recorded hip path.
      // The 2 mm offset preserves knee flexion at heel strike. Fade
      // back to the longer support orbit as the equipment gets heavier.
      compressionShift=run*(1-brace)*(1-kitReach)*(.002-.0036*c2-.0068*s2);
    }
    const walkingShift=.038*weight-massX*effort;
    const runningShift=path+.5*(right.bodyX-left.bodyX)-massX;
    const shift=balance+walkingShift+run*(runningShift-walkingShift)
      +.265*corner+.027*bankDrive+.054*stance+.009*look+.007*radio+.005*Math.sin(time*1.18)*(1-effort);
    const rise=.5*(left.height+right.height);
    const vault=.5-.5*Math.cos(phase*2*tau);
    // Share weight over both rocking soles without crouching between steps.
    const walkingHeight=.024*(1-vault)*rollWalk+.934+.002*idle+effort*(.25*rise-.077+.061*vault-massY);
    // The spring predicts total mass motion. The hip marker reaches its
    // low point earlier. Match the two means using average support force
    // k * sag = m * g, retaining more of the spring under heavier gear.
    const sag=orbit.mass*gravity/orbit.stiffness;
    const hipOrbit=bounce.y-massY;
    const captureWeight=(.55-.32*orbit.load)*run*(1-brace);
    const heelRise=.0065*run*(1-brace)*(1-kitReach)*(.5+.5*Math.cos(2*tau*phase));
    const runningHeight=touchdown+heelRise+hipOrbit+captureWeight*(rise-sag+.016-hipOrbit)+compressionShift;
    // Load both knees progressively as the turn tightens into a pivot.
    brace+=(pivot-brace)*smooth;
    const height=walkingHeight+run*(runningHeight-walkingHeight)-blend*.012
      -.016*Math.abs(lean)-.025*lean**2*run-(.022+.019*run+.05*brace*(1-.65*effort))*brace-.009*Math.abs(stance);
    // The source left hip is on +X. Our left hip is on -X. Reflect
    // rotations about Y and Z exactly once, keeping pitch unchanged.
    // At steady speed the fit already includes the counter-rotation.
    const lateralAngle=key=>.5*(right[key]-left[key])*effort;
    const transient=clamp(1-effort+pivot+Math.abs(lean),0,1);
    const yaw=lateralAngle("hipYaw")-.04*swing*transient+.061*stance;
    const bank=-.22*corner+lateralAngle("hipRoll")+.014*weight*transient+.092*stance;
    const twist=(.73+.08*run)*lateralAngle("chestYaw")+.045*shoulders*transient;
    const roll=lateralAngle("chestRoll")-.018*weight*transient;
    waist.position.set(shift,height,surge-clamp(massZ+.021-.010*run,-.032,.032)*effort).applyAxisAngle(up,heading);
    waist.rotation.set(.033*effort,heading+yaw,bank,"YXZ");
    // Maintain two lanes through a pivot. Give the stepping leg priority
    // for the correction so the loaded boot can stay where it landed.
    const side=v(Math.cos(heading),0,-Math.sin(heading));
    let spanX=side.dot(legs[1].contact)-side.dot(legs[0].contact);
    // A long stride magnifies even a small difference between the
    // direction of travel and the pelvis. Keep the legs ordered in both.
    const stagger=Math.abs(reach);
    const hipGap=(.094+reach*Math.sin(yaw))/Math.cos(yaw);
    // Keep the minimum anatomical separation. Ask for the wider lane
    // only once a walking boot is free to move sideways.
    const stepping=legs[1-next];
    const clearance=stepping.contact.y-position.y-soleHeight(stepping.roll);
    const widen=Math.max(run,pivot,ease(clamp((clearance-.001)/.018,0,1)));
    const lane=.16-.044*effort*(1-pivot)*ease(clamp((stagger-.12)/.24,0,1));
    const gap=hipGap+widen*Math.max(0,lane-hipGap);
    // During the flight phase of a cut, clear the lane the descending
    // heel will occupy at touchdown. The other boot is already free,
    // so move it across before displacing the next supporting footprint.
    const trailing=legs[next];
    const air=trailing.contact.y-position.y-soleHeight(trailing.roll);
    if(air>.002&&pivot>.02&&step&&step.age>step.duration*.55){
      const lead=clamp(step.duration-step.age,0,.085);
      const bearing=heading+clamp(aim+anticipate,-6.4*lead,6.4*lead);
      const across=v(Math.cos(bearing),0,-Math.sin(bearing));
      const spanAhead=across.dot(legs[1].contact)-across.dot(legs[0].contact);
      const room=ease(clamp((air-.002)/.03,0,1))*ease(clamp((pivot-.02)/.27,0,1));
      const transfer=ease(clamp((step.age/step.duration-.55)/.21,0,1));
      const travel=clamp(gap-spanAhead,0,3.6*dt)*room*transfer;
      trailing.contact.addScaledVector(across,trailing.s*travel);
      spanX+=travel*side.dot(across);
    }
    // Once the other boot yields, the descending heel must not
    // reclaim the whole lateral correction in one tick. Keep the
    // last corrected point in world space, limit the return speed
    // and leave the anatomical separation constraint in charge.
    const floor=activeStep?.outside;
    if(floor){
      const remaining=activeStep.duration-activeStep.age;
      const maxTravel=dt*2.65*ease(clamp(remaining/.034,0,1));
      const limit=Math.min(.178,stepping.s*(side.dot(floor)-side.dot(position))-maxTravel);
      const d=side.dot(position)+stepping.s*limit-side.dot(stepping.contact);
      if(stepping.s*d>0){
        stepping.contact.addScaledVector(side,d);
        spanX+=stepping.s*d;
        floor.copy(stepping.contact);
      }
    }
    if(spanX<gap){
      const swing=legs[1-next],support=legs[next];
      const room=.28-swing.s*(side.dot(swing.contact)-side.dot(position));
      // Once the trailing toe is clear, move the unloaded boot out
      // of the descending heel's path. Limit sideways motion in m/s.
      const free=ease(clamp((support.contact.y-position.y-soleHeight(support.roll))/.025,0,1));
      const landing=1-ease(clamp((swing.contact.y-position.y-soleHeight(swing.roll)-.004)/.05,0,1));
      const yieldRoom=Math.min(gap-spanX,2.88*dt*free*landing);
      const correction=clamp(room,0,gap-spanX-yieldRoom);
      swing.contact.addScaledVector(side,swing.s*correction);
      // The swing pose is rebuilt every tick. Preserve the corrected
      // footprint so the heel never slides back when support changes.
      if(step?.landing)step.landing.addScaledVector(side,swing.s*correction);
      support.contact.addScaledVector(side,support.s*(gap-spanX-correction));
      if(activeStep&&air>.002&&pivot>.05&&activeStep.age>.80*activeStep.duration&&correction>.03)
        (activeStep.outside??=v()).copy(swing.contact);
    }
    const hips=legs.map(leg=>v(leg.s*.098,0,0).applyQuaternion(waist.quaternion).add(waist.position));
    const ankles=legs.map(leg=>leg.contact.clone().sub(position));
    // The trailing foot changes from support to swing halfway through
    // recovery. Follow one phase per leg across that change, starting
    // only after toe-off and handing back to the planned landing.
    if(run>.5){
      const through=v(Math.sin(heading),0,Math.cos(heading));
      for(let i=0;i<2;i++){
        const cycle=(phase+i*.5)%1;
        const leg=legs[i],ankle=ankles[i],start=leg.takeoff;
        // Record the final two planted poses in the travel frame.
        // Do not carry a release across a stop, cut or skipped stance.
        if(cycle<=release*.5){
          const z=through.dot(ankle),interval=cycle-start.phase;
          start.ready=interval>1e-6&&interval<.025&&run>.8&&brace<.15;
          if(start.ready){
            start.dy=(ankle.y-start.y)/interval;
            start.dz=(z-start.z)/interval;
          }
          start.phase=cycle;start.y=ankle.y;start.z=z;
        }else if(cycle>=join||brace>=.15){
          start.ready=false;
        }
        const follow=ease(clamp((cycle-release*.5)/.115,0,1))*(1-ease(clamp((cycle-.68)/.16,0,1)))
          *ease(2*run-1)*(1-brace);
        if(!follow)continue;
        const pose=curves[i];
        // The vest reduces knee flexion near peak recovery. Leave the
        // measured thigh angle intact and rebuild the two links together.
        const thigh=pose.thigh,shin=swingShin(pose,cycle);
        const reach=.425*(Math.sin(thigh)+Math.sin(shin));
        const lift=hips[i].y-.425*(Math.cos(thigh)+Math.cos(shin));
        const a=ankles[i];
        a.addScaledVector(through,follow*(reach-through.dot(a)));
        a.y+=follow*(Math.max(soleHeight(legs[i].roll)+.018,lift)-a.y);
        // A cubic Hermite segment preserves the release velocity in
        // both axes. The fitted endpoint follows the moving hip.
        if(start.ready&&cycle>start.phase&&start.phase>release*.5-.025){
          const span=join-start.phase,t=(cycle-start.phase)/span;
          const {point,tangent}=swingEnd[i];
          const path=(p,q,dp,dq)=>p+(q-p)*ease(t)+span*t*(1-t)*((1-t)*dp-t*dq);
          const z=path(start.z,point.z,start.dz,tangent.z);
          const y=path(start.y,hips[i].y+point.y,start.dy,tangent.y);
          const blend=ease(clamp((run-.8)/.2,0,1))*(1-ease(clamp(brace/.15,0,1)));
          a.addScaledVector(through,blend*(z-through.dot(a)));
          a.y+=blend*(Math.max(soleHeight(leg.roll),y)-a.y);
        }
      }
    }
    if(run<=.5)for(const leg of legs){
      leg.takeoff.phase=-1;
      leg.takeoff.ready=false;
    }
    // During recovery flex the knee before the pelvis has to follow
    // a falling boot. Use sole clearance to leave planted feet untouched.
    for(let i=0;i<2;i++){
      const d=hips[i].clone().sub(ankles[i]);
      const gap=ankles[i].y-soleHeight(legs[i].roll);
      const cycle=(phase+i*.5)%1;
      // Let the shin extend through the last part of the swing
      // without engaging the shorter recovery limit just before contact.
      const length=.836+.009*run*(1-brace)*ease(clamp((cycle-.84)/.09,0,1));
      const bound=Math.sqrt(Math.max(0,length**2-d.x*d.x-d.z*d.z));
      ankles[i].y+=Math.max(0,d.y-bound)*ease(clamp(gap/.014,0,1));
    }
    // Track the orbit velocity through abrupt speed changes. A short
    // correction pays back any lag. Never drive a planted leg past reach.
    let limit=Infinity;
    for(let i=0;i<2;i++){
      const d=hips[i].clone().sub(ankles[i]);
      limit=Math.min(limit,height-d.y+Math.sqrt(Math.max(0,.847**2-d.x*d.x-d.z*d.z)));
    }
    const last=previousHeight??height;
    const orbitStart=lastOrbit??height;
    const rate=(height-orbitStart)/Math.max(dt,1e-6)+32*(orbitStart-last);
    verticalRate+=clamp(rate-verticalRate,-28*dt,28*dt);
    // The walking vault has no flight phase. Return
    // height control to that path as the final running step ends.
    const running=ease(clamp(run/.04,0,1));
    const nextHeight=height+running*(last+verticalRate*dt-height);
    const target=Math.min(limit,last+.93*dt,nextHeight);
    // A reach projection is a position correction, not a downward
    // impulse. Retain the integrated velocity through the release.
    if(dt>0)verticalRate=(Math.min(last+.93*dt,nextHeight)-last)/dt;
    lastOrbit=height;
    previousHeight=waist.position.y=target;
    const sink=height-target;
    // Reconstruct the two spine segments independently. Use deviations
    // from the captured means so the upright rest pose fits the harness.
    const tilt=(key)=>effort*((left[key]+right[key])*.5-walk[key][0]*(1-run)-jog[key][0]*run);
    const expansion=idle*(.003+.006*exertion);
    ribs.position.y=.155+expansion;
    // The harness follows the rib cage. Its contents lag vertically
    // under load. Integrate the damped response in absolute coordinates
    // then bound travel relative to the straps, including on a hard stop.
    const anchor=target+ribs.position.y;
    packHeight??=anchor;
    const frequency=46;
    const offsetY=packHeight-anchor;
    const impulseY=packSpeed+frequency*offsetY;
    const decayY=Math.exp(-frequency*dt);
    packHeight=anchor+(offsetY+impulseY*dt)*decayY;
    packSpeed=(packSpeed-frequency*impulseY*dt)*decayY;
    pack.position.y=.05+.011*Math.tanh((packHeight-anchor)/.029);
    const recovering=exertion*(1-effort);
    const breathing=.085*recovering-(.012+.023*exertion)*idle*(1-.72*effort);
    const lowNod=tilt("lowPitch");
    const lowRoll=-.8*corner+lateralAngle("lowRoll")-.065*bankDrive-.014*look+.019*stance;
    const compression=bounce.force/(orbit.mass*gravity);
    const highNod=tilt("highPitch")+run*.014*(compression-1);
    // Preserve the bend between spine segments while matching the
    // measured change in forward distance between shoulders and hips.
    // Keep the captured mean pitch as well as the oscillation. Adding
    // a separate running lean to both links put the entire arm orbit
    // ahead of the hips. Keep the extra hinge for launches and cuts.
    const cruise=run*(1-brace)*(1-clamp(lean,0,1));
    const basePitch=(.155*.165+.175*.225)/.33;
    const align=run*(1-brace)*(back-.155*lowNod-.175*highNod)/.33
      +cruise*(jog.lean[0]+.21*orbit.load-basePitch);
    // Fold at the hips when both knees load for the pivot. As the
    // legs extend, hand the forward bend back to the running stride.
    const hinge=.145*brace*brace;
    const lowPitch=hinge+.015+effort*(.03+.12*run)+lowNod+align+.084*lean;
    const pitch=hinge+.04+effort*(.055+.13*run)+run*.14*orbit.load+highNod+align+.105*lean+breathing;
    const highRoll=-corner+.85*roll+.15*lateralAngle("highRoll")-(.09+.1*run)*bankDrive+.048*radio-.053*stance;
    // Follow the intended bearing in world space. Keep the state relative
    // to the pelvis so crossing north never selects a different turn.
    const gazeFrequency=18;
    const targetYaw=clamp(aim+anticipate+remaining-change,-.98,.98);
    const deltaYaw=gaze-change-targetYaw;
    const gazeImpulse=gazeRate+gazeFrequency*deltaYaw;
    const gazeDecay=Math.exp(-gazeFrequency*dt);
    gaze=targetYaw+(deltaYaw+gazeImpulse*dt)*gazeDecay;
    gazeRate=(gazeRate-gazeFrequency*gazeImpulse*dt)*gazeDecay;
    // Keep the angular momentum of the loaded torso when the control
    // heading changes. Integrate a critically damped spring in the new
    // pelvis frame. Leave the captured stride twist on top of it.
    const omega=38,decay=Math.exp(-omega*dt);
    const bearingError=aim+anticipate+remaining-change;
    recovery.advance(dt,speed,run,bearingError);
    const lead=.24*turn+.4*gaze+recovery.shoulderLead(bearingError,change,omega*dt);
    const error=steeringYaw-change-lead;
    const impulse=yawRate+omega*error;
    steeringYaw=lead+(error+impulse*dt)*decay;
    yawRate=(yawRate-omega*impulse*dt)*decay;
    const twistTarget=twist-yaw+steeringYaw+.18*look-.115*radio;
    lumbar.rotation.set(lowPitch,.37*twistTarget,lowRoll-bank,"YXZ");
    ribs.rotation.set(pitch-lowPitch,.63*twistTarget,highRoll-lowRoll,"YXZ");
    // Project the shoulder midpoint into the direction across the stride.
    // Bend the lumbar segment and counter-rotate the ribs so the shoulders
    // keep their recorded bank. Yield to steering when entering a cut.
    if(run>0){
      const shoulder=v(0,.175,0).applyQuaternion(ribs.quaternion);
      shoulder.y+=ribs.position.y;
      shoulder.applyQuaternion(lumbar.quaternion);
      shoulder.y+=.111;
      shoulder.applyQuaternion(waist.quaternion);
      const sideShift=shoulder.x*Math.cos(heading)-shoulder.z*Math.sin(heading);
      const correction=.016*Math.tanh((shoulderPath-path+.315*corner-sideShift)/.016)*run*(1-brace);
      lumbar.rotation.z-=correction/.155;
      ribs.rotation.z+=correction/.155;
    }
    settleVest(position,dt);
    // The neck counter-rotates against the ribs to steady the helmet.
    const neckPitch=tilt("neckPitch")-pitch;
    const neckRoll=-.29*corner+lateralAngle("neckRoll")-highRoll;
    head.position.set(-.094*neckRoll,.463-.047*(neckRoll**2+neckPitch**2),.01+.094*neckPitch);
    head.rotation.set(neckPitch+.017*Math.sin(time*1.37)+nod+.11*radio,
      -.83*twist+gaze-steeringYaw+.78*look+.13*radio,.82*neckRoll+.022*idle-.18*radio,"YXZ");
    // Pitch on a banked shoulder also rotates the sightline in yaw.
    // Correct the horizontal bearing around world up in the neck frame.
    if(Math.abs(corner)>.0001){
      const torso=waist.quaternion.clone().multiply(lumbar.quaternion).multiply(ribs.quaternion);
      const sight=v(0,0,1).applyQuaternion(head.quaternion).applyQuaternion(torso);
      const drift=arc(heading+gaze+.96*look-Math.atan2(sight.x,sight.z));
      const axis=up.clone().applyQuaternion(torso.invert());
      const gain=.7*corner**2/(.012+corner**2);
      head.quaternion.premultiply(torso.setFromAxisAngle(axis,gain*drift));
    }
    // Look ahead by the response time of the shoulder so the hands stay
    // opposite the advancing knee during steady motion.
    // The forearm fit measures lateral motion in the stride frame.
    // Express that axis in the shoulder frame before solving the elbow.
    const runningArms=run*(1-brace)*(1-radio);
    // Carry the shoulder bearing through a cut. The input heading can
    // change a tick before the upper body has begun to turn.
    const acrossChest=side.clone().applyAxisAngle(up,steeringYaw).applyQuaternion(waist.quaternion.clone()
      .multiply(lumbar.quaternion).multiply(ribs.quaternion).invert());
    // Measured at the rendered joints, the loaded swing lags the fit
    // while forearm adduction leads it. Preserve walking timing and
    // fade the separate phase leads out during cuts and gestures.
    const mix=.5-.5*Math.cos(breath),period=2*duration;
    const armCycle=armPose(phase+(.038+.014*runningArms)/period,run,mix,slowBody,swingKeys);
    const lateralCycle=armPose(phase+(.038-.013*runningArms)/period,run,mix,slowBody,lateralKeys);
    for(let i=0;i<2;i++){
      const leg=legs[i],{arm,elbow}=arms[i],pose=armCycle[i];
      const drive=leg.s*armBeat;
      const [sweep,spread,bend,across]=recovery.apply(i,dt,
        .13+effort*(pose.arm-pitch-.13-.033*run)+.043*drive+.018*idle,
        .139+effort*(.024+.66*pose.spread-.074*runningArms),
        .32+effort*(pose.elbow-.32)-.024*drive,
        .03+effort*(lateralCycle[i].forearm-.03),pitch);
      const carriage=clamp((bend-.5)/1.1,0,1);
      arms[i].carriage=carriage;
      const free=i===1?1-radio:1;
      // Let the shoulder drop into the headset reach to clear the sleeve.
      arm.position.y=.355-.014*(1-free)+free*(.55*expansion+.012*carriage+.028*(spread-.14));
      arm.position.z=free*clamp((.13-sweep)*.042,-.022,.022);
      clavicles[i].position.set(0,arm.position.y-.18,arm.position.z);
      // Rotate the upper arm about its long axis to steer the forearm.
      // The bend is a hinge. In XZY order the outward component of the
      // lower arm is sin(spread)cos(bend) - cos(spread)sin(bend)sin(twist).
      // Keep a glove outside the vest until the wrist swings forward.
      const forward=Math.sin(bend-sweep);
      const drift=leg.s*(acrossChest.z*forward-acrossChest.y*Math.cos(bend-sweep));
      const travel=arm.position.z-.292*Math.cos(spread)*Math.sin(sweep)+.291*forward;
      const clear=ease(clamp((travel-.142)/.186,0,1));
      // Open the return path before the knuckles reach the pouch.
      // The right forearm needs more room on the way back. Let the
      // glove come in again once it passes the front edge of the vest.
      const rear=ease(clamp((.213-travel)/.155,0,1));
      const inward=(i===1?.061:.205)*clear-.072*(1-clear)-(i===1?.122:.025)*rear;
      const limit=-.082-.17*carriage-Math.sin(spread);
      const out=Math.max(Math.sin(across)-runningArms*(.88*drift+inward),limit);
      const twist=Math.asin(clamp((Math.sin(spread)*Math.cos(bend)-out)/
        Math.max(.15,Math.cos(spread)*Math.sin(bend)),-.65,.65));
      arm.rotation.set(sweep,-leg.s*twist,leg.s*spread,"XZY");
      elbow.rotation.set(-bend,0,0);
      if(i===0&&timer>.0001){
        const target=v(-.142-.078*(1-timer),.28+.006*idle,.383);
        reachWrist(arms[i],target,v(-.65,-1,.25),timer);
      }
      if(i===1 && radio>0)checkRadio(arms[i],head,radio);
      hips[i].y-=sink;
      // Only change boot orientation once the entire tread clears the
      // ground for every pitch. Keep the contact planner independent.
      const cycle=(phase+.5*i)%1;
      const air=ease(clamp((ankles[i].y-.218)/.08,0,1));
      const recoveryMix=air*run*(1-brace)*ease(clamp((cycle-.32)/.18,0,1))*(1-ease(clamp((cycle-.66)/.15,0,1)));
      solve(leg,hips[i],ankles[i],heading,leg.roll,leg.heading,curves[i],recoveryMix);
      leg.cuffMotion.advance(leg.shin,position,dt);
    }
    root.position.copy(position);
    for(let i=0;i<2;i++)arms[i].carry(arms[i].elbow,dt,i===1?radio:0);
  }

  // Only fractional display times need a pose pair. Keep the solved
  // transforms intact for the next physics tick. Blending local joint
  // rotations preserves link lengths and keeps the equipment attached.
  let pair,showingBlend=false,fromHeading;
  function remember(){
    fromHeading=heading;
    if(!pair){
      pair=[];
      root.traverse(node=>pair.push({node,from:node.position.clone(),to:node.position.clone(),
        start:node.quaternion.clone(),end:node.quaternion.clone()}));
    }
    for(const b of pair){
      b.from.copy(b.node.position);
      b.start.copy(b.node.quaternion);
    }
  }
  function show(alpha){
    for(const b of pair){
      b.node.position.lerpVectors(b.from,b.to,alpha);
      b.node.quaternion.slerpQuaternions(b.start,b.end,alpha);
    }
    // Hip and ankle are independent in root space. Reconstruct the
    // knee at display time so blending never shortens a shin or pushes
    // the curved tread through the runway. Leave the physics state alone.
    const facing=fromHeading+arc(heading-fromHeading)*alpha;
    for(const leg of legs){
      const ankle=leg.boot.position;
      const {x:roll,y:yaw}=leg.boot.rotation;
      ankle.y=Math.max(ankle.y,soleHeight(roll));
      solve(leg,leg.thigh.position,ankle,facing,roll,yaw-leg.s*.073);
    }
    showingBlend=true;
  }
  function updateHose(dt,publish,alpha){
    const mask=v(0,-.012,.174).applyQuaternion(head.quaternion).add(head.position);
    // The hose socket sits on the lower webbing at lumbar height.
    const inverse=ribs.quaternion.clone().invert();
    const socket=v(.136,.106-ribs.position.y,.165).applyQuaternion(inverse).addScaledVector(up,.18);
    // Keep the free loop inboard of the advancing glove.
    const guide=v(.122-.095*run,.05-ribs.position.y,.312).applyQuaternion(inverse).addScaledVector(up,.18);
    hose(mask,guide,socket,dt,-.064*turn+.021*effort*Math.sin(phase*tau),publish,alpha,arms[1]);
  }
  return function advance(position,dt,facing,anticipate=0,publish=true,alpha=1){
    if(dt===0&&previous){
      if(showingBlend){
        show(alpha);
        for(const deform of panels)deform();
        updateHose(0,true,alpha);
      }
      return phase;
    }
    if(showingBlend){
      for(const b of pair){
        b.node.position.copy(b.to);
        b.node.quaternion.copy(b.end);
      }
      showingBlend=false;
    }
    const blend=publish&&alpha<1&&previous!=null;
    if(blend)remember();
    if(!previous && facing!=null)heading=facing;
    const source=previous?.clone()??position;
    const n=Math.max(1,Math.ceil(dt*120-1e-9));
    const start=heading;
    for(let i=1;i<=n;i++){
      const target=facing==null?null:start+arc(facing-start)*i/n;
      // The input bearing belongs to the end of the render frame.
      // Aim at it throughout all simulation ticks of a slow frame.
      const remaining=facing==null?0:arc(facing-target);
      tick(source.clone().lerp(position,i/n),dt/n,target,anticipate,remaining);
    }
    for(let i=0;i<2;i++){
      const gesture=i===1?radio:0;
      arms[i].curl(arms[i].carriage,arms[i].arm.rotation.x*(1-gesture),gesture,dt,arms[i].contact);
      if(i===0)arms[i].radius.rotation.y+=1.27*ease(clamp((timer-.17)/.83,0,1));
      clearPocket(arms[i],legs[i],dt);
    }
    if(blend){
      updateHose(dt,false,1);
      for(const b of pair){
        b.to.copy(b.node.position);
        b.end.copy(b.node.quaternion);
      }
      show(alpha);
    }
    if(publish)for(const deform of panels)deform();
    updateHose(blend?0:dt,publish,blend?alpha:1);
    return phase;
  };
}
