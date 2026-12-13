// A single vertex-coloured shell plus two spinning meshes. No offscreen camera.
import { colors, vertices, triangles } from "./chase_model.js?v=__RELEASE_BUILD__";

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
  const blur = new THREE.MeshBasicMaterial({ color:0x283239, transparent:true, opacity:.45, depthWrite:false });
  const rotor = new THREE.Mesh(new THREE.BoxGeometry(12.6,.035,.29), blur);
  rotor.position.set(0,2.61,.75);
  const tail = new THREE.Mesh(new THREE.BoxGeometry(.035,2.1,.12), blur);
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
      rotor.rotation.y += Math.max(0, pose.main_rotor_rpm || 0) * Math.PI / 30 * step;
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
      blur.dispose();
    },
  };
}
