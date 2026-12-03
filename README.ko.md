# alloytools-rs (`alloy-rs`) — 순수 Rust로 포팅한 Alloy Analyzer 6.2.0

[![Crates.io](https://img.shields.io/crates/v/alloytools-rs.svg)](https://crates.io/crates/alloytools-rs)
[![GitHub Release](https://img.shields.io/github/v/release/taehoon1lee/alloytools-rs)](https://github.com/taehoon1lee/alloytools-rs/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

[English](README.md) | 한국어

`alloytools-rs` (`alloy-rs`)는 형식 명세(formal specification) 및 관계형 모델 파인더(relational model finder)인 [Alloy Analyzer](https://alloytools.org) 6.2.0을 **순수 Rust로 포팅**한 도구입니다. Alloy(`.als`) 모델의 파싱과 타입 검사, Kodkod/Pardinus 관계형 엔진(`var`, LTL, 과거 연산자를 포함한 Alloy 6 시간 논리 지원)을 통한 변환, 그리고 내장 BatSat SAT 솔버를 이용한 풀이를 수행합니다. 언어 서버(`alloy-rs lsp`), 그래프 시각화 도구(`alloy-viz`), 데스크톱 GUI(`gui/`)를 함께 제공하며, **JVM과 C/C++ 툴체인 없이** Java Alloy 6.2.0과 **동일한 결과**를 **약 14배 빠른 속도**로 산출하는 것을 목표로 합니다.

## 주요 기능

- `run` 및 `check` 명령 실행 (Alloy 6 시간 논리 `var`, LTL/과거 연산자, `steps` 스코프 지원)
- 명령 헤더, 판정 결과(`SAT`/`UNSAT`), 소요 시간, CNF 통계, 첫 번째 인스턴스 또는 반례를 단일 JSON 문서로 출력
- Alloy 6.2.0 호환 XML 형식으로 인스턴스 내보내기 (`--xml`)
- 해 개수 세기 (`--count`)
- 독립 AST 평가기를 통한 SAT 인스턴스 재검증 옵션 (`--verify`)
- **언어 서버 (`alloy-rs lsp`)**: 진단, 호버, 정의로 이동, 참조 찾기, 이름 바꾸기를 지원하는 stdio 기반 Alloy LSP 서버
- **시각화 및 데스크톱 GUI**: 포팅된 Alloy 그래프 시각화 엔진(`crates/alloy-viz`) 및 정적/시간 논리 해 탐색을 지원하는 실험적 Tauri 2 데스크톱 앱([`gui/README.md`](gui/README.md))
- MIT 라이선스 기반의 100% 순수 Rust 구현 (형식 검증 · 모델 체킹 · SAT 풀이)

## 설치 방법

### 미리 빌드된 바이너리

Windows, Linux, macOS용 바이너리가 각 [GitHub Releases](https://github.com/taehoon1lee/alloytools-rs/releases) 페이지에 제공됩니다.

### crates.io에서 설치

```sh
cargo install alloytools-rs        # `alloy-rs` 바이너리 설치
```

### 소스에서 빌드

최신 안정(stable) Rust 툴체인만 있으면 빌드할 수 있습니다. git 서브모듈은 테스트 시에만 필요합니다.

```sh
git clone https://github.com/taehoon1lee/alloytools-rs.git
cd alloytools-rs
cargo build --release              # 생성 위치: target/release/alloy-rs (Windows는 .exe)
```

## 빠른 시작 및 사용법

다음과 같은 `model.als` 파일이 있을 때:

```alloy
sig Node { link: lone Node }

run { some link } for 3

assert NoSelfLoop { no n: Node | n in n.link }
check NoSelfLoop for 3
```

모든 명령 실행:

```sh
alloy-rs exec --json --file model.als
```

추가 CLI 예제 (명령 인덱스는 0부터 시작):

```sh
# 파싱 및 타입 검사만 수행하고 명령 목록 출력
alloy-rs exec --file model.als --no-solve

# 대칭 깨기(symmetry breaking) 없이 첫 번째 명령의 해를 최대 100개까지 카운트
alloy-rs exec --file model.als --command 0 --symmetry 0 --count 100 --no-instance

# 첫 번째 명령의 인스턴스를 Alloy XML로 저장
alloy-rs exec --file model.als --command 0 --xml instance.xml

# 에디터 연동을 위한 Alloy 언어 서버(LSP) 실행
alloy-rs lsp
```

전체 JSON 스키마와 상세 CLI 옵션은 [README.md](README.md#options) 및 [harness/SCHEMA.md](harness/SCHEMA.md)를 참고하세요.

## Java Alloy 6.2.0 대비 호환성 및 성능

[Alloy 공식 모델 저장소](https://github.com/AlloyTools/models) 및 Alloy 기본 예제의 199개 `.als` 파일 기준 비교 결과(2026-11-24 기준):

| 검증 항목 | 결과 |
|---|---|
| 파일 파싱 상태 및 명령 목록 | 199/199 |
| 명령별 SAT / UNSAT / ERROR 판정 일치 | 465/465 |
| 대칭 깨기 비활성화(`symmetry=0`) 시 해 개수 일치 | 432/432 |
| 전체 명령 순차 실행 총 소요 시간 | Rust 20.47 s vs. Java 285.66 s (약 14배 빠름) |

Java 실행 시간에는 각 파일의 JVM 시작 및 JIT 웜업 시간이 포함되어 있으며, 시스템 부하에 따라 달라질 수 있습니다. 에러 위치(행/열) 정합성 및 제외된 명령 등 자세한 현황은 [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md#current-status)를 확인하세요.

## 프로젝트 구조

| 경로 | 설명 |
|---|---|
| `crates/alloy-core` | 렉서, 파서, AST, 모듈 로더, 타입 검사기 |
| `crates/alloy-translate` | Alloy → Kodkod/Pardinus 변환, 바운드 계산, 인스턴스, XML |
| `crates/pardinus` | 관계형 엔진 (Kodkod/Pardinus 포팅, 시간 논리 풀이 포함) |
| `crates/satsolver` | SAT 솔버 트레이트 및 백엔드 |
| `crates/batsat` | 내장 BatSat SAT 솔버 (벤더링 및 수정본) |
| `crates/alloy-viz` | 그래프 시각화 파이프라인 (인스턴스 XML → 모델 → 그래프 → 레이아웃) |
| `crates/alloy-lsp` | Alloy 언어 서버 (`alloy-rs lsp`) |
| `crates/alloy-cli` | `alloy-rs` CLI 바이너리 |
| `gui/` | 실험적 Tauri 2 데스크톱 앱 ([`gui/README.md`](gui/README.md)) |
| `harness/` | Java Alloy 대비 비교 검증 하네스 |
| `reference/` | Java 원본 소스 및 예제 모델 (git 서브모듈) |
| `docs/` | 프로젝트 설계 및 개발 문서 |

## 문서

| 문서 | 내용 |
|---|---|
| [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) | 저장소 구조, 테스트 하네스, 현재 구현 현황, 디버깅 |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | 풀이 파이프라인, 시간 논리, 해 개수 세기 |
| [docs/EXACT_PORT.md](docs/EXACT_PORT.md) | 변환 파이프라인 및 정확성 검증 방식 |
| [docs/GUI_PORT.md](docs/GUI_PORT.md) | 시각화 엔진 및 GUI 포팅 설계 |
| [docs/JAVA_MAP.md](docs/JAVA_MAP.md) | Java 파일 ↔ Rust 모듈 대응표 |
| [docs/LOOP.md](docs/LOOP.md) | 포팅에 사용된 에이전트 루프 |
| [gui/README.md](gui/README.md) | 데스크톱 앱 빌드 및 테스트 |
| [harness/SCHEMA.md](harness/SCHEMA.md) | JSON 출력 형식 |

## 라이선스

MIT 라이선스입니다. [LICENSE](LICENSE)에는 업스트림 Alloy, Kodkod, MiniSat, BatSat 고지 및 MIT(Massachusetts Institute of Technology) 비보증(no-endorsement) 조항이 포함되어 있으며, 각 구성 요소의 출처는 [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md)에서 확인할 수 있습니다.
