import assert from "node:assert/strict";
import test from "node:test";
import * as THREE from "../../../vendor/three.module.js";
import { createCanyonSkyline } from "../canyon_skyline.js";

test("one distant ridge mesh wraps outside the flight area, facing the valley", () => {
  const lateLight = { value: 1 };
  const sun = new THREE.Vector3(.5,.28,-.82).normalize();
  const {geometry,material} = createCanyonSkyline(THREE,sun,lateLight);
  assert.equal(material.uniforms.lateLight, lateLight);
  assert.ok(geometry.index.count/3 < 13000);
  const {position, normal} = geometry.attributes;
  for (let i=0; i<position.count; i++) {
    const x = position.getX(i), z = position.getZ(i);
    assert.ok(Math.hypot(x,z) > 8000*Math.SQRT2);
    assert.ok(Number.isFinite(position.getY(i)));
    assert.ok(x*normal.getX(i)+z*normal.getZ(i) < 0);
  }
  geometry.dispose();
  material.dispose();
});
