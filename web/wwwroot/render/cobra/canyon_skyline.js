// Distant scenery beyond the 16 km square flight area. The nearest foothill
// starts outside its corners. World-space rings preserve parallax in a turn.
export function createCanyonSkyline(THREE, sun, lateLight) {
  const columns = 768;
  const rows = 5;
  const positions = [];
  const indices = [];
  const layers = [];
  let seed = 919;
  function random() {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed / 4294967296;
  }
  for (let layer = 0; layer < 2; layer++) {
    // Periodic ridged noise. Short spurs follow the long watershed and
    // gradually subside toward the valley. Wrap the indices at true north.
    const start = positions.length / 3;
    const profile = new Float32Array(columns);
    for (let stride = 96; stride >= 1; stride = Math.floor(stride / 2)) {
      const knots = Array.from({length: columns / stride}, random);
      for (let i = 0; i < columns; i++) {
        const j = Math.floor(i / stride);
        const f = i / stride - j;
        const v = knots[j] * (1-f) + knots[(j+1) % knots.length] * f;
        profile[i] += (1 - Math.abs(2*v - 1)) * Math.pow(stride / 96, .72);
      }
    }
    for (let i = 0; i < columns; i++) {
      const angle = i * 2 * Math.PI / columns;
      const ridge = 0.038 + 0.079 * profile[i] + layer * 0.045;
      const crest = 13800 + layer * 4400 + 480 * Math.sin(11 * angle + layer);
      for (let j = 0; j < rows; j++) {
        const rise = j / (rows - 1);
        const r = crest - (1-rise) * (1550 + 270 * Math.cos(angle*35));
        const h = rise * ridge * crest + (1-rise) * (-330 + 230 * random());
        positions.push(r * Math.cos(angle), h, r * Math.sin(angle));
        layers.push(layer);
        if (j === rows - 1) continue;
        const a = start + i * rows + j;
        const b = start + ((i+1) % columns) * rows + j;
        indices.push(a,b,a+1, b,b+1,a+1);
      }
    }
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.setAttribute("layer", new THREE.Float32BufferAttribute(layers, 1));
  geometry.setIndex(indices);
  geometry.computeVertexNormals();
  const material = new THREE.ShaderMaterial({
    uniforms: { lateLight, key: {value:sun} },
    vertexShader: `
      attribute float layer;
      uniform float lateLight;
      uniform vec3 key;
      varying vec3 paint;
      void main() {
        vec3 ray = normalize(position - cameraPosition);
        float forwardGlow = pow(max(0.0, dot(ray, key)), 4.0);
        float altitude = smoothstep(80.0, 3000.0, position.y);
        float relief = smoothstep(-0.22, 0.78, dot(normal, key));
        vec3 rock = mix(vec3(0.063,0.112,0.135),vec3(0.094,0.066,0.103),lateLight);
        rock += relief * mix(vec3(0.11,0.115,0.103),vec3(0.235,0.105,0.047),lateLight);
        vec3 air = mix(vec3(0.32,0.445,0.505),vec3(0.515,0.246,0.174),lateLight);
        air += forwardGlow * mix(vec3(0.065),vec3(0.45,0.19,0.045),lateLight);
        float veil = mix(0.95,0.26 + 0.34 * layer,altitude);
        paint = mix(rock,air,veil);
        gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
      }
    `,
    fragmentShader: `
      varying vec3 paint;
      void main() {
        gl_FragColor = vec4(paint,1.0);
        #include <tonemapping_fragment>
        #include <colorspace_fragment>
      }
    `,
  });
  const mesh = new THREE.Mesh(geometry,material);
  mesh.name = "Distant limestone ranges";
  mesh.renderOrder = -999;
  return mesh;
}
