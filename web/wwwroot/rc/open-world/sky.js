import {createNightEnvironment} from './night-environment.js';
import * as T from '../../vendor/three.module.js';
import {daylight} from './daylight.mjs';
export function createWorldSky({scene, sun, hemi, contactSun, renderer, preset}) {
  const background = new T.Color(),
    nightEnvironment = renderer ? createNightEnvironment(renderer) : null;
  let dayEnvironment = scene.environment;
  const starsGeometry = new T.BufferGeometry(),
    starsPositions = [];
  for (let i = 0; i < 500; i++) {
    const a = i * 2.399963,
      z = 0.1 + 0.9 * (((i * 73) % 499) / 499),
      r = Math.sqrt(1 - z * z);
    starsPositions.push(Math.cos(a) * r * 12000, z * 12000, Math.sin(a) * r * 12000);
  }
  starsGeometry.setAttribute('position', new T.Float32BufferAttribute(starsPositions, 3));
  const starsMaterial = new T.PointsMaterial({
      color: '#dce8ff',
      size: 13,
      sizeAttenuation: true,
      fog: false,
      transparent: true,
      depthWrite: false
    }),
    stars = new T.Points(starsGeometry, starsMaterial);
  stars.frustumCulled = false;
  scene.add(stars);
  const day = new T.Color('#83b9df'),
    night = new T.Color('#182a48'),
    fogDay = new T.Color('#b9c9cf'),
    fogNight = new T.Color('#283a51');
  const skyMaterial = new T.ShaderMaterial({
    side: T.BackSide,
    depthWrite: false,
    fog: false,
    uniforms: {
      daylight: {value: 1},
      zenith: {value: new T.Color('#0877d8')},
      horizon: {value: new T.Color('#c8dce3')},
      dark: {value: new T.Color('#071528')}
    },
    vertexShader: `varying vec3 direction; void main(){direction=position;gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);}`,
    fragmentShader: `
 varying vec3 direction;uniform float daylight;uniform vec3 zenith,horizon,dark;
 float hash(vec2 p){return fract(sin(dot(p,vec2(127.1,311.7)))*43758.5453);}
 float noise(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+vec2(1,1)),f.x),f.y);}
 void main(){vec3 d=normalize(direction);float h=max(d.y,0.);vec3 col=mix(horizon,zenith,pow(h,.2));
 // Direction-space clouds keep their rounded silhouette near the horizon;
 // planar projection stretched the old noise into long white shards.
 vec2 p=vec2(atan(d.z,d.x)*3.,d.y*8.);
 float n=noise(p)*.49+noise(p*2.03+4.7)*.25+noise(p*4.1+9.2)*.14+noise(p*8.2+2.3)*.08+noise(p*16.4)*.04;
 float clouds=smoothstep(.65,.72,n)*smoothstep(.04,.15,h)*(1.-smoothstep(.65,.95,h));
 vec3 cloud=mix(vec3(.68,.78,.87),vec3(1.,.98,.91),smoothstep(.58,.78,n));
 col=mix(col,cloud,clouds*.92);col=mix(dark,col,daylight);
 gl_FragColor=vec4(col,1.);
 #include <tonemapping_fragment>
 #include <colorspace_fragment>
 }`
  });
  const skyGeometry = new T.SphereGeometry(18000, 24, 12),
    sky = new T.Mesh(skyGeometry, skyMaterial);
  sky.frustumCulled = false;
  sky.renderOrder = -10;
  scene.add(sky);
  const geo = new T.SphereGeometry(0.6, 8, 6),
    mat = new T.MeshBasicMaterial({color: '#ffffff'}),
    lights = new T.InstancedMesh(geo, mat, 18),
    o = new T.Object3D(),
    c = new T.Color();
  lights.frustumCulled = false;
  scene.add(lights);
  for (let i = 0; i < 18; i++)
    lights.setColorAt(i, c.set(i % 3 === 0 ? '#f87070' : i % 3 === 1 ? '#91ffb9' : '#f5f3bd'));
  return {
    update(seconds, pos, forceNight) {
      const v = daylight(seconds, forceNight);
      if (nightEnvironment) {
        if (scene.environment !== nightEnvironment.texture) dayEnvironment = scene.environment;
        scene.environment = v.night > 0.7 ? nightEnvironment.texture : dayEnvironment;
      }
      sky.position.set(...pos);
      skyMaterial.uniforms.daylight.value = v.day;
      stars.position.set(...pos);
      stars.visible = v.night > 0.05;
      starsMaterial.opacity = v.night * 0.8;
      background.copy(night).lerp(day, v.day);
      scene.background = background;
      scene.fog.color.copy(fogNight).lerp(fogDay, v.day);
      // The authored afternoon has one warm key and diffuse sky fill. Fade
      // the opposite rim light in at dusk, retaining the existing night rig.
      if (preset) {
        sun.intensity = preset.sun[1] * v.day + (0.3 * 0.72 + 0.24) * v.night;
        hemi.intensity = preset.hemi[2] * v.day + (0.85 * 0.65 + 0.18) * v.night;
        contactSun.intensity = 0.3 * v.night;
        if (renderer) renderer.toneMappingExposure = preset.exposure * v.day + v.night;
      } else {
        sun.intensity = v.sun * 0.72 + v.night * 0.24;
        hemi.intensity = Math.max(0.38, v.ambient * 0.65) + v.night * 0.18;
        contactSun.intensity = 0.3;
        if (renderer) renderer.toneMappingExposure = 1 - 0.1 * v.day;
      }
      lights.visible = v.night > 0.1;
      // Five conventional night-wave flights and one friendly alien, parallel to the runways.
      for (let i = 0; i < 6; i++) {
        const along = ((seconds * (i === 5 ? 23 : 34) + i * 110) % 900) - 450;
        for (let j = 0; j < 3; j++) {
          o.position.set(
            pos[0] + along * 0.656 + (j - 1) * 3,
            pos[1] + 85 + i * 12 + (i === 5 ? Math.sin(seconds) * 4 : 0),
            pos[2] - along * 0.755 + i * 20
          );
          o.updateMatrix();
          lights.setMatrixAt(i * 3 + j, o.matrix);
        }
      }
      lights.instanceMatrix.needsUpdate = true;
      return v;
    },
    dispose() {
      sky.removeFromParent();
      skyGeometry.dispose();
      skyMaterial.dispose();
      lights.removeFromParent();
      geo.dispose();
      mat.dispose();
      stars.removeFromParent();
      starsGeometry.dispose();
      starsMaterial.dispose();
      nightEnvironment?.dispose();
    }
  };
}
