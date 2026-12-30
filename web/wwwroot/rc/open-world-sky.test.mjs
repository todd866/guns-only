import test from 'node:test';
import assert from 'node:assert/strict';
import * as T from '../vendor/three.module.js';
import {PIXAR_WORLD} from './visuals.js';
import {createWorldSky} from './open-world/sky.js';
test('world sky survives asynchronous HDR background replacement by the polish renderer', () => {
  const scene = new T.Scene();
  scene.fog = new T.Fog('#ffffff', 1, 100);
  const sun = {},
    hemi = {},
    contactSun = {},
    sky = createWorldSky({scene, sun, hemi, contactSun});
  scene.background = new T.DataTexture(new Uint8Array(4), 1, 1);
  sky.update(0, [0, 0, 0], false);
  assert.ok(scene.background.isColor);
  const day = scene.background.clone(),
    dayAmbient = hemi.intensity;
  scene.background = new T.DataTexture(new Uint8Array(4), 1, 1);
  sky.update(600, [0, 0, 0], true);
  assert.ok(scene.background.isColor);
  assert.notEqual(scene.background.getHex(), day.getHex());
  assert.ok(hemi.intensity > 0);
  assert.ok(hemi.intensity < dayAmbient);
  sky.dispose();
  assert.equal(scene.children.length, 0);
});

test('the world clock honours the authored daylight rig and keeps the classic night', () => {
  const sample = (preset, time, night = false) => {
    const scene = new T.Scene(), sun = {}, hemi = {}, contactSun = {};
    scene.fog = new T.Fog('#ffffff', 1, 100);
    const sky = createWorldSky({scene, sun, hemi, contactSun, preset});
    const {day} = sky.update(time, [0, 0, 0], night);
    sky.dispose();
    return [sun.intensity, hemi.intensity, contactSun.intensity, day];
  };
  assert.deepEqual(sample(PIXAR_WORLD, 0), [PIXAR_WORLD.sun[1], PIXAR_WORLD.hemi[2], 0, 1]);
  assert.deepEqual(sample(PIXAR_WORLD, 0, true), sample(null, 600));
  assert.deepEqual(sample(PIXAR_WORLD, 1200), sample(PIXAR_WORLD, 0));
  const [key, fill, rim, day] = sample(PIXAR_WORLD, 300);
  assert.ok(day > 0 && day < 1 && key < PIXAR_WORLD.sun[1] && fill < PIXAR_WORLD.hemi[2]);
  assert.ok(rim > 0 && rim < 0.3);
});
