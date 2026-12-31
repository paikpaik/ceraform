import { EXAMPLES, type ExampleId } from "./examples";

/** 완성된 예제. 누르면 새 프로젝트로 열린다. */
export function ExampleCards({ onOpen }: { onOpen(id: ExampleId): void }) {
  return (
    <ul className="example-cards">
      {EXAMPLES.map(({ id, name, shows, picture }) => (
        <li key={id}>
          <button title={shows} onClick={() => onOpen(id)}>
            <img src={picture} alt="" draggable={false} />
            <strong>{name}</strong>
            <small>{shows}</small>
          </button>
        </li>
      ))}
    </ul>
  );
}
