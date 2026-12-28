import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import type { MeshData } from "../../bridge/mesh";

export interface ViewportScene {
  setMesh(data: MeshData): void;
  /** 현재 장면을 즉시 그리고 GPU 작업이 끝날 때까지 기다린다. */
  renderAndFinish(): void;
  dispose(): void;
}

export function createScene(container: HTMLElement): ViewportScene {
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

  const camera = new THREE.PerspectiveCamera(40, 1, 1, 5000);
  camera.position.set(170, 150, 220);
  const controls = new OrbitControls(camera, renderer.domElement);
  controls.target.set(0, 45, 0);

  // 정점을 공유하는 메시도 모서리가 또렷하도록 면 단위로 음영을 계산한다.
  const material = new THREE.MeshStandardMaterial({
    color: 0xb9785a,
    roughness: 0.85,
    flatShading: true,
  });
  const body = new THREE.Mesh(new THREE.BufferGeometry(), material);
  scene.add(body);

  let frame = 0;
  const render = () => {
    frame = 0;
    renderer.render(scene, camera);
  };
  const requestRender = () => {
    frame ||= requestAnimationFrame(render);
  };
  controls.addEventListener("change", requestRender);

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
  controls.update();
  resize();

  return {
    setMesh({ positions, indices }) {
      const geometry = new THREE.BufferGeometry();
      geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
      geometry.setIndex(new THREE.BufferAttribute(indices, 1));
      body.geometry.dispose();
      body.geometry = geometry;
      requestRender();
    },
    renderAndFinish() {
      render();
      const gl = renderer.getContext();
      gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
    },
    dispose() {
      cancelAnimationFrame(frame);
      observer.disconnect();
      controls.dispose();
      body.geometry.dispose();
      material.dispose();
      renderer.dispose();
      renderer.domElement.remove();
    },
  };
}
