// Airless sky, sunlit dust and brushed steel. Reuse the surface pass's
// camera, terrain culling, transient geometry and close shadow map.
// Five sizes of noise, each turned against the one before, so that no grid shows.
fn folds(at:vec2f)->f32 {
    var p=at;
    var sum=0.;
    var size=.5;
    for (var i=0;i<5;i++) {
        sum+=size*noise(p);
        p=mat2x2f(.80,.60,-.60,.80)*p*2.07+vec2(17.3,5.1);
        size*=.5;
    }
    return sum/.96875;
}

fn surface_light(f:Sample,dir:vec3f,span:vec3f)->vec4f {
    let mars=view.eye.w== -2.;
    let venus=view.eye.w== -3.;
    let alaska=view.eye.w== -4.;
    let haze=select(vec3(.95,.54,.32),select(vec3(.98,.81,.51),vec3(.76,.88,1.),alaska),venus || alaska);
    if f.material!=0u {
        if mars || venus || alaska {
            let zenith=select(vec3(.46,.22,.13),select(vec3(.85,.52,.19),vec3(.065,.29,.62),alaska),venus || alaska);
            let uv=dir.xz/(abs(dir.y)+.1)+view.eye.xz*.0008;
            let clouds=noise(uv*1.6)*.55+noise(uv*4.)*.27+noise(uv*11.)*.13+noise(uv*29.)*.05;
            var sky=mix(haze,zenith,smoothstep(.0,.73,abs(dir.y)));
            if !mars {
                let amount=select(.15,.63,venus);
                sky=mix(sky,vec3(1.,.96,.86),smoothstep(.29,.73,clouds)*amount);
                if venus && dir.y<0. {sky=mix(sky,vec3(.66,.41,.15)+.56*clouds,smoothstep(0.,.17,-dir.y));}
            }
            return vec4(sky+vec3(1.,.87,.63)*pow(max(dot(dir,sun),0.),160.),1.);
        }
        let axis=normalize(vec3(-.28,.22,1.));
        let u=normalize(cross(vec3(0.,1.,0.),axis));
        let v=cross(axis,u);
        let q=vec2(dot(dir,u),dot(dir,v))/.074;
        let r=length(q);
        if r<1. && dot(dir,axis)>0. {
            let n=vec3(q,sqrt(max(0.,1.-r*r)));
            // Flattened from the far side, so that nothing is drawn out along the edge. North leans to the left.
            let p=mat2x2f(.92,.39,-.39,.92)*(q/(1.+n.z));
            let bend=vec2(folds(p*2.3+7.1),folds(p*2.3-3.7))-.5;
            let land=folds(p*2.1+bend*.9+vec2(4.3,1.6));
            let north=abs(p.y)+.10*(land-.5);
            let shore=smoothstep(.505,.525,land);
            let dry=smoothstep(.42,.62,folds(p*3.7+11.3)-.35*abs(abs(p.y)-.3)+.06);
            let ground=mix(mix(vec3(.050,.105,.036),vec3(.36,.255,.125),dry),vec3(.80,.85,.90),smoothstep(.70,.80,north));
            let sea=mix(vec3(.010,.050,.165),vec3(.025,.150,.260),smoothstep(.44,.51,land));
            // Weather is drawn out along the lines of latitude, and curls.
            let weather=folds(p*vec2(2.6,5.2)+bend*3.4+vec2(1.7,8.9));
            let cloud=smoothstep(.49,.70,weather)*.94;
            let lit=clamp(dot(n,vec3(.81,.37,.31))*1.15,0.,1.);
            let globe=mix(mix(sea,ground,shore),vec3(.93,.95,.98),cloud)*(lit+.012);
            let air=vec3(.16,.42,.90)*pow(r,7.)*(.75*lit+.02);
            return vec4((globe+air)*clamp((1.-r)*70.,0.,1.),1.);
        }
        let star=hash(floor(dir.xy*1350.+dir.z*740.));
        return vec4(vec3(.001,.002,.005)+vec3(.32)*smoothstep(.9994,1.,star),1.);
    }
    var n=normalize(f.n);
    if dot(n,dir)>0. {n= -n;}
    if f.rgb.r>1. {return vec4(f.rgb,1.);}
    let p=f.p;
    var base=f.rgb;
    let ground=abs(base.r-.43)<.001;
    let steel=abs(base.r-.64)<.001;
    if ground && !venus && !alaska {
        // Rotate each scale independently and transform its slopes back into
        // world space. Fade the relief before the far pane undersamples it.
        let pixel=length(span);
        let broad=mat2x2f(.8,.6,-.6,.8);
        let grain=mat2x2f(.384615,-.923077,.923077,.384615);
        let beds=crust(broad*p.xz*.071);
        let drift=crust(grain*p.xz*.54+beds.x*.64);
        let variation=beds.x+.47*drift.x;
        var slope=transpose(grain)*drift.yz*.085*(1.-smoothstep(.32,1.3,pixel));
        var tone=.87+.38*variation;
        if pixel<.27 {
            let dust=crust(broad*p.xz*3.7+drift.x*.84);
            let fade=1.-smoothstep(.045,.27,pixel);
            slope+=transpose(broad)*dust.yz*.096*fade;
            tone+=.15*dust.x*fade;
            if pixel<.075 {
                let grit=crust(grain*p.xz*21.3);
                let fine=1.-smoothstep(.012,.075,pixel);
                slope+=transpose(grain)*grit.yz*.085*fine;
                tone+=.32*grit.x*fine;
                let wave=sin(p.x*11.+p.z*17.+drift.x*6.);
                slope+=vec2(.045,.07)*wave*fine;
                let stone=grain*p.xz*3.;
                let pebble=fract(stone)-.5;
                let size=.05+.21*hash(floor(stone));
                let mask=(1.-smoothstep(size*.61,size,length(pebble)))*fine;
                slope+=transpose(grain)*pebble*mask*3.;
                tone-=.23*mask;
            }
            // Shallow impact pits with a raised sunward lip. A pit including
            // its apron fits inside one cell, so no neighbour loop is needed.
            let cell=grain*p.xz*.37;
            let id=floor(cell);
            let seed=hash(id+37.);
            let centre=.32+.36*vec2(hash(id),hash(id-17.));
            let radius=.045+.17*seed*seed;
            let q=(fract(cell)-centre)/radius;
            let r=length(q)+dust.x*.13;
            let cut=(1.-smoothstep(.68,1.,r))*smoothstep(0.,.64,r);
            let lip=smoothstep(.83,1.02,r)*(1.-smoothstep(1.02,1.4,r));
            let strength=fade*smoothstep(.25,.72,seed);
            slope+=transpose(grain)*q*(.31*lip-.42*cut)*strength;
            tone+=strength*(.19*lip-.15*(1.-smoothstep(.52,.98,r)));
        }
        n=normalize(n+vec3(slope.x,0.,slope.y));
        base=select(vec3(.43,.43,.42),vec3(.68,.275,.115),mars)
            *tone*mix(.87,1.22,smoothstep(-32.,52.,p.x+variation*33.));
    }
    if ground && (venus || alaska) {
        let pixel=length(span);
        let fine=1.-smoothstep(.025,.20,pixel);
        let r=length(p.xz);
        let marks=crust(p.xz*1.7);
        let grit=crust(p.xz*13.);
        let wear=marks.x+.46*fine*grit.x;
        let width=clamp(pixel*.45,.006,.48);
        if venus || r<20. {
            let size=select(vec2(5.),vec2(4.,2.),venus);
            let tile=p.xz/size;
            let edge=abs(fract(tile+.5)-.5)*size;
            let d=min(edge.x,edge.y);
            let seam=(1.-smoothstep(.012,.012+width,d))*.032/(.032+width);
            let bevel=(1.-smoothstep(.02,.09+width,abs(d-.07)))*fine;
            let panel=hash(floor(tile));
            if venus {
                let bolt=1.-smoothstep(.032,.032+width,length(edge-.14));
                let scuff=noise(p.xz*vec2(1.7,28.));
                base=mix(vec3(.16,.21,.28),vec3(.36,.41,.45),panel)*(.91+.14*wear+.15*fine*scuff);
                base+=vec3(.13,.14,.15)*bevel;
                base*=1.-.91*seam-.75*bolt*fine;
                let spec=pow(max(0.,dot(reflect(dir,n),sun)),28.);
                base+=vec3(.44,.33,.23)*spec;
            } else {
                let soot=1.-smoothstep(2.,9.,r+wear*1.8);
                base=vec3(.36,.37,.38)*(.94+.17*wear+.08*panel-.6*seam-.72*soot);
            }
            if abs(r-19.)<.28 || abs(r-224.)<.55 {base=vec3(.91,.52,.06)*(.91+.22*wear);}
            n=normalize(n+vec3(marks.y,0.,marks.z)*.034*fine);
        } else {
            let drift=crust(p.xz*vec2(.13,.31));
            let small=crust(p.xz*vec2(.47,1.3)+drift.x*.85);
            let shape=drift.yz*.115+small.yz*.062*(1.-smoothstep(.16,1.,pixel));
            let frost=smoothstep(.57,.84,n.y+.21*drift.x+.16*small.x);
            n=normalize(n+vec3(shape.x,0.,shape.y));
            let hollow=.81+.19*drift.x+.11*small.x;
            let snow=mix(vec3(.36,.52,.73),vec3(.97,.98,1.),smoothstep(.54,.97,hollow));
            let rockFace=vec3(.16,.18,.21)*(.9+.52*small.x+.38*drift.x);
            base=mix(rockFace,snow,frost);
            base+=vec3(.38)*fine*smoothstep(.41,.5,grit.x)*frost;
        }
    }
    // Broken faces catch grazing light at several scales.
    // Perspective interpolation need not reproduce a flat colour bit for bit.
    let rock=abs(vec4(base.r)-vec4(.17,.81,.49,.27));
    if !ground && any(rock<vec4(.001)) {
        let uv=p.xz+p.y*vec2(.57,.83);
        let face=crust(uv*4.);
        n=normalize(n+vec3(face.y,0.,face.z)*.24);
        base*=.66+.32*face.x+.24*noise(uv*28.);
    }
    var shadow=occlusion(p,n,false);
    if ground {
        let ship=view.finish.xyz;
        let h=clamp(dot(p.xz-ship.xz,-sun.xz)*sun.y/dot(sun.xz,sun.xz),ship.y,ship.y+43.);
        let a=length(p.xz-ship.xz+sun.xz*h/sun.y);
        shadow=max(shadow,1.-smoothstep(3.7,4.8,a));
        base+=vec3(.42,.25,.09)*view.finish.w*max(0.,1.-length(p-ship)/12.);
    }
    let diffuse=max(0.,dot(n,sun))*(1.-shadow);
    var colour=base*(vec3(.115,.135,.17)+vec3(1.37,1.30,1.22)*diffuse);
    let glass=abs(base.b-.18)<.001 && abs(base.r-.042)<.001;
    let enamel=abs(base.r-.89)<.001 || abs(base.r-.04)<.001 || abs(base.r-.97)<.001;
    if steel || glass || enamel {
        let reflection=reflect(dir,n);
        let rim=pow(clamp(1.-abs(dot(n,dir)),0.,1.),3.);
        let horizon=1.-smoothstep(-.18,.06,reflection.y);
        let sky=select(vec3(.016,.026,.047),haze*.62,mars || venus || alaska);
        let floorTint=select(vec3(.46,.45,.43),vec3(.59,.25,.10),mars);
        // The rear glass sees the bright ground under a dark sky. Reflect
        // distant ridges in direction space so the silhouette follows the eye.
        let ridge=.018+.052*noise(reflection.xz*9.);
        let edge=select(.095,.018,glass);
        let land=1.-smoothstep(ridge-edge,ridge+edge,reflection.y);
        let env=mix(sky,floorTint*(.57+.42*horizon),land);
        let bounce=max(0.,-n.y);
        colour+=base*floorTint*(.035+.22*bounce)*(1.-.55*shadow);
        let glint=pow(max(0.,dot(reflection,sun)),select(56.,128.,glass))*(1.-shadow);
        if steel {
            colour=colour*.42+env*vec3(.75,.79,.83)+vec3(.16,.19,.22)*rim;
        } else if glass {
            let tint=vec3(.044,.12,.19)*(1.-smoothstep(.03,.62,reflection.y));
            colour=colour*.26+tint+env*(.3+.54*rim)+vec3(.05,.15,.22)*rim;
        } else {
            colour+=env*(.055+.17*rim);
        }
        colour+=vec3(1.,.91,.8)*glint*select(.52,1.9,steel || glass);
    }
    if mars || venus || alaska {
        let dist=distance(p,view.eye.xyz);
        colour=mix(colour,haze,1.-exp(-dist*select(.0015,.0016,venus)));
    }
    return vec4(colour,1.);
}

// Closest point of the viewing ray to each engine axis. Clip at the
// visible surface so the nozzles, legs and ground hide the hot gas.
fn lunar(f:Sample,dir:vec3f,span:vec3f)->vec4f {
    var colour=surface_light(f,dir,span).rgb;
    let power=view.finish.w;
    if power<=0. {return vec4(colour,1.);}
    let rel=view.finish.xyz-view.eye.xyz;
    let end=distance(f.p,view.eye.xyz);
    let inverse=1./max(.001,dot(dir.xz,dir.xz));
    let closest=dot(rel.xz,dir.xz)*inverse;
    let radius=length(dir.xz*closest-rel.xz);
    if radius<5. && closest<end+5. {
        for(var i=0;i<4;i++) {
            let axis=rel.xz+vec2(select(-1.38,1.38,i<2),select(-1.38,1.38,i%2==0));
            let t=dot(axis,dir.xz)*inverse;
            let y=rel.y+1.54-t*dir.y;
            let along=y/(2.+power*11.);
            if t>0. && t<end && along>0. && along<1. {
                let r=length(dir.xz*t-axis);
                let shock=pow(.5+.5*cos(y*3.4),5.);
                let width=.86-.51*along-.16*shock;
                let core=exp(-3.*r*r/(width*width));
                let fringe=exp(-1.42*r*r);
                let flame=vec3(.09,.31,.89)*fringe+vec3(1.,.74,.39)*core*(.7+shock*2.5);
                colour*=1.-.67*fringe*(1.-along);
                colour+=flame*(1.-smoothstep(.15,1.,along));
            }
        }
    }
    if view.finish.y<13. && f.material==0u && f.p.y<1. {
        let q=f.p.xz-view.finish.xz;
        let r=length(q);
        let dust=folds(q*.34+q/max(.1,r)*view.finish.y);
        let cloud=smoothstep(.22,.74,dust)*(1.-smoothstep(3.,21.,r))*(1.-view.finish.y/13.);
        colour=mix(colour,vec3(.92,.8,.67),cloud*.71);
    }
    return vec4(colour,1.);
}
