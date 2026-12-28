import { Component, type ReactNode } from "react";

/** 화면이 멈춰도 작업은 Rust에 남아 있으므로 화면만 다시 연다. */
export class Crash extends Component<{ children: ReactNode }, { reason: string | null }> {
  state = { reason: null };

  static getDerivedStateFromError(error: unknown) {
    return { reason: String(error) };
  }

  render() {
    if (this.state.reason === null) return this.props.children;
    return (
      <div className="crash" role="alert">
        <h1>화면에 문제가 생겼습니다</h1>
        <p>작업은 그대로 남아 있습니다. 화면을 다시 열면 이어서 할 수 있습니다.</p>
        <button className="primary" onClick={() => location.reload()}>
          화면 다시 열기
        </button>
        <small>{this.state.reason}</small>
      </div>
    );
  }
}
