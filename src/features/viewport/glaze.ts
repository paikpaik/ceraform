import * as THREE from "three";
import type { SceneObject } from "../../bridge/model";
import { fire, flowOf, isMixed, rawThickness } from "../glaze/fired";
import type { Kiln } from "../glaze/glazes";
import { EDGE_MM } from "./shading";

/** Rust의 MAX_COATS와 같다. */
export const MAX_COATS = 4;

const NO_END = 1e6;
const AREAS = { all: 0, outside: 1, inside: 2 } as const;

const VERTEX = /* glsl */ `
  attribute vec2 edge;
  attribute vec3 region;
  varying vec2 vEdge;
  varying vec3 vRegion;
  varying vec3 vClay;
`;

const FRAGMENT = /* glsl */ `
  uniform int coatCount;
  uniform float groundY;
  uniform vec3 coatColor[${MAX_COATS}];
  uniform vec4 coatLook[${MAX_COATS}];  // 광택, 불투명, 모서리 비침, 반점
  uniform vec4 coatReach[${MAX_COATS}]; // 아래 끝, 위 끝, 흘러내림, 빙렬
  uniform vec3 coatAbsorb[${MAX_COATS}];
  uniform vec3 coatScatter[${MAX_COATS}];
  uniform vec2 coatFilm[${MAX_COATS}];  // 배합 유약의 두께(직접 정한 유약은 0), 모서리에서 물러나는 정도
  uniform vec3 coatPlace[${MAX_COATS}]; // 입힌 곳, 굽 안쪽, 안쪽에도 아래 끝
  varying vec2 vEdge;
  varying vec3 vRegion;
  varying vec3 vClay;

  vec3 scatter(vec3 p) {
    p = fract(p * vec3(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yxz + 33.33);
    return fract((p.xxy + p.yxx) * p.zyx);
  }
  float cloud(vec3 p) {
    vec3 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    vec2 o = vec2(0.0, 1.0);
    return mix(
      mix(mix(scatter(i).x, scatter(i + o.yxx).x, f.x), mix(scatter(i + o.xyx).x, scatter(i + o.yyx).x, f.x), f.y),
      mix(mix(scatter(i + o.xxy).x, scatter(i + o.yxy).x, f.x), mix(scatter(i + o.xyy).x, scatter(i + o.yyy).x, f.x), f.y),
      f.z);
  }
  /** 표면을 따라 잰, 가장 가까운 금까지의 거리. 칸 크기를 1로 본다. */
  float crack(vec3 p, vec3 facing) {
    vec3 cell = floor(p), f = fract(p), nearest = vec3(0.0), toward = vec3(0.0);
    float best = 8.0;
    for (int x = -1; x <= 1; x++) for (int y = -1; y <= 1; y++) for (int z = -1; z <= 1; z++) {
      vec3 g = vec3(x, y, z), r = g + scatter(cell + g) - f;
      float d = dot(r, r);
      if (d < best) { best = d; nearest = g; toward = r; }
    }
    float edge = 8.0;
    for (int x = -1; x <= 1; x++) for (int y = -1; y <= 1; y++) for (int z = -1; z <= 1; z++) {
      vec3 g = nearest + vec3(x, y, z), r = g + scatter(cell + g) - f;
      vec3 across = r - toward;
      if (dot(across, across) < 1e-4) continue;
      across = normalize(across);
      // 금이 표면과 비스듬히 만나도 굵어지지 않게 한다.
      float lean = dot(across, facing);
      edge = min(edge, dot(0.5 * (toward + r), across) / sqrt(max(1.0 - lean * lean, 0.02)));
    }
    return edge;
  }
  float spots(vec3 p, float amount) {
    vec3 cell = floor(p), f = fract(p);
    float dark = 0.0;
    for (int x = -1; x <= 1; x++) for (int y = -1; y <= 1; y++) for (int z = -1; z <= 1; z++) {
      vec3 g = vec3(x, y, z), h = scatter(cell + g), r = g + h - f;
      vec3 pick = scatter(cell + g + 71.0);
      if (pick.x > amount * 0.7) continue;
      float size = mix(0.08, 0.34, pick.y * pick.y);
      dark = max(dark, (1.0 - smoothstep(size * 0.55, size, length(r))) * mix(0.5, 1.0, pick.z));
    }
    return dark;
  }

  /** 흘러내린 줄기의 길이 비율. 줄기마다 자리, 굵기, 길이가 다르고 끝이 둥글다. */
  float drips(vec2 around, float radius, float seed) {
    const float COUNT = 18.0;
    float turn = (atan(around.y, around.x) / 6.2831853 + 0.5) * COUNT;
    float longest = 0.0;
    for (int k = -1; k <= 1; k++) {
      float cell = floor(turn) + float(k);
      vec3 pick = scatter(vec3(mod(cell, COUNT), seed, 3.0));
      float away = abs(turn - cell - mix(0.2, 0.8, pick.x)) * 6.2831853 * radius / COUNT;
      float body = 1.0 - smoothstep(0.0, mix(2.5, 6.0, pick.y), away);
      longest = max(longest, pow(body, 0.55) * mix(0.12, 1.0, pick.z * pick.z));
    }
    return longest;
  }

  /** 바탕 위에 유약 한 층을 얹은 반사율(Kubelka–Munk). fired.ts의 layered와 같은 식이다. */
  vec3 layered(vec3 ground, vec3 absorb, vec3 scatters, float mm) {
    vec3 a = 1.0 + absorb / scatters;
    vec3 b = sqrt(max(a * a - 1.0, 1e-6));
    vec3 x = clamp(b * scatters * mm, 1e-4, 20.0);
    vec3 e = exp(-2.0 * x);
    vec3 coth = b * (1.0 + e) / (1.0 - e);
    return clamp((1.0 - ground * (a - coth)) / (a - ground + coth), 0.0, 1.0);
  }

  /** 겹친 유약의 색과 거칠기를 아래에서 위로 쌓는다. */
  void applyCoats(inout vec3 tone, inout float rough) {
    float y = vClay.y - groundY;
    float blur = max(fwidth(y), 1e-4);
    float detail = length(fwidth(vClay));
    vec2 around = normalize(vClay.xz + 1e-5);
    vec3 facing = normalize(cross(dFdx(vClay), dFdy(vClay)));
    float outside = step(vRegion.x + vRegion.y + vRegion.z, 0.5);
    for (int i = 0; i < ${MAX_COATS}; i++) {
      if (i >= coatCount) break;
      vec4 look = coatLook[i], reach = coatReach[i];
      vec3 place = coatPlace[i];
      float seed = float(i) * 17.0;
      // 유약선은 자로 그은 듯 곧지 않다.
      float wobble = (cloud(vec3(around * 7.0, seed)) - 0.5) * 1.3;
      float inside = step(0.5, vRegion.x), under = step(0.5, vRegion.y);
      float low = reach.x > 0.0 && (inside < 0.5 || place.z > 0.5) ? reach.x + wobble - reach.z * drips(around, length(vClay.xz), seed) : -1e6;
      float high = reach.y + wobble;
      float mask = smoothstep(low - blur, low + blur, y) * (1.0 - smoothstep(high - blur, high + blur, y));
      mask *= place.x < 0.5 ? outside + inside : place.x < 1.5 ? outside : inside;
      if (under > 0.5) mask = place.x < 1.5 ? place.y : 0.0;
      if (vRegion.z > 0.5) mask = 0.0;
      if (mask <= 0.0) continue;

      // 모서리에서는 얇아지고, 오목한 곳과 흘러내린 끝에는 고인다.
      float bare = 1.0 - smoothstep(0.0, ${EDGE_MM[0].toFixed(1)}, vEdge.x);
      float pool = max(1.0 - smoothstep(0.0, ${EDGE_MM[1].toFixed(1)}, vEdge.y), 0.7 * (1.0 - smoothstep(0.0, 1.0 + 0.4 * reach.z, y - low)));
      float uneven = 0.12 * (cloud(vClay / 16.0 + seed) - 0.5) + 0.05 * (cloud(vClay / 2.5 + seed) - 0.5);
      vec2 film = coatFilm[i];
      vec3 seen;
      if (film.x > 0.0) {
        float mm = film.x * (1.0 - 0.8 * film.y * bare) * (1.0 + 0.9 * film.y * pool) * (1.0 + 2.0 * uneven);
        seen = layered(tone, coatAbsorb[i], coatScatter[i], mm);
      } else {
        float body = 1.0 - 0.6 * look.z * bare;
        vec3 color = coatColor[i];
        seen = mix(tone * mix(vec3(1.0), color, body), color, look.y * body);
        seen *= mix(vec3(1.0), mix(color, vec3(1.0), 0.45), pool * (1.0 - 0.6 * look.y));
        seen *= 1.0 + uneven;
      }
      if (look.w > 0.0) seen = mix(seen, vec3(0.05, 0.022, 0.01), 0.85 * spots(vClay / 3.2 + seed, look.w));
      if (reach.w > 0.0) {
        vec3 bent = vClay + 1.2 * (vec3(cloud(vClay / 6.0), cloud(vClay / 6.0 + 9.0), cloud(vClay / 6.0 + 18.0)) - 0.5);
        float line = min(crack(bent / 13.0 + seed, facing) * 13.0, 0.06 + crack(bent / 6.0 + seed + 40.0, facing) * 6.0);
        // 멀어서 한 점보다 가늘어지면 그만큼 옅게 그린다.
        float width = max(0.1, 0.75 * detail);
        seen = mix(seen, seen * vec3(0.4, 0.34, 0.28), reach.w * min(1.0, 0.16 / width) * (1.0 - smoothstep(0.3 * width, width, line)));
      }
      tone = mix(tone, seen, mask);
      rough = mix(rough, mix(0.78, 0.07, sqrt(look.x)), mask);
    }
  }
`;

const uniforms = () => ({
  coatCount: { value: 0 },
  groundY: { value: 0 },
  coatColor: { value: Array.from({ length: MAX_COATS }, () => new THREE.Color()) },
  coatLook: { value: Array.from({ length: MAX_COATS }, () => new THREE.Vector4()) },
  coatReach: { value: Array.from({ length: MAX_COATS }, () => new THREE.Vector4()) },
  coatAbsorb: { value: Array.from({ length: MAX_COATS }, () => new THREE.Vector3()) },
  coatScatter: { value: Array.from({ length: MAX_COATS }, () => new THREE.Vector3()) },
  coatFilm: { value: Array.from({ length: MAX_COATS }, () => new THREE.Vector2()) },
  coatPlace: { value: Array.from({ length: MAX_COATS }, () => new THREE.Vector3()) },
});

/** 구운 흙과 그 위의 유약. 객체마다 하나씩 쓰되 셰이더는 함께 쓴다. */
export class ClayMaterial extends THREE.MeshStandardMaterial {
  private readonly coats = uniforms();

  constructor() {
    super({ roughness: 0.82 });
    // 고른 객체가 덮은 자리를 표시해 두어 윤곽선이 바깥 둘레에만 그려지게 한다.
    this.stencilRef = 1;
    this.stencilZPass = THREE.ReplaceStencilOp;
  }

  override onBeforeCompile = (shader: THREE.WebGLProgramParametersWithUniforms) => {
    Object.assign(shader.uniforms, this.coats);
    shader.vertexShader = VERTEX + shader.vertexShader.replace(
      "#include <begin_vertex>",
      "#include <begin_vertex>\nvEdge = edge; vRegion = region; vClay = position;",
    );
    shader.fragmentShader = FRAGMENT + shader.fragmentShader
      .replace("#include <color_fragment>", "#include <color_fragment>\nfloat coatRough = roughness;\napplyCoats(diffuseColor.rgb, coatRough);")
      .replace("#include <roughnessmap_fragment>", "float roughnessFactor = coatRough;");
  };

  override customProgramCacheKey = () => "ceraform-clay";

  /** 유약을 입힌다. 높이는 `groundY`에서 잰다. */
  paint({ coats, firing }: SceneObject, kiln: Kiln) {
    this.color.set(kiln.clay.firedColor);
    const { coatCount, coatColor, coatLook, coatReach, coatAbsorb, coatScatter, coatFilm, coatPlace } = this.coats;
    coatCount.value = Math.min(MAX_COATS, coats.length);
    coats.slice(0, MAX_COATS).forEach(({ glaze, area, fromMm, toMm, dripMm, underside, levelInside, layer }, i) => {
      if (isMixed(glaze)) {
        const fired = fire(glaze, firing ?? kiln.firing, kiln.clay);
        const raw = rawThickness(layer);
        coatAbsorb.value[i].fromArray(fired.absorb);
        coatScatter.value[i].fromArray(fired.scatter);
        coatFilm.value[i].set(raw * fired.shrink, fired.drain);
        coatLook.value[i].set(fired.gloss, 0, 0, 0);
        coatReach.value[i].set(fromMm, toMm ?? NO_END, dripMm + flowOf(fired, raw), fired.crackle);
      } else {
        coatFilm.value[i].set(0, 0);
        coatColor.value[i].set(glaze.color);
        coatLook.value[i].set(glaze.gloss, glaze.opacity, glaze.breaking, glaze.speckle);
        coatReach.value[i].set(fromMm, toMm ?? NO_END, dripMm, glaze.crackle);
      }
      coatPlace.value[i].set(AREAS[area], underside ? 1 : 0, levelInside ? 1 : 0);
    });
  }

  set ground(y: number) {
    this.coats.groundY.value = y;
  }
}
