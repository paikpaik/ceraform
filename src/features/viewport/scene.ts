import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { TransformControls } from "three/addons/controls/TransformControls.js";
import { RoomEnvironment } from "three/addons/environments/RoomEnvironment.js";
import * as api from "../../bridge/commands";
import type { MeshData, MovedVertices } from "../../bridge/mesh";
import type { Brush, Clay, Mold, MoldKind, MoldShape, Place, Ray, SceneObject, Size, Vec3 } from "../../bridge/model";
import type { Kiln } from "../glaze/glazes";
import type { Grip } from "../freeform/freeform";
import { createCage, type Cage, type Drift } from "./cage";
import { ClayMaterial } from "./glaze";
import { createMeasure, type Hit, type Measured } from "./measure";
import { createGrid, creasedGeometry, outlineMaterial, sculptGeometry } from "./shading";

/** 화면에 놓는 물건. 보통은 문서의 객체 그대로다. */
export interface Shown extends SceneObject {
  /** 성형 크기로 보일 때의 배율. */
  scale?: number;
  /** 기물 대신 그 몰드의 석고 파트나 거푸집 조각 하나를 보인다. */
  piece?: { mold: Mold; clay: Clay; shape: MoldShape };
  /** 기물 대신 이 크기의 흙덩이를 보인다. */
  lumpMm?: number;
  /** 굽지 않은 흙처럼, 구운 색 대신 칠할 색. */
  tint?: string;
}

const PIECE_COLORS: Record<MoldKind, string> = { plaster: "#d3d1cc", form: "#8b9cb8" };

export type GizmoMode = "translate" | "rotate";
export type ViewAngle = "front" | "top" | "studio" | "side" | "bottom";

export interface PierceTarget {
  id: string;
  radiusMm: number;
}

export interface SceneEvents {
  /** additive면 기존 선택에 더하거나 뺀다. */
  onSelect(id: string | null, additive: boolean): void;
  /** 고른 객체를 옮기거나 돌렸다. 손을 뗐을 때 한 번 호출한다. */
  onPlace(places: Place[]): void;
  /** 구멍 도구로 표면을 눌렀다. 자리는 객체 자신의 축 기준이다. */
  onPierce(id: string, point: Vec3, normal: Vec3): void;
  /** 형상이 문서와 맞아 새 획을 시작해도 되는지. */
  canSculpt(id: string): boolean;
  /** 손을 뗐을 때 한 번 호출한다. */
  onStrokeEnd(id: string): void;
  onSculptError(reason: unknown): void;
  /** 화면을 눈에 띄게 돌렸다. */
  onTurn(): void;
  /** 재기 도구로 고른 점이 바뀌었다. */
  onMeasure(measured: Measured | null): void;
  /** 자유형 기물의 점을 잡았다. */
  onGrip(grip: Grip): void;
  /** 잡은 점을 끈다. 자리는 기물 자신의 축 기준이고, 처음 자리면 null이다. 손을 떼면 done이다. */
  onReshape(grip: Grip, to: Vec3 | null, done: boolean): void;
}

export interface ViewportScene {
  /** 객체 목록과 배치, 선택을 문서에 맞춘다. 형상은 setGeometry로 따로 넣는다. */
  sync(objects: Shown[], selectedIds: string[], kiln: Kiln): void;
  setGeometry(id: string, data: MeshData): void;
  setGizmo(mode: GizmoMode): void;
  /** 고른 객체를 높이는 그대로 두고 작업대 한가운데로 옮긴다. */
  center(): void;
  /** 조각할 객체와 브러시. 조각하지 않으면 null. */
  setSculpt(target: { id: string; brush: Brush } | null): void;
  /** 누르면 구멍을 낼 객체. 구멍 도구를 쓰지 않으면 null. */
  setPierce(target: PierceTarget | null): void;
  /** 끌어 옮길 점과 고리. 자유형 기물을 고치지 않으면 null. */
  setCage(next: Cage | null): void;
  /** 손맛 때문에 점과 선이 옮겨 가는 거리. null이면 반듯하다. */
  setDrift(drift: Drift | null): void;
  /** 표면을 눌러 재는 동안 true. 조각과 구멍 도구보다 먼저다. */
  setMeasure(on: boolean): void;
  /** 원근 없이 보기. */
  setOrthographic(on: boolean): void;
  fit(): void;
  /** 정해진 방향에서 모두 보이게 한다. room을 주면 작업대 가운데에 그만한 것이 설 자리까지 담는다. */
  look(angle: ViewAngle, room?: Size): void;
  /** 늘어놓은 파트가 화면에 가득 차도록 거의 정면에서 본다. */
  lineUp(): void;
  /** 화면의 시점은 그대로 두고 정해진 방향에서 본 모습을 JPEG로 만든다. id를 주면 그 객체만 담는다. */
  capture(angle: ViewAngle, id: string | null): string;
  /** 흰 배경에 이 객체만, 빈 곳을 잘라 낸 JPEG data URL. 화면에 없으면 null. */
  portrait(id: string): string | null;
  /** 지금 시점 그대로 편집용 표시 없이 크게 그린 PNG. */
  picture(background: string | null): Promise<Blob>;
  /** 현재 장면을 즉시 그리고 GPU 작업이 끝날 때까지 기다린다. */
  renderAndFinish(): void;
  dispose(): void;
}

const CLICK_TOLERANCE_PX = 4;
/** 이만큼은 돌려야 일부러 돌린 것으로 본다. */
const TURNED_RAD = 0.15;
/** 이보다 눕혀 보면 바닥을 따라 끌 때 너무 멀리 가므로 좌우로만 옮긴다. */
const LOW_VIEW = 0.2;
/** 저장하는 그림의 긴 변. */
const PICTURE_PX = 3200;

/** 작업 지시서에 넣는 그림의 긴 변. */
const PORTRAIT_PX = 1000;

const VIEWS: Record<ViewAngle, Vec3> = {
  front: [0, 0, 1],
  // 바로 위에서는 화면의 위아래를 정할 수 없어 아주 조금 기울인다.
  top: [0, 1, 0.001],
  studio: [170, 105, 220],
  side: [1, 0, 0],
  bottom: [0, -1, 0.001],
};

/** 비어 있지 않은 픽셀을 모두 담는 네모. */
function filledBox(canvas: HTMLCanvasElement) {
  const { width, height } = canvas;
  const { data } = canvas.getContext("2d")!.getImageData(0, 0, width, height);
  let [left, top, right, bottom] = [width, height, -1, -1];
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      if (data[(y * width + x) * 4 + 3] < 8) continue;
      left = Math.min(left, x);
      right = Math.max(right, x);
      top = Math.min(top, y);
      bottom = y;
    }
  }
  return right < 0 ? null : { x: left, y: top, width: right - left + 1, height: bottom - top + 1 };
}

export function createScene(container: HTMLElement, events: SceneEvents): ViewportScene {
  // 배경은 CSS가 그린다.
  const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true, stencil: true });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFShadowMap;
  container.appendChild(renderer.domElement);

  const scene = new THREE.Scene();
  const generator = new THREE.PMREMGenerator(renderer);
  const room = new RoomEnvironment();
  const surroundings = generator.fromScene(room);
  room.dispose();
  generator.dispose();
  scene.environment = surroundings.texture;
  scene.environmentIntensity = 0.55;
  const sun = new THREE.DirectionalLight(0xfff8ee, 2.1);
  sun.castShadow = true;
  sun.shadow.mapSize.set(2048, 2048);
  sun.shadow.radius = 6;
  sun.shadow.normalBias = 0.4;
  scene.add(sun, sun.target);
  const ground = new THREE.Mesh(
    new THREE.PlaneGeometry(1, 1).rotateX(-Math.PI / 2),
    new THREE.ShadowMaterial({ color: 0x1c2740, opacity: 0.22, depthWrite: false }),
  );
  ground.receiveShadow = true;
  ground.position.y = -0.05;
  const grid = createGrid();
  grid.position.y = -0.04;
  scene.add(ground, grid);

  const perspective = new THREE.PerspectiveCamera(40, 1, 1, 100000);
  perspective.position.set(170, 150, 220);
  const orthographic = new THREE.OrthographicCamera(-100, 100, 100, -100, 1, 100000);
  let camera: THREE.PerspectiveCamera | THREE.OrthographicCamera = perspective;
  const orbit = new OrbitControls<THREE.PerspectiveCamera | THREE.OrthographicCamera>(camera, renderer.domElement);
  orbit.target.set(0, 45, 0);

  const outline = outlineMaterial(0x2450b8);

  const parts = new THREE.Group();
  scene.add(parts);
  const meshes = new Map<string, THREE.Mesh<THREE.BufferGeometry, ClayMaterial>>();

  const gizmo = new TransformControls(camera, renderer.domElement);
  gizmo.setTranslationSnap(1);
  gizmo.setRotationSnap(THREE.MathUtils.degToRad(5));
  gizmo.setSize(0.75);
  gizmo.setColors(0xc8553d, 0x4f8f5b, 0x2450b8, 0xe0a526);
  scene.add(gizmo.getHelper());

  /** 그림자가 모든 기물을 담으면서도 또렷하도록 조명을 크기에 맞춘다. */
  const light = () => {
    const box = bounds();
    if (box.isEmpty()) return;
    const { center, radius } = box.getBoundingSphere(new THREE.Sphere());
    const reach = radius * 1.6;
    sun.target.position.copy(center);
    sun.position.set(-0.55, 1.15, 0.6).normalize().multiplyScalar(reach * 3).add(center);
    const eye = sun.shadow.camera;
    [eye.left, eye.right, eye.bottom, eye.top, eye.near, eye.far] = [-reach, reach, -reach, reach, reach, reach * 6];
    eye.updateProjectionMatrix();
    ground.position.set(center.x, ground.position.y, center.z);
    ground.scale.setScalar(reach * 8);
  };

  const cage = createCage(scene, renderer.getPixelRatio());
  const measure = createMeasure(container, events.onMeasure);
  let measuring = false;

  let frame = 0;
  const render = () => {
    frame = 0;
    light();
    renderer.render(scene, camera);
    measure.draw(camera);
  };
  const requestRender = () => {
    frame ||= requestAnimationFrame(render);
  };
  orbit.addEventListener("change", requestRender);
  let faced = [0, 0];
  const facing = () => [orbit.getAzimuthalAngle(), orbit.getPolarAngle()];
  orbit.addEventListener("start", () => (faced = facing()));
  orbit.addEventListener("end", () => {
    const [round, tilt] = facing().map((angle, i) => Math.abs(angle - faced[i]));
    if (Math.max(Math.min(round, 2 * Math.PI - round), tilt) > TURNED_RAD) events.onTurn();
  });
  gizmo.addEventListener("change", requestRender);

  // 고른 객체 옮기기. 여러 개면 가운데에 둔 축을 옮기고 모두 그 축을 따라간다.
  let chosen: THREE.Mesh[] = [];
  const pivot = new THREE.Object3D();
  scene.add(pivot);
  /** 옮기기 시작할 때의 자리. 옮기는 중이 아니면 null. */
  let held: { pivot: THREE.Vector3; meshes: { mesh: THREE.Mesh; position: THREE.Vector3; turn: THREE.Quaternion }[] } | null = null;
  const hold = () => {
    held = {
      pivot: pivot.position.clone(),
      meshes: chosen.map((mesh) => ({ mesh, position: mesh.position.clone(), turn: mesh.quaternion.clone() })),
    };
  };
  const followPivot = () => {
    for (const { mesh, position, turn } of held?.meshes ?? []) {
      mesh.position.copy(position).sub(held!.pivot).applyQuaternion(pivot.quaternion).add(pivot.position);
      mesh.quaternion.copy(pivot.quaternion).multiply(turn);
    }
  };
  const seatPivot = () => {
    pivot.quaternion.identity();
    pivot.position.set(0, 0, 0);
    chosen.forEach((mesh) => pivot.position.add(mesh.position));
    // 1mm에 맞춰 두어야 옮긴 거리도 1mm씩이 된다.
    pivot.position.divideScalar(chosen.length || 1).round();
  };
  const place = () => {
    held = null;
    events.onPlace(
      chosen.map((mesh) => ({
        id: mesh.name,
        transform: { position: mesh.position.toArray(), rotationQuaternion: mesh.quaternion.toArray() },
      })),
    );
  };
  gizmo.addEventListener("dragging-changed", ({ value }) => {
    orbit.enabled = !value;
  });
  gizmo.addEventListener("mouseDown", hold);
  gizmo.addEventListener("objectChange", () => {
    if (gizmo.object === pivot) followPivot();
  });
  gizmo.addEventListener("mouseUp", place);

  const bounds = (shown: Iterable<THREE.Mesh> = meshes.values()) => {
    const box = new THREE.Box3();
    for (const mesh of shown) if (mesh.geometry.getAttribute("position")) box.expandByObject(mesh);
    return box;
  };
  const isVisible = (box: THREE.Box3) => {
    if (box.isEmpty()) return true;
    camera.updateMatrixWorld();
    return [0, 1, 2, 3, 4, 5, 6, 7].every((i) => {
      const corner = new THREE.Vector3(
        i & 1 ? box.max.x : box.min.x,
        i & 2 ? box.max.y : box.min.y,
        i & 4 ? box.max.z : box.min.z,
      ).project(camera);
      return Math.abs(corner.x) <= 1 && Math.abs(corner.y) <= 1 && Math.abs(corner.z) <= 1;
    });
  };
  /** 직교 카메라가 물러설 거리. 크기에는 영향이 없고, 기물이 카메라 뒤로 넘어가지만 않으면 된다. */
  const standOff = (radius: number) => Math.max(radius * 4, radius + 300);
  /** 상자가 모두 보이는 자리로 카메라를 옮기고 바라볼 가운데를 돌려준다. */
  const frameBox = (eye: THREE.PerspectiveCamera | THREE.OrthographicCamera, box: THREE.Box3, direction: THREE.Vector3) => {
    const { center, radius } = box.getBoundingSphere(new THREE.Sphere());
    if (eye instanceof THREE.OrthographicCamera) {
      eye.zoom = Math.min(eye.top, eye.right) / Math.max(radius * 1.2, 1);
      eye.updateProjectionMatrix();
      eye.position.copy(center).addScaledVector(direction, standOff(radius));
      return center;
    }
    const vertical = THREE.MathUtils.degToRad(eye.fov / 2);
    const narrow = Math.min(vertical, Math.atan(Math.tan(vertical) * eye.aspect));
    eye.position.copy(center).addScaledVector(direction, (radius / Math.sin(narrow)) * 1.2);
    return center;
  };
  const fit = (direction = camera.position.clone().sub(orbit.target).normalize(), room?: Size) => {
    const box = bounds();
    if (room) {
      const { width, height, depth } = room;
      box.union(new THREE.Box3(new THREE.Vector3(-width / 2, 0, -depth / 2), new THREE.Vector3(width / 2, height, depth / 2)));
    }
    if (box.isEmpty()) return;
    orbit.target.copy(frameBox(camera, box, direction));
    orbit.update();
    requestRender();
  };

  /** 편집용 표시와 other 객체들을 감춘 채 그리고, 화면은 원래대로 되돌린다. */
  const drawClean = <T,>(eye: THREE.Camera, others: THREE.Object3D[], draw: () => T): T => {
    const hidden = [gizmo.getHelper(), ring, cage.group, ...[...meshes.values()].map((mesh) => mesh.children[0]), ...others];
    const before = hidden.map((thing) => thing.visible);
    hidden.forEach((thing) => (thing.visible = false));
    light();
    renderer.render(scene, eye);
    const drawn = draw();
    hidden.forEach((thing, i) => (thing.visible = before[i]));
    return drawn;
  };
  /** 지금 그려진 화면을 배경 위에 옮긴다. */
  const flatten = (width: number, height: number, background: string | null) => {
    const picture = document.createElement("canvas");
    [picture.width, picture.height] = [Math.round(width), Math.round(height)];
    const context = picture.getContext("2d")!;
    if (background) {
      context.fillStyle = background;
      context.fillRect(0, 0, picture.width, picture.height);
    }
    context.drawImage(renderer.domElement, 0, 0, picture.width, picture.height);
    return picture;
  };

  // 조각. 커서의 광선을 Rust로 보내고 움직인 정점만 받아 화면에 반영한다.
  let sculpt: { id: string; brush: Brush } | null = null;
  let stroke: { rays: Ray[]; down: boolean } | null = null;
  const ring = new THREE.LineLoop(
    new THREE.BufferGeometry().setFromPoints(
      Array.from({ length: 64 }, (_, i) => {
        const a = (i / 64) * 2 * Math.PI;
        return new THREE.Vector3(Math.cos(a), Math.sin(a), 0);
      }),
    ),
    new THREE.LineBasicMaterial({ color: 0x1c2740, depthTest: false, transparent: true, opacity: 0.8 }),
  );
  ring.visible = false;
  ring.renderOrder = 1;
  scene.add(ring);

  const aim = (event: PointerEvent) => {
    const rect = renderer.domElement.getBoundingClientRect();
    const pointer = new THREE.Vector2(
      ((event.clientX - rect.left) / rect.width) * 2 - 1,
      1 - ((event.clientY - rect.top) / rect.height) * 2,
    );
    const ray = new THREE.Raycaster();
    ray.setFromCamera(pointer, camera);
    return ray;
  };
  const localRay = (mesh: THREE.Mesh, event: PointerEvent): Ray => {
    mesh.updateMatrixWorld();
    const { origin, direction } = aim(event).ray.applyMatrix4(mesh.matrixWorld.clone().invert());
    return { origin: origin.toArray(), direction: direction.toArray() };
  };
  const applyMoved = (mesh: THREE.Mesh, { vertices, positions }: MovedVertices) => {
    const attribute = mesh.geometry.getAttribute("position") as THREE.BufferAttribute;
    const target = attribute.array;
    vertices.forEach((v, i) => {
      target[v * 3] = positions[i * 3];
      target[v * 3 + 1] = positions[i * 3 + 1];
      target[v * 3 + 2] = positions[i * 3 + 2];
    });
    attribute.needsUpdate = true;
    mesh.geometry.computeVertexNormals();
    // 다음 클릭 판정이 옛 경계로 이루어지지 않게 한다.
    mesh.geometry.boundingSphere = null;
    mesh.geometry.boundingBox = null;
    requestRender();
  };
  /** 획 하나를 처음부터 끝까지 순서대로 처리한다. 계산하는 동안 쌓인 광선은 한꺼번에 보낸다. */
  const runStroke = async (mesh: THREE.Mesh, brush: Brush, current: { rays: Ray[]; down: boolean }) => {
    const id = mesh.name;
    try {
      const first = await api.sculptBegin(id, brush, current.rays.shift()!);
      if (first) applyMoved(mesh, first);
      while (current.down || current.rays.length) {
        const rays = current.rays.splice(0);
        if (rays.length) applyMoved(mesh, await api.sculptExtend(rays));
        else await new Promise((resolve) => setTimeout(resolve, 4));
      }
    } catch (reason) {
      events.onSculptError(reason);
    }
    stroke = null;
    orbit.enabled = true;
    events.onStrokeEnd(id);
  };

  let hovering = false;
  let hovered: PointerEvent | null = null;
  const hover = async (event: PointerEvent) => {
    hovered = event;
    if (hovering) return;
    hovering = true;
    while (hovered && sculpt && !measuring) {
      const at: PointerEvent = hovered;
      hovered = null;
      const { id, brush } = sculpt;
      const mesh = meshes.get(id);
      const hit = mesh && (await api.sculptPick(id, localRay(mesh, at)).catch(() => null));
      ring.visible = Boolean(hit) && sculpt !== null && !measuring;
      if (hit && mesh) {
        const normal = new THREE.Vector3(...hit.normal).transformDirection(mesh.matrixWorld);
        ring.position.copy(mesh.localToWorld(new THREE.Vector3(...hit.point)));
        ring.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), normal);
        ring.scale.setScalar(brush.radiusMm);
      }
      requestRender();
    }
    hovering = false;
  };
  // 카메라 조작보다 먼저 받아서, 기물 위에서 시작한 끌기는 조각으로 쓴다.
  const onSculptDown = (event: PointerEvent) => {
    if (measuring || !sculpt || stroke || event.button !== 0 || event.target !== renderer.domElement) return;
    const mesh = meshes.get(sculpt.id);
    if (!mesh || !aim(event).intersectObject(mesh, false).length) return;
    orbit.enabled = false;
    if (!events.canSculpt(sculpt.id)) {
      // 앞선 획을 저장하는 짧은 순간. 화면이 돌아가지 않게만 한다.
      window.addEventListener("pointerup", () => (orbit.enabled = true), { once: true });
      return;
    }
    renderer.domElement.setPointerCapture(event.pointerId);
    stroke = { rays: [localRay(mesh, event)], down: true };
    const { brush } = sculpt;
    void runStroke(
      mesh,
      event.shiftKey
        ? { ...brush, tool: "smooth", depthMm: brush.tool === "smooth" ? brush.depthMm : 0.6, invert: false }
        : { ...brush, invert: brush.invert !== event.altKey },
      stroke,
    );
  };
  const onSculptMove = (event: PointerEvent) => {
    if (measuring || !sculpt) return;
    const mesh = meshes.get(sculpt.id);
    if (stroke?.down && mesh) stroke.rays.push(localRay(mesh, event));
    else if (event.buttons === 0) void hover(event);
  };
  const onSculptUp = () => {
    if (stroke) stroke.down = false;
  };
  container.addEventListener("pointerdown", onSculptDown, { capture: true });
  container.addEventListener("pointermove", onSculptMove);
  container.addEventListener("pointerup", onSculptUp);
  container.addEventListener("pointercancel", onSculptUp);

  // 자유형 기물의 점. 화면과 나란한 면에서 끈다.
  let grab: { grip: Grip; from: Vec3; drift: number[]; plane: THREE.Plane; offset: THREE.Vector3 } | null = null;
  const gripAt = (event: PointerEvent) => {
    if (measuring || pierce || !cage.current || event.target !== renderer.domElement) return null;
    const rect = renderer.domElement.getBoundingClientRect();
    const at = new THREE.Vector2(
      ((event.clientX - rect.left) / rect.width) * 2 - 1,
      1 - ((event.clientY - rect.top) / rect.height) * 2,
    );
    return cage.pick(at, rect, camera, parts.children);
  };
  const onCageDown = (event: PointerEvent) => {
    const grip = event.button === 0 && !grab ? gripAt(event) : null;
    if (!grip) return;
    const from = cage.current!.rings[grip.ring][grip.point!];
    const seen = cage.seen(grip);
    const start = cage.world(seen);
    const plane = new THREE.Plane().setFromNormalAndCoplanarPoint(camera.getWorldDirection(new THREE.Vector3()), start);
    const hit = aim(event).ray.intersectPlane(plane, new THREE.Vector3());
    if (!hit) return;
    const drift = seen.map((v, i) => v - from[i]);
    grab = { grip, from, drift, plane, offset: start.sub(hit) };
    orbit.enabled = false;
    renderer.domElement.setPointerCapture(event.pointerId);
    events.onGrip(grip);
  };
  /** 끌어간 자리. 1mm에 맞추되 움직이지 않은 방향은 원래 값을 지킨다. */
  const draggedTo = (event: PointerEvent): Vec3 | null => {
    const hit = grab && aim(event).ray.intersectPlane(grab.plane, new THREE.Vector3());
    if (!grab || !hit) return null;
    const { from, drift } = grab;
    const at = cage.local(hit.add(grab.offset)).toArray().map((v, i) => v - drift[i]);
    const to = at.map((v, i) => (Math.abs(v - from[i]) < 0.5 ? from[i] : Math.round(v))) as Vec3;
    return to.every((v, i) => v === from[i]) ? null : to;
  };
  const onCageMove = (event: PointerEvent) => {
    if (grab) events.onReshape(grab.grip, draggedTo(event), false);
    else if (event.buttons === 0 && cage.current) container.style.cursor = gripAt(event) ? "grab" : "";
  };
  const releaseCage = (to: Vec3 | null) => {
    if (!grab) return;
    const { grip } = grab;
    grab = null;
    orbit.enabled = true;
    events.onReshape(grip, to, true);
  };
  const onCageUp = (event: PointerEvent) => releaseCage(draggedTo(event));
  const onCageCancel = () => releaseCage(null);
  container.addEventListener("pointerdown", onCageDown, { capture: true });
  container.addEventListener("pointermove", onCageMove);
  container.addEventListener("pointerup", onCageUp);
  container.addEventListener("pointercancel", onCageCancel);

  let pierce: PierceTarget | null = null;
  const surfaceAt = (id: string, event: PointerEvent) => {
    const mesh = meshes.get(id);
    const hit = mesh && aim(event).intersectObject(mesh, false)[0];
    return mesh && hit?.face ? { mesh, point: hit.point, normal: hit.face.normal } : null;
  };
  const onPierceMove = (event: PointerEvent) => {
    if (measuring || !pierce || event.buttons !== 0) return;
    const at = surfaceAt(pierce.id, event);
    ring.visible = at !== null;
    if (at) {
      ring.position.copy(at.point);
      const normal = at.normal.clone().transformDirection(at.mesh.matrixWorld);
      ring.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), normal);
      ring.scale.setScalar(pierce.radiusMm);
    }
    requestRender();
  };
  container.addEventListener("pointermove", onPierceMove);

  const anywhere = (event: PointerEvent): Hit | null => {
    const hit = aim(event).intersectObjects<THREE.Mesh>(parts.children, false)[0];
    return hit?.face ? { mesh: hit.object, point: hit.point, normal: hit.face.normal } : null;
  };
  // 고른 기물의 몸통을 잡아 작업대를 따라 끈다. 고르지 않은 기물과 빈 곳을 끌면 화면이 돈다.
  let carry: { x: number; y: number; from: THREE.Vector3; reach: number; plane: THREE.Plane; moved: boolean } | null = null;
  const holdable = (event: PointerEvent) => {
    // 조각, 구멍, 재기, 점 끌기를 하는 동안에는 이동 손잡이도 없다.
    if (!gizmo.object || gizmo.mode !== "translate" || gizmo.axis || event.target !== renderer.domElement) return null;
    if (event.shiftKey || event.metaKey || event.ctrlKey) return null;
    const hit = anywhere(event);
    return hit && chosen.includes(hit.mesh) ? hit.point : null;
  };
  const onCarryDown = (event: PointerEvent) => {
    const from = event.button === 0 && !carry ? holdable(event) : null;
    if (!from) return;
    const facing = camera.getWorldDirection(new THREE.Vector3());
    const normal = Math.abs(facing.y) < LOW_VIEW ? facing.setY(0).normalize() : new THREE.Vector3(0, 1, 0);
    const plane = new THREE.Plane().setFromNormalAndCoplanarPoint(normal, from);
    carry = { x: event.clientX, y: event.clientY, from, reach: aim(event).ray.origin.distanceTo(from) * 4, plane, moved: false };
    orbit.enabled = false;
    renderer.domElement.setPointerCapture(event.pointerId);
    hold();
  };
  let handShown = false;
  const showHand = (cursor: "grab" | "grabbing" | "") => {
    if (cursor || handShown) container.style.cursor = cursor;
    handShown = cursor !== "";
  };
  const onCarryMove = (event: PointerEvent) => {
    if (!carry) {
      if (event.buttons === 0 && !cage.current) showHand(holdable(event) ? "grab" : "");
      return;
    }
    carry.moved ||= Math.hypot(event.clientX - carry.x, event.clientY - carry.y) > CLICK_TOLERANCE_PX;
    if (!carry.moved) return;
    showHand("grabbing");
    const { ray } = aim(event);
    const to = ray.intersectPlane(carry.plane, new THREE.Vector3());
    // 지평선 가까이로 끌면 끝없이 멀어지므로 마지막 자리에 둔다.
    if (!to || !held || to.distanceTo(ray.origin) > carry.reach) return;
    const by = to.sub(carry.from).setY(0).round();
    for (const { mesh, position } of held.meshes) mesh.position.copy(position).add(by);
    pivot.position.copy(held.pivot).add(by);
    requestRender();
  };
  const dropCarry = (keep: boolean) => {
    if (!carry) return;
    const { moved } = carry;
    carry = null;
    orbit.enabled = true;
    showHand("");
    if (keep && moved) return place();
    if (held) for (const { mesh, position } of held.meshes) mesh.position.copy(position);
    if (held) pivot.position.copy(held.pivot);
    held = null;
    requestRender();
  };
  const onCarryUp = () => dropCarry(true);
  const onCarryCancel = () => dropCarry(false);
  container.addEventListener("pointerdown", onCarryDown, { capture: true });
  container.addEventListener("pointermove", onCarryMove);
  container.addEventListener("pointerup", onCarryUp);
  container.addEventListener("pointercancel", onCarryCancel);

  const onMeasureMove = (event: PointerEvent) => {
    if (!measuring || event.buttons !== 0) return;
    measure.hover(anywhere(event));
    requestRender();
  };
  const onMeasureLeave = () => {
    measure.hover(null);
    requestRender();
  };
  container.addEventListener("pointermove", onMeasureMove);
  container.addEventListener("pointerleave", onMeasureLeave);

  // 클릭으로 선택. 카메라를 돌리거나 기즈모를 잡은 경우는 제외한다.
  let pressed: { x: number; y: number } | null = null;
  const onPointerDown = (event: PointerEvent) => {
    pressed = event.button === 0 && !grab && (measuring || (!gizmo.axis && !sculpt)) ? { x: event.clientX, y: event.clientY } : null;
  };
  const onPointerUp = (event: PointerEvent) => {
    if (!pressed) return;
    const moved = Math.hypot(event.clientX - pressed.x, event.clientY - pressed.y);
    pressed = null;
    if (moved > CLICK_TOLERANCE_PX) return;
    if (measuring) {
      measure.hover(null);
      measure.press(anywhere(event));
      requestRender();
      return;
    }
    if (pierce) {
      const at = surfaceAt(pierce.id, event);
      if (at) events.onPierce(pierce.id, at.mesh.worldToLocal(at.point.clone()).toArray(), at.normal.toArray());
      return;
    }
    events.onSelect(
      aim(event).intersectObjects(parts.children, false)[0]?.object.name ?? null,
      event.shiftKey || event.metaKey || event.ctrlKey,
    );
  };
  renderer.domElement.addEventListener("pointerdown", onPointerDown);
  renderer.domElement.addEventListener("pointerup", onPointerUp);

  const resize = () => {
    const { clientWidth: width, clientHeight: height } = container;
    if (!width || !height) return;
    renderer.setSize(width, height);
    outline.uniforms.size.value.set(width, height);
    perspective.aspect = width / height;
    perspective.updateProjectionMatrix();
    orthographic.left = -100 * perspective.aspect;
    orthographic.right = 100 * perspective.aspect;
    orthographic.updateProjectionMatrix();
    render();
  };
  const observer = new ResizeObserver(resize);
  observer.observe(container);
  orbit.update();
  resize();

  return {
    sync(objects, selectedIds, kiln) {
      const alive = new Set(objects.map((object) => object.id));
      for (const [id, mesh] of meshes) {
        if (alive.has(id)) continue;
        if (gizmo.object === mesh) gizmo.detach();
        measure.forget(mesh);
        parts.remove(mesh);
        mesh.geometry.dispose();
        mesh.material.dispose();
        meshes.delete(id);
      }
      for (const object of objects) {
        const { id, transform, generator, scale = 1, piece, tint = piece && PIECE_COLORS[piece.shape.kind] } = object;
        let mesh = meshes.get(id);
        if (!mesh) {
          mesh = new THREE.Mesh(new THREE.BufferGeometry(), new ClayMaterial());
          mesh.name = id;
          // 형상 없이 먼저 그리면 three가 법선이 없는 재질로 굳혀 면이 각져 보인다.
          mesh.visible = false;
          mesh.castShadow = true;
          mesh.receiveShadow = true;
          const line = new THREE.Mesh(mesh.geometry, outline);
          line.raycast = () => {};
          line.renderOrder = 1;
          mesh.add(line);
          meshes.set(id, mesh);
          parts.add(mesh);
        }
        mesh.children[0].visible = selectedIds.includes(id);
        mesh.material.stencilWrite = selectedIds.includes(id);
        mesh.material.paint(object, tint ? { ...kiln, clay: { ...kiln.clay, firedColor: tint } } : kiln);
        mesh.userData.sculpted = generator.type === "sculpted";
        mesh.userData.patterned = object.textures.length > 0;
        mesh.position.fromArray(transform.position);
        mesh.quaternion.fromArray(transform.rotationQuaternion);
        mesh.scale.setScalar(scale);
      }
      chosen = selectedIds.flatMap((id) => meshes.get(id) ?? []);
      if (!held) seatPivot();
      const grip = chosen.length > 1 ? pivot : chosen[0];
      if (!grip || sculpt || pierce || measuring || cage.current) gizmo.detach();
      else if (gizmo.object !== grip) gizmo.attach(grip);
      if (cage.current) cage.place(meshes.get(cage.current.id));
      measure.refresh();
      requestRender();
    },
    setCage(next) {
      cage.set(next);
      if (next) {
        gizmo.detach();
        cage.place(meshes.get(next.id));
      } else container.style.cursor = "";
      requestRender();
    },
    setDrift(drift) {
      cage.drift(drift);
      requestRender();
    },
    setGeometry(id, data) {
      const mesh = meshes.get(id);
      if (!mesh) return;
      measure.forget(mesh);
      const wasVisible = isVisible(bounds());
      mesh.geometry.dispose();
      mesh.geometry = mesh.userData.sculpted ? sculptGeometry(data) : creasedGeometry(data, mesh.userData.patterned);
      (mesh.children[0] as THREE.Mesh).geometry = mesh.geometry;
      mesh.visible = true;
      mesh.geometry.computeBoundingBox();
      mesh.material.ground = mesh.geometry.boundingBox!.min.y;
      // 사용자가 일부러 확대해 둔 경우가 아니라면, 커진 모델이 화면을 벗어나지 않게 한다.
      if (wasVisible && !isVisible(bounds())) fit();
      requestRender();
    },
    setSculpt(target) {
      sculpt = target;
      if (target) {
        gizmo.detach();
        ring.scale.setScalar(target.brush.radiusMm);
      } else ring.visible = false;
      requestRender();
    },
    setPierce(target) {
      pierce = target;
      if (target) gizmo.detach();
      else if (!sculpt) ring.visible = false;
      requestRender();
    },
    setMeasure(on) {
      measuring = on;
      if (on) {
        gizmo.detach();
        ring.visible = false;
      } else measure.clear();
      requestRender();
    },
    setOrthographic(on) {
      const next = on ? orthographic : perspective;
      if (camera === next) return;
      const direction = camera.position.clone().sub(orbit.target);
      const away = direction.length();
      direction.normalize();
      const slope = Math.tan(THREE.MathUtils.degToRad(perspective.fov / 2));
      // 바라보는 가운데가 같은 크기로 보이게 옮긴다.
      if (on) {
        orthographic.zoom = orthographic.top / (away * slope);
        orthographic.updateProjectionMatrix();
        const box = bounds();
        const sphere = box.getBoundingSphere(new THREE.Sphere());
        const reach = box.isEmpty() ? 0 : sphere.radius + sphere.center.distanceTo(orbit.target);
        next.position.copy(orbit.target).addScaledVector(direction, Math.max(away, standOff(reach)));
      } else {
        next.position.copy(orbit.target).addScaledVector(direction, orthographic.top / orthographic.zoom / slope);
      }
      camera = next;
      orbit.object = next;
      gizmo.camera = next;
      orbit.update();
      requestRender();
    },
    setGizmo(mode) {
      gizmo.setMode(mode);
    },
    center() {
      if (!chosen.length || held) return;
      const box = bounds(chosen);
      if (box.isEmpty()) return;
      const middle = box.getCenter(new THREE.Vector3()).round();
      // 하나면 돌림 축처럼 기물이 가진 중심을 맞춘다. 손잡이 때문에 몸통이 밀리지 않는다.
      const own = chosen[0].position;
      if (chosen.length === 1 && box.containsPoint(own.clone().setY(box.min.y))) middle.copy(own);
      chosen.forEach((mesh) => mesh.position.sub(middle.clone().setY(0)));
      seatPivot();
      if (!isVisible(bounds())) fit();
      requestRender();
      place();
    },
    fit: () => fit(),
    look: (angle, room) => fit(new THREE.Vector3(...VIEWS[angle]).normalize(), room),
    lineUp() {
      const box = bounds();
      if (box.isEmpty()) return;
      const back = new THREE.Vector3(0.3, 0.6, 1).normalize();
      fit(back);
      const center = box.getCenter(new THREE.Vector3());
      const right = new THREE.Vector3(0, 1, 0).cross(back).normalize();
      const up = back.clone().cross(right);
      // 모서리가 모두 들어오는 가장 가까운 거리. 가로로 긴 배치는 구에 맞추면 너무 작아진다.
      const tall = Math.tan(THREE.MathUtils.degToRad(perspective.fov / 2)) * 0.8;
      const wide = tall * perspective.aspect;
      let [away, half] = [0, 0];
      for (let i = 0; i < 8; i++) {
        const corner = new THREE.Vector3(
          i & 1 ? box.max.x : box.min.x,
          i & 2 ? box.max.y : box.min.y,
          i & 4 ? box.max.z : box.min.z,
        ).sub(center);
        const [x, y] = [Math.abs(corner.dot(right)), Math.abs(corner.dot(up))];
        away = Math.max(away, corner.dot(back) + Math.max(x / wide, y / tall));
        half = Math.max(half, x / perspective.aspect, y);
      }
      if (camera instanceof THREE.OrthographicCamera) {
        camera.zoom = (camera.top * 0.8) / half;
        camera.updateProjectionMatrix();
      } else camera.position.copy(center).addScaledVector(back, away);
      orbit.target.copy(center);
      orbit.update();
      requestRender();
    },
    capture(angle, id) {
      const eye = perspective.clone();
      const only = id === null ? undefined : meshes.get(id);
      const box = bounds(only ? [only] : undefined);
      if (!box.isEmpty()) eye.lookAt(frameBox(eye, box, new THREE.Vector3(...VIEWS[angle]).normalize()));
      const others: THREE.Object3D[] = only ? [...meshes.values()].filter((mesh) => mesh !== only) : [];
      if (angle === "bottom") others.push(grid, ground);
      const url = drawClean(eye, others, () => {
        const { width, height } = renderer.domElement;
        const scale = Math.min(1, 1000 / Math.max(width, height));
        return flatten(width * scale, height * scale, "#e9ecf1").toDataURL("image/jpeg", 0.85);
      });
      render();
      return url;
    },
    portrait(id) {
      const mesh = meshes.get(id);
      if (!mesh) return null;
      const eye = perspective.clone();
      eye.lookAt(frameBox(eye, bounds([mesh]), new THREE.Vector3(...VIEWS.studio).normalize()));
      const others = [...meshes.values()].filter((one) => one !== mesh);
      const seen = drawClean(eye, [grid, ground, ...others], () =>
        flatten(renderer.domElement.width, renderer.domElement.height, null),
      );
      render();
      const box = filledBox(seen);
      if (!box) return null;
      const scale = Math.min(1, PORTRAIT_PX / Math.max(box.width, box.height));
      const cut = document.createElement("canvas");
      [cut.width, cut.height] = [Math.ceil(box.width * scale), Math.ceil(box.height * scale)];
      const context = cut.getContext("2d")!;
      context.fillStyle = "#ffffff";
      context.fillRect(0, 0, cut.width, cut.height);
      context.drawImage(seen, box.x, box.y, box.width, box.height, 0, 0, cut.width, cut.height);
      return cut.toDataURL("image/jpeg", 0.9);
    },
    picture(background) {
      const { clientWidth: width, clientHeight: height } = container;
      const ratio = renderer.getPixelRatio();
      renderer.setPixelRatio(PICTURE_PX / Math.max(width, height));
      try {
        const picture = drawClean(camera, [grid], () =>
          flatten(renderer.domElement.width, renderer.domElement.height, background),
        );
        return new Promise((resolve, reject) =>
          picture.toBlob((png) => (png ? resolve(png) : reject(new Error("그림을 만들지 못했습니다"))), "image/png"),
        );
      } finally {
        renderer.setPixelRatio(ratio);
        render();
      }
    },
    renderAndFinish() {
      render();
      const gl = renderer.getContext();
      gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
    },
    dispose() {
      cancelAnimationFrame(frame);
      observer.disconnect();
      renderer.domElement.removeEventListener("pointerdown", onPointerDown);
      renderer.domElement.removeEventListener("pointerup", onPointerUp);
      container.removeEventListener("pointerdown", onSculptDown, { capture: true });
      container.removeEventListener("pointermove", onSculptMove);
      container.removeEventListener("pointermove", onPierceMove);
      container.removeEventListener("pointermove", onMeasureMove);
      container.removeEventListener("pointerleave", onMeasureLeave);
      measure.dispose();
      container.removeEventListener("pointerdown", onCarryDown, { capture: true });
      container.removeEventListener("pointermove", onCarryMove);
      container.removeEventListener("pointerup", onCarryUp);
      container.removeEventListener("pointercancel", onCarryCancel);
      container.removeEventListener("pointerdown", onCageDown, { capture: true });
      container.removeEventListener("pointermove", onCageMove);
      container.removeEventListener("pointerup", onCageUp);
      container.removeEventListener("pointercancel", onCageCancel);
      cage.dispose();
      container.removeEventListener("pointerup", onSculptUp);
      container.removeEventListener("pointercancel", onSculptUp);
      sculpt = null;
      if (stroke) stroke.down = false;
      ring.geometry.dispose();
      ring.material.dispose();
      gizmo.detach();
      gizmo.dispose();
      orbit.dispose();
      for (const mesh of meshes.values()) {
        mesh.geometry.dispose();
        mesh.material.dispose();
      }
      outline.dispose();
      surroundings.dispose();
      sun.dispose();
      for (const thing of [ground, grid]) {
        thing.geometry.dispose();
        (thing.material as THREE.Material).dispose();
      }
      renderer.dispose();
      renderer.domElement.remove();
    },
  };
}
