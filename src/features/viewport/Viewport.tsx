import { useEffect, useRef } from "react";
import type { MeshData } from "../../bridge/mesh";
import { createScene, type ViewportScene } from "./scene";

export function Viewport({ mesh }: { mesh: MeshData | null }) {
  const container = useRef<HTMLDivElement>(null);
  const scene = useRef<ViewportScene | null>(null);

  useEffect(() => {
    const created = createScene(container.current!);
    scene.current = created;
    return () => {
      scene.current = null;
      created.dispose();
    };
  }, []);

  useEffect(() => {
    if (mesh) scene.current?.setMesh(mesh);
  }, [mesh]);

  return <div ref={container} className="viewport" />;
}
