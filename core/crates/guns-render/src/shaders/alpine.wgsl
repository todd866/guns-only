struct View { vp:mat4x4<f32>, eye:vec4<f32>, finish:vec4<f32>, palms:array<vec4f,4> }
@group(0) @binding(0) var<uniform> view:View;
@group(0) @binding(1) var shade:texture_depth_2d;
@group(0) @binding(2) var pcf:sampler_comparison;
@group(0) @binding(3) var ridge_map:texture_2d<f32>;
@group(0) @binding(4) var ridge_filter:sampler;
@group(0) @binding(5) var canopy_map:texture_2d<f32>;
const powder_shadow=vec3(.296,.478,.756);
const sun=vec3(-0.844,0.435,0.314);
// A lower winter sun only on the training range. Build each basis from
// constants so rounding of the other worlds' shadow texels stays unchanged.
const winter_sun=vec3(-.93159,.26044,.29049);
fn light_space(p:vec3<f32>)->vec3<f32> {
    let winter=view.eye.w== -4.;
    let right=normalize(cross(vec3(0.,1.,0.),sun));
    let up=cross(sun,right);
    let side=normalize(cross(vec3(0.,1.,0.),winter_sun));
    let high=cross(winter_sun,side);
    let x=select(right,side,winter);
    let y=select(up,high,winter);
    let light=select(sun,winter_sun,winter);
    let eye=view.eye.xyz;
    let xy=vec2(dot(p,x),dot(p,y));
    let centre=round(vec2(dot(eye,x),dot(eye,y))*32.)/32.;
    return vec3((xy-centre)/16.,.5-dot(p-eye,light)/128.);
}
@vertex fn shadow_vs(@location(0) p:vec3<f32>)->@builtin(position) vec4<f32>{
    return vec4(light_space(p),1.);
}
fn occlusion(p:vec3<f32>,n:vec3<f32>,fitted:bool)->f32 {
    // The ground's bias can put the receiver outside an entire glove.
    // Keep the footprint small on the rider while retaining four taps.
    let l=light_space(p+n*select(.032,.016,fitted));
    let uv=l.xy*vec2(.5,-.5)+.5;
    let fringe=max(abs(l.x),abs(l.y));
    if fringe>1. || l.z<0. || l.z>1. {return 0.;}
    let z=l.z-select(.00023,.000115,fitted);
    let a=select(vec2(.00062,.00032),vec2(.00034,.00018),fitted);
    let b=vec2(-a.y,a.x);
    let lit=textureSampleCompareLevel(shade,pcf,uv+a,z)+textureSampleCompareLevel(shade,pcf,uv-a,z)
           +textureSampleCompareLevel(shade,pcf,uv+b,z)+textureSampleCompareLevel(shade,pcf,uv-b,z);
    return (1.-lit*.25)*(1.-smoothstep(.66,.98,fringe));
}
struct Sample {
    @builtin(position) clip:vec4<f32>,
    // Leave position at the pixel centre for derivatives. Read material
    // signs and normals inside the primitive, even on a sliver of a tree.
    @location(0) p:vec3<f32>,
    @location(1) @interpolate(perspective,centroid) n:vec3<f32>,
    @location(2) @interpolate(perspective,centroid) rgb:vec3<f32>,
    // Zero trail distance can round slightly negative. Never classify
    // the sky from an interpolated distance on a partially covered pixel.
    @location(3) @interpolate(flat) material:u32
}
@vertex fn vs(@location(0) p:vec3<f32>, @location(1) n:vec3<f32>, @location(2) rgb:vec3<f32>)->Sample {
    // Colours carry no tags on the moon and beyond: a bright plume there is only bright.
    if view.eye.w<0. {return Sample(view.vp*vec4(p-view.eye.xyz,1.),p,n,rgb,select(0u,1u,rgb.r<0.));}
    if rgb.g>=8. && rgb.b>=0. {
        // A flat 24-bit dye over the low byte of fabric tags. Pass the two
        // pattern coordinates through the unused colour interpolant.
        let cut=(u32(rgb.r)<<8u)|u32(rgb.g);
        // Preserve sub-millimetre differences across a fold. At world
        // coordinates a few kilometres out the interpolation loses them.
        let local=p-view.eye.xyz;
        let u=fract(rgb.g)*2.;
        // The top has rows of left edge, optional centre and right edge.
        // Interpolate their span separately from the printed artwork.
        let kind=cut & 255u;
        let span=select(0.,.5+.5*sign(u-.5),kind==17u || kind==18u);
        return Sample(view.vp*vec4(local,1.),local,n,vec3(u,rgb.b,span),cut);
    }
    if rgb.g>=2. && rgb.g<3.5 && rgb.b>=0. {
        return Sample(view.vp*vec4(p-view.eye.xyz,1.),p,n,rgb-vec3(0.,2.,0.),5u);
    }
    if rgb.g>3.5 && rgb.b>=0. {
        let hard=rgb.g>5.5;
        let dye=rgb-vec3(0.,select(4.,6.,hard),0.);
        return Sample(view.vp*vec4(p-view.eye.xyz,1.),p,n,dye,select(3u,4u,hard));
    }
    return Sample(view.vp*vec4(p-view.eye.xyz,1.),p,n,rgb,select(select(0u,1u,rgb.r<0.),2u,rgb.r< -1.5));
}
// Mesh::batches retires the outer sprays at 32 tree heights. Let the
// notched inner crown expand first so both layers never thin at once.
fn crown_scales(ratio:f32)->vec2f {
    return vec2(.51+.49*smoothstep(20.,26.,ratio),max(.001,1.-smoothstep(24.,32.,ratio)));
}
@vertex fn tree_vs(@location(0) p:vec3<f32>, @location(1) n:vec3<f32>, @location(2) rgb:vec3<f32>,
                   @location(3) root:vec4<f32>, @location(4) shape:vec4<f32>,
                   @builtin(vertex_index) index:u32)->Sample {
    let rot=mat2x2<f32>(shape.xy,vec2(-shape.y,shape.x));
    let centre=root.xyz+vec3(0.,.5*root.w,0.);
    let ratio=distance(centre,view.eye.xyz)/root.w;
    let scales=crown_scales(ratio);
    let detail=select(scales.x,scales.y,index>=u32(shape.w));
    let xz=rot*p.xz*(shape.z*detail);
    let point=root.xyz+vec3(xz.x,p.y,xz.y)*root.w;
    let side=rot*n.xz;
    let normal=normalize(vec3(side.x,n.y*shape.z*detail,side.y));
    // A snow fold and the needles below it can land on a single sample.
    // Keep the exposed top light and the interior cool as the facets merge.
    let frost=clamp(p.y*.81+.04,0.,1.);
    let crown=mix(vec3(.029,.060,.072),vec3(.305,.366,.434),frost);
    let bough=mix(rgb,crown,.54*smoothstep(16.,70.,ratio));
    return Sample(view.vp*vec4(point-view.eye.xyz,1.),point,normal,vec3(bough.r,-bough.g,bough.b),0u);
}
fn hash(p:vec2<f32>)->f32 {
    var v=fract(p.xyx*vec3(.1031,.1030,.0973));
    v+=dot(v,v.yzx+33.33);
    return fract((v.x+v.y)*v.z);
}
fn noise(p:vec2<f32>)->f32 {
    let i=floor(p);
    let t=fract(p);
    let s=t*t*(3.-2.*t);
    return mix(mix(hash(i),hash(i+vec2(1.,0.)),s.x),mix(hash(i+vec2(0.,1.)),hash(i+1.),s.x),s.y);
}
// Analytic derivatives of the cubic noise above. The shoulders of the
// wind crust catch the sun even when the underlying slope is in shade.
fn crust(p:vec2f)->vec3f {
    let i=floor(p);
    let t=fract(p);
    let s=t*t*(3.-2.*t);
    let a=hash(i);
    let b=hash(i+vec2(1.,0.));
    let c=hash(i+vec2(0.,1.));
    let d=hash(i+1.);
    let slope=6.*t*(1.-t)*vec2(mix(b-a,d-c,s.y),mix(c-a,d-b,s.x));
    return vec3(mix(mix(a,b,s.x),mix(c,d,s.x),s.y)-.5,slope);
}

// Beyond the near tree wells each clump has one ground pattern for
// its outline, lit edge and shadow. Return coverage, sunward slope and
// shade on the snow between crowns. Preserve the broad stands at distance.
fn stand_light(site:vec2f,cover:f32,n:vec3f,pixel:vec2f)->vec3f {
    let scale=vec2(.018,.014);
    let width=max(pixel.x*scale.x,pixel.y*scale.y);
    let fade=1.-smoothstep(.28,.72,width);
    if fade<=0. {return vec3(smoothstep(.268,.603,cover),0.,0.);}
    let direction=normalize(sun.xz);
    let clump=crust(site*scale);
    let density=smoothstep(.268,.603,cover+.32*clump.x*fade);
    let edge=max(0.,dot(-clump.yz,scale*direction)/scale.x)*fade;
    let direct=dot(n,sun);
    var shade=0.;
    if density<1. && cover>.108 && direct>0. {
        // Trace back towards the sun by one shadow length. The receiving
        // slope shortens the shadow uphill, as in the near woods.
        let reach=clamp(15.*length(sun.xz)*n.y/max(.01,direct),12.,41.);
        let caster=crust((site+direction*reach)*scale).x;
        shade=smoothstep(.268,.603,cover+.32*caster*fade)*(1.-density)*fade*smoothstep(0.,.12,direct);
    }
    return vec3(density,edge,shade);
}

// Remnants of an earlier run, stationary in world space. The old edge
// winds back and forth inside a strip. Its shoulders vanish before the
// strip boundary. Project pixel size onto the normal of each turn.
fn old_cut(q:vec2f,px:vec2f,py:vec2f,pair:bool)->vec3f {
    let pitch=select(11.3,8.6,pair);
    let x=q.x+select(1.1,-2.3,pair);
    let lane=floor(x/pitch);
    let seed=hash(vec2(lane,pitch));
    let rate=.103+.096*seed;
    let a=q.y*rate+6.283*seed;
    let b=q.y*.057+lane;
    let bend=sin(a);
    let dx=2.68*rate*cos(a)+.041*cos(b);
    let scale=inverseSqrt(1.+dx*dx);
    let side=((fract(x/pitch)-.5)*pitch-2.68*bend-.72*sin(b))*scale;
    let axis=vec2(1.,-dx)*scale;
    let blur=max(.008,.55*length(vec2(dot(px,axis),dot(py,axis))));
    if blur>=.34 {return vec3(0.);}
    let w=select(.102+.084*abs(bend),.045,pair);
    let offset=select(side,abs(side)-.16,pair);
    // Integrate the groove over a pixel, then shade the displaced lip.
    let fill=clamp((min(offset+blur,w)-max(offset-blur,-w))/(2.*blur),0.,1.);
    let outward=side-clamp(bend*5.,-1.,1.)*select(w+.048,.258,pair);
    let lip=1.-smoothstep(.014,.073+blur,abs(outward));
    let wear=(.63+.37*sin(.163*q.y+lane*2.17))*(1.-smoothstep(.075,.34,blur));
    let wall=select(1.,sign(side),pair)*sign(offset)*(1.-smoothstep(.005,.036+blur,abs(abs(offset)-w)));
    let slope=(.082*wall-.14*abs(bend)*lip*clamp(outward*29.,-1.,1.))*(1.-smoothstep(.024,.174,blur));
    return vec3(wear*(.08*abs(bend)*lip-.183*fill),wear*axis*slope);
}

// Three old lines funnel into a park lip and diverge again past the knuckle.
// The x channel holds a pair of ski edges, y and z hold broad board turns.
// Keep the paths and their widths in metres. Only coverage depends on the lens.
// Return the scuffed bed, displaced snow and the two slopes of the raised lip.
fn park_cuts(p:vec2f,station:f32,px:vec2f,py:vec2f,wind:f32,chop:f32)->vec4f {
    let on_run=smoothstep(-44.,-25.,p.y)*(1.-smoothstep(-4.,0.,p.y))
        +smoothstep(8.,18.,p.y)*(1.-smoothstep(36.,49.,p.y));
    if on_run<=0. {return vec4(0.);}
    let t=select(p.y,p.y-22.,p.y>0.);
    let side=fract(station*.137)-.5;
    let entry=vec3(-1.49,1.43,.10)+side*vec3(.94,1.36,-1.12);
    let turn=vec3(-.035,-.067,.091)+side*vec3(.036,-.034,.045);
    let curl=vec3(-.002,.00079,-.00093);
    let path=p.x+entry+t*(turn+t*curl);
    let slope=turn+2.*t*curl;
    let channel=vec3(abs(path.x)-.174,path.yz);
    let width=vec3(.044,.112,.152)*(.98+.41*wind);

    // Project each pixel onto each cross section. Integrate the bed over
    // the pixel rather than sampling its centre at a grazing angle.
    let u=px.x+px.y*slope;
    let v=py.x+py.y*slope;
    let blur=max(vec3(.008),.55*sqrt(u*u+v*v));
    let fill=clamp((min(channel+blur,width)-max(channel-blur,-width))/(2.*blur),vec3(0.),vec3(1.));
    let pressure=on_run*clamp(.56+.55*wind+.76*chop,.05,.95);
    let visible=pressure*(1.-smoothstep(vec3(.08),vec3(.39),blur));
    let ridge=channel+(width+.046)*vec3(1.,-1.,1.);
    let bank=visible*(1.-smoothstep(vec3(.018),.107+blur,abs(ridge)));
    let wall=bank*clamp(-17.*ridge,vec3(-1.),vec3(1.))*vec3(.14*sign(path.x),.204,.236);
    return vec4(dot(visible*fill,vec3(.32,.22,.192)),dot(bank,vec3(.07,.13,.163)),
        dot(wall,vec3(1.)),dot(wall,slope));
}

// One silvered layer over a coloured filter. Use this pane's ray and
// the worn lens normal. The environment is analytic so the other player
// gets a separate reflection without a texture or a second scene draw.
fn visor(dir:vec3<f32>,normal:vec3<f32>,dye:vec3<f32>,storm:f32,d:f32,shade_fraction:f32)->vec3<f32> {
    let ray=reflect(dir,normal);
    let azimuth=ray.xz;
    let ridge=.105+.064*sin(dot(azimuth,vec2(7.,4.)))+.037*cos(dot(azimuth,vec2(12.,-17.)));
    let blur=clamp(.06+d*.009,.065,.28);
    let sky=smoothstep(ridge-blur,ridge+blur,ray.y);
    let slope=1.-smoothstep(-.28-blur,.025+blur,ray.y);
    let falloff=.16+.68*smoothstep(-.96,-.18,ray.y);
    let mirror=mix(vec3(.016,.026,.055),dye*falloff+vec3(.008,.015,.035),slope);
    let zenith=mix(vec3(.74,.89,.99),vec3(.025,.095,.26),smoothstep(.12,.84,ray.y));
    var glass=mix(mirror,mix(zenith,dye,.26),sky);
    let rim=pow(clamp(1.-abs(dot(dir,normal)),0.,1.),4.);
    let glare=pow(max(dot(ray,sun),0.),64.)*(1.-storm*.96)*(1.-shade_fraction)*smoothstep(0.,.22,dot(normal,sun));
    glass=mix(glass,vec3(.54,.66,.80),.56*rim+.15*storm)+vec3(1.,.88,.64)*glare;
    return glass;
}

// UVs run around the garment and along the bone. Use the projected stitch
// footprint to suppress the tiny features first, leaving the pressed seams
// and broad folds in the other pane. No world noise slides across the hand.
fn piping(distance:f32,radius:f32,blur:f32)->f32 {
    let w=max(.0001,blur);
    return 1.-smoothstep(max(0.,radius-w),radius+w,abs(distance));
}

// The seam runs across the fabric on a bias. Use its own projected
// width. At a grazing angle the piping vanishes before the panel does.
fn shell_panel(d:f32,footprint:f32)->vec2f {
    let w=max(.008,1.35*footprint);
    let visible=1.-smoothstep(.023,.081,footprint);
    let panel=smoothstep(-w,w,d);
    let welt=piping(d,.009,w)*visible;
    return vec2(1.-.18*panel-.32*welt,(.0016*panel-.0021*welt)*visible);
}

// Positive relief is in metres. A single pass derives the slope in the
// local tangent plane from neighbouring pixels, independent of camera roll.
fn textile(base:vec3f,cut:u32,uv:vec2f,px:vec2f)->vec4f {
    let u=uv.x;
    let v=uv.y;
    let angle=u*6.2831853;
    let fibre=1.-smoothstep(.018,.055,max(px.x,px.y));
    var cloth=base;
    var relief=0.;
    var seam=1.;
    var along=v;
    var across=px.x;
    var stitch=px.y;
    var pitch=30.;
    var width=.005;
    if cut==8u {
        // A set-in sleeve. Folds bunch above the gauntlet, curve around the
        // inside of the elbow and soften over the outside of the arm.
        let grain=vec2(cos(angle),sin(angle));
        let tuck=v+.041*grain.y+.017*sin(angle*2.+v*13.);
        let gathering=smoothstep(.39,.91,v);
        let ripples=sin(46.*tuck+2.3*sin(17.*tuck+angle));
        let ridge=sin(89.*tuck+4.*sin(15.*v+angle))*(1.-smoothstep(.009,.021,px.y+.32*px.x));
        let crease=smoothstep(.63,1.,-ripples);
        let folds=(.24+.76*gathering)*fibre;
        relief=(.0016*ripples-.00065*crease+.00037*ridge)*folds;
        cloth*=1.+(.08*ripples-.18*crease+.05*ridge)*folds;
        let side=abs(grain.x+.15*grain.y);
        cloth*=mix(vec3(1.),vec3(.54,.62,.74),smoothstep(.77,.80,side));
        seam=(side-.783)*.27;
        pitch=76.;
        width=.0037;
        // The cut runs from the high shoulder down towards the chest.
        // A shallow diagonal pull across the upper arm joins the elbow
        // pleats. These broad folds survive past the fine wrist wrinkles.
        let cap=shell_panel(.244-v+.044*grain.y,px.y+.28*px.x);
        let bias=v+.082*grain.x-.036*grain.y;
        let resolve=1.-smoothstep(1.15,2.9,25.*(px.y+.58*px.x));
        let pull=(1.-smoothstep(.09,.36,abs(v-.55)))*resolve;
        let roll=sin(25.*bias+1.2*grain.y);
        let dent=smoothstep(.31,.95,-roll);
        relief+=cap.y+(.0028*roll-.0016*dent)*pull;
        cloth*=cap.x*(1.+(.12*roll-.19*dent)*pull);
        cloth*=1.-.19*smoothstep(.92,1.,v);
    }else if cut==9u {
        // Insulated gauntlet. The webbing passes over the folded leather.
        let band=v+.034*sin(angle);
        let strap=smoothstep(.42,.45,band)*(1.-smoothstep(.77,.80,band));
        let rib=cos(6.2831853*30.*u)*(1.-smoothstep(.009,.024,px.x));
        cloth*=.83+.17*cos(17.*v+sin(angle))+.05*rib;
        cloth=mix(cloth,vec3(.058,.067,.084)*(.89+.11*rib),strap);
        let edge=min(abs(band-.448),abs(band-.774));
        cloth*=1.-.42*piping(edge,.015,px.y);
        relief=(.00048*strap+.00005*rib)*fibre;
        seam=min(abs(band-.492),abs(band-.733));
        along=u;
        across=px.y;
        stitch=px.x;
        pitch=54.;
        width=.009;
    }else if cut==10u {
        // Four soft metacarpal pads. Quilting terminates at the knuckles.
        let bend=v+.055*cos(angle*2.);
        let pad=smoothstep(.2,.54,bend);
        seam=abs(fract(u*8.)-.5)*.125;
        let valley=1.-smoothstep(.001,.021,seam);
        cloth*=1.+pad*(.24-.56*valley)*fibre;
        relief=-.00074*valley*pad*fibre;
        cloth*=1.-.33*piping(bend-.34,.016,px.y);
        pitch=13.;
        width=.004;
    }else if cut==11u {
        seam=min(abs(u-.56),abs(u-.94));
        // A shallow crease cuts across the base of the thumb. Break up
        // the long highlight with finer grain only on a resolved palm.
        let bend=v+.059*sin(angle)+.018*sin(3.*angle);
        let line=piping(bend-.42,.027,px.y+.61*px.x);
        let grain=(noise(uv*vec2(47.,39.))-.5)*(1.-smoothstep(.28,.78,max(47.*px.x,39.*px.y)));
        cloth*=.91+.075*cos(bend*12.)+.06*sin(angle*3.)+.23*grain-.2*line*fibre;
        relief=(.000095*grain-.00035*line)*fibre;
        pitch=12.;
        width=.007;
    }else if cut==13u || cut==14u {
        // The lower jacket gathers above the belt. Trouser fabric stacks
        // behind the knee and above the boot. Keep the ridges on the cloth
        // throughout a turn, filtering by the projected size of a fold.
        let jacket=cut==13u;
        let front=sin(angle);
        let side=cos(angle);
        let knee=1.-smoothstep(.035,.20,abs(v-.51));
        let boot=1.-smoothstep(.04,.19,abs(v-.87));
        let waist=1.-smoothstep(.08,.32,abs(v-.31));
        let load=select(.61*knee*(1.-.68*front)+.82*boot,waist*(.83+.17*side),jacket);
        let fold=v+.026*sin(2.*angle+v*7.)+.045*side+.018*front;
        let pitch_r=select(68.,49.,jacket);
        let phase=fold*pitch_r+1.4*sin(19.*fold+angle);
        let line=sin(phase);
        let trough=smoothstep(.52,.98,-line);
        let resolved=1.-smoothstep(1.1,3.3,(px.y+.39*px.x)*pitch_r);
        let tension=(.17+.83*load)*resolved;
        relief=(.0031*line-.0018*trough)*tension;
        cloth*=1.+(.09*line-.23*trough)*tension;
        // Contact darkening at the belt, under the pack and inside the hem.
        let back=smoothstep(.32,.84,-front);
        let shade=select(.28*(1.-smoothstep(.06,.21,v))+.20*smoothstep(.9,1.,v),
            .22*(1.-smoothstep(.01,.06,v))+.27*back*smoothstep(.26,.54,v),jacket);
        cloth*=1.-shade;
        if jacket {
            let yoke=shell_panel(v-.73-.037*front-.028*side*side,px.y+.42*px.x);
            let loose=1.-smoothstep(.055,.45,v);
            let drape=sin(3.*angle+.92*sin(angle-4.*v));
            let gather=sin(16.*(v+.04*side)+.6*drape);
            let filtered=1.-smoothstep(1.,2.8,25.*px.x+19.*px.y);
            let hem=(.65*drape+.35*gather)*loose*filtered;
            let valley=smoothstep(.35,.95,-hem);
            relief+=yoke.y+.0042*hem-.0022*valley;
            cloth*=yoke.x*(1.+.14*hem-.22*valley);
        }else if v>.68 {
            // Trousers bunch against the top of the boot. Place the ridge
            // above its own shadow and turn the last strip of cloth under.
            // Use the same panel coordinates as the raised knee.
            let bias=v-.031*side-.021*front*side;
            let pixel=px.y+.33*px.x;
            let gather=1.-smoothstep(.018,.075,pixel);
            let ridge=piping(bias-.866,.048,pixel);
            let recess=piping(bias-.904,.023,pixel);
            let edge=piping(v-.972,.012,px.y)*(1.-smoothstep(.009,.046,px.y));
            cloth*=1.+(.15*ridge-.27*recess)*gather-.31*edge;
            relief+=gather*(.0032*ridge-.0017*recess)-.0013*edge;
        }
        seam=min(min(u,1.-u),abs(u-.5));
        width=.004;
        pitch=select(52.,39.,jacket);
    }else{
        // Expansion pleats over the two moving finger joints.
        let elbow=min(abs(v-.35),abs(v-.69));
        relief=-.00038*piping(elbow,.036,px.y)*fibre;
        cloth*=1.-.38*piping(elbow,.024,px.y);
        seam=abs(u-.25)-.172;
        pitch=11.;
        width=.008;
    }
    let welt=piping(seam,width*2.6,across)*fibre;
    let piping_strength=piping(seam,width,across)*fibre;
    let dashes=smoothstep(-.27,.26,cos(6.2831853*along*pitch));
    let sewn=mix(.46,dashes,1.-smoothstep(.24,.50,pitch*stitch));
    // Fine nap disappears once a pixel spans a lattice interval. Broader
    // creases and seams stay visible from the chase camera.
    let nap=(noise(uv*vec2(71.,87.))-.5)*(1.-smoothstep(.38,.94,max(71.*px.x,87.*px.y)));
    // Reinforcing yarns in the shell run in two directions. Filter
    // each one independently when the arm turns away from the lens.
    if cut==8u || cut==13u || cut==14u {
        let count=select(vec2(54.,86.),vec2(97.,126.),cut!=8u);
        let grid=cos(6.2831853*uv*count)*(1.-smoothstep(vec2(.20),vec2(.46),px*count));
        cloth*=1.+.043*(grid.x+grid.y);
        relief+=.000018*(grid.x+grid.y);
    }
    let dyed=cloth*(1.-.45*welt+.18*nap*fibre)+vec3(.12,.135,.15)*(piping_strength*sewn);
    return vec4(dyed,relief-.00009*welt);
}

// Subtract the filtered edges so a stripe loses coverage as its width
// falls below a pixel, including in the second player's pane.
fn inlay(u:f32,a:f32,b:f32,px:f32)->f32 {
    return smoothstep(a-px,a+px,u)-smoothstep(b-px,b+px,u);
}

// Size foil under the clear coat. Millimetres across the 124 mm shovel
// and along the arc, reading from the binding at either end.
fn size_loop(p:vec2f,r:vec2f,corner:f32)->f32 {
    let q=abs(p)-r+corner;
    return abs(length(max(q,vec2f(0.)))+min(max(q.x,q.y),0.)-corner);
}

fn size_line(p:vec2f,a:vec2f,b:vec2f)->f32 {
    let delta=b-a;
    return length(p-a-delta*clamp(dot(p-a,delta)/dot(delta,delta),0.,1.));
}

fn ski_stamp(uv:vec2f,px:vec2f)->f32 {
    let v=min(uv.y,1.-uv.y);
    let pixel=max(124.*px.x,1820.*px.y);
    if v<.068 || v>.142 || pixel>=7. {return 0.;}
    let xy=vec2((uv.x-.5)*select(-124.,124.,uv.y>.5),1820.*(v-.105));
    let p=vec2(.944*xy.x-.328*xy.y,.328*xy.x+.944*xy.y);
    let aa=max(.06,.55*pixel);
    // 180 cm. A condensed face with a flag on the one and open counters.
    let a=p+vec2(0.,11.);
    let one=min(size_line(a,vec2(-21.,-14.),vec2(-21.,14.)),
        size_line(a,vec2(-27.,-10.),vec2(-21.,-14.)));
    let eight=size_loop(vec2(a.x+3.,abs(a.y)-7.),vec2(7.,7.),5.);
    let zero=size_loop(a-vec2(19.,0.),vec2(7.5,14.),6.);
    let size=(1.-smoothstep(2.4-aa,2.4+aa,min(one,min(eight,zero))))
        *(1.-smoothstep(2.3,7.,pixel));
    // Waist in mm, between two witness marks. Lose this finer line first.
    let b=p-vec2(0.,19.);
    let nine=min(size_loop(b+vec2(6.,3.5),vec2(3.8,3.6),3.2),
        size_line(b,vec2(-2.2,-3.),vec2(-7.,7.)));
    let c=b-vec2(6.,0.);
    let hook=max(size_loop(c+vec2(0.,3.6),vec2(3.9,3.5),3.4),c.y+3.4);
    let two=min(hook,min(size_line(c,vec2(3.9,-3.4),vec2(-3.9,7.)),
        size_line(c,vec2(-3.9,7.),vec2(4.,7.))));
    let rule=inlay(abs(b.x),15.,30.,aa)*inlay(b.y,-.83,.83,aa);
    let tick=inlay(abs(b.x),28.5,30.,aa)*inlay(b.y,-3.5,3.5,aa);
    let waist=1.-smoothstep(1.2-aa,1.2+aa,min(nine,two));
    return max(size,max(waist,max(rule,tick))*(1.-smoothstep(1.,3.6,pixel)));
}

struct DeckFinish {
    surface:vec4f,
    foil:f32,
}

// Measure in millimetres from the boot toward the end of the ski.
// The indicator is behind a rim. A ribbed thumb pad covers the heel lever.
fn binding_cover(dye:vec3f,uv:vec2f,footprint:vec2f,cut:u32)->DeckFinish {
    let mm=select(select(vec2(82.,74.),vec2(44.,89.),cut==24u),vec2(68.,47.),cut==25u);
    let p=(uv-vec2(.5,0.))*mm;
    let px=max(vec2(.25),mm*footprint);
    let pixel=max(px.x,px.y);
    let bed=vec3(.015,.018,.024);
    let shell=vec3(.054,.066,.084);
    let far=mix(shell,dye,.27);
    if pixel>=14. {return DeckFinish(vec4(far,0.),0.);}
    let aa=px*.57;
    let x=abs(p.x);
    let z=p.y;
    let fade=1.-smoothstep(5.,14.,pixel);
    let detail=1.-smoothstep(1.2,4.,pixel);
    if cut==25u {
        // The steel catch runs across the heel, between two coloured ears.
        let ears=inlay(x-.10*z,17.,25.,aa.x+.10*aa.y)*inlay(z,6.,44.,aa.y);
        let socket=inlay(p.x,-16.,16.,aa.x)*inlay(z,4.,42.,aa.y);
        let latch=inlay(z,14.,24.,aa.y)*inlay(p.x,-14.,14.,aa.x);
        let lip=inlay(z,20.,23.,aa.y)*detail;
        let body=mix(mix(shell,dye,ears),bed,socket);
        let colour=mix(body,vec3(.19,.22,.27)+vec3(.31)*lip,latch);
        return DeckFinish(vec4(mix(far,colour,fade),(.0005*ears-.001*socket+.0013*latch)*fade),latch*fade);
    }
    if cut==24u {
        let pad=inlay(z,14.,83.,aa.y)*inlay(p.x,-17.,17.,aa.x);
        let phase=(z-.22*x)*.66139;
        let tread=.5+.5*cos(phase)*(1.-smoothstep(2.3,4.8,px.y+.22*px.x));
        let edge=inlay(z,9.,86.,aa.y)*inlay(p.x,-20.,20.,aa.x);
        let rubber=mix(bed,shell,tread);
        let colour=mix(mix(bed,dye*.86,edge),rubber,pad);
        return DeckFinish(vec4(mix(far,colour,fade),(.0004*edge+.0011*tread*pad)*fade),0.);
    }
    let width=mix(40.02,17.4,uv.y);
    let edge=width-x;
    let mould=smoothstep(1.-aa.x,3.+aa.x,edge)*inlay(z,1.,72.,aa.y);
    let rail=inlay(edge,3.,10.,aa.x+.31*aa.y)*inlay(z,6.,68.,aa.y);
    var colour=mix(mix(bed,shell,mould),dye,rail);
    let dial=size_loop(p-vec2(0.,32.),vec2(10.,18.),4.);
    let bevel=1.-smoothstep(.8,1.6+pixel*.5,dial);
    let recess=inlay(p.x,-9.,9.,aa.x)*inlay(z,15.,49.,aa.y);
    let marks=inlay(x,5.,9.,aa.x)*smoothstep(-.2,.4,cos((z-32.)*.8976))*detail;
    let line=inlay(p.x,-7.,7.,aa.x)*inlay(z,30.,34.,aa.y);
    let scale=mix(bed,vec3(.60,.66,.69),marks);
    colour=mix(colour,mix(scale,vec3(.96,.195,.034),line),recess);
    colour=mix(colour,vec3(.16,.19,.22),bevel*detail);
    let h=p-vec2(0.,60.);
    let r=length(h);
    let seat=1.-smoothstep(6.-.5*pixel,6.+.5*pixel,r);
    let slot=inlay(.8*h.x+.6*h.y,-.94,.94,.6*pixel)*detail;
    let steel=(1.-smoothstep(4.3-.5*pixel,4.3+.5*pixel,r))*(1.-slot);
    colour=mix(mix(colour,bed,seat),vec3(.37,.42,.48),steel);
    let bump=.00065*mould-.0011*recess+.0003*bevel-.0012*seat+.00075*steel;
    return DeckFinish(vec4(mix(far,colour,fade),bump*detail),steel*detail);
}

// A glove shields the sky as well as the sun. Its grip can cross more
// than one triangle, and the hand itself moves away during release.
fn palm_cover(point:vec3f)->f32 {
    var cover=0.;
    for(var i=0u;i<4u;i++) {
        let hand=view.palms[i];
        let d=point-hand.xyz;
        cover=max(cover,hand.w*(1.-smoothstep(.00024,.0044,dot(d,d))));
    }
    return cover;
}

// The ground base and the lacquer share one print registered to the
// running length. x is physical width, so neither the die cut nor the
// grind is squeezed to a point where the shovel turns in.
fn laminate(ink:vec3f,cut:u32,print:vec2f,crossing:f32,footprint:vec3f)->DeckFinish {
    // Mesh::gripped adds a constant even band to every corner of
    // the face. The pattern derivatives still follow the original UVs.
    let band=floor((print.y+.5)*.5);
    let uv=vec2(print.x,print.y-2.*band);
    let px=footprint.xy;
    let steel=vec3(.37,.425,.49);
    let rubber=vec3(.027,.033,.046);
    if cut==19u {return DeckFinish(vec4(steel,0.),0.);}
    if cut==20u {
        let aa=max(.002,px.x*.55);
        let lip=inlay(uv.x,-.02,.19,aa);
        let shoulder=inlay(uv.x,.79,1.02,aa);
        return DeckFinish(vec4(mix(mix(rubber,ink,.66*shoulder),steel,lip),0.),0.);
    }
    let board=cut==16u || cut==18u;
    let base=cut<=16u;
    let x=uv.x-.5;
    let v=min(uv.y,1.-uv.y);
    let u=x*select(-1.,1.,uv.y>.5);
    let fleck=select(vec3(.94,.475,.026),vec3(.022,.162,.55),ink.r>.42);
    let ivory=vec3(.81,.84,.80);
    let carbon=mix(vec3(.012,.019,.033),vec3(.033,.049,.064),uv.x);
    let slope=select(.037,.072,board);
    let aa=max(.00005,.56*(px.y+slope*px.x));
    // Split summit, shadow spur and a fine keyline below the ridge.
    let summit=.034+slope*abs(u+.085);
    let spur=.034+slope*(.115+abs(u-.235));
    let ridge=v-min(summit,spur);
    let face=inlay(ridge,0.,.013,aa);
    let trim=inlay(ridge,.0169,.0191,aa);
    let snow=mix(ivory,fleck,smoothstep(.06,.06+max(.001,px.x),u)*
        (1.-smoothstep(-aa,aa,v-summit)));
    let slash=v+slope*(.64*u-.12);
    let field=inlay(slash,.069,.132,aa);
    let ribbon=inlay(slash,.136,.147,aa);
    let ar=max(.0001,.6*px.x);
    let rail=inlay(u,-.341,-.329,ar)*inlay(slash,.152,.313,aa);
    var dye=mix(carbon,ink,select(.91,.06,base));
    dye=mix(dye,select(carbon,ink,base),field);
    dye=mix(dye,fleck,max(ribbon,rail*.8));
    dye=mix(dye,snow,max(face,trim*.84));
    if band>0. {
        // The thumb sits further up the topsheet than the returning
        // pads on the running base. Tighten the penumbra under load.
        let left=band>16.;
        let hold=(band-select(0.,16.,left))*.0625;
        let toe=x*select(.296,-.296,left);
        let delta=vec2(toe-.119,(uv.y-.405)*1.615-select(.035,0.,base));
        let size=select(vec2(.027,.028),vec2(.024,.049),base);
        let radius=length(delta/size);
        let blur=.49-.26*hold+min(.9,5.*px.x+21.*px.y);
        let contact=1.-smoothstep(.84-blur,1.+blur,radius);
        dye*=1.-.57*contact*hold;
    }
    if !base {
        // Radius on the rolled shoulder. The extra interpolant follows
        // the actual sidecut even where the print is cropped at the tip.
        let width=select(.112,.278,board);
        let from_edge=width*min(crossing,1.-crossing);
        let edge_pixel=max(.0001,width*footprint.z);
        let border=inlay(from_edge,0.,.002,edge_pixel);
        let shoulder=smoothstep(0.,.0045,from_edge);
        let metres=vec2(x*width,uv.y*select(1.82,1.62,board));
        let pixel=max(width*px.x,1.8*px.y);
        let mount=select(.377,.33,board);
        let seat=smoothstep(mount-.11,mount-.014,v)*(1.-smoothstep(mount+.022,mount+.089,v));
        let film=mix(.5,noise(metres*vec2(53.,11.)),1.-smoothstep(.23,.54,max(width*px.x*53.,20.*px.y)));
        let grit=mix(.5,noise(metres*270.),1.-smoothstep(.001,.004,pixel));
        let chips=mix(.5,noise(metres*87.),1.-smoothstep(.004,.012,pixel));
        let scratch=pow(noise(vec2(157.*(uv.x-.045*v),v*26.)),8.)
            *(1.-smoothstep(.21,.52,max(157.*px.x,33.*px.y)));
        let deposition=.42*film+.33*grit+.25*chips;
        let shelter=1.-smoothstep(.002,.030,from_edge);
        let ice=smoothstep(.72,.82,deposition+.075*shelter+.16*seat)
            *(1.-smoothstep(.008,.026,pixel));
        // Packed snow buries both the engraving and its kick of light.
        var foil=0.;
        if cut==17u {foil=ski_stamp(uv,px);}
        let exposed=foil*(1.-ice);
        let stamped=mix(dye,vec3(.57,.62,.67)*(.89+.22*film),foil);
        let worn=mix(stamped,vec3(.16,.21,.255),border*.84);
        let grain=worn*(.88+.15*film+.10*grit)+vec3(.18,.21,.22)*scratch;
        let snow=vec3(.65,.72,.81)*(.73+.42*grit);
        let relief=shoulder*(.00105+.00084*ice*(.65+.48*chips)+.000018*grit)
            *(1.-smoothstep(.0016,.0045,edge_pixel));
        return DeckFinish(vec4(mix(grain,snow,ice*.93)*(1.-.42*seat),relief-.00011*exposed),exposed);
    }

    // Long ground grooves, softer wax dragged across them and sparse
    // interrupted scrapes. Fade each frequency before it aliases.
    let pitch=select(117.,268.,board);
    let grind=(noise(uv*vec2(pitch,9.))-.5)*(1.-smoothstep(.27,.55,max(px.x*pitch,9.*px.y)));
    let wax=(noise(uv*vec2(17.,23.))-.5)*(1.-smoothstep(.2,.55,max(px.x*17.,px.y*23.)));
    let score=pow(noise(vec2((uv.x+.34*uv.y)*pitch*.39,uv.y*3.)),7.)
        *(1.-smoothstep(.22,.54,max(3.*px.y,(px.x+.34*px.y)*pitch*.39)));
    return DeckFinish(vec4(dye*(1.+.26*grind+.12*wax)+vec3(.095,.102,.11)*score,.000025*grind),0.);
}

// Light from an overcast sky also fills the snow between the eye and
// the next ridge. Settle the clouds into that colour at the horizon.
const overcast=vec3(.409,.494,.588);
fn atmosphere(colour:vec3f,dir:vec3f,d:f32,height:f32,storm:f32)->vec3f {
    // Integrate a denser lower layer along the sight line. Leave the
    // foreground crisp and let the sheltered valley recede in steps.
    let low=1.-smoothstep(40.,1120.,height);
    let eye_low=1.-smoothstep(40.,1120.,view.eye.y);
    let basin=(low+eye_low)*.5;
    let across=max(0.,d-200.)/(d+1520.);
    let depth=d*(.000028+.000013*basin)+across*(.088+.22*basin);
    let mist=1.-exp(-mix(1.17*depth,d*.00133,storm));
    let forward=max(0.,dot(dir,sun));
    let warm=forward*forward*forward;
    let blue=mix(vec3(.187,.307,.485),vec3(.405,.502,.611),basin);
    let veil=mix(blue,vec3(.852,.659,.468),.46*warm);
    let dry=mix(veil,vec3(.82,.68,.55),smoothstep(6200.,27800.,d));
    let snow=mix(vec3(.277,.380,.505),overcast,smoothstep(240.,2350.,d));
    return mix(colour,mix(dry,snow,storm),mist);
}

// A sunlit bank sends warmer light up the sunward side of the sleeve.
// The other side sees shaded blue snow. Visibility changes the direct
// beam strongly but never switches off the whole hemisphere.
fn rider_light(dye:vec3f,cut:u32,n:vec3f,dir:vec3f,storm:f32,shadow:f32,variance:f32,relief:f32)->vec3f {
    let metal=cut==5u;
    let shell=cut==4u || metal;
    let casing=cut==23u || cut==25u;
    let hide=cut==11u || cut==22u;
    let rubber=cut==9u || cut==10u || cut==12u || cut==21u;
    let cloud=1.-storm;
    let facing=clamp(dot(n,-dir),0.,1.);
    let ndl=dot(n,sun);
    let ground=clamp(.5-.5*n.y,0.,1.);
    let near_sun=smoothstep(-.54,.8,dot(n,vec3(-.63,-.72,.24)))*cloud;
    let sky=mix(vec3(.25,.39,.63),vec3(.43,.52,.64),storm);
    let snow=mix(vec3(.35,.52,.78),vec3(.87,.76,.63),near_sun*.85);
    let rim=1.-facing;
    let shadow_fill=1.-shadow*(.41-.19*storm);
    let fold=1.-.22*smoothstep(.00025,.0026,-relief);
    let fill=(sky*(1.-.85*ground)+snow*(.085+.68*ground))*shadow_fill*fold;
    let warm=vec3(1.,.79,.586);
    let direct=(1.-shadow)*(1.-.925*storm);
    let wrap=select(.11,.025,hide || rubber || shell || casing);
    let beam=max(0.,(ndl+wrap)/(1.+wrap))*direct;
    var colour=dye*(fill+warm*beam*1.08);
    if hide || rubber {
        // Snow seen by a turned palm fills the underside of the glove.
        colour+=sqrt(dye)*vec3(.117,.183,.24)*ground*shadow_fill*fold;
    }

    // Average a narrow highlight over the pixel's cone of normals. Drop
    // its peak as the lobe widens on a distant helmet or a small pane.
    // A moulded binding scatters the sun over a wider angle than the
    // polished helmet. Keep the scale legible at the reflection angle.
    let power=select(select(13.,28.,rubber),select(42.,142.,shell),hide || shell || casing);
    let peak=select(select(.016,.048,rubber),select(select(.137,.060,casing),.66,shell),hide || shell || casing);
    let spread=1./(1.+power*variance*.86);
    let reflection=reflect(dir,n);
    let light=max(0.,dot(reflection,sun));
    let glint=peak*spread*pow(light,max(2.,power*spread))*smoothstep(.0,.22,ndl)*direct;
    let horizon=.10+.095*reflection.x-.06*reflection.z;
    let blur=select(.46,.10,shell)+min(.36,variance*3.);
    let above=smoothstep(horizon-blur,horizon+blur,reflection.y);
    let bank=mix(vec3(.70,.81,.94),vec3(.43,.56,.72),storm);
    let vault=mix(vec3(.085,.226,.46),vec3(.40,.50,.63),storm);
    let environment=mix(bank,vault,above);
    let rim2=rim*rim;
    let clearcoat=.045+.49*rim2*rim2*rim;
    let glancing=select(.013+.06*rim2*rim2,.024+.12*rim2*rim2,hide);
    let satin=select(glancing,clearcoat,shell);
    if metal {
        // Brushed tube. Reflected snow below the horizon, a narrow dark
        // band of treeline and cold sky above. Soften all three to a
        // single highlight when the tube is only a couple of pixels wide.
        let band=1.-smoothstep(.0,blur+.09,abs(reflection.y-horizon));
        let tint=mix(dye,vec3(.91,.95,1.),rim2*rim2);
        let reflected=environment*(1.-.45*band*(1.-blur)*cloud);
        colour=colour*.32+tint*reflected*shadow_fill*1.37;
    }else if shell || hide || rubber || casing {
        colour=colour*(1.-satin)+environment*satin*fold*shadow_fill;
        if shell {
            let ridge=1.-smoothstep(.02,.095+blur,abs(reflection.y-horizon));
            colour+=vec3(.23,.32,.46)*ridge*cloud*spread*.23;
        }
    }else{
        // Light grazing the nap is partly tinted by the yarn.
        let nap=mix(sqrt(dye),vec3(.73,.84,.99),.28);
        colour+=nap*rim2*(.058+.13*beam)*shadow_fill*fold;
        colour+=nap*fold*(warm*(.31*rim+.06)*beam+vec3(.052,.099,.168)*shadow_fill*ground);
    }
    return colour+vec3(1.,.88,.72)*glint*fold;
}

@fragment fn fs(f:Sample)->@location(0) vec4<f32> {
    let cut=f.material & 255u;
    let ray=select(f.p-view.eye.xyz,f.p,cut>=8u);
    let d=length(ray);
    let dir=ray/d;
    let pattern_pixel=fwidth(f.rgb);
    let deck=cut>=15u && cut<=20u;
    let hardware=cut>=23u && cut<=25u;
    let fitted=cut>=3u && !deck;
    var foil=0.;
    var garment=vec4(f.rgb,0.);
    if cut>=8u {
        let dye=unpack4x8unorm(f.material>>8u).rgb;
        if deck {
            let finish=laminate(dye*dye,cut,f.rgb.xy,f.rgb.z,pattern_pixel);
            garment=finish.surface;
            foil=finish.foil;
        }else if hardware {
            let cover=binding_cover(dye*dye,f.rgb.xy,pattern_pixel.xy,cut);
            garment=cover.surface;
            foil=cover.foil;
        }else if cut>=21u {
            // Plain palm and rubber panels meet the patterned gauntlet.
            garment=vec4(dye*dye,0.);
        }else{
            garment=textile(dye*dye,cut,f.rgb.xy,pattern_pixel.xy);
        }
    }
    // Evaluate derivatives before any lane leaves for the sky or glass.
    let dx=dpdx(vec4(f.p,garment.w));
    let dy=dpdy(vec4(f.p,garment.w));
    let dn=fwidth(f.n);
    let span=abs(dx.xyz)+abs(dy.xyz);
    let footprint=span.xz;

    if view.eye.w<0. {return lunar(f,dir,span);}
    let ridge_uv=(f.p.zx/30.+vec2(320.5,512.5))/1024.;
    let du=dx.zx/30720.;
    let dv=dy.zx/30720.;
    let storm=view.eye.w;
    let horizon=mix(vec3(.82,.68,.55),overcast,storm);
    if f.material==2u {
        let dye=vec3(-2.-f.rgb.r,f.rgb.gb);
        let normal=normalize(f.n);
        let glass=visor(dir,normal,dye,storm,d,occlusion(f.p,normal,true));
        return vec4(atmosphere(glass,dir,d,f.p.y,storm),1.);
    }
    if f.material==1u {
        let v=max(dir.y,0.);
        let uv=dir.xz/(.09+v)*1.7;
        let cloud=.55*noise(uv)+.28*noise(uv*2.9)+.17*noise(uv*7.8);
        var sky=mix(horizon,vec3(.055,.22,.43),1.-exp(-3.6*v));
        sky=mix(sky,vec3(.81,.84,.87),smoothstep(.42,.76,cloud)*.67);
        let gleam=max(0.,dot(dir,sun));
        sky+=vec3(1.,.72,.43)*(.38*pow(gleam,20.)+.7*pow(gleam,400.)+smoothstep(.99991,.99996,gleam));
        let ceiling=mix(overcast,vec3(.43,.51,.6)*(.75+cloud*.45),smoothstep(0.,.23,v));
        return vec4(mix(sky,ceiling,storm),1.);
    }
    let terrain=cut<8u && f.rgb.b<0.;
    // A curved silhouette can turn away inside a covered edge pixel.
    // The fitted garment normals already face out, even at that fringe.
    var n=normalize(select(-f.n,f.n,terrain || f.material>=3u || dot(f.n,ray)<0.));
    if (cut>=8u && cut<=18u) || hardware {
        let a=cross(dy.xyz,n);
        let b=cross(n,dx.xyz);
        let det=dot(dx.xyz,a);
        let grad=(dx.w*a+dy.w*b)*sign(det)/max(abs(det),1e-10);
        // Limit the slope at silhouette pixels and across small triangles.
        n=normalize(n-grad*min(1.,.56/max(.001,length(grad))));
    }
    let q=f.p.xz;
    var exposure=select(1.,clamp(f.rgb.g,0.,1.),terrain);
    // Fine cloth and deck coordinates stay eye-relative for derivatives.
    // Haze and the shadow projection both need the world position.
    let world=select(f.p,f.p+view.eye.xyz,cut>=8u);
    var height=world.y;
    var crest=0.;
    var survey=0.;
    if terrain && textureDimensions(ridge_map).x>1u {
        // Leave the trail mesh and its horizon intact inside the bowl. Past
        // the join, light the original survey even on long skyline triangles.
        let away=abs(q-vec2(200.,1200.));
        let border=abs(ridge_uv-.5);
        survey=smoothstep(1390.,1700.,max(away.x,away.y))*(1.-smoothstep(.43,.495,max(border.x,border.y)));
        if survey>0. {
            let rock=textureSampleGrad(ridge_map,ridge_filter,ridge_uv,du,dv);
            let axis=rock.rg*2.-1.;
            let face=vec3(axis.x,sqrt(max(.001,1.-dot(axis,axis))),axis.y);
            n=normalize(mix(n,face,.96*survey));
            exposure=mix(exposure,rock.b,survey);
            let high=2700.*rock.a*rock.a;
            height=mix(height,high,survey);
            // A cirque sees less skylight than the lip above it.
            let broad=textureSampleLevel(ridge_map,ridge_filter,ridge_uv,2.5).a;
            // Once the pixel itself spans the 170 m neighbourhood the
            // two samples exchange roles. Lose local relief before then.
            let reach=max(length(dx.xz),length(dy.xz));
            crest=clamp((high-2700.*broad*broad)*.022,-1.,1.)*survey*(1.-smoothstep(65.,170.,reach));
        }
    }
    let beam=vec3(1.115,.843,.568)*(1.+.3*survey)*(1.-storm*.91)*exposure;
    let daylight=beam*max(0.,dot(n,sun));
    let skylight=mix(vec3(.228,.346,.546),vec3(.115,.191,.318),survey);
    let ambient=mix(skylight,vec3(.42,.50,.61),storm);
    var light=ambient*(.52+.48*max(0.,n.y))+daylight;
    var rgb=garment.rgb;
    if terrain {
        let edge=noise(q*.063)+.42*noise(q*.22)-.71;
        let wild=smoothstep(11.,37.,f.rgb.r+edge*8.);
        rgb=vec3(.907,.943,.983);
        if wild>0. {
            // Filter in metres per pixel. A look across the valley can cover
            // much more snow than a downward look from the same altitude.
            let width=max(footprint.x,footprint.y);
            let fine=1.-smoothstep(1.1,3.6,width);
            // Cross the valley on two different axes. In a grazing view
            // the footprint along a gully can dwarf the one across it.
            let creek=noise(vec2(q.x+.47*q.y,q.y-.41*q.x+height*.8)*vec2(.0025,.0018));
            let strand=q+vec2(139.,-73.)*creek;
            let stands=noise(vec2(strand.x-.58*strand.y,strand.y+.62*strand.x)*vec2(.0037,.0028));
            let a=vec3(.88,0.,.47);
            let b=vec3(-.47,.22,.88);
            let c=vec3(.62,0.,-.78);
            let e=vec3(.78,0.,.62);
            let pa=max(.01*length(vec2(dot(dx.xyz,a),dot(dy.xyz,a))),
                       .006*length(vec2(dot(dx.xyz,b),dot(dy.xyz,b))));
            let pb=max(.032*length(vec2(dot(dx.xyz,c),dot(dy.xyz,c))),
                       .021*length(vec2(dot(dx.xyz,e),dot(dy.xyz,e))));
            let p=f.p;
            let combs=mix(.5,noise(vec2(dot(p,a),dot(p,b))*vec2(.01,.006)
                +vec2(stands,creek)*1.35),1.-smoothstep(.25,.65,pa));
            let bark=mix(.5,noise(vec2(dot(p,c),dot(p,e))*vec2(.032,.021)+combs*.9),
                         1.-smoothstep(.25,.65,pb));
            // A narrow spruce survives along the contour after the slope
            // under it has shrunk to a fraction of a pixel. Project a
            // second octave across the face, including the vertical rise.
            let pitch=vec2(q.x*.113+q.y*.008,f.p.y*.066+q.y*.019);
            let px=max(.113*footprint.x+.008*footprint.y,.066*span.y+.019*footprint.y);
            let twig=(noise(pitch+vec2(combs,bark)*1.68)-.5)*(1.-smoothstep(.44,1.23,px));
            // When the floor is almost edge on, resolve the sunlit
            // shoulders of each clump across the valley instead.
            let lane=vec2(q.x*.069-q.y*.004,q.y*.008+f.p.y*.051);
            let streak=crust(lane+vec2(creek,combs)*1.83);
            let line_px=max(.069*footprint.x+.004*footprint.y,.008*footprint.y+.051*span.y);
            let shoots=streak*(1.-smoothstep(.47,1.07,line_px));
            let grain=twig+.63*shoots.x;
            let wood=.32*stands+.15*creek+.29*combs+.24*bark;
            let aspect=dot(n.xz,sun.xz);
            let limit=height+208.*(.5-wood)-83.*grain+62.*aspect-37.*crest+35.*(.5-exposure);
            let forest=(1.-smoothstep(319.,480.,limit))*smoothstep(.68,.91,n.y);
            let crag=q+vec2(0.9,-0.6)*height;
            let ledge=vec2(q.x+q.y*.38,height*.92+q.y*.12);
            let stone=max(width,span.y);
            let seams=1.-smoothstep(.7,2.5,stone);
            let cracks=.735+seams*(noise(ledge*vec2(.043,.31))-.5)
                +.47*(noise(ledge*vec2(.19,.53))-.5)*(1.-smoothstep(.38,1.6,stone));
            // Broad ribs follow the contours. Use the gradient of the same
            // field for light and exposed rock so ledges have a sunward lip.
            let ribs=crust(crag*vec2(.005,.014));
            let flanks=crust(crag*.038);
            let small=1.-smoothstep(6.,22.,stone);
            let strata=.72+ribs.x+.44*flanks.x*small;
            let steep=smoothstep(.018,.28,1.-n.y);
            let slope_detail=(ribs.yz*vec2(.14,.27)+.135*flanks.yz*small)*steep;
            let normal=normalize(n-vec3(slope_detail.x,0.,slope_detail.y));
            var ice=vec3(.89,.94,1.);
            if steep>0. {
                // Snow holds on the lips of dipping beds, interrupted by
                // chutes. Even a shaded cliff needs relief from skylight.
                let shelf=vec2(q.x*.63+q.y*.77,height+.19*q.y+.13*q.x);
                let fracture=vec2(q.x-.73*q.y+.31*height,height+.39*q.y-.22*q.x);
                let chips=(noise(fracture*.17)-.5)*(1.-smoothstep(2.,5.,stone));
                let split=(noise(fracture*vec2(.092,.049)+chips*.44)-.5)*(1.-smoothstep(4.,11.,stone));
                let layer=crust(shelf*vec2(.027,.079)+vec2(1.6*flanks.x,1.9*ribs.x+.69*flanks.x+.86*split+.38*chips));
                let beds=1.-smoothstep(3.,13.,stone);
                let chute=1.-abs(2.*flanks.x);
                let ledges=(.24*layer.x+.11*layer.z)*beds+.16*(chute-.67)*small+.27*split+.21*chips;
                let face=1.-normal.y+.32*(strata-.69)+.27*(cracks-.71)+.07*crest;
                // Fractured spurs run down the face. Use elevation and
                // cross-slope distance so walls don't stretch the grain.
                let wall=vec2(q.y+.46*q.x+.18*height,height-.09*q.y);
                let groove=crust(wall*vec2(.031,.009)+vec2(1.8*ribs.x+.74*flanks.x*small,.6*ribs.x));
                let spurs=1.-smoothstep(9.,32.,stone);
                let chipscale=1.-smoothstep(3.,10.,stone);
                let comb=crust(wall*vec2(.092,.042)+vec2(1.6*groove.x,1.4*flanks.x));
                let spur=(.78-abs(groove.y))*.135+.32*groove.x+.24*comb.x*chipscale;
                let grit=(noise(wall*.22+groove.x)-.5)*(1.-smoothstep(1.3,5.,stone));
                let rib=(spur+.17*grit-.077)*spurs;
                let rock=smoothstep(.122,.308,face-ledges+rib)*smoothstep(0.,.1,steep);
                let dust=smoothstep(.045,.37,ledges)*.38;
                let mineral=vec3(.093,.106,.137)*(.52+cracks*.71+.29*layer.x*beds+.46*split+.29*chips);
                ice=mix(ice,mineral,rock*(1.-dust));
                let folds=.28*groove.y*spurs+.21*comb.y*chipscale+.43*grit;
                light*=1.+steep*wild*clamp(.27*layer.z*beds+.23*flanks.x*small+folds,-.65,.69);
            }
            // A stand catches less skylight where the crowns touch. Use
            // the same exposure through both panes, filtered by pixel size.
            let cell=(q-vec2(-1024.,512.))/2560.;
            // The outer mip levels may include crowns even in the clear
            // guard texels. Never extend their shadow along a clamped edge.
            let border=abs(cell-.5);
            let inside=1.-smoothstep(.48,.5,max(border.x,border.y));
            let canopy=textureSampleGrad(canopy_map,ridge_filter,cell,dx.xz/2560.,dy.xz/2560.).rg*inside;
            let needles=(noise(q*.23)-.5)*fine;
            let thicket=clamp(canopy.r*(1.17+.52*needles),0.,1.);
            let shadow_ray=clamp(canopy.g*(1.21+.62*needles),0.,1.);
            let warp=vec2(creek-.5,stands-.5)*310.;
            let margin=(q+warp-vec2(252.,1725.))/vec2(1150.,1280.);
            let remote=smoothstep(.71,1.31,length(margin));
            // Drifted gullies remain pale between stands. Keep real
            // clearings when small crowns have merged into a single pixel.
            let gully=abs(creek-.49+.083*(combs-.5)+.035*(bark-.5));
            let hollow=smoothstep(.12,.55,-crest+.13*(bark-.5));
            let bank=(1.-smoothstep(28.,105.,height))*smoothstep(.25,.62,combs);
            let drainage=(1.-smoothstep(.004,.055,gully))*bank+.38*hollow;
            let wash=1.-smoothstep(6.,24.,height);
            let cover=wood+.098*crest+.22*grain-.22*drainage-.23*wash;
            let land=remote*smoothstep(4.,23.,height);
            var stand=vec3(0.);
            if land*forest>0. {
                let site=q+vec2(creek,stands)*vec2(101.,130.);
                let pixel=sqrt(dx.xz*dx.xz+dy.xz*dy.xz);
                stand=stand_light(site,cover,n,pixel);
            }
            let timber=stand.x*land;
            let crown=(.74+.27*combs+.19*crest)*(.86+.28*exposure);
            let rim=.74*max(0.,shoots.y)+1.52*stand.y;
            let flank=rim/(1.+.26*rim)*exposure*(1.-storm);
            let grove=vec3(.015,.043,.047)*crown+vec3(.18,.15,.12)*flank
                +vec3(.16,.214,.254)*max(0.,.22+needles+.69*(bark-.5)+.78*grain);
            let shadowed=stand.z*land*forest*exposure*(1.-shadow_ray)*(1.-.91*storm);
            let cool=mix(vec3(1.),powder_shadow,.7*shadowed);
            let snow_floor=mix(ice,vec3(.092,.15,.22),thicket*.85)*cool;
            let slope=mix(snow_floor,grove,forest*timber);
            rgb=mix(rgb,slope,wild);
            let ridge_light=max(0.,dot(normal,sun))-max(0.,dot(n,sun));
            light+=beam*ridge_light*wild;
            light*=mix(vec3(1.),vec3(.32,.46,.69),shadow_ray*wild*(1.-.69*storm)*(.48+.52*exposure));
            light*=mix(1.,.74+.33*strata+.21*crest,wild);
        }
        // Wind scours little streaks across the trail. Fade fine structure
        // before it aliases at speed, including on small split-screen panes.
        if d<180. {
            let packed=1.-smoothstep(10.,31.,f.rgb.r+edge*4.);
            let fresh=1.-packed*(1.-.48*storm);
            let fade=1.-smoothstep(65.,180.,d);
            let band=crust(q*vec2(.37,.086)+edge*.14);
            let drift=crust(vec2(.094*q.x+.22*q.y,.13*q.y-.25*q.x));
            let resolved=1.-smoothstep(.21,.65,dot(footprint,vec2(2.1,.37)));
            var fluting=vec3(0.);
            if resolved>0. { fluting=crust(q*vec2(2.1,.37)+band.x*.73); }
            let groove=fluting.x*resolved;
            let rut=band.yz*vec2(.082,.019)+fluting.yz*vec2(.059,.010)*resolved;
            let bank=vec2(.38*drift.y-drift.z,.88*drift.y+.52*drift.z);
            // A pass of the tiller is 4.8 m wide. Measure the footprint
            // across its teeth instead of fading the ribs with camera distance.
            let lane=q.x+.13*sin(q.y*.072)+.04*band.x;
            let axis=vec2(1.,.00936*cos(q.y*.072))+.04*band.yz*vec2(.37,.086);
            let pixel=length(vec2(dot(axis,dx.xz),dot(axis,dy.xz)));
            let period=78.*lane;
            let resolved_rib=1.-smoothstep(.013,.041,pixel);
            let rib=sin(period)*resolved_rib;
            let tooth=sin(2.*period)*(1.-smoothstep(.006,.020,pixel));
            let pass_edge=(fract((lane+205.)/4.8)-.5)*4.8;
            let seam=(1.-smoothstep(.012,.092+pixel,abs(pass_edge)))*(1.-smoothstep(.04,.22,pixel));

            // The tiller reaches the whole feature. Riders favour the middle
            // on approach. After the flight their tracks fan out, planing
            // the landing and banking displaced snow to either side.
            let local=vec2(q.x+205.,q.y+f.rgb.b);
            let polished=packed*(1.-.73*storm);
            var passage=0.;
            var apron=0.;
            var banked=0.;
            var scar=0.;
            var ridge=0.;
            var runs=vec4(0.);
            if f.rgb.b < -1.5 && abs(local.x)<9. {
                let offset=local.x+.68*band.x+.65*drift.x;
                passage=(1.-smoothstep(1.,5.6,abs(local.x+1.4*band.x)))
                    *smoothstep(-44.,-14.,local.y)*(1.-smoothstep(24.,49.,local.y));
                apron=smoothstep(7.,21.,local.y)*(1.-smoothstep(34.,50.,local.y))
                    *(1.-smoothstep(3.,8.,abs(local.x+1.8*band.x)));
                let fan=abs(offset)-(.65+.072*local.y);
                let impact=apron*polished;
                let smear=clamp(.38+.8*band.x+.66*drift.x+.74*groove,0.,1.);
                banked=impact*(1.-smoothstep(.05,1.62,abs(fan)))*(.39+.86*smear);
                scar=impact*(1.-smoothstep(-.9,.84,fan))*(.23+.77*smear);
                ridge=-.16*clamp(fan*2.2,-1.,1.)*sign(offset)*banked;
                runs=park_cuts(local,f.rgb.b,dx.xz,dy.xz,band.x,groove+.55*drift.x)*polished;
            }
            let wear=smoothstep(-.32,.42,.68*drift.x+.62*band.x+.51*groove+.49*apron);
            let groomed=packed*(1.-.59*storm)*(1.-.96*wear)*(1.-.81*passage);
            let churn=packed*max(wear,passage)+.64*fresh;
            // Trade tiny clods for oblique heel scrapes in the trafficked
            // lane. Both sit on the same bands of wind crust at all scales.
            let grains=dot(footprint,vec2(6.4,2.9));
            var broken=vec3(0.);
            if grains<.59 {
                let chunks=crust(q*vec2(6.4,2.9)+vec2(fluting.x,band.x)*.67);
                broken=chunks*vec3(.153,.125,.063)*(.12+.88*churn)*(1.-smoothstep(.17,.59,grains));
            }
            let reach=length(footprint);
            if passage>0. && reach<.56 {
                let angular=vec2(.82*q.x+.57*q.y,-.57*q.x+.82*q.y);
                let scrape=crust(angular*vec2(1.12,1.51)+band.x*.69+drift.x*.47);
                let slopes=vec2(.918*scrape.y-.861*scrape.z,.638*scrape.y+1.238*scrape.z);
                broken+=vec3(.13*scrape.x,.108*slopes)*passage*polished*(1.-smoothstep(.17,.56,reach));
            }
            let comb=(.103*rib-.026*tooth-.118*seam*clamp(21.*pass_edge,-1.,1.))*groomed;
            var track=vec3(0.);
            if packed>0. {
                let cuts=old_cut(q,dx.xz,dy.xz,true)+old_cut(q,dx.xz,dy.xz,false);
                track=cuts*packed*(1.-.66*storm)*(.63+.59*wear);
            }
            let tilt=(rut*(.64+.58*fresh+.74*wear)+.112*bank*(.67+fresh+.27*wear)
                +broken.yz+axis*comb+track.yz+vec2(ridge,0.)+runs.zw)*fade;
            let facet=normalize(n-vec3(tilt.x,0.,tilt.y));
            let sunward=dot(facet,sun);
            let relief=max(0.,sunward)-max(0.,dot(n,sun));
            // Ice shows the sky at a glancing angle and the low sun in a
            // narrow lobe. Keep the shaded facets blue, even in the trough.
            let ice=(scar+.5*runs.x)*fade;
            var sheen=0.;
            if ice>0. {
                let facing=clamp(-dot(facet,dir),0.,1.);
                let shine=max(0.,dot(reflect(dir,facet),sun));
                let glancing=1.-facing;
                let rim=glancing*glancing;
                sheen=(.31*pow(shine,16.)+.14*rim*rim)*smoothstep(0.,.24,sunward)*ice;
            }
            light+=beam*(relief+sheen)+ambient*(.48*(facet.y-n.y)+.32*relief*(1.-exposure*(1.-storm)));
            rgb*=vec3(1.)+fade*(vec3(.094,.087,.073)*banked-vec3(.27,.18,.075)*scar
                +vec3(.93,.92,.85)*runs.y-vec3(1.08,.94,.69)*runs.x);
            let marks=track.x-.106*seam*groomed;
            let trough=(.5-.5*cos(period))*resolved_rib*groomed;
            let grain_pixel=max(length(dx.xz),length(dy.xz));
            var grain=0.;
            if grain_pixel<.016 {
                grain=(noise(q*66.)-.5)*(1.-smoothstep(.005,.016,grain_pixel));
            }
            let spark=pow(max(0.,dot(reflect(dir,facet),sun)),18.)*max(0.,grain)*smoothstep(0.,.22,dot(facet,sun));
            light+=vec3(spark)*exposure*(1.-storm)*(1.-smoothstep(6.,20.,d));
            rgb*=1.+(.165*band.x+.164*drift.x+.17*groove+broken.x+marks-.054*trough)*fade
                +.10*grain*(1.-smoothstep(3.,12.,d));
        }
        // A thin sprayed line follows both shoulders up to the actual crest.
        // Broken lines open out over the landing. Leave the bypass unmarked.
        if f.rgb.b < -1.5 && d<230. {
            let along=q.y+f.rgb.b;
            let side=abs(q.x+205.);
            let blur=clamp(.045+footprint.x*.45,.045,.26);
            let lip=max(abs(along)-.4,side-6.);
            let border=max(abs(side-5.85)-.19,abs(along+11.)-11.);
            let apron=max(abs(side-5.85)-.19,abs(along-23.)-16.);
            let dash=abs(fract((along-1.)/6.)-.5)*6.-1.85;
            let line=min(min(lip,border),max(apron,dash));
            let dye=(1.-smoothstep(-blur,blur,line+.075*edge))*(1.-smoothstep(115.,230.,d));
            rgb=mix(rgb,vec3(.012,.20,.64),dye*(.81+.1*edge));
        }
        // Each pane has its own timing line. Filter the two rows of dye
        // into a solid band when a square covers less than a pixel.
        let delta=q-view.finish.xy;
        if view.finish.z>0. && abs(delta.y)<3. && abs(delta.x)<22. && d<200. {
            let cell=view.finish.w;
            let blur=clamp(footprint*.55,vec2(.035),vec2(.8));
            let mask=1.-smoothstep(-blur,blur,abs(delta)-vec2(view.finish.z,cell)+.055*edge);
            let wave=sin(delta*3.141593/cell);
            let weave=smoothstep(-blur*3.,blur*3.,wave);
            let check=mix(.5,.5+2.*(weave.x-.5)*(weave.y-.5),1.-smoothstep(.38,1.,max(footprint.x,footprint.y)/cell));
            rgb=mix(rgb,vec3(.012,.057,.16),mask.x*mask.y*(.16+.77*check)*(1.-smoothstep(95.,200.,d)));
        }
        // Blue snow dye on the wing runout. Use world coordinates to
        // follow the rolled ground without a second depth-tested surface.
        if abs(q.x+205.)<24. && q.y>2340. && q.y<2520. && d<550. {
            let local=q-vec2(-205.,2475.);
            let side=abs(local.x);
            let ring=abs(length(local)-10.)-.56;
            let bull=length(local)-2.25;
            let rail=max(abs(side-16.)-.26,abs(fract(local.y/20.+.5)-.5)*20.-5.);
            let tick=max(abs(side-13.)-2.9,abs(fract(local.y/40.+.5)-.5)*40.-.46);
            let mark=min(min(rail,tick),min(ring,bull))+.17*edge;
            let blur=.07+d*.00095;
            let dye=(1.-smoothstep(-blur,blur,mark))*(1.-smoothstep(310.,550.,d));
            let pigment=mix(vec3(.008,.17,.53),vec3(.92,.12,.012),select(0.,1.,bull<blur));
            rgb=mix(rgb,pigment,dye*(.93-.19*storm+.06*edge));
        }
        // The inlet reflects blue sky below the snow line. Avoid sampling
        // trail or rock colours on sea-level triangles.
        if height<3. {
            let width=max(footprint.x,footprint.y);
            // The upper bowl looks along the inlet at a grazing angle. A
            // pixel there spans metres across the water and hundreds along it.
            let wave=(noise(q*vec2(.001,.003))-.5)*(1.-smoothstep(150.,590.,width))
                +.69*(noise(q*vec2(.004,.01))-.5)*(1.-smoothstep(49.,210.,width));
            // Intersect the reflected slope with the opposite bank. A rough
            // surface softens the outline and breaks it into wind ripples.
            var bank=0.;
            for (var i=1;i<=5;i++) {
                let reach=2300.*f32(i);
                let uv=ridge_uv+dir.zx*(reach/30720.);
                let y=textureSampleLevel(ridge_map,ridge_filter,uv,2.).a;
                let side=abs(uv-.5);
                let angle=2700.*y*y/reach+dir.y+.06*wave;
                bank=max(bank,smoothstep(-.048,.066,angle)*(1.-smoothstep(.45,.5,max(side.x,side.y))));
            }
            let glint=pow(max(0.,dot(reflect(dir,vec3(0.,1.,0.)),sun)),55.)*exposure*(1.-.96*storm);
            let reflection=pow(1.-abs(dir.y),5.);
            let sky=mix(vec3(.31,.56,.67),vec3(.028,.124,.173),bank*survey);
            let water=mix(vec3(.009,.069,.105),sky,reflection)*(.52+.48*exposure);
            let cover=1.-smoothstep(.4,2.1,height);
            rgb=mix(rgb,water*(1.+.43*wave)+vec3(1.,.63,.32)*glint*max(0.,.45+wave),cover);
            light=mix(light,vec3(.89-storm*.4),cover);
        }
    }
    if f.rgb.g<0. && !terrain {
        rgb.g=-rgb.g;
        if d<185. {
            let branch=f.p.xz+f.p.y*vec2(.43,1.17);
            let twig=max(span.x,span.z)+span.y;
            let speck=(noise(branch*6.)-.5)*(1.-smoothstep(.06,.18,twig))
                +.45*(noise(branch*17.)-.5)*(1.-smoothstep(.02,.07,twig));
            let local=1.-smoothstep(50.,185.,d);
            rgb*=1.+speck*local*.56;
            // Powder lodged between the dark sprays, broken up in world space.
            if rgb.r<.065 {
                rgb+=vec3(.25,.33,.41)*local*smoothstep(.18,.51,speck)*max(0.,n.y+.4);
            }
        }
    }
    let shadow=occlusion(world,n,fitted);
    light*=mix(vec3(1.),powder_shadow,shadow*(1.-storm*.68)*exposure);
    var colour=rgb*light;
    if deck {
        let metal=cut==19u || (cut==20u && f.rgb.x<.19);
        let lacquer=cut==17u || cut==18u;
        let refl=reflect(dir,n);
        let rim=1.-clamp(dot(n,-dir),0.,1.);
        let sky=mix(vec3(.19,.345,.58),vec3(.47,.54,.62),storm);
        let bounce=mix(vec3(.66,.74,.85)*(1.-.24*storm),sky,smoothstep(-.14,.12,refl.y));
        let gloss=select(select(.016,.037+.086*foil,lacquer),.28,metal);
        let glint=pow(max(0.,dot(refl,sun)),select(select(22.,74.,lacquer),128.,metal))
            *smoothstep(0.,.22,dot(n,sun));
        colour+=rgb*bounce*(.17+.28*(1.-n.y)*.5)+bounce*(gloss+.16*rim*rim*rim)
            +vec3(1.,.87,.73)*glint*(1.-shadow)*(1.-storm*.92)*select(gloss*8.,1.32,metal);
        if cut==17u && view.palms[0].w>0. {colour*=1.-.65*palm_cover(f.p);}
    }else if hardware {
        let finish=select(cut,21u,cut==24u);
        colour=rider_light(rgb,finish,n,dir,storm,shadow,dot(dn,dn),garment.w);
        if foil>0. {colour=mix(colour,rider_light(rgb,5u,n,dir,storm,shadow,dot(dn,dn),garment.w),foil);}
    }else if fitted {
        colour=rider_light(rgb,cut,n,dir,storm,shadow,dot(dn,dn),garment.w);
    }
    if terrain {
        let peak=max(colour.r,max(colour.g,colour.b));
        let hot=max(peak-.81,0.);
        colour*=1.-hot*hot/((.19+hot)*max(.001,peak));
    }
    return vec4(atmosphere(colour,dir,d,height,storm),1.);
}

// Powder is translucent and scatters skylight even behind a ridge.
// Keep the grain in material space so a puff doesn't shimmer with camera motion.
struct SnowSample {
    @builtin(position) clip:vec4f,
    @location(0) p:vec3f,
    @location(1) n:vec3f,
    @location(2) @interpolate(perspective,centroid) rgb:vec3f,
}
@vertex fn spray_vs(@location(0) p:vec3f,@location(1) n:vec3f,@location(2) rgb:vec3f)->SnowSample {
    // Measure the width of a cut at pixel centres. Centroid interpolation
    // would move the samples on either side of a narrow MSAA triangle.
    return SnowSample(view.vp*vec4(p-view.eye.xyz,1.),p,n,rgb);
}
@fragment fn spray_fs(f:SnowSample)->@location(0) vec4<f32> {
    let pixel=length(vec2(dpdx(f.n.x),dpdy(f.n.x)));
    let span=fwidth(f.p.xz);
    if f.rgb.y < -1.5 {
        // Twin amber running lights. The hot annulus grows through
        // the diffuser on boost, keeping the blades visible at trim.
        let radius=length(f.n.xy);
        let boost=smoothstep(.58,.98,f.rgb.x);
        let width=clamp(.032+.55*pixel,.032,.124);
        let rim=1.-smoothstep(.01,.01+width,abs(radius-.292));
        let bloom=exp(-6.4*radius*radius)*(1.-smoothstep(.7,.99,radius));
        let core=1.-smoothstep(.19,.34,radius);
        let glow=.98*rim+boost*(.7*bloom+.66*core);
        let strength=clamp(.23*f.rgb.x+boost,0.,1.);
        return vec4(mix(vec3(1.,.22,.018),vec3(1.,.89,.49),clamp(core*boost+.65*rim,0.,1.)),
            clamp(glow*strength,0.,.95));
    }
    if f.rgb.y<-.5 {
        // Interpolate the gaps inside the steel and hold the nearest
        // edge's height through the penumbra. Distances are in metres.
        let x=f.n.x;
        let w=max(f.rgb.x,.002);
        let h=mix(f.n.y,f.n.z,clamp(.5+.5*x/w,0.,1.));
        let outside=max(abs(x)-w,0.);
        let radius=length(vec2(outside/.055,max(0.,h)/.057));
        let shade=1.-smoothstep(.08,1.,radius);
        let near=1.-smoothstep(.026,.075,pixel);
        let visible=smoothstep(-.016,-.003,h);
        // These are linear values. Keep even a dyed patch in the
        // shadow of a tree darker than its unoccluded surroundings.
        let skirt=shade*(.42+.58*shade);
        let intensity=mix(.55,.44,view.eye.w);
        return vec4(powder_shadow*.022,intensity*skirt*near*visible*f.rgb.z);
    }
    if f.rgb.y>.5 {
        // x runs from -1 to 1 across the swept base. A hard, narrow
        // trench catches the sun on its inner wall. A sideways slide
        // planes a wide bed with ridges only at the shoulders.
        let fine=1.-smoothstep(.21,.88,pixel);
        let detail=1.-smoothstep(.016,.055,max(span.x,span.y));
        let chop=(noise(f.p.xz*17.)-.5)*detail;
        let broad=smoothstep(.32,.93,f.rgb.z);
        let x=f.n.x+.17*chop*(1.-.6*broad);
        let across=abs(x);
        let bank=clamp(.44+1.15*f.n.y*x,0.,1.);
        let rim=mix(.67,.87,broad);
        let scale=mix(1.,1.75,broad);
        let slope=(across-rim)*scale;
        let ridge=1.-smoothstep(.025,.245,abs(slope));
        let shoulder=ridge*bank;
        let floor=1.-smoothstep(rim-.39/scale,rim,across);
        let inner=smoothstep(.04,.32,across)*(1.-smoothstep(.32,.62,across))*(1.-broad);
        // The bed slopes up toward either shoulder. The gradient
        // changes sign again on the outer face of the raised lip.
        let wall=-f.n.z*sign(x)*(inner*.55+shoulder*clamp(-9.*slope,-1.,1.));
        let shadow=occlusion(f.p,vec3(0.,1.,0.),false)*(1.-.68*view.eye.w);
        let sheltered=mix(vec3(1.),powder_shadow,shadow);
        let daylight=(1.-.77*view.eye.w)*(1.-shadow);
        let base=mix(vec3(.245,.375,.556),vec3(.56,.68,.82),broad*.48+chop*.22);
        let blue=base+vec3(1.,.84,.68)*(.39*wall*daylight*fine);
        let crest=vec3(1.,.99,.97)+vec3(.37,.32,.24)*wall*daylight;
        let snow=mix(blue,crest,shoulder*(.64+.36*fine))*sheltered;
        let feather=1.-smoothstep(.88,1.,across);
        let density=.235+.22*floor+.34*shoulder+.19*chop;
        let coverage=(1.-smoothstep(.72,2.8,pixel))*(1.-smoothstep(85.,145.,distance(f.p,view.eye.xyz)));
        let tint=snow*mix(vec3(1.),vec3(.8,.88,.99),view.eye.w);
        return vec4(tint,clamp(feather*coverage*f.rgb.x*density,0.,1.));
    }
    let uv=f.n.xy;
    let q=uv*2.8+vec2(f.n.z,f.n.z*.37);
    let fleck=noise(q)*.72+noise(q*3.7)*.28;
    let radial=max(0.,1.-dot(uv,uv));
    let veil=radial*radial*(.32+1.28*fleck);
    let tint=mix(vec3(.39,.55,.74),vec3(1.,.99,.96),clamp(.43+.49*fleck+.34*uv.y,0.,1.));
    let ice=tint*mix(vec3(1.),vec3(.84,.9,.99),view.eye.w);
    return vec4(ice,clamp(veil*f.rgb.x,0.,1.));
}
