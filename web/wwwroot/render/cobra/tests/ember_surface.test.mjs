import test from "node:test";
import assert from "node:assert/strict";
import * as THREE from "../../../vendor/three.module.js";
import { bindApronSurface } from "../ember_surface.js";

test("the standard apron shader tracks the live hover target and releases its texture", () => {
  const material = new THREE.MeshStandardMaterial();
  bindApronSurface(THREE, material);
  const { vertexShader, fragmentShader } = THREE.ShaderLib.standard;
  const program = { uniforms: {}, vertexShader, fragmentShader };
  material.onBeforeCompile(program);
  assert.match(program.vertexShader, /vApronWorld =/);
  assert.match(program.fragmentShader, /emberTarget\.y/);
  assert.match(program.fragmentShader, /vApronWorld - emberAircraft\.xy/);
  const { emberGrit, emberAircraft, emberTarget } = program.uniforms;
  assert.equal(program.uniforms.emberWash.value, material.userData.apron.wash);
  assert.equal(emberTarget.value, material.userData.apron.target);
  assert.equal(emberAircraft.value, material.userData.apron.aircraft);
  assert.ok(emberGrit.value.image.data.byteLength <= 65536);
  let released = false;
  emberGrit.value.addEventListener("dispose", () => { released = true; });
  material.dispose();
  assert.ok(released);
});
