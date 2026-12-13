import assert from "node:assert/strict";
import test from "node:test";
import * as THREE from "../../../vendor/three.module.js";
import { createChase } from "../chase.js";

const pose = { x_m:30, y_m:100, z_m:70, yaw_rad:0, roll_rad:.2, pitch_rad:.1, main_rotor_rpm:300 };
test("free-flight camera follows the sim pose, clears terrain and freezes on pause", () => {
  const chase = createChase(THREE);
  const camera = new THREE.PerspectiveCamera(70, 16/9, .3, 32000);
  const scene = new THREE.Scene();
  scene.add(chase.group);
  assert.equal(chase.group.visible, false);
  chase.update(pose, camera, .02, () => 110);
  assert.deepEqual(chase.group.position.toArray(), [30,100,-70]);
  assert.equal(camera.position.y,112);
  const [, main, tail] = chase.group.children;
  const spin = main.rotation.y;
  assert.ok(spin > 0 && tail.rotation.x > 0);
  chase.update(pose, camera, 0, () => 110);
  assert.equal(main.rotation.y, spin);
  chase.hide();
  assert.ok(!chase.group.visible);
  chase.update({...pose,yaw_rad:Math.PI/2}, camera, .02, () => 0);
  assert.ok(camera.position.x < pose.x_m);
  chase.dispose();
  assert.equal(scene.children.length, 0);
});
test("chase hull is a single finite mesh and the complete silhouette fits three draws", () => {
  const chase = createChase(THREE);
  assert.equal(chase.group.children.length, 3);
  const hull = chase.group.children[0];
  assert.ok(hull.geometry.attributes.position.count / 3 <= 1100);
  const normal = hull.geometry.attributes.normal;
  for (let i=0; i<normal.count; i++)
    assert.ok(Math.hypot(normal.getX(i), normal.getY(i), normal.getZ(i)) > .99);
  hull.geometry.computeBoundingBox();
  assert.ok(Math.abs(hull.geometry.boundingBox.min.y+.315)<.001);
  chase.dispose();
});

test("both rotors resolve at rest, blur with speed and release their materials", () => {
  const chase = createChase(THREE);
  const camera = new THREE.PerspectiveCamera();
  const discs = chase.group.children.slice(1);
  let released = 0;
  chase.update({...pose,main_rotor_rpm:0},camera,.02,() => 0);
  for (const { material } of discs) {
    material.addEventListener("dispose", () => { released++; });
    assert.equal(material.uniforms.exposure.value, 0);
    assert.equal(material.forceSinglePass, true);
    assert.equal(material.depthWrite, false);
  }
  chase.update(pose,camera,.02,() => 0);
  const [main,tail] = discs.map(m => m.material.uniforms.exposure.value);
  assert.ok(0 < main && main < tail && tail <= 1);
  chase.dispose();
  assert.equal(released,2);
});
