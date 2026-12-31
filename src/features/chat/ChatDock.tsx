import { useCallback, useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode, type RefObject } from "react";
import { chatAccount, chatLogin, type ChatAccount } from "../../bridge/commands";
import type { SceneObject } from "../../bridge/model";
import { Icon, type IconName } from "../../components/Icon";
import { IconButton } from "../../components/IconButton";
import { Popover } from "../../components/Popover";
import { readPhoto, type LoadedPhoto } from "../photo/image";
import { usePhotoDrop } from "../photo/usePhotoDrop";
import { ChatPanel } from "./ChatPanel";
import { subjectOf } from "./next";
import { NextSteps } from "./NextSteps";
import { Rich } from "./Rich";
import { titleOf, type Item, type Talk } from "./talk";
import type { Turn } from "./useChat";
import { useTalks } from "./useTalks";

const STARTERS = ["높이 95mm쯤 되는 머그 하나 만들어줘", "어깨가 넓은 달항아리 같은 화병 만들어줘", "지름 260mm 파스타 접시 만들어줘"];
const EDITS = ["입구를 10mm 넓혀줘", "좀 더 날씬하게 다듬어줘", "여기에 맞는 뚜껑 만들어줘", "이걸 뜰 석고 몰드 만들어줘"];
const INSTALL = "curl -fsSL https://claude.ai/install.sh | bash";
const MAX_PHOTOS = 4;
/** 바닥에서 이만큼 안에 있으면 새 글을 따라 내려간다. */
const FOLLOW_PX = 60;

interface ChatDockProps {
  open: boolean;
  project: string;
  revision: number;
  objects: SceneObject[];
  selectedIds: string[];
  /** 이보다 얇은 벽을 알린다. */
  minWallMm: number;
  onWorksheet(): void;
  onMaking(): void;
  turn: Turn;
  /** Claude의 편집을 대화에 적는 함수를 여기에 건다. */
  hear: RefObject<(text: string) => boolean>;
  onClose(): void;
}

/** 말로 기물을 고치는 패널. 닫아도 하던 답은 이어진다. */
export function ChatDock({ open, project, revision, objects, selectedIds, minWallMm, onWorksheet, onMaking, turn, hear, onClose }: ChatDockProps) {
  const dock = useRef<HTMLElement>(null);
  const [account, setAccount] = useState<ChatAccount | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const check = useCallback(() => void chatAccount().then(setAccount, (reason) => setProblem(String(reason))), []);
  const chat = useTalks(project, turn, check);
  const { talk, doing } = chat;
  hear.current = chat.hear;
  const selected = selectedIds.flatMap((id) => objects.find((object) => object.id === id)?.name ?? []);
  const subject = subjectOf(objects, selectedIds);

  useEffect(check, [check]);
  const usable = account?.loggedIn ?? false;
  useEffect(() => {
    if (usable) return;
    // 터미널에서 로그인하고 돌아오면 바로 이어 간다.
    window.addEventListener("focus", check);
    return () => window.removeEventListener("focus", check);
  }, [usable, check]);

  const say = usable && chat.ready ? (text: string) => void chat.send(text, []) : undefined;
  const following = (onReady?: () => void) =>
    open && doing === null && subject ? (
      <NextSteps
        key={subject.id}
        object={subject}
        objects={objects}
        revision={revision}
        minWallMm={minWallMm}
        onSay={say}
        onOpen={(what) => (what === "making" ? onMaking() : onWorksheet())}
        onReady={onReady}
      />
    ) : null;

  return (
    <section className="talk" aria-label="대화" ref={dock} hidden={!open}>
      <header>
        <h2>대화</h2>
        <span className="grow" />
        <IconButton icon="add" label="새 대화" disabled={!talk || doing !== null} onClick={() => chat.open(null)} />
        <Menu icon="history" label="지난 대화" disabled={!chat.talks.length || doing !== null}>
          {(close) => (
            <History
              talks={chat.talks}
              openId={talk?.id ?? null}
              onOpen={(id) => {
                chat.open(id);
                close();
              }}
              onRemove={chat.remove}
            />
          )}
        </Menu>
        <Menu icon="link" label="다른 Claude에서 대화하기">
          {() => <ChatPanel />}
        </Menu>
        <IconButton icon="close" label="대화 닫기" onClick={onClose} />
      </header>
      {account && !usable ? (
        <SignIn account={account} onProblem={setProblem} />
      ) : (
        <Messages open={open} talk={talk} doing={doing} revision={revision} onUndo={(item) => void chat.undo(item)} after={following}>
          <Hello
            hasObject={selected.length > 0}
            onPick={say}
          />
        </Messages>
      )}
      {problem && (
        <p className="talk-problem" role="alert">
          {problem}
        </p>
      )}
      <Composer
        dock={dock}
        open={open}
        selected={selected}
        ready={usable && chat.ready}
        busy={doing !== null}
        onSend={(text, photos) => {
          setProblem(null);
          void chat.send(text, photos);
        }}
        onStop={chat.stop}
        onProblem={setProblem}
      />
    </section>
  );
}

interface MenuProps {
  icon: IconName;
  label: string;
  disabled?: boolean;
  children(close: () => void): ReactNode;
}

function Menu({ icon, label, disabled, children }: MenuProps) {
  const [open, setOpen] = useState(false);
  const close = () => setOpen(false);
  return (
    <div className="menu">
      <IconButton icon={icon} label={label} disabled={disabled} expanded={open} onClick={() => setOpen(!open)} />
      {open && !disabled && <Popover onClose={close}>{children(close)}</Popover>}
    </div>
  );
}

const dayOf = (at: number) => new Date(at).toLocaleDateString("ko-KR", { month: "long", day: "numeric" });

interface HistoryProps {
  talks: Talk[];
  openId: string | null;
  onOpen(id: string): void;
  onRemove(id: string): void;
}

function History({ talks, openId, onOpen, onRemove }: HistoryProps) {
  return (
    <>
      <h3>이 프로젝트에서 나눈 대화</h3>
      <ul className="objects history">
        {talks.map((talk) => (
          <li key={talk.id}>
            <button className="item" aria-pressed={talk.id === openId} onClick={() => onOpen(talk.id)}>
              <span>{titleOf(talk)}</span>
              <small>{dayOf(talk.at)}</small>
            </button>
            <span className="item-actions">
              <IconButton icon="trash" label="대화 지우기" onClick={() => onRemove(talk.id)} />
            </span>
          </li>
        ))}
      </ul>
    </>
  );
}

function SignIn({ account, onProblem }: { account: ChatAccount; onProblem(text: string): void }) {
  const [waiting, setWaiting] = useState(false);
  const [copied, setCopied] = useState(false);
  const login = async () => {
    try {
      await chatLogin();
      setWaiting(true);
    } catch (reason) {
      onProblem(String(reason));
    }
  };
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(INSTALL);
      setCopied(true);
    } catch {
      onProblem("복사하지 못했습니다. 명령을 직접 골라 복사해 주세요");
    }
  };
  return (
    <div className="messages">
      <div className="hello">
        <h1>말로 기물을 만들어 보세요</h1>
        {account.installed ? (
          <>
            <p>이 컴퓨터의 Claude Code에 로그인하면 쓰고 계신 Claude 구독으로 대화할 수 있습니다.</p>
            <button className="primary" onClick={() => void login()}>
              Claude Code에 로그인
            </button>
            {waiting && <p className="hint">열린 터미널에서 로그인을 마치고 앱으로 돌아오면 바로 이어집니다.</p>}
          </>
        ) : (
          <>
            <p>대화에는 Claude Code가 필요합니다. 터미널에서 아래 명령으로 설치한 뒤 앱으로 돌아와 주세요.</p>
            <code>{INSTALL}</code>
            <button className="primary" onClick={() => void copy()}>
              {copied ? "복사했습니다" : "명령 복사"}
            </button>
          </>
        )}
      </div>
    </div>
  );
}

function Hello({ hasObject, onPick }: { hasObject: boolean; onPick?(text: string): void }) {
  return (
    <div className="hello">
      <h1>{hasObject ? "어떻게 고칠까요?" : "무엇을 만들까요?"}</h1>
      <p>화면에서 직접 고치다가 말로 이어 가도 됩니다. 직접 정한 치수는 그대로 지킵니다.</p>
      <ul className="examples">
        {(hasObject ? EDITS : STARTERS).map((text) => (
          <li key={text}>
            <button disabled={!onPick} onClick={() => onPick?.(text)}>
              {text}
            </button>
          </li>
        ))}
      </ul>
      <p className="hint">대화하는 동안 기물의 치수와 화면 모습, 넣은 사진이 Claude로 전달됩니다.</p>
    </div>
  );
}

interface MessagesProps {
  open: boolean;
  talk: Talk | null;
  doing: string | null;
  revision: number;
  onUndo(item: Extract<Item, { type: "undo" }>): void;
  /** 마지막 말 아래에 놓을 것. 늦게 나타나면 받은 함수를 불러 따라 내려가게 한다. */
  after(onReady: () => void): ReactNode;
  children: ReactNode;
}

function Messages({ open, talk, doing, revision, onUndo, after, children }: MessagesProps) {
  const list = useRef<HTMLDivElement>(null);
  const following = useRef(true);
  const count = talk?.items.filter((item) => item.type === "you").length ?? 0;
  useLayoutEffect(() => {
    following.current = true;
  }, [talk?.id, count]);
  useLayoutEffect(() => {
    follow();
  }, [talk, doing, open]);
  const follow = () => {
    if (following.current && talk) list.current!.scrollTop = list.current!.scrollHeight;
  };
  return (
    <div
      className="messages"
      ref={list}
      onScroll={({ currentTarget: el }) => {
        following.current = el.scrollHeight - el.scrollTop - el.clientHeight < FOLLOW_PX;
      }}
    >
      {!talk?.items.length && children}
      {talk?.items.map((item, i) => <Message key={i} item={item} revision={doing === null ? revision : null} onUndo={onUndo} />)}
      {doing && (
        <p className="doing" role="status">
          {doing}
        </p>
      )}
      {after(follow)}
    </div>
  );
}

function Message({ item, revision, onUndo }: { item: Item; revision: number | null; onUndo: MessagesProps["onUndo"] }) {
  switch (item.type) {
    case "you":
      return (
        <>
          {item.touched.length > 0 && (
            <div className="touched">
              <Icon name="hand" size={14} />
              <div>
                <strong>직접 고침</strong>
                {item.touched.map((text) => (
                  <span key={text}>{text}</span>
                ))}
              </div>
            </div>
          )}
          <div className="you">
            {item.photos.map((url, i) => (
              <img key={i} src={url} alt="보낸 사진" />
            ))}
            {item.text && <p>{item.text}</p>}
          </div>
        </>
      );
    case "claude":
      return item.text.trim() ? (
        <div className="claude">
          <Rich text={item.text} />
        </div>
      ) : null;
    case "edit":
      return (
        <p className="edit">
          <Icon name="check" size={14} />
          {item.text}
        </p>
      );
    case "note":
      return <p className="talk-note">{item.text}</p>;
    case "alert":
      return <p role="alert">{item.text}</p>;
    case "undo":
      // 그 뒤에 다른 것을 고쳤으면 한 번에 되돌릴 수 없다.
      return item.revision === revision ? (
        <button className="undo" onClick={() => onUndo(item)}>
          <Icon name="undo" size={14} />이 답이 바꾼 것 되돌리기
        </button>
      ) : null;
  }
}

interface ComposerProps {
  dock: RefObject<HTMLElement | null>;
  open: boolean;
  selected: string[];
  ready: boolean;
  busy: boolean;
  onSend(text: string, photos: LoadedPhoto[]): void;
  onStop(): void;
  onProblem(text: string | null): void;
}

function Composer({ dock, open, selected, ready, busy, onSend, onStop, onProblem }: ComposerProps) {
  const [text, setText] = useState("");
  const [photos, setPhotos] = useState<LoadedPhoto[]>([]);
  const area = useRef<HTMLTextAreaElement>(null);
  const picker = useRef<HTMLInputElement>(null);
  const canSend = ready && !busy && (text.trim() !== "" || photos.length > 0);

  useLayoutEffect(() => {
    const el = area.current!;
    el.style.height = "auto";
    el.style.height = `${el.scrollHeight}px`;
  }, [text, open]);

  useEffect(() => {
    if (open) area.current!.focus();
  }, [open]);

  const drop = (gone: LoadedPhoto[]) => gone.forEach((photo) => URL.revokeObjectURL(photo.url));
  const addPhoto = async (file: File) => {
    try {
      const photo = await readPhoto(file);
      onProblem(null);
      setPhotos((old) => [...old, photo].slice(-MAX_PHOTOS));
      area.current?.focus();
    } catch (reason) {
      onProblem((reason as Error).message);
    }
  };
  const dropping = usePhotoDrop((file) => void addPhoto(file), dock);

  const send = () => {
    if (!canSend) return;
    onSend(text.trim(), photos);
    drop(photos);
    setText("");
    setPhotos([]);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    // 한글을 조합하는 중의 Enter는 글자를 확정할 뿐이다. 웹킷은 이때 229를 보낸다.
    if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing || event.keyCode === 229) return;
    event.preventDefault();
    send();
  };

  return (
    <footer className="composer">
      {selected.length > 0 && (
        <p className="about">
          고른 객체 <strong>{selected.join(", ")}</strong>
        </p>
      )}
      <div className="box">
        {photos.length > 0 && (
          <div className="attached">
            {photos.map((photo) => (
              <span key={photo.url}>
                <img src={photo.url} alt={photo.name} />
                <IconButton
                  icon="close"
                  label="사진 빼기"
                  onClick={() => {
                    drop([photo]);
                    setPhotos((old) => old.filter((one) => one !== photo));
                  }}
                />
              </span>
            ))}
          </div>
        )}
        <textarea
          ref={area}
          rows={1}
          aria-label="Claude에게 할 말"
          placeholder="만들거나 고칠 것을 말해 주세요"
          value={text}
          onChange={(event) => setText(event.target.value)}
          onKeyDown={onKeyDown}
          onPaste={(event) => {
            const file = [...event.clipboardData.files].find((one) => one.type.startsWith("image/"));
            if (!file) return;
            event.preventDefault();
            void addPhoto(file);
          }}
        />
        <div className="box-end">
          <IconButton icon="photo" label="사진 넣기" disabled={photos.length >= MAX_PHOTOS} onClick={() => picker.current?.click()} />
          <span className="grow" />
          {busy ? (
            <button className="primary round stop" aria-label="멈추기" title="멈추기" onClick={onStop}>
              <Icon name="stop" size={16} />
            </button>
          ) : (
            <button className="primary round" aria-label="보내기" title="보내기" disabled={!canSend} onClick={send}>
              <Icon name="send" size={16} />
            </button>
          )}
        </div>
      </div>
      <input
        ref={picker}
        type="file"
        accept="image/*"
        hidden
        onChange={(event) => {
          const file = event.target.files?.[0];
          event.target.value = "";
          if (file) void addPhoto(file);
        }}
      />
      {dropping && (
        <div className="drop-hint">
          <p>
            <Icon name="photo" size={32} />
            사진을 놓으면 말과 함께 보냅니다
          </p>
        </div>
      )}
    </footer>
  );
}
