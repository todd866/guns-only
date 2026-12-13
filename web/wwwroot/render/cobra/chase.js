// A single vertex-coloured shell plus two spinning meshes. No offscreen camera.
import { colors, vertices, triangles } from "./chase_model.js?v=__RELEASE_BUILD__";

// Integrate a pair of sweeping blades over a short virtual shutter. At idle
// the silhouette resolves into separate blades. This also avoids strobing
// long straight bars at low frame rates. Each disc is a single transparent draw.
function rotorDisc(THREE, radius, chord, tail = false) {
  const geometry = new THREE.CircleGeometry(radius, tail ? 32 : 64);
  if (tail) geometry.rotateY(Math.PI / 2);
  else geometry.rotateX(-Math.PI / 2);
  const material = new THREE.ShaderMaterial({
    uniforms: { exposure: { value: 0 }, halfChord: { value: chord / (2 * radius) } },
    transparent: true, depthWrite: false, side: THREE.DoubleSide, forceSinglePass: true,
    vertexShader: `
      varying vec2 blade;
      void main() {
        blade = uv * 2.0 - 1.0;
        gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
      }
    `,
    fragmentShader: `
      varying vec2 blade;
      uniform float exposure;
      uniform float halfChord;
      void main() {
        float r = length(blade);
        float edge = max(0.001, fwidth(r));
        float smear = r * exposure;
        float width = halfChord + smear;
        float mask = 1.0 - smoothstep(halfChord - edge, width + edge, abs(blade.y));
        float tip = smoothstep(0.91, 0.92, r);
        float opacity = mask * sqrt(halfChord / width) + exposure * (0.16 + tip * 0.17);
        opacity *= 1.0 - smoothstep(1.0 - edge, 1.0, r);
        gl_FragColor = vec4(mix(vec3(0.017,0.025,0.031),vec3(0.91,0.48,0.095),tip),
                            min(0.96, opacity));
        #include <tonemapping_fragment>
        #include <colorspace_fragment>
      }
    `,
  });
  return new THREE.Mesh(geometry, material);
}

export function createChase(THREE) {
  const group = new THREE.Group();
  group.name = "Canyon chase";
  const palette = colors.map(hex => new THREE.Color(hex));
  const points = new Float32Array(triangles.length * 9);
  const paint = new Float32Array(points.length);
  let cursor = 0;
  for (const [slot, a, b, c] of triangles) {
    for (const index of [a,b,c]) {
      points.set(vertices[index], cursor);
      palette[slot].toArray(paint, cursor);
      cursor += 3;
    }
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(points, 3));
  geometry.setAttribute("color", new THREE.BufferAttribute(paint, 3));
  geometry.computeVertexNormals();
  const hull = new THREE.Mesh(geometry, new THREE.MeshStandardMaterial({
    vertexColors:true, roughness:.49, metalness:.12, side:THREE.DoubleSide,
  }));
  hull.castShadow = hull.receiveShadow = true;
  group.add(hull);
  const rotor = rotorDisc(THREE, 6.3, .29);
  rotor.position.set(0,2.61,.75);
  const tail = rotorDisc(THREE, 1.05, .12, true);
  tail.position.set(-.3,2.58,8.21);
  group.add(rotor, tail);
  const aim = new THREE.Vector3();
  let bearing = null;
  group.visible = false;
  return {
    group,
    hide() { group.visible = false; bearing = null; },
    update(pose, camera, dt, groundAt) {
      group.visible = true;
      const yaw = pose.yaw_rad;
      const step = Math.min(.1, Math.max(0, dt));
      if (bearing === null) bearing = yaw;
      const delta = yaw - bearing;
      bearing += Math.atan2(Math.sin(delta), Math.cos(delta)) * (1 - Math.exp(-6 * step));
      group.position.set(pose.x_m, pose.y_m, -pose.z_m);
      group.rotation.set(pose.pitch_rad, -yaw, -pose.roll_rad, "YXZ");
      const angularSpeed = Math.max(0, pose.main_rotor_rpm || 0) * Math.PI / 30;
      rotor.material.uniforms.exposure.value = Math.min(.65, angularSpeed / 96);
      tail.material.uniforms.exposure.value = Math.min(.95, angularSpeed * 4.7 / 96);
      rotor.rotation.y += angularSpeed * step;
      tail.rotation.x = rotor.rotation.y * 4.7;
      // Offset from the tail so the pilot can see the pad between the skids.
      const side = Math.sin(bearing), forward = Math.cos(bearing);
      const back = camera.aspect < 1 ? 23 : 16;
      const x = pose.x_m - side * back + forward * 5;
      const z = -pose.z_m + forward * back + side * 5;
      camera.position.set(x, Math.max(pose.y_m + 6.4, groundAt(x, -z) + 2), z);
      aim.set(pose.x_m + side * 2, pose.y_m + 1.1, -pose.z_m - forward * 2);
      camera.lookAt(aim);
    },
    dispose() {
      group.removeFromParent();
      geometry.dispose();
      hull.material.dispose();
      rotor.geometry.dispose();
      tail.geometry.dispose();
      rotor.material.dispose();
      tail.material.dispose();
    },
  };
}
