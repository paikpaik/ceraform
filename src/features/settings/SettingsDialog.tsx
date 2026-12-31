import { getVersion } from "@tauri-apps/api/app";
import { useEffect, useRef, useState } from "react";
import * as api from "../../bridge/commands";
import type { Clay, Firing } from "../../bridge/model";
import { Icon, Logo, type IconName } from "../../components/Icon";
import { IconButton } from "../../components/IconButton";
import { TextField } from "../../components/TextField";
import { COMMON } from "../glaze/firing";
import { choicesFor, restoredText, sameClay, sameKiln, type Choice } from "./settings";
import { ShelfView } from "./ShelfView";

interface SettingsDialogProps {
  /** 지금 작품의 흙과 가마. */
  clay: Clay;
  firing: Firing;
  /** 새 작품의 값이 바뀌었다. 빈 작품이면 문서도 바뀌었을 수 있다. */
  onStart(): void;
  /** 보관함이 바뀌었다. */
  onShelf(): void;
  onClose(): void;
}

type Tab = "general" | "shelf" | "backup";
const TABS: { value: Tab; label: string; icon: IconName }[] = [
  { value: "general", label: "기본값", icon: "settings" },
  { value: "shelf", label: "보관함", icon: "divided" },
  { value: "backup", label: "백업", icon: "save" },
];

/** Rust의 `Clay::example`. */
const EXAMPLE_CLAY = "예시 점토";
const isExample = (clay: Clay) => clay.presetId === null && clay.name === EXAMPLE_CLAY;

const pad = (value: number) => String(value).padStart(2, "0");
const today = () => {
  const now = new Date();
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
};

export function SettingsDialog({ clay, firing, onStart, onShelf, onClose }: SettingsDialogProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [tab, setTab] = useState<Tab>("general");
  const [version, setVersion] = useState("");
  const [problem, setProblem] = useState<string | null>(null);
  const [done, setDone] = useState<string | null>(null);
  const fail = (reason: unknown) => setProblem(String(reason));
  useEffect(() => {
    dialog.current!.showModal();
    void getVersion().then(setVersion, fail);
  }, []);
  const open = (next: Tab) => {
    setTab(next);
    setProblem(null);
    setDone(null);
  };

  const run = async (task: () => Promise<string | null>) => {
    setProblem(null);
    setDone(null);
    try {
      setDone(await task());
    } catch (reason) {
      fail(reason);
    }
  };
  const backUp = () => run(async () => ((await api.saveBackup(today())) ? "백업 파일을 저장했습니다" : null));
  const restore = () =>
    run(async () => {
      const result = await api.restoreBackup();
      if (!result) return null;
      onShelf();
      onStart();
      return restoredText(result);
    });

  return (
    <dialog
      ref={dialog}
      className="settings"
      aria-labelledby="settings-title"
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      onKeyDown={(event) => event.stopPropagation()}
    >
      <header>
        <h2 id="settings-title">설정</h2>
        <IconButton icon="close" label="설정 닫기" onClick={onClose} />
      </header>
      <nav>
        {TABS.map(({ value, label, icon }) => (
          <button key={value} className="item" aria-pressed={tab === value} onClick={() => open(value)}>
            <Icon name={icon} />
            <span>{label}</span>
          </button>
        ))}
        <footer>
          <Logo size={24} />
          <span>
            <strong>Ceraform</strong>
            <small>버전 {version}</small>
          </span>
        </footer>
      </nav>
      <div className="settings-body">
        {problem && <p role="alert">{problem}</p>}
        {tab === "general" && <General clay={clay} firing={firing} onStart={onStart} onError={setProblem} />}
        {tab === "shelf" && <ShelfView kiln={{ clay, firing }} onChange={onShelf} onError={setProblem} />}
        {tab === "backup" && (
          <>
            <h3>백업 파일 만들기</h3>
            <p className="hint">저장한 유약과 시편, 점토, 가마와 콘 기록, 원료, 기본값을 파일 하나에 담습니다. 작품은 들어가지 않으니 프로젝트 파일을 따로 보관해 주세요.</p>
            <div className="actions">
              <button className="primary" onClick={() => void backUp()}>
                <Icon name="save" size={16} />
                백업 저장
              </button>
            </div>
            <h3>백업에서 되돌리기</h3>
            <p className="hint">지금 있는 것은 지우거나 덮어쓰지 않습니다. 이름이 같고 내용이 다르면 둘 다 남깁니다. 다른 컴퓨터로 옮기거나 유약을 나눌 때도 쓸 수 있습니다.</p>
            <div className="actions">
              <button onClick={() => void restore()}>
                <Icon name="open" size={16} />
                백업 열기
              </button>
            </div>
          </>
        )}
        {done && <p role="status">{done}</p>}
      </div>
    </dialog>
  );
}

interface GeneralProps {
  clay: Clay;
  firing: Firing;
  onStart(): void;
  onError(message: string | null): void;
}

function General({ clay, firing, onStart, onError }: GeneralProps) {
  const [settings, setSettings] = useState<api.Settings | null>(null);
  const [clays, setClays] = useState<Clay[]>([]);
  const [firings, setFirings] = useState<Firing[]>([]);
  useEffect(() => {
    Promise.all([api.getSettings(), api.listClays(), api.listFirings()]).then(
      ([settings, clays, firings]) => {
        setSettings(settings);
        setClays(clays);
        setFirings(firings);
      },
      (reason) => onError(String(reason)),
    );
  }, [onError]);
  if (!settings) return null;

  const change = async (patch: Partial<api.Settings>) => {
    const next = { ...settings, ...patch };
    setSettings(next);
    onError(null);
    try {
      await api.saveSettings(next);
      onStart();
    } catch (reason) {
      setSettings(settings);
      onError(String(reason));
    }
  };

  return (
    <>
      <h3>작가</h3>
      <TextField
        label="작가 이름"
        optional
        maxLength={40}
        placeholder="이름이나 공방, 브랜드"
        value={settings.author}
        onCommit={(author) => void change({ author })}
      />
      <p className="hint">1:1 도안에 함께 적힙니다. 비워 두면 적지 않습니다.</p>
      <h3>새 작품을 시작할 때</h3>
      <Pick
        label="흙"
        value={settings.clay}
        choices={choicesFor(settings.clay, [{ title: "저장한 점토", items: clays }], isExample(clay) ? null : clay, sameClay)}
        blank={EXAMPLE_CLAY}
        onPick={(clay) => void change({ clay })}
      />
      <Pick
        label="가마"
        value={settings.firing}
        choices={choicesFor(settings.firing, [{ title: "저장한 가마", items: firings }, { title: "흔한 소성", items: COMMON }], firing, sameKiln)}
        blank="예시 (1250℃ 환원)"
        onPick={(firing) => void change({ firing })}
      />
      <p className="hint">다음에 만드는 작품부터 적용됩니다. 저장한 점토나 가마를 고르면 그것을 고칠 때 함께 바뀝니다.</p>
    </>
  );
}

interface PickProps<T> {
  label: string;
  value: T | null;
  choices: { list: Choice<T>[]; at: number };
  /** 정하지 않았을 때의 이름. */
  blank: string;
  onPick(value: T | null): void;
}

function Pick<T extends { name: string }>({ label, value, choices: { list, at }, blank, onPick }: PickProps<T>) {
  const titles = [...new Set(list.map(({ title }) => title))];
  return (
    <label className="row">
      <span>{label}</span>
      <select value={value ? at : -1} onChange={(event) => onPick(list[Number(event.target.value)]?.item ?? null)}>
        <option value={-1}>{blank}</option>
        {titles.map((title) => (
          <optgroup key={title} label={title}>
            {list.map((choice, i) =>
              choice.title === title ? (
                <option key={i} value={i}>
                  {choice.item.name}
                </option>
              ) : null,
            )}
          </optgroup>
        ))}
      </select>
    </label>
  );
}
