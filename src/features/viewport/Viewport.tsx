import { useEffect, useImperativeHandle, useRef, useState, type ReactNode, type Ref } from "react";
import { generateMesh, moldMesh, touchedPoints } from "../../bridge/commands";
import type { MeshData } from "../../bridge/mesh";
import type { Brush, Generator, Size, Texture, Touch } from "../../bridge/model";
import type { Kiln } from "../glaze/glazes";
import { IconButton } from "../../components/IconButton";
import { driftOf, type Cage } from "./cage";
import { lumpMesh } from "./lump";
import type { Measured } from "./measure";
import { MeasurePanel } from "./MeasurePanel";
import { createScene, type GizmoMode, type Shown, type PierceTarget, type SceneEvents, type ViewAngle, type ViewportScene } from "./scene";

/** 유약은 어느 면이 안쪽인지도 알아야 그릴 수 있다. */
const jobOf = ({ generator, textures, touch, coats, piece, lumpMm }: Shown) =>
  JSON.stringify(lumpMm ? { lumpMm } : [generator, textures, touch, coats.length > 0, piece]);

type Job = { lumpMm: number } | [Generator, Texture[], Touch | null, boolean, Shown["piece"] | null];

async function meshFor(job: Job): Promise<MeshData> {
  if (!Array.isArray(job)) return lumpMesh(job.lumpMm);
  const [generator, textures, touch, glazed, piece] = job;
  return piece ? moldMesh(generator, piece.mold, piece.clay, piece.shape) : generateMesh(generator, textures, touch, glazed);
}

/** 한 객체의 형상 계산. 형상은 JSON으로 비교한다. */
interface ShapeJob {
  wanted: string;
  done: string;
  busy: boolean;
  /** 조각한 획을 문서에 남기는 중. */
  saving: boolean;
}

export interface ViewportHandle {
  /** objects의 형상이 모두 화면에 오른 뒤의 모습. JPEG data URL. */
  capture(objects: Shown[], angle: ViewAngle, id: string | null): Promise<string>;
  /** 지금 시점 그대로의 PNG. 배경이 null이면 투명하다. */
  picture(background: string | null): Promise<Blob>;
  /** 비스듬히 위에서 모두 보이게 한다. */
  look(): void;
  /** 고른 객체를 작업대 한가운데로 옮긴다. */
  center(): void;
  /** 이 객체만 그린 JPEG data URL. 그리지 못하면 null. */
  portrait(object: Shown): Promise<string | null>;
}

const settled = (jobs: Map<string, ShapeJob>, object: Shown) => {
  const job = jobs.get(object.id);
  return job !== undefined && !job.busy && job.done === jobOf(object);
};

/** 이보다 오래 걸리면 만드는 중이라고 알린다. */
const LATE_MS = 250;
/** 형상 계산을 기다리는 시간. */
const SETTLE_MS = 10_000;

interface ViewportProps extends Pick<SceneEvents, "onSelect" | "onPlace" | "onPierce" | "onGrip" | "onReshape" | "onTurn"> {
  /** 미리보기 중인 형상이 반영된 목록. */
  objects: Shown[];
  /** 기물 대신 보고 있는 것. 바뀌면 화면을 다시 맞춘다. 이때 치수는 실제 크기이고 옮길 수 없다. */
  stage: { key: string; spread: boolean; room?: Size } | null;
  selectedIds: string[];
  /** 유약의 모습을 정하는 가마와 흙. */
  kiln: Kiln;
  /** 조각할 객체와 브러시. */
  sculpt: { id: string; brush: Brush } | null;
  /** 구멍을 낼 객체와 구멍 크기. */
  pierce: PierceTarget | null;
  /** 자유형 기물에서 끌어 옮길 점과 고리. 고른 것이 자유형이 아니면 null. */
  cage: Cage | null;
  /** 점을 끄는 중이면 true, 객체를 통째로 옮기는 중이면 false. */
  shaping: boolean;
  onShaping(on: boolean): void;
  /** 획을 문서에 남긴다. 거부되면 false. */
  onStrokeEnd(): Promise<boolean>;
  onError(message: string): void;
  /** 형상을 만들지 못한 이유. 모두 성공하면 null. */
  onShapeError(message: string | null): void;
  ref?: Ref<ViewportHandle>;
  /** 화면 위에 겹쳐 보일 안내. */
  children?: ReactNode;
}

const isTyping = (target: EventTarget | null) =>
  target instanceof HTMLElement && target.closest("input, select, textarea") !== null;

export function Viewport(props: ViewportProps) {
  const { objects, stage, selectedIds, kiln, sculpt, pierce, cage, shaping, onSelect, onPlace, onPierce, onGrip, onReshape, onTurn, onShaping, onStrokeEnd, onError, onShapeError, children, ref } = props;
  const container = useRef<HTMLDivElement>(null);
  const scene = useRef<ViewportScene | null>(null);
  const shapes = useRef(new Map<string, ShapeJob>());
  const [redraw, setRedraw] = useState(0);
  const [measuring, setMeasuring] = useState(false);
  const [measured, setMeasured] = useState<Measured | null>(null);
  const [flat, setFlat] = useState(false);
  const events = useRef<SceneEvents>(null!);
  events.current = {
    onSelect,
    onPlace,
    onPierce,
    onGrip,
    onReshape,
    onTurn,
    canSculpt: (id) => {
      const job = shapes.current.get(id);
      return job !== undefined && !job.busy && !job.saving && job.done === job.wanted;
    },
    onStrokeEnd: async (id) => {
      const job = shapes.current.get(id);
      if (!job) return;
      job.saving = true;
      const saved = await onStrokeEnd();
      job.saving = false;
      if (saved) return;
      // 화면에만 남은 자국을 지우고 문서의 형상으로 되돌린다.
      job.done = "";
      setRedraw((n) => n + 1);
    },
    onSculptError: (reason) => onError(String(reason)),
    onMeasure: setMeasured,
  };
  const [mode, setMode] = useState<GizmoMode>("translate");

  useEffect(() => {
    const created = createScene(container.current!, {
      onSelect: (id, additive) => events.current.onSelect(id, additive),
      onPlace: (places) => events.current.onPlace(places),
      onPierce: (id, point, normal) => events.current.onPierce(id, point, normal),
      canSculpt: (id) => events.current.canSculpt(id),
      onStrokeEnd: (id) => events.current.onStrokeEnd(id),
      onSculptError: (reason) => events.current.onSculptError(reason),
      onMeasure: (next) => events.current.onMeasure(next),
      onGrip: (grip) => events.current.onGrip(grip),
      onReshape: (grip, to, done) => events.current.onReshape(grip, to, done),
      onTurn: () => events.current.onTurn(),
    });
    scene.current = created;
    shapes.current.clear();
    return () => {
      scene.current = null;
      created.dispose();
    };
  }, []);

  // 선택보다 먼저 알려야 조각하는 동안 이동 손잡이가 붙지 않는다.
  useEffect(() => scene.current!.setSculpt(sculpt), [sculpt]);
  useEffect(() => scene.current!.setPierce(pierce), [pierce]);
  useEffect(() => scene.current!.setMeasure(measuring), [measuring]);
  const bars = shaping && !measuring ? cage : null;
  useEffect(() => scene.current!.setCage(bars), [bars]);
  // 손맛을 준 기물이면 점과 선도 휜 표면 위로 옮긴다. 끄는 동안에는 바로 앞에 잰 만큼 어긋난 채로 따라간다.
  const wantedBars = bars && JSON.stringify([bars.touch, bars.rings, bars.edges, bars.within]);
  const latestBars = useRef(bars);
  latestBars.current = bars;
  useEffect(() => {
    const now = latestBars.current;
    if (!now?.touch) return scene.current!.setDrift(null);
    let stale = false;
    const { generator, touch } = now.touch;
    driftOf(now, (points) => touchedPoints(generator, touch, points)).then(
      (drift) => !stale && scene.current?.setDrift(drift),
      () => {}, // 만들 수 없는 모양은 형상 계산이 알린다.
    );
    return () => {
      stale = true;
    };
  }, [wantedBars]);
  const barred = bars !== null;
  useEffect(() => scene.current!.setOrthographic(flat), [flat]);
  const empty = objects.length === 0;
  useEffect(() => {
    if (empty) setMeasuring(false);
  }, [empty]);

  useEffect(() => {
    scene.current!.sync(objects, selectedIds, kiln);
    const jobs = shapes.current;
    for (const id of jobs.keys()) {
      if (!objects.some((object) => object.id === id)) jobs.delete(id);
    }
    // 객체마다 한 번에 하나씩만 계산한다. 계산하는 동안 바뀐 형상은 마지막 것만 이어서 만든다.
    const pump = async (id: string, job: ShapeJob) => {
      job.busy = true;
      while (jobs.get(id) === job && job.done !== job.wanted) {
        const wanted = job.wanted;
        try {
          const mesh = await meshFor(JSON.parse(wanted) as Job);
          if (jobs.get(id) !== job) return;
          scene.current?.setGeometry(id, mesh);
          onShapeError(null);
        } catch (reason) {
          // 실패하면 마지막으로 유효했던 형상을 남긴다.
          if (jobs.get(id) === job && job.wanted === wanted) onShapeError(String(reason));
        }
        job.done = wanted;
      }
      job.busy = false;
    };
    for (const object of objects) {
      const { id } = object;
      const job = jobs.get(id) ?? { wanted: "", done: "", busy: false, saving: false };
      jobs.set(id, job);
      job.wanted = jobOf(object);
      if (!job.busy) void pump(id, job);
    }
  }, [objects, selectedIds, kiln, sculpt, pierce, measuring, barred, redraw, onShapeError]);

  const stageKey = stage?.key ?? null;
  const spread = stage?.spread ?? false;
  const latestRoom = useRef(stage?.room);
  latestRoom.current = stage?.room;
  const staged = useRef(stageKey);
  const latest = useRef(objects);
  latest.current = objects;
  useEffect(() => {
    if (staged.current === stageKey) return;
    staged.current = stageKey;
    // 새로 보일 형상이 모두 만들어진 뒤에 맞춘다.
    const deadline = Date.now() + SETTLE_MS;
    const timer = setInterval(() => {
      const ready = latest.current.every((object) => settled(shapes.current, object));
      if (!ready && Date.now() < deadline) return;
      clearInterval(timer);
      if (spread) scene.current?.lineUp();
      else scene.current?.look("studio", latestRoom.current);
    }, 30);
    return () => clearInterval(timer);
  }, [stageKey, spread]);

  // 단계의 모습을 만드는 동안 앞의 모습이나 빈 작업대를 그 단계로 알지 않게 알린다.
  const [late, setLate] = useState(false);
  const onStage = stageKey !== null;
  useEffect(() => {
    setLate(false);
    if (!onStage) return;
    const since = Date.now();
    const timer = setInterval(() => {
      const ready = latest.current.every((object) => settled(shapes.current, object));
      setLate(!ready && Date.now() - since > LATE_MS);
      if (ready) clearInterval(timer);
    }, 60);
    return () => clearInterval(timer);
  }, [objects, onStage]);

  /** 이 객체들이 화면에 그려질 때까지 기다린다. */
  const settle = async (wanted: Shown[]) => {
    const deadline = Date.now() + SETTLE_MS;
    do await new Promise((resolve) => setTimeout(resolve, 30));
    while (!wanted.every((object) => settled(shapes.current, object)) && Date.now() < deadline);
    if (!scene.current) throw new Error("화면이 아직 준비되지 않았습니다");
  };

  useImperativeHandle(ref, () => ({
    async capture(wanted, angle, id) {
      await settle(wanted);
      return scene.current!.capture(angle, id);
    },
    async portrait(object) {
      await settle([object]);
      return scene.current!.portrait(object.id);
    },
    picture: (background) => scene.current!.picture(background),
    look: () => scene.current!.look("studio"),
    center: () => scene.current!.center(),
  }), []);

  const choose = (next: GizmoMode) => {
    setMode(next);
    onShaping(false);
    scene.current?.setGizmo(next);
  };
  const fit = () => (spread ? scene.current?.lineUp() : scene.current?.fit());
  const movable = !sculpt && !pierce && !measuring && stage === null;
  const { dryingRate, firingRate } = kiln.clay;
  const press = useRef<(key: string) => void>(() => {});
  press.current = (key) => {
    if (key === "v" && movable) choose("translate");
    if (key === "r" && movable) choose("rotate");
    if (key === "c" && movable && selectedIds.length > 0) scene.current?.center();
    if (key === "e" && movable && cage) onShaping(true);
    if (key === "m" && objects.length > 0) setMeasuring(!measuring);
    if (key === "escape") setMeasuring(false);
    if (key === "4") setFlat(!flat);
    if (key === "f") fit();
    if (key === "1") scene.current?.look("studio");
    if (key === "2") scene.current?.look("front");
    if (key === "3") scene.current?.look("top");
  };
  useEffect(() => {
    // 한글 자판에서도 같은 자리의 키로 동작하도록 글자가 아니라 키 위치를 본다.
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.metaKey || event.ctrlKey || event.altKey || isTyping(event.target)) return;
      press.current(event.code.replace(/^(Key|Digit)/, "").toLowerCase());
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  return (
    <div className="viewport">
      <div ref={container} className="canvas" />
      <div className="viewport-tools left">
        {cage && (
          <IconButton
            icon="points"
            label="점 끌기"
            keys="E"
            pressed={movable && shaping}
            disabled={!movable}
            onClick={() => onShaping(true)}
          />
        )}
        <IconButton
          icon="move"
          label="이동"
          keys="V"
          pressed={movable && !barred && mode === "translate"}
          disabled={!movable}
          onClick={() => choose("translate")}
        />
        <IconButton
          icon="rotate"
          label="회전"
          keys="R"
          pressed={movable && !barred && mode === "rotate"}
          disabled={!movable}
          onClick={() => choose("rotate")}
        />
        <IconButton
          icon="center"
          label="가운데로"
          keys="C"
          disabled={!movable || !selectedIds.length}
          onClick={() => scene.current?.center()}
        />
        <span className="divider" />
        <IconButton
          icon="measure"
          label="재기"
          keys="M"
          pressed={measuring}
          disabled={!objects.length}
          onClick={() => setMeasuring(!measuring)}
        />
      </div>
      {measuring && <MeasurePanel measured={measured} forming={stage === null ? 1 / ((1 - dryingRate) * (1 - firingRate)) : null} />}
      <div className="viewport-tools right">
        <IconButton icon="studio" label="입체로 보기" keys="1" onClick={() => scene.current?.look("studio")} />
        <IconButton icon="front" label="정면에서 보기" keys="2" onClick={() => scene.current?.look("front")} />
        <IconButton icon="top" label="위에서 보기" keys="3" onClick={() => scene.current?.look("top")} />
        <span className="divider" />
        <IconButton icon="flat" label="원근 없이 보기" keys="4" pressed={flat} onClick={() => setFlat(!flat)} />
        <IconButton icon="fit" label="화면 맞춤" keys="F" onClick={fit} />
      </div>
      {late && (
        <p className="late" role="status">
          모습을 만드는 중…
        </p>
      )}
      {objects.length > 0 && <span className="scale">격자 한 칸 10 mm</span>}
      {children}
    </div>
  );
}
