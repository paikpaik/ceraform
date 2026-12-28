import { invoke } from "@tauri-apps/api/core";
import { generateCylinder } from "../bridge/mesh";
import { createScene } from "../features/viewport/scene";

const WARMUP = 5;
const RUNS = 50;

const percentile = (sorted: number[], p: number) =>
  sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * p))].toFixed(1);

/** Rust 생성 → IPC → 화면 갱신 시간을 재고 표를 표준 출력에 남긴 뒤 앱을 닫는다. */
export async function runIpcBench(root: HTMLElement) {
  let report: string;
  try {
    root.style.height = "100vh";
    const scene = createScene(root);
    const lines = [
      "| 삼각형 | 전송 크기 | 생성+전송 중앙값 | 생성+전송 p95 | 화면까지 중앙값 | 화면까지 p95 |",
      "|---:|---:|---:|---:|---:|---:|",
    ];
    for (const [radialSegments, verticalSegments] of [[64, 38], [128, 194], [256, 389], [512, 487]]) {
      const transfer: number[] = [];
      const total: number[] = [];
      let triangles = 0;
      let bytes = 0;
      for (let i = 0; i < WARMUP + RUNS; i++) {
        const start = performance.now();
        const mesh = await generateCylinder({ radius: 40 + i / 10, height: 90, radialSegments, verticalSegments });
        const received = performance.now();
        scene.setMesh(mesh);
        scene.renderAndFinish();
        const drawn = performance.now();
        triangles = mesh.indices.length / 3;
        bytes = mesh.positions.buffer.byteLength;
        if (i >= WARMUP) {
          transfer.push(received - start);
          total.push(drawn - start);
        }
      }
      for (const list of [transfer, total]) list.sort((a, b) => a - b);
      lines.push(
        `| ${triangles} | ${(bytes / 1024).toFixed(0)}KB | ${percentile(transfer, 0.5)}ms | ${percentile(transfer, 0.95)}ms | ${percentile(total, 0.5)}ms | ${percentile(total, 0.95)}ms |`,
      );
    }
    report = lines.join("\n");
  } catch (error) {
    report = `측정 실패: ${String(error)}`;
  }
  await invoke("finish_bench", { report });
}
