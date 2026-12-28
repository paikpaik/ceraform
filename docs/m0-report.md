# M0 기술 검증 결과

- 측정일: 2026-12-28
- 장비: Apple M1 Pro, macOS (Darwin 25.2.0)
- 도구: Rust 1.100.0, Tauri 2.13.1, Three.js 0.188.0, release 빌드

## 결론

| 항목 | 결정 |
|---|---|
| 메시 전송 | Tauri 바이너리 응답을 사용한다. JSON과 별도 렌더러는 필요하지 않다. |
| 파트 합치기 | `manifold-rust`를 채택 후보로 확정한다. 실제 의존성 추가는 M1-3에서 한다. |
| 자유 조각 | 정점 이동 방식으로 진행한다. 자기교차 검사는 브러시 획마다 하지 않고 백그라운드나 출력 시점에 한다. |

## 메시 전송과 화면 갱신

Rust에서 원통을 생성해 화면에 그릴 때까지의 시간. 크기별 5회 예열 후 50회 측정했다.
웹뷰의 시계 해상도가 1ms라서 작은 값은 대략적인 수치다.

| 삼각형 | 전송 크기 | 생성+전송 중앙값 | 생성+전송 p95 | 화면까지 중앙값 | 화면까지 p95 |
|---:|---:|---:|---:|---:|---:|
| 4992 | 88KB | 1.0ms | 2.0ms | 2.0ms | 5.0ms |
| 49920 | 878KB | 2.0ms | 2.0ms | 4.0ms | 7.0ms |
| 199680 | 3510KB | 4.0ms | 5.0ms | 9.0ms | 10.0ms |
| 499712 | 8784KB | 10.0ms | 11.0ms | 19.0ms | 21.0ms |

명세의 목표는 5만 삼각형 이하에서 100ms 이내다. 원통은 생성 계산이 단순하므로 Boolean이나 조각이 들어간 모델은 해당 단계에서 다시 측정한다.

재현: `pnpm bench:ipc` (측정이 끝나면 앱이 스스로 닫힌다. 이후 일반 앱은 `pnpm tauri build`로 다시 만든다.)

## Boolean 엔진 비교

`체적 항등식 오차`는 V(A∪B) + V(A∩B) = V(A) + V(B)가 얼마나 어긋나는지를 나타낸다. 시간은 1회 측정값이다.

| 사례 | 엔진 | 합집합 | 닫힘 | 체적 항등식 오차 | A-B 닫힘 |
|---|---|---:|---|---:|---|
| 컵+손잡이 | manifold-rust exact | 22.0ms | OK | 6.2e-14 | OK |
| 컵+손잡이 | manifold-rust auto | 26.2ms | OK | 6.2e-14 | OK |
| 컵+손잡이 | boolmesh | 6.2ms | OK | 6.2e-14 | OK |
| 컵+손잡이(고해상도) | manifold-rust exact | 87.2ms | OK | 4.0e-13 | OK |
| 컵+손잡이(고해상도) | manifold-rust auto | 370.7ms | OK | 4.0e-13 | OK |
| 컵+손잡이(고해상도) | boolmesh | 96.1ms | OK | 4.0e-13 | OK |
| 판 위의 원통(면 접촉) | manifold-rust exact | 7.6ms | OK | 7.8e-15 | OK |
| 판 위의 원통(면 접촉) | manifold-rust auto | 9.5ms | OK | 7.8e-15 | OK |
| 판 위의 원통(면 접촉) | boolmesh | 8.4ms | OK | NaN | OK |
| 같은 크기 원통 쌓기 | manifold-rust exact | 7.5ms | OK | 5.7e-15 | OK |
| 같은 크기 원통 쌓기 | manifold-rust auto | 8.8ms | OK | 5.7e-15 | OK |
| 같은 크기 원통 쌓기 | boolmesh | 7.4ms | OK | NaN | OK |
| 코일 겹침 | manifold-rust exact | 1.0ms | OK | 1.2e-15 | OK |
| 코일 겹침 | manifold-rust auto | 6.0ms | OK | 1.2e-15 | OK |
| 코일 겹침 | boolmesh | 1.0ms | OK | 5.8e-16 | OK |
| 코일 선 접촉 | manifold-rust exact | 0.4ms | OK | 1.9e-16 | OK |
| 코일 선 접촉 | manifold-rust auto | 5.4ms | OK | 1.9e-16 | OK |
| 코일 선 접촉 | boolmesh | 0.5ms | OK | NaN | OK |
| 떨어진 파트 | manifold-rust exact | 0.3ms | OK | 5.8e-16 | OK |
| 떨어진 파트 | manifold-rust auto | 5.5ms | OK | 5.8e-16 | OK |
| 떨어진 파트 | boolmesh | 0.5ms | OK | NaN | OK |
| 완전히 같은 형상 | manifold-rust exact | 17.5ms | OK | 3.1e-16 | 빈 결과 |
| 완전히 같은 형상 | manifold-rust auto | 19.1ms | OK | 3.1e-16 | 빈 결과 |
| 완전히 같은 형상 | boolmesh | 11.6ms | OK | 7.7e-16 | 실패 empty pos matrix |
| 요철 원통+손잡이 | manifold-rust exact | 60.1ms | OK | 7.0e-15 | OK |
| 요철 원통+손잡이 | manifold-rust auto | 239.9ms | OK | 7.0e-15 | OK |
| 요철 원통+손잡이 | boolmesh | 75.5ms | OK | 7.8e-15 | OK |

- 두 라이브러리 모두 모든 사례에서 닫힌 합집합을 만들었다. 면이 정확히 맞닿은 판과 원통도 포함한다.
- `NaN`은 `boolmesh`가 겹치는 부분이 없는 교집합을 빈 결과 대신 오류로 돌려준 경우다.
- `manifold-rust`를 고른 이유: 빈 결과를 정상 처리하고, 오류 종류를 구분하며, 작업 취소와 자기교차 검사를 제공한다. 라이선스는 Apache-2.0이다.
- 기본은 빠른 `Exact`를 쓰고, 자기교차가 있을 수 있는 조각 메시에는 `Auto`를 쓴다.
- C++ 바인딩인 `manifold3d`와 `csgrs`는 시험하지 않았다.

## 메시 조각

| 조각 메시 | 브러시 1회 | 변경 정점 | undo 크기 | 자기교차 검사 |
|---|---:|---:|---:|---:|
| 50688개 삼각형 | 0.02ms | 795 | 24KB | 342ms (정상) |
| 205824개 삼각형 | 0.07ms | 3219 | 100KB | 1422ms (정상) |
| 501760개 삼각형 | 0.36ms | 7847 | 245KB | 3489ms (정상) |

- 브러시 계산과 undo 저장 비용은 작다. 자기교차 검사는 드래그 중에 실행하기에 느리다.
- 표면을 당기는 브러시 한 종류의 계산 비용만 확인했다. 조각감, 메시 세분화, 화면 연동은 M1-4에서 검증한다.

재현: `cargo run --release -p ceramic-geometry --example boolean_spike`

## 남은 위험

- `manifold-rust`는 아직 1.0 이전 버전이다. M1-3에서 버전을 고정하고, 위 사례를 회귀 테스트로 옮긴다.
- Windows 빌드는 확인하지 않았다.
