import { useEffect, useMemo, useRef, useState } from "react";
import * as api from "../../bridge/commands";
import type { Clay, Firing, SceneObject, Seam } from "../../bridge/model";
import { Icon } from "../../components/Icon";
import { IconButton } from "../../components/IconButton";
import { NumberField } from "../../components/NumberField";
import { Segmented } from "../../components/Segmented";
import { today } from "../../components/today";
import { slurryLiters } from "../glaze/fired";
import { clayNeed, dryOf, glazesIn, gravityOf, litersText, needOf, sheetOf, usualBatch, weightText, type Job } from "./worksheet";

interface WorksheetDialogProps {
  objects: SceneObject[];
  /** 고른 객체. 없으면 모두 적는다. */
  chosen: SceneObject[];
  project: string;
  clay: Clay;
  firing: Firing;
  seam: Seam;
  bedMm: number;
  /** 기물만 그린 JPEG data URL. */
  portrait(object: SceneObject): Promise<string | null>;
  onSaved(): void;
  onClose(): void;
}

type Loaded = Job & { picture: string | null };

const PREVIEW_MS = 150;
const within = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value));

/** 개수와 넉넉히 준비할 양을 정해 작업 지시서를 저장한다. 오른쪽은 저장할 종이 그대로다. */
export function WorksheetDialog({ objects, chosen, project, clay, firing, seam, bedMm, portrait, onSaved, onClose }: WorksheetDialogProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [scope, setScope] = useState<"chosen" | "all">(chosen.length ? "chosen" : "all");
  const [count, setCount] = useState(1);
  const [sparePercent, setSpare] = useState(10);
  const [batches, setBatches] = useState<Record<number, number>>({});
  const [author, setAuthor] = useState("");
  const [loaded, setLoaded] = useState<Record<string, Loaded>>({});
  const [pages, setPages] = useState<string[] | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const fail = (reason: unknown) => setProblem(String(reason));

  useEffect(() => {
    dialog.current!.showModal();
    void api.getSettings().then((settings) => setAuthor(settings.author), fail);
  }, []);

  const targets = scope === "all" ? objects : chosen;
  const glazes = useMemo(() => glazesIn(objects), [objects]);
  useEffect(() => {
    let stale = false;
    void (async () => {
      for (const object of targets) {
        if (loaded[object.id]) continue;
        const making = await api.getMaking(object.id, seam);
        const mold = object.mold ? await api.moldReport(object.generator, object.mold, clay, bedMm) : null;
        const url = await portrait(object);
        if (stale) return;
        setLoaded((old) => ({ ...old, [object.id]: { object, making, mold, picture: url && url.slice(url.indexOf(",") + 1) } }));
      }
    })().catch((reason) => !stale && fail(reason));
    return () => {
      stale = true;
    };
    // 창이 열려 있는 동안 기물은 바뀌지 않는다.
  }, [scope]);

  const jobs = targets.flatMap(({ id }) => loaded[id] ?? []);
  const ready = jobs.length === targets.length;
  const needs = glazes.map((glaze) => needOf(glaze, jobs) * count);
  const order = { count, sparePercent, batchesG: glazes.map((glaze, i) => batches[i] ?? usualBatch(glaze, needs[i])) };
  const requests = ready
    ? jobs.map((job) => ({
        id: job.object.id,
        sheet: sheetOf(job, order, glazes, { clay, firing, author, project, date: today() }, job.picture),
      }))
    : null;
  const key = JSON.stringify(requests?.map(({ id, sheet }) => [id, { ...sheet, picture: null }]) ?? null);
  useEffect(() => {
    if (!requests) return;
    let stale = false;
    const timer = setTimeout(() => {
      api.worksheetPages(requests).then(
        (next) => {
          if (stale) return;
          setPages(next);
          setProblem(null);
        },
        (reason) => !stale && fail(reason),
      );
    }, PREVIEW_MS);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [key]);

  const save = async () => {
    setSaving(true);
    setProblem(null);
    try {
      if (await api.saveWorksheet(targets.length === 1 ? targets[0].name : project, requests!)) onSaved();
    } catch (reason) {
      fail(reason);
    } finally {
      setSaving(false);
    }
  };

  const used = glazes.map((glaze, i) => ({ glaze, i, need: needs[i] })).filter(({ need }) => need > 0);
  const poured = ready && jobs.every(({ mold }) => mold);
  return (
    <dialog
      ref={dialog}
      className="worksheet"
      aria-labelledby="worksheet-title"
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      onKeyDown={(event) => event.stopPropagation()}
    >
      <header>
        <h2 id="worksheet-title">작업 지시서</h2>
        <IconButton icon="close" label="작업 지시서 닫기" onClick={onClose} />
      </header>
      <div className="worksheet-order">
        {chosen.length > 0 && chosen.length < objects.length && (
          <Segmented<"chosen" | "all">
            label="적을 기물"
            value={scope}
            options={[
              { value: "chosen", label: chosen.length === 1 ? "고른 기물" : `고른 ${chosen.length}개` },
              { value: "all", label: `전체 ${objects.length}개` },
            ]}
            onChange={setScope}
          />
        )}
        <NumberField label={targets.length > 1 ? "만들 벌 수" : "만들 개수"} unit={targets.length > 1 ? "벌" : "개"} min={1} step={1} value={count} onCommit={(value) => setCount(within(Math.round(value), 1, 999))} />
        {!poured && (
          <>
            <NumberField label="흙 여유" unit="%" min={0} step={5} value={sparePercent} onCommit={(value) => setSpare(within(Math.round(value), 0, 200))} />
            {ready && <p className="hint">준비할 젖은 흙 {weightText(clayNeed(jobs, order))}</p>}
          </>
        )}
        {used.length > 0 && <h3>갤 유약</h3>}
        {used.map(({ glaze, i, need }) => {
          const batchG = order.batchesG[i];
          const dryG = dryOf(glaze, batchG);
          const gravity = gravityOf(glaze, targets);
          const short = dryG < need;
          return (
            <div key={i}>
              <NumberField label={glaze.name} unit="g" min={1} step={100} value={batchG} onCommit={(value) => setBatches((old) => ({ ...old, [i]: within(value, 1, 100000) }))} />
              <p className={short ? "hint wrong" : "hint"}>
                {short ? "모자랍니다. " : ""}기물에 약 {weightText(need)} 묻습니다.
                {gravity !== null && ` 물을 타면 약 ${litersText(slurryLiters(dryG, gravity))}입니다.`}
              </p>
            </div>
          );
        })}
        {used.length > 0 && <p className="hint">첨가를 뺀 기본 배합의 마른 무게입니다. 담가 입히려면 기물이 잠길 만큼 더 개어 주세요.</p>}
        {problem && <p role="alert">{problem}</p>}
        <footer>
          <button className="primary wide" disabled={!requests || saving} onClick={() => void save()}>
            <Icon name="save" size={16} />
            PDF 저장
          </button>
          {!author && <p className="hint">작가 이름은 설정에서 넣으면 함께 적힙니다.</p>}
        </footer>
      </div>
      <div className="worksheet-pages" aria-busy={!pages}>
        {pages ? (
          pages.map((page, i) => <img key={i} alt={`${i + 1}쪽 미리보기`} src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(page)}`} />)
        ) : (
          !problem && <p className="hint">지시서를 쓰는 중입니다…</p>
        )}
      </div>
    </dialog>
  );
}
