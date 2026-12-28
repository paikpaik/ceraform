import * as THREE from "three";
import { NumberField } from "../../components/NumberField";
import type { Transform, Vec3 } from "../../bridge/model";

interface PlacementFieldsProps {
  transform: Transform;
  onCommit(transform: Transform): void;
}

const AXES = ["X", "Y", "Z"] as const;

export function PlacementFields({ transform, onCommit }: PlacementFieldsProps) {
  const euler = new THREE.Euler().setFromQuaternion(
    new THREE.Quaternion(...transform.rotationQuaternion),
  );
  const degrees = [euler.x, euler.y, euler.z].map(THREE.MathUtils.radToDeg) as Vec3;
  const replace = (values: Vec3, axis: number, value: number) =>
    values.map((old, i) => (i === axis ? value : old)) as Vec3;

  return (
    <>
      <div className="row axes">
        <span>위치</span>
        {AXES.map((axis, i) => (
          <NumberField
            key={axis}
            label={`위치 ${axis}`}
            short={axis}
            unit=""
            step={1}
            value={transform.position[i]}
            onCommit={(value) => onCommit({ ...transform, position: replace(transform.position, i, value) })}
          />
        ))}
      </div>
      <div className="row axes">
        <span>회전</span>
        {AXES.map((axis, i) => (
          <NumberField
            key={axis}
            label={`회전 ${axis}`}
            short={axis}
            unit="°"
            step={1}
            value={degrees[i]}
            onCommit={(value) => {
              const [x, y, z] = replace(degrees, i, value).map(THREE.MathUtils.degToRad);
              const q = new THREE.Quaternion().setFromEuler(new THREE.Euler(x, y, z));
              onCommit({ ...transform, rotationQuaternion: [q.x, q.y, q.z, q.w] });
            }}
          />
        ))}
      </div>
    </>
  );
}
