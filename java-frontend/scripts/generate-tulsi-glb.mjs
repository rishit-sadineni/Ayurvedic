import fs from 'node:fs';
import path from 'node:path';
import sharp from 'sharp';
import * as THREE from 'three';
import { GLTFExporter } from 'three/examples/jsm/exporters/GLTFExporter.js';

const LEAF_SCAN_PATH =
  '/Users/sathwikreddygiri/.gemini/antigravity/brain/872e0eef-2c06-45a3-b93e-fdd1f7af474b/tropical_leaf_specimen_1797314638595.jpg';
const SOIL_SCAN_PATH =
  '/Users/sathwikreddygiri/.gemini/antigravity/brain/872e0eef-2c06-45a3-b93e-fdd1f7af474b/organic_potting_soil_texture_1797238462506.jpg';

if (typeof globalThis.FileReader === 'undefined') {
  globalThis.FileReader = class {
    readAsArrayBuffer(blob) {
      blob.arrayBuffer().then((buf) => {
        this.result = buf;
        this.onloadend?.({ target: this });
        this.onload?.({ target: this });
      });
    }
    readAsDataURL(blob) {
      blob.arrayBuffer().then((buf) => {
        const b64 = Buffer.from(buf).toString('base64');
        this.result = `data:${blob.type || 'image/png'};base64,${b64}`;
        this.onloadend?.({ target: this });
        this.onload?.({ target: this });
      });
    }
  };
}

if (typeof globalThis.ImageData === 'undefined') {
  globalThis.ImageData = class {
    constructor(data, width, height) {
      this.data = data;
      this.width = width;
      this.height = height;
    }
  };
}

class MockCanvas {
  constructor() {
    this.width = 512;
    this.height = 512;
    this._rgba = null;
    this._flipY = false;
  }

  getContext() {
    const self = this;
    return {
      fillStyle: '#000000',
      fillRect(_x, _y, w, h) {
        self.width = w;
        self.height = h;
        const hex = String(this.fillStyle).replace('#', '');
        const r = parseInt(hex.slice(0, 2) || 'ff', 16);
        const g = parseInt(hex.slice(2, 4) || 'ff', 16);
        const b = parseInt(hex.slice(4, 6) || 'ff', 16);
        const buf = Buffer.alloc(w * h * 4);
        for (let i = 0; i < w * h; i++) {
          buf[i * 4] = r;
          buf[i * 4 + 1] = g;
          buf[i * 4 + 2] = b;
          buf[i * 4 + 3] = 255;
        }
        self._rgba = buf;
      },
      translate() {},
      scale(_sx, sy) {
        if (sy < 0) self._flipY = true;
      },
      putImageData(imageData) {
        self._rgba = Buffer.from(imageData.data);
        self.width = imageData.width;
        self.height = imageData.height;
      },
      getImageData(_x, _y, w, h) {
        const data = self._rgba
          ? new Uint8ClampedArray(self._rgba)
          : new Uint8ClampedArray(w * h * 4);
        return { data, width: w, height: h };
      },
      drawImage(src) {
        if (src?.data) {
          self._rgba = Buffer.from(src.data);
          self.width = src.width;
          self.height = src.height;
        } else if (src?._rgba) {
          self._rgba = Buffer.from(src._rgba);
          self.width = src.width;
          self.height = src.height;
        }
      },
    };
  }

  toBlob(callback, mimeType = 'image/png') {
    let pipeline = sharp(this._rgba, {
      raw: {
        width: this.width,
        height: this.height,
        channels: 4,
      },
    });
    if (this._flipY) {
      pipeline = pipeline.flip();
    }
    const outPromise =
      mimeType === 'image/jpeg'
        ? pipeline.jpeg({ quality: 92 }).toBuffer()
        : pipeline.png({ compressionLevel: 7 }).toBuffer();

    outPromise.then((buf) => {
      callback(new Blob([buf], { type: mimeType }));
    });
  }
}

if (typeof globalThis.HTMLCanvasElement === 'undefined') {
  globalThis.HTMLCanvasElement = MockCanvas;
}

if (typeof globalThis.document === 'undefined') {
  globalThis.document = {
    createElementNS(_ns, tag) {
      return this.createElement(tag);
    },
    createElement(tag) {
      if (tag === 'canvas') return new MockCanvas();
      return {};
    },
  };
}

/**
 * Rich, saturated Urban Bloom emerald greens calibrated so that studio lighting +
 * subtle emissive translucency renders crisp deep green blades, dark vein grooves,
 * and bright pale-green midribs just like the reference photograph.
 */
async function buildLeafTextures(size = 512) {
  const trimmed = await sharp(LEAF_SCAN_PATH)
    .trim({ threshold: 14 })
    .resize(size - 20, size - 14, {
      fit: 'contain',
      background: { r: 255, g: 255, b: 255, alpha: 1 },
    })
    .extend({
      top: 14,
      bottom: 0,
      left: 10,
      right: 10,
      background: { r: 255, g: 255, b: 255, alpha: 1 },
    })
    .ensureAlpha()
    .raw()
    .toBuffer({ resolveWithObject: true });

  const w = trimmed.info.width;
  const h = trimmed.info.height;
  const src = trimmed.data;

  const matureRgba = new Uint8Array(w * h * 4);
  const midRgba = new Uint8Array(w * h * 4);
  const youngRgba = new Uint8Array(w * h * 4);
  const heightField = new Float32Array(w * h);

  for (let i = 0; i < w * h; i++) {
    const r0 = src[i * 4];
    const g0 = src[i * 4 + 1];
    const b0 = src[i * 4 + 2];
    const maxC = Math.max(r0, g0, b0);
    const minC = Math.min(r0, g0, b0);
    const sat = maxC - minC;
    const lum0 = 0.299 * r0 + 0.587 * g0 + 0.114 * b0;

    let a = 255;
    if (lum0 > 236 && sat < 26) {
      a = 0;
    } else if (lum0 > 205 && sat < 38) {
      a = Math.max(0, Math.min(255, Math.round(((236 - lum0) / 31) * 255)));
    }

    const normLum = Math.max(0, Math.min(1, (lum0 / 255 - 0.14) / 0.68));
    heightField[i] = normLum;

    // Deep contrast curve preserving rich dark emerald valleys & bright midrib highlights
    const nr = Math.pow(r0 / 255, 1.32);
    const ng = Math.pow(g0 / 255, 1.12);
    const nb = Math.pow(b0 / 255, 1.45);

    // 1. Deep glossy Urban Bloom emerald (outer & mid mature leaves)
    matureRgba[i * 4] = Math.min(255, Math.round(nr * 0.68 * 255));
    matureRgba[i * 4 + 1] = Math.min(255, Math.round(ng * 0.78 * 255));
    matureRgba[i * 4 + 2] = Math.min(255, Math.round(nb * 0.55 * 255));
    matureRgba[i * 4 + 3] = a;

    // 2. Balanced medium emerald-leaf green
    midRgba[i * 4] = Math.min(255, Math.round(nr * 0.78 * 255));
    midRgba[i * 4 + 1] = Math.min(255, Math.round(ng * 0.88 * 255));
    midRgba[i * 4 + 2] = Math.min(255, Math.round(nb * 0.62 * 255));
    midRgba[i * 4 + 3] = a;

    // 3. Slightly fresher inner leaf green
    youngRgba[i * 4] = Math.min(255, Math.round(nr * 0.90 * 255));
    youngRgba[i * 4 + 1] = Math.min(255, Math.round(ng * 0.98 * 255));
    youngRgba[i * 4 + 2] = Math.min(255, Math.round(nb * 0.68 * 255));
    youngRgba[i * 4 + 3] = a;
  }

  const dilate = (rgba) => {
    const copy = new Uint8Array(rgba);
    for (let pass = 0; pass < 8; pass++) {
      const snap = new Uint8Array(copy);
      for (let y = 1; y < h - 1; y++) {
        for (let x = 1; x < w - 1; x++) {
          const idx = y * w + x;
          if (snap[idx * 4 + 3] > 60) continue;
          let sr = 0;
          let sg = 0;
          let sb = 0;
          let cnt = 0;
          for (let dy = -1; dy <= 1; dy++) {
            for (let dx = -1; dx <= 1; dx++) {
              const nIdx = (y + dy) * w + (x + dx);
              if (snap[nIdx * 4 + 3] > 60) {
                sr += snap[nIdx * 4];
                sg += snap[nIdx * 4 + 1];
                sb += snap[nIdx * 4 + 2];
                cnt++;
              }
            }
          }
          if (cnt > 0) {
            copy[idx * 4] = Math.round(sr / cnt);
            copy[idx * 4 + 1] = Math.round(sg / cnt);
            copy[idx * 4 + 2] = Math.round(sb / cnt);
          }
        }
      }
    }
    return copy;
  };

  const matureBleed = dilate(matureRgba);
  const midBleed = dilate(midRgba);
  const youngBleed = dilate(youngRgba);

  const normalRgba = new Uint8Array(w * h * 4);
  const roughRgba = new Uint8Array(w * h * 4);
  const strength = 4.2;

  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const xm = Math.max(0, x - 1);
      const xp = Math.min(w - 1, x + 1);
      const ym = Math.max(0, y - 1);
      const yp = Math.min(h - 1, y + 1);

      const tl = heightField[ym * w + xm];
      const tc = heightField[ym * w + x];
      const tr = heightField[ym * w + xp];
      const ml = heightField[y * w + xm];
      const mr = heightField[y * w + xp];
      const bl = heightField[yp * w + xm];
      const bc = heightField[yp * w + x];
      const br = heightField[yp * w + xp];

      const dX = tr + 2 * mr + br - (tl + 2 * ml + bl);
      const dY = bl + 2 * bc + br - (tl + 2 * tc + tr);

      const nx = -dX * strength;
      const ny = -dY * strength;
      const nz = 1.0;
      const len = Math.sqrt(nx * nx + ny * ny + nz * nz);

      const idx = (y * w + x) * 4;
      normalRgba[idx] = Math.round(((nx / len) * 0.5 + 0.5) * 255);
      normalRgba[idx + 1] = Math.round(((ny / len) * 0.5 + 0.5) * 255);
      normalRgba[idx + 2] = Math.round(((nz / len) * 0.5 + 0.5) * 255);
      normalRgba[idx + 3] = 255;

      // Smooth waxy satin ribs (roughness ~0.28..0.52) matching Urban Bloom sheen
      const hVal = heightField[y * w + x];
      const rough = Math.round(Math.max(72, Math.min(138, (1.0 - hVal * 0.52) * 145)));
      roughRgba[idx] = rough;
      roughRgba[idx + 1] = rough;
      roughRgba[idx + 2] = rough;
      roughRgba[idx + 3] = 255;
    }
  }

  const makeTex = (data, isColor) => {
    const tex = new THREE.DataTexture(data, w, h, THREE.RGBAFormat);
    tex.colorSpace = isColor ? THREE.SRGBColorSpace : THREE.NoColorSpace;
    tex.flipY = false;
    tex.needsUpdate = true;
    return tex;
  };

  return {
    matureMap: makeTex(matureBleed, true),
    midMap: makeTex(midBleed, true),
    youngMap: makeTex(youngBleed, true),
    normalMap: makeTex(normalRgba, false),
    roughnessMap: makeTex(roughRgba, false),
  };
}

async function buildSoilTextures(size = 512) {
  const res = await sharp(SOIL_SCAN_PATH)
    .resize(size, size, { fit: 'cover' })
    .ensureAlpha()
    .raw()
    .toBuffer({ resolveWithObject: true });

  const w = res.info.width;
  const h = res.info.height;
  const albedo = new Uint8Array(res.data);
  const normal = new Uint8Array(w * h * 4);
  const heightField = new Float32Array(w * h);

  for (let i = 0; i < w * h; i++) {
    const lum = (0.3 * albedo[i * 4] + 0.59 * albedo[i * 4 + 1] + 0.11 * albedo[i * 4 + 2]) / 255;
    heightField[i] = lum;
  }

  const strength = 3.6;
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const xm = Math.max(0, x - 1);
      const xp = Math.min(w - 1, x + 1);
      const ym = Math.max(0, y - 1);
      const yp = Math.min(h - 1, y + 1);

      const dX = heightField[y * w + xp] - heightField[y * w + xm];
      const dY = heightField[yp * w + x] - heightField[ym * w + x];

      const nx = -dX * strength;
      const ny = -dY * strength;
      const nz = 1.0;
      const len = Math.sqrt(nx * nx + ny * ny + nz * nz);
      const idx = (y * w + x) * 4;
      normal[idx] = Math.round(((nx / len) * 0.5 + 0.5) * 255);
      normal[idx + 1] = Math.round(((ny / len) * 0.5 + 0.5) * 255);
      normal[idx + 2] = Math.round(((nz / len) * 0.5 + 0.5) * 255);
      normal[idx + 3] = 255;
    }
  }

  const map = new THREE.DataTexture(albedo, w, h, THREE.RGBAFormat);
  map.colorSpace = THREE.SRGBColorSpace;
  map.needsUpdate = true;

  const normalMap = new THREE.DataTexture(normal, w, h, THREE.RGBAFormat);
  normalMap.colorSpace = THREE.NoColorSpace;
  normalMap.needsUpdate = true;

  return { map, normalMap };
}

function createUrbanBloomPot() {
  // Smooth rounded matte-white ceramic pot from the Urban Bloom reference
  const pts = [
    new THREE.Vector2(0.0, 0.0),
    new THREE.Vector2(0.39, 0.0),
    new THREE.Vector2(0.47, 0.03),
    new THREE.Vector2(0.56, 0.12),
    new THREE.Vector2(0.63, 0.28),
    new THREE.Vector2(0.65, 0.48),
    new THREE.Vector2(0.63, 0.70),
    new THREE.Vector2(0.605, 0.82),
    new THREE.Vector2(0.59, 0.855),
    new THREE.Vector2(0.555, 0.855),
    new THREE.Vector2(0.542, 0.76),
    new THREE.Vector2(0.51, 0.68),
    new THREE.Vector2(0.0, 0.68),
  ];

  const geo = new THREE.LatheGeometry(pts, 96);
  geo.computeVertexNormals();

  const pos = geo.attributes.position;
  const colors = new Float32Array(pos.count * 3);
  for (let i = 0; i < pos.count; i++) {
    const y = pos.getY(i);
    const r = Math.hypot(pos.getX(i), pos.getZ(i));
    let shade = 1.0;
    if (y < 0.04) shade = 0.94;
    if (r < 0.545 && y > 0.67 && y < 0.80) shade = 0.90;
    colors[i * 3] = 0.978 * shade;
    colors[i * 3 + 1] = 0.975 * shade;
    colors[i * 3 + 2] = 0.966 * shade;
  }
  geo.setAttribute('color', new THREE.BufferAttribute(colors, 3));

  const mat = new THREE.MeshStandardMaterial({
    vertexColors: true,
    roughness: 0.28,
    metalness: 0.02,
  });

  const mesh = new THREE.Mesh(geo, mat);
  mesh.name = 'CeramicPot';
  mesh.castShadow = true;
  mesh.receiveShadow = true;
  return mesh;
}

function createOrganicSoil(soilTex) {
  const geo = new THREE.CylinderGeometry(0.54, 0.50, 0.10, 40, 10, false);
  const pos = geo.attributes.position;
  const colors = new Float32Array(pos.count * 3);

  for (let i = 0; i < pos.count; i++) {
    const x = pos.getX(i);
    const y = pos.getY(i);
    const z = pos.getZ(i);
    const r = Math.hypot(x, z);

    if (y > 0.01) {
      const mound = Math.max(0, 0.022 * (1 - Math.pow(r / 0.54, 1.4)));
      const clump = Math.sin(x * 20 + z * 14) * 0.006 + Math.cos(x * 31 - z * 27) * 0.004;
      pos.setY(i, y + mound + clump);
    }

    const ao = r > 0.45 ? 0.72 : 1.0;
    colors[i * 3] = ao;
    colors[i * 3 + 1] = ao;
    colors[i * 3 + 2] = ao;
  }
  geo.setAttribute('color', new THREE.BufferAttribute(colors, 3));
  geo.computeVertexNormals();

  const mat = new THREE.MeshStandardMaterial({
    map: soilTex.map,
    normalMap: soilTex.normalMap,
    normalScale: new THREE.Vector2(1.2, 1.2),
    vertexColors: true,
    roughness: 0.94,
    metalness: 0.0,
  });

  const mesh = new THREE.Mesh(geo, mat);
  mesh.name = 'OrganicSoil';
  mesh.position.y = 0.73;
  mesh.receiveShadow = true;
  return mesh;
}

/**
 * High-resolution 3D leaf blade with ACTUAL sculpted 3D corrugated pinnate vein ribs,
 * central midrib keel, V-cupping, and smooth outward arch.
 */
function createLeafCardGeometry({
  length = 0.84,
  width = 0.42,
  outwardArch = 0.12,
  cup = 0.048,
  twist = 0.05,
}) {
  const segU = 20;
  const segV = 26;
  const positions = [];
  const uvs = [];
  const indices = [];

  for (let iv = 0; iv <= segV; iv++) {
    const v = iv / segV;
    const midribY =
      Math.sin(v * Math.PI * 0.65) * (outwardArch * 0.55) -
      Math.pow(v, 1.9) * outwardArch;
    const twistAngle = (v - 0.15) * twist;
    const bladeMask = Math.sin(Math.pow(Math.max(0, (v - 0.08) / 0.92), 0.8) * Math.PI);

    for (let iu = 0; iu <= segU; iu++) {
      const u = iu / segU;
      const uCentered = u - 0.5;
      const absU = Math.abs(uCentered) * 2; // 0 at midrib -> 1 at edge

      const rawX = uCentered * width;
      const rawZ = v * length;

      // Real 3D corrugated pinnate vein ribs (catching studio highlights in 3D!)
      const veinRib =
        Math.sin((v * 11.5 - absU * 2.8) * Math.PI * 2) *
        0.0085 *
        bladeMask *
        Math.sin(absU * Math.PI);

      // Subtle central midrib channel/keel + V-cupping
      const cupY =
        Math.pow(absU, 1.25) * cup * Math.sin(v * Math.PI) + veinRib;

      const cosT = Math.cos(twistAngle);
      const sinT = Math.sin(twistAngle);
      const x = rawX * cosT - cupY * sinT;
      const y = midribY + rawX * sinT + cupY * cosT;

      positions.push(x, y, rawZ);
      uvs.push(u, 1 - v);
    }
  }

  for (let iv = 0; iv < segV; iv++) {
    for (let iu = 0; iu < segU; iu++) {
      const a = iv * (segU + 1) + iu;
      const b = a + 1;
      const c = a + (segU + 1);
      const d = c + 1;
      indices.push(a, c, b);
      indices.push(b, c, d);
    }
  }

  const geo = new THREE.BufferGeometry();
  geo.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geo.setAttribute('uv', new THREE.Float32BufferAttribute(uvs, 2));
  geo.setIndex(indices);
  geo.computeVertexNormals();
  return geo;
}

function createGreenPetioleStem(points, rBottom, rTop, sharedMat) {
  const curve = new THREE.CatmullRomCurve3(points);
  const segs = 18;
  const radSegs = 8;
  const geo = new THREE.TubeGeometry(curve, segs, rBottom, radSegs, false);

  const pos = geo.attributes.position;
  for (let i = 0; i <= segs; i++) {
    const t = i / segs;
    const center = curve.getPointAt(t);
    const scale = (rBottom * (1 - t) + rTop * t) / rBottom;
    for (let j = 0; j <= radSegs; j++) {
      const idx = i * (radSegs + 1) + j;
      if (idx < pos.count) {
        pos.setXYZ(
          idx,
          center.x + (pos.getX(idx) - center.x) * scale,
          center.y + (pos.getY(idx) - center.y) * scale,
          center.z + (pos.getZ(idx) - center.z) * scale
        );
      }
    }
  }
  geo.computeVertexNormals();

  const mesh = new THREE.Mesh(geo, sharedMat);
  mesh.castShadow = true;
  mesh.receiveShadow = true;
  return mesh;
}

function seededRandom(seed) {
  let s = seed % 2147483647;
  if (s <= 0) s += 2147483646;
  return () => {
    s = (s * 16807) % 2147483647;
    return (s - 1) / 2147483646;
  };
}

async function generate() {
  const rand = seededRandom(909);
  const leafTex = await buildLeafTextures(512);
  const soilTex = await buildSoilTextures(512);

  const root = new THREE.Group();
  root.name = 'UrbanBloomPlantRoot';

  root.add(createUrbanBloomPot());
  root.add(createOrganicSoil(soilTex));

  const leafMaterials = [
    new THREE.MeshStandardMaterial({
      map: leafTex.matureMap,
      normalMap: leafTex.normalMap,
      normalScale: new THREE.Vector2(1.4, 1.4),
      roughnessMap: leafTex.roughnessMap,
      roughness: 0.32,
      metalness: 0.02,
      alphaTest: 0.44,
      side: THREE.DoubleSide,
    }),
    new THREE.MeshStandardMaterial({
      map: leafTex.midMap,
      normalMap: leafTex.normalMap,
      normalScale: new THREE.Vector2(1.3, 1.3),
      roughnessMap: leafTex.roughnessMap,
      roughness: 0.30,
      metalness: 0.02,
      alphaTest: 0.44,
      side: THREE.DoubleSide,
    }),
    new THREE.MeshStandardMaterial({
      map: leafTex.youngMap,
      normalMap: leafTex.normalMap,
      normalScale: new THREE.Vector2(1.15, 1.15),
      roughnessMap: leafTex.roughnessMap,
      roughness: 0.28,
      metalness: 0.02,
      alphaTest: 0.44,
      side: THREE.DoubleSide,
    }),
  ];

  const leafGeos = [
    createLeafCardGeometry({ length: 0.88, width: 0.42, outwardArch: 0.07, cup: 0.052, twist: 0.05 }),
    createLeafCardGeometry({ length: 0.82, width: 0.40, outwardArch: 0.11, cup: 0.048, twist: -0.06 }),
    createLeafCardGeometry({ length: 0.76, width: 0.37, outwardArch: 0.14, cup: 0.044, twist: 0.04 }),
    createLeafCardGeometry({ length: 0.66, width: 0.32, outwardArch: 0.12, cup: 0.038, twist: -0.04 }),
  ];

  const petioleMat = new THREE.MeshStandardMaterial({
    color: new THREE.Color('#235216'),
    roughness: 0.44,
    metalness: 0.0,
  });

  const stemsGroup = new THREE.Group();
  stemsGroup.name = 'PlantPetioles';
  const foliageGroup = new THREE.Group();
  foliageGroup.name = 'PlantFoliage';

  let leafCounter = 0;

  const spawnStalkAndLeaf = ({
    baseR,
    angle,
    stalkTopY,
    spreadR,
    leafPitch,
    leafYawOffset = 0,
    leafRoll = 0,
    scale = 1,
    ageBand = 0,
    geoIdx = 0,
  }) => {
    const p0 = new THREE.Vector3(Math.cos(angle) * baseR, 0.74, Math.sin(angle) * baseR);
    const p2 = new THREE.Vector3(
      Math.cos(angle) * spreadR,
      stalkTopY,
      Math.sin(angle) * spreadR
    );
    const p1 = p0
      .clone()
      .lerp(p2, 0.5)
      .add(new THREE.Vector3(-Math.cos(angle) * 0.025, 0.04, -Math.sin(angle) * 0.025));

    stemsGroup.add(createGreenPetioleStem([p0, p1, p2], 0.013, 0.007, petioleMat));

    const curve = new THREE.CatmullRomCurve3([p0, p1, p2]);
    const tangent = curve.getTangentAt(1);
    const yaw = Math.atan2(tangent.x, tangent.z) + leafYawOffset;

    const holder = new THREE.Group();
    holder.name = `LeafNode_${leafCounter++}`;
    holder.position.copy(p2).addScaledVector(tangent, -0.05);
    holder.rotation.set(leafPitch, yaw, leafRoll, 'YXZ');

    const mesh = new THREE.Mesh(leafGeos[geoIdx], leafMaterials[ageBand]);
    mesh.scale.setScalar(scale);
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    holder.add(mesh);
    foliageGroup.add(holder);
  };

  // Exact Urban Bloom sculptural arrangement:
  // 1. Tall central upright leaves (facing sideways/3-quarter so ribbed faces catch light!)
  [
    { angle: 2.85, stalkTopY: 1.32, spreadR: 0.08, pitch: -1.16, yawOff: 0.35, roll: 0.14, scale: 1.04, ageBand: 1, geoIdx: 0 },
    { angle: 1.55, stalkTopY: 1.30, spreadR: 0.12, pitch: -1.04, yawOff: 0.20, roll: -0.18, scale: 1.00, ageBand: 0, geoIdx: 0 },
    { angle: 4.55, stalkTopY: 1.28, spreadR: 0.12, pitch: -1.02, yawOff: -0.25, roll: 0.16, scale: 0.98, ageBand: 1, geoIdx: 1 },
  ].forEach((s) =>
    spawnStalkAndLeaf({
      baseR: 0.03 + rand() * 0.02,
      angle: s.angle,
      stalkTopY: s.stalkTopY,
      spreadR: s.spreadR,
      leafPitch: s.pitch,
      leafYawOffset: s.yawOff,
      leafRoll: s.roll,
      scale: s.scale,
      ageBand: s.ageBand,
      geoIdx: s.geoIdx,
    })
  );

  // 2. Prominent right & left fanning mid-upper blades (matching Urban Bloom silhouette!)
  const midSpecs = [
    { angle: 1.25, stalkTopY: 1.18, spreadR: 0.21, pitch: -0.62, yawOff: 0.18, roll: -0.22, scale: 1.0, ageBand: 0, geoIdx: 1 },
    { angle: 1.78, stalkTopY: 1.15, spreadR: 0.24, pitch: -0.44, yawOff: 0.12, roll: -0.18, scale: 0.96, ageBand: 1, geoIdx: 2 },
    { angle: 2.35, stalkTopY: 1.14, spreadR: 0.22, pitch: -0.52, yawOff: -0.15, roll: 0.12, scale: 0.95, ageBand: 0, geoIdx: 1 },
    { angle: 3.35, stalkTopY: 1.16, spreadR: 0.20, pitch: -0.58, yawOff: 0.10, roll: -0.14, scale: 0.94, ageBand: 0, geoIdx: 1 },
    { angle: 4.18, stalkTopY: 1.18, spreadR: 0.23, pitch: -0.50, yawOff: -0.18, roll: 0.20, scale: 0.98, ageBand: 1, geoIdx: 2 },
    { angle: 4.88, stalkTopY: 1.15, spreadR: 0.24, pitch: -0.60, yawOff: -0.10, roll: 0.22, scale: 0.96, ageBand: 0, geoIdx: 1 },
    { angle: 5.75, stalkTopY: 1.12, spreadR: 0.21, pitch: -0.32, yawOff: 0.24, roll: -0.12, scale: 0.90, ageBand: 1, geoIdx: 2 },
  ];
  midSpecs.forEach((s) =>
    spawnStalkAndLeaf({
      baseR: 0.05 + rand() * 0.03,
      angle: s.angle,
      stalkTopY: s.stalkTopY,
      spreadR: s.spreadR,
      leafPitch: s.pitch,
      leafYawOffset: s.yawOff,
      leafRoll: s.roll,
      scale: s.scale,
      ageBand: s.ageBand,
      geoIdx: s.geoIdx,
    })
  );

  // 3. Lower-outer fanning leaves (including front-facing gentle outward curve showing upper ribbed surface)
  const lowerSpecs = [
    { angle: 0.15, stalkTopY: 1.06, spreadR: 0.22, pitch: -0.18, yawOff: 0.15, roll: 0.08, scale: 0.86, ageBand: 2, geoIdx: 2 },
    { angle: 0.95, stalkTopY: 1.02, spreadR: 0.27, pitch: -0.26, yawOff: 0.10, roll: -0.16, scale: 0.88, ageBand: 0, geoIdx: 2 },
    { angle: 2.05, stalkTopY: 1.00, spreadR: 0.28, pitch: -0.28, yawOff: 0.05, roll: -0.12, scale: 0.88, ageBand: 0, geoIdx: 3 },
    { angle: 3.15, stalkTopY: 1.02, spreadR: 0.26, pitch: -0.30, yawOff: -0.08, roll: 0.10, scale: 0.86, ageBand: 1, geoIdx: 3 },
    { angle: 4.45, stalkTopY: 1.00, spreadR: 0.28, pitch: -0.26, yawOff: -0.12, roll: 0.16, scale: 0.88, ageBand: 0, geoIdx: 2 },
    { angle: 5.50, stalkTopY: 1.04, spreadR: 0.25, pitch: -0.20, yawOff: -0.18, roll: -0.08, scale: 0.84, ageBand: 2, geoIdx: 3 },
  ];
  lowerSpecs.forEach((s) =>
    spawnStalkAndLeaf({
      baseR: 0.08 + rand() * 0.03,
      angle: s.angle,
      stalkTopY: s.stalkTopY,
      spreadR: s.spreadR,
      leafPitch: s.pitch,
      leafYawOffset: s.yawOff,
      leafRoll: s.roll,
      scale: s.scale,
      ageBand: s.ageBand,
      geoIdx: s.geoIdx,
    })
  );

  root.add(stemsGroup);
  root.add(foliageGroup);
  root.position.set(0, -0.96, 0);

  const outDir = path.resolve(process.cwd(), 'public/models');
  fs.mkdirSync(outDir, { recursive: true });
  const outPath = path.join(outDir, 'tulsi-plant.glb');

  const exporter = new GLTFExporter();
  const glbBuffer = await new Promise((resolve, reject) => {
    exporter.parse(
      root,
      (result) => {
        if (result instanceof ArrayBuffer) {
          resolve(Buffer.from(result));
        } else {
          reject(new Error('Expected binary ArrayBuffer from GLTFExporter'));
        }
      },
      (err) => reject(err),
      { binary: true, onlyVisible: true }
    );
  });

  fs.writeFileSync(outPath, glbBuffer);
  console.log(
    `Generated sculpted Urban Bloom 3D plant GLB: ${outPath} (${(glbBuffer.length / 1024).toFixed(
      1
    )} KB), leaf nodes: ${leafCounter}`
  );
}

generate().catch((err) => {
  console.error(err);
  process.exit(1);
});
