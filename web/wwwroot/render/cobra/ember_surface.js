// Camp coordinates are metres around the pad. Keep the wear pattern anchored
// to the mesh, and the helicopter shadow in world coordinates through turns.
export function bindApronSurface(THREE, material) {
  let seed = 0x165a;
  const bytes = new Uint8Array(256 * 256);
  for (let i = 0; i < bytes.length; i++) {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    bytes[i] = seed >>> 24;
  }
  const grit = new THREE.DataTexture(bytes, 256, 256, THREE.RedFormat);
  grit.generateMipmaps = true;
  grit.wrapS = grit.wrapT = THREE.RepeatWrapping;
  grit.minFilter = THREE.LinearMipMapLinearFilter;
  grit.magFilter = THREE.LinearFilter;
  grit.needsUpdate = true;
  material.addEventListener("dispose", () => grit.dispose());
  const aircraft = new THREE.Vector4(0, 0, 1000, 0);
  const target = new THREE.Vector2(0, 0);
  const wash = new THREE.Vector2();
  material.userData.apron = { aircraft, target, wash };
  material.customProgramCacheKey = () => "ember-apron-1";
  material.onBeforeCompile = program => {
    program.uniforms.emberGrit = { value: grit };
    program.uniforms.emberAircraft = { value: aircraft };
    program.uniforms.emberTarget = { value: target };
    program.uniforms.emberWash = { value: wash };
    program.vertexShader = `
      varying vec3 vApron;
      varying vec2 vApronWorld;
    ` + program.vertexShader.replace("#include <begin_vertex>", `
      #include <begin_vertex>
      vApron = position;
      vApronWorld = (modelMatrix * vec4(position, 1.0)).xz;
    `);
    program.fragmentShader = `
      varying vec3 vApron;
      varying vec2 vApronWorld;
      uniform sampler2D emberGrit;
      uniform vec4 emberAircraft;
      uniform vec2 emberTarget;
      uniform vec2 emberWash;
    ` + program.fragmentShader.replace("#include <color_fragment>", `
      #include <color_fragment>
      vec2 ground = vApron.xz;
      vec2 uvEmber = ground + vApron.y * vec2(0.35, 0.83);
      float broad = texture2D(emberGrit, uvEmber * 0.00056).r;
      float grains = texture2D(emberGrit, uvEmber * 0.052).r;
      float scuffs = texture2D(emberGrit, uvEmber * vec2(0.0081, 0.0025)).r;
      float rangeM = length(cameraPosition.xz - vApronWorld);
      float localDetail = 1.0 - smoothstep(65.0, 190.0, rangeM);
      float footprint = max(0.01, length(fwidth(ground)));
      diffuseColor.rgb *= 0.78 + 0.38 * broad + (0.37 * grains + 0.28 * scuffs - 0.325) * localDetail;
      if (vApron.y < 0.4 && localDetail > 0.0) {
        if (max(abs(ground.x),abs(ground.y)) < 15.0) {
          vec2 panels = ground / vec2(2.08, 3.65);
          panels.y += 0.5 * mod(floor(panels.x + 0.5), 2.0);
          vec2 joint = abs(fract(panels + 0.5) - 0.5);
          float line = min((0.5 - joint.x)*2.08, (0.5 - joint.y)*3.65);
          float seam = 1.0 - smoothstep(0.012, 0.012 + footprint, line);
          diffuseColor.rgb *= 1.0 - 0.52 * seam * localDetail / (1.0 + 12.0*footprint);
          if (emberTarget.x > 0.0) {
            float arc = abs(length(ground) - emberTarget.x);
            float band = 1.0 - smoothstep(0.065, 0.065 + footprint, arc);
            float turn = atan(ground.x, -ground.y + 0.000001) * 0.15915494;
            float litArc = step(fract(turn), emberTarget.y);
            vec3 guide = mix(vec3(1.0,0.56,0.12),vec3(0.15,1.0,0.54),litArc);
            diffuseColor.rgb = mix(diffuseColor.rgb, guide, 0.86 * band * localDetail);
          }
        }
        if (emberAircraft.z < 16.0) {
          vec2 offset = vApronWorld - emberAircraft.xy;
          vec2 axis = vec2(sin(emberAircraft.w), -cos(emberAircraft.w));
          vec2 body = vec2(dot(offset, axis.yx * vec2(-1.0,1.0)), dot(offset, axis));
          float lift = max(0.0, emberAircraft.z);
          vec2 ellipse = body / (vec2(1.38,3.75) + lift * 0.37);
          vec2 skid = vec2(abs(body.x) - 0.95, max(0.0,abs(body.y) - 1.9));
          float shade = 0.56 * exp(-dot(ellipse,ellipse)) +
            0.42 * exp(-dot(skid,skid)*50.0) * max(0.0,1.0-lift);
          diffuseColor.rgb *= 1.0 - shade * (1.0 - smoothstep(0.0,16.0,lift));
          // Advect streaks radially across the dirt, keeping the centre and
          // touchdown markings clear. The clock freezes with the simulation.
          float radial = length(offset);
          float fan = smoothstep(2.5,6.0,radial) * (1.0-smoothstep(8.0,15.0,radial));
          float force = fan * emberWash.y * (1.0 - smoothstep(1.0,10.0,lift));
          if (force > 0.001) {
            vec2 outward = offset / max(0.1,radial);
            vec2 flow = vec2(radial * 0.012 - emberWash.x * 0.09, dot(outward,vec2(0.23,0.15)));
            float a = textureLod(emberGrit,flow,0.0).r;
            float b = textureLod(emberGrit,vec2(flow.x*0.41,outward.y*0.055),0.0).r;
            float dust = smoothstep(0.18,0.87,a*b) * force;
            diffuseColor.rgb = mix(diffuseColor.rgb,vec3(0.77,0.55,0.31),0.33*dust);
          }
        }
      }
    `);
  };
}
