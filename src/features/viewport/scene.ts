import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { TransformControls } from "three/addons/controls/TransformControls.js";
import type { MeshData } from "../../bridge/mesh";
import type { SceneObject, Transform } from "../../bridge/model";

export type GizmoMode = "translate" | "rotate";

export interface SceneEvents {
  /** additive면 기존 선택에 더하거나 뺀다. */
  onSelect(id: string | null, additive: boolean): void;
  onTransform(id: string, transform: Transform): void;
}

export interface ViewportScene {
  /** 객체 목록과 배치, 선택을 문서에 맞춘다. 형상은 setGeometry로 따로 넣는다. */
  sync(objects: SceneObject[], selectedIds: string[]): void;
  setGeometry(id: string, data: MeshData): void;
  setGizmo(mode: GizmoMode): void;
  fit(): void;
  /** 현재 장면을 즉시 그리고 GPU 작업이 끝날 때까지 기다린다. */
  renderAndFinish(): void;
  dispose(): void;
}

const CLICK_TOLERANCE_PX = 4;

export function createScene(container: HTMLElement, events: SceneEvents): ViewportScene {
  const renderer = new THREE.WebGLRenderer({ antialias: true });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
  container.appendChild(renderer.domElement);

  const scene = new THREE.Scene();
  scene.background = new THREE.Color(0xe9e6e1);
  scene.add(new THREE.HemisphereLight(0xffffff, 0x8a7f72, 2));
  const sun = new THREE.DirectionalLight(0xffffff, 2);
  sun.position.set(120, 220, 160);
  scene.add(sun);
  scene.add(new THREE.GridHelper(300, 30, 0x8c857b, 0xc9c4bb)); // 한 칸 10mm
  scene.add(new THREE.AxesHelper(60));

  const camera = new THREE.PerspectiveCamera(40, 1, 1, 100000);
  camera.position.set(170, 150, 220);
  const orbit = new OrbitControls(camera, renderer.domElement);
  orbit.target.set(0, 45, 0);

  // 정점을 공유하는 메시도 모서리가 또렷하도록 면 단위로 음영을 계산한다.
  const clay = { roughness: 0.85, flatShading: true };
  const normalMaterial = new THREE.MeshStandardMaterial({ ...clay, color: 0xb9785a });
  const selectedMaterial = new THREE.MeshStandardMaterial({ ...clay, color: 0xd28a5f, emissive: 0x3a1a08 });

  const parts = new THREE.Group();
  scene.add(parts);
  const meshes = new Map<string, THREE.Mesh>();

  const gizmo = new TransformControls(camera, renderer.domElement);
  gizmo.setTranslationSnap(1);
  gizmo.setRotationSnap(THREE.MathUtils.degToRad(5));
  scene.add(gizmo.getHelper());

  let frame = 0;
  const render = () => {
    frame = 0;
    renderer.render(scene, camera);
  };
  const requestRender = () => {
    frame ||= requestAnimationFrame(render);
  };
  orbit.addEventListener("change", requestRender);
  gizmo.addEventListener("change", requestRender);
  gizmo.addEventListener("dragging-changed", ({ value }) => {
    orbit.enabled = !value;
  });
  gizmo.addEventListener("mouseUp", () => {
    const mesh = gizmo.object;
    if (!mesh) return;
    events.onTransform(mesh.name, {
      position: mesh.position.toArray(),
      rotationQuaternion: mesh.quaternion.toArray(),
    });
  });

  const bounds = () => new THREE.Box3().setFromObject(parts);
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
  const fit = () => {
    const box = bounds();
    if (box.isEmpty()) return;
    const { center, radius } = box.getBoundingSphere(new THREE.Sphere());
    const vertical = THREE.MathUtils.degToRad(camera.fov / 2);
    const narrow = Math.min(vertical, Math.atan(Math.tan(vertical) * camera.aspect));
    const direction = camera.position.clone().sub(orbit.target).normalize();
    orbit.target.copy(center);
    camera.position.copy(center).addScaledVector(direction, (radius / Math.sin(narrow)) * 1.15);
    orbit.update();
    requestRender();
  };

  // 클릭으로 선택. 카메라를 돌리거나 기즈모를 잡은 경우는 제외한다.
  let pressed: { x: number; y: number } | null = null;
  const onPointerDown = (event: PointerEvent) => {
    pressed = event.button === 0 && !gizmo.axis ? { x: event.clientX, y: event.clientY } : null;
  };
  const onPointerUp = (event: PointerEvent) => {
    if (!pressed) return;
    const moved = Math.hypot(event.clientX - pressed.x, event.clientY - pressed.y);
    pressed = null;
    if (moved > CLICK_TOLERANCE_PX) return;
    const rect = renderer.domElement.getBoundingClientRect();
    const pointer = new THREE.Vector2(
      ((event.clientX - rect.left) / rect.width) * 2 - 1,
      1 - ((event.clientY - rect.top) / rect.height) * 2,
    );
    const ray = new THREE.Raycaster();
    ray.setFromCamera(pointer, camera);
    events.onSelect(
      ray.intersectObjects(parts.children, false)[0]?.object.name ?? null,
      event.shiftKey || event.metaKey || event.ctrlKey,
    );
  };
  renderer.domElement.addEventListener("pointerdown", onPointerDown);
  renderer.domElement.addEventListener("pointerup", onPointerUp);

  const resize = () => {
    const { clientWidth: width, clientHeight: height } = container;
    if (!width || !height) return;
    renderer.setSize(width, height);
    camera.aspect = width / height;
    camera.updateProjectionMatrix();
    render();
  };
  const observer = new ResizeObserver(resize);
  observer.observe(container);
  orbit.update();
  resize();

  return {
    sync(objects, selectedIds) {
      const alive = new Set(objects.map((object) => object.id));
      for (const [id, mesh] of meshes) {
        if (alive.has(id)) continue;
        if (gizmo.object === mesh) gizmo.detach();
        parts.remove(mesh);
        mesh.geometry.dispose();
        meshes.delete(id);
      }
      for (const { id, transform } of objects) {
        let mesh = meshes.get(id);
        if (!mesh) {
          mesh = new THREE.Mesh(new THREE.BufferGeometry(), normalMaterial);
          mesh.name = id;
          meshes.set(id, mesh);
          parts.add(mesh);
        }
        mesh.material = selectedIds.includes(id) ? selectedMaterial : normalMaterial;
        mesh.position.fromArray(transform.position);
        mesh.quaternion.fromArray(transform.rotationQuaternion);
      }
      // 여러 개를 고른 동안에는 옮기지 않는다.
      const selected = selectedIds.length === 1 ? meshes.get(selectedIds[0]) : undefined;
      if (!selected) gizmo.detach();
      else if (gizmo.object !== selected) gizmo.attach(selected);
      requestRender();
    },
    setGeometry(id, { positions, indices }) {
      const mesh = meshes.get(id);
      if (!mesh) return;
      const wasVisible = isVisible(bounds());
      const geometry = new THREE.BufferGeometry();
      geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
      geometry.setIndex(new THREE.BufferAttribute(indices, 1));
      mesh.geometry.dispose();
      mesh.geometry = geometry;
      // 사용자가 일부러 확대해 둔 경우가 아니라면, 커진 모델이 화면을 벗어나지 않게 한다.
      if (wasVisible && !isVisible(bounds())) fit();
      requestRender();
    },
    setGizmo(mode) {
      gizmo.setMode(mode);
    },
    fit,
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
      gizmo.detach();
      gizmo.dispose();
      orbit.dispose();
      for (const mesh of meshes.values()) mesh.geometry.dispose();
      normalMaterial.dispose();
      selectedMaterial.dispose();
      renderer.dispose();
      renderer.domElement.remove();
    },
  };
}
