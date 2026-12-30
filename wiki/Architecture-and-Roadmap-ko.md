<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap">English</a> · <strong>한국어</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap-ja">日本語</a></p>

# 아키텍처 및 로드맵

TinPack은 모듈식 Rust 워크스페이스(`edition = "2024"`, `resolver = "3"`, `license = "MIT OR Apache-2.0"`)로 구성되어 있습니다.

---

## 1. 워크스페이스 크레이트

| 크레이트 | 경로 | 역할 |
|---|---|---|
| `tinpack-core` | `crates/core` | 컨테이너 PE 오버레이(`TNPK`), 매니페스트 파싱/스키마, `InstallReceipt`, `tar+zstd` 아카이브, `ActionJournal` 롤백, 5종 설정 딥 머지, SQLite/외부 DB 마이그레이션, `.tpbak` 백업 엔진, `ChangePreview` diff, Win32 연동, JSONL 로거 |
| `tinpack-packer` | `crates/packer` | `tinpack.exe` CLI(`init`, `validate`, `schema`, `--updater` 지원 `build`, `keygen`, `release`, `inspect`, `--sign-cmd`) |
| `tinpack-ui` | `crates/ui` | 순수 Rust `egui`/`eframe` 0.31 Design B 플로팅 UI(Aura Orb & Spatial Sheet, 모달, 기본 `rfd` 탐색기 대화 상자, `i18n`, `theme`, `capture`, 내장 미리보기 지원) |
| `tinpack-stub` | `crates/stub` | `tinpack-stub.exe` 자동 압축 해제 설치 프로그램 및 독립 유지보수 런타임(GUI + 무인 CLI) |
| `tinpack-update` | `crates/update` | Ed25519 서명/검증, `releases.json` + `.sig` 정적 피드 전송(`https`, `\\UNC`, `file://`, 로컬), 자동 전체 폴백을 지원하는 `bsdiff+zstd` 델타 엔진, 업데이트 코디네이터(`check`, `diff`, `stage`, `apply`, `rollback_last`) |
| `tinpack-updater` | `crates/updater` | `tinpack-updater.exe` 언어 독립적 CLI/JSON 사이드카 업데이터 및 `.tpbak` 백업 관리 유틸리티 |
| `tinpack-studio` | `crates/studio` | `tinpack-studio.exe` `tinpack.toml` 작성, 실시간 내장 Design B 미리보기, Ed25519 키 생성 및 원클릭 `Setup.exe` 패키징을 위한 시각적 GUI 빌더 |

---

## 2. 단일 EXE PE 오버레이 컨테이너 (`container.rs`)

고객 빌드마다 Rust를 다시 컴파일하는 대신, `tinpack build`는 사전 빌드된 `tinpack-stub.exe` 바로 뒤에 압축된 페이로드 바이트와 고정 **64바이트 `TNPK` 푸터**를 추가합니다.

```text
+--------------------------------------+
| tinpack-stub.exe (PE binary)         |
+--------------------------------------+
| Payload archive (tar + zstd)         |  <- manifest, files, aux configs/migrations
+--------------------------------------+
| 64-byte TNPK Footer                  |  <- magic, version, flags, offset, len, CRC32, SHA-256
+--------------------------------------+
| [Optional PE Authenticode CertTable] |  <- skipped cleanly by inspect_container()
+--------------------------------------+
```

- **CRC32 및 SHA-256 검증**: 변조된 헤더나 수정된 페이로드는 즉시 거부됩니다.
- **Authenticode 인식 검사**: `inspect_container`가 PE Data Directory 인증서 테이블 항목을 읽으므로 빌드 후 `signtool.exe` 서명이 푸터 검색을 깨뜨리지 않습니다.

---

## 3. 원자적 롤백 (`ActionJournal`)

모든 변경 단계는 `Action` 트레이트를 구현하며 실행 취소 메타데이터를 `ActionJournal`에 추가합니다. 도중에 어떤 단계라도 실패하면(파일 복사 오류, 잠긴 DLL, SQLite 마이그레이션 실패, 설정 병합 실패 등) TinPack은 실행된 단계를 역순으로 되돌립니다.
- 새로 생성된 파일과 디렉터리가 삭제됩니다.
- 덮어쓴 바이너리와 병합된 설정 파일이 임시 백업에서 복원됩니다.
- 이번 실행에서 생성된 레지스트리 값, 환경 변수, 바로가기 및 훅이 되돌려집니다.

---

## 4. Win32 네이티브 연동 (`win32.rs`)

모든 `unsafe` 블록은 엄격한 `#![deny(clippy::undocumented_unsafe_blocks)]` 및 `// SAFETY:` 문서와 함께 `crates/core/src/win32.rs` 내부에 격리되어 있습니다.
- `SingleInstanceGuard` 뮤텍스(`1618` 보호)
- Windows Restart Manager(`find_locking_processes`, `--close-apps` 정상 종료)
- 레지스트리(`REG_SZ`, `REG_DWORD`, `REG_MULTI_SZ`, 트리 정리) 및 환경 변수
- `.lnk` 바로가기 생성 및 제거
- UAC 권한 상승(`ShellExecuteW` `runas` 위임)
- 자가 삭제 도우미(`--self-delete --wait-pid`)
- 논리 드라이브 여유 공간 확인, UI 로케일 감지, `SetWindowRgn` 둥근 클리핑, 작업 영역 중앙 배치 및 `HWND_TOPMOST` 전환

---

## 5. 거버넌스 및 보안

워크스페이스 린트로 엄격한 프로덕션 안전성을 강제합니다.
- `unwrap_used = "deny"`, `panic = "deny"`, `todo = "deny"`, `unimplemented = "deny"`, `dbg_macro = "deny"`
- `unsafe_op_in_unsafe_fn = "deny"`, `undocumented_unsafe_blocks = "deny"`, `missing_safety_doc = "deny"`
- 허용적 라이선스(`MIT`, `Apache-2.0`, `BSD`, `BSL-1.0`, `OFL-1.1`, `Ubuntu-font-1.0` 등)만 허용하는 `cargo-deny` 라이선스 정책

---

## 6. 마일스톤 로드맵

**7개 크레이트 워크스페이스**(**70/70 테스트** 통과) 전반에 걸쳐 5개 마일스톤(**M1–M5**)이 모두 **완료**되었습니다.

- **M1 (완료)**: 워크스페이스 기반 구조, `tinpack.toml`, `TNPK` 단일 EXE 오버레이, `ActionJournal`, 무인 CLI 수명 주기(`e2e_m1`).
- **M2 (완료)**: 5종 설정 딥 머지, SQLite WAL 안전 마이그레이션, `.tpbak` 백업/복원, `ChangePreview` diff, Win32 서비스/레지스트리/바로가기/훅/Restart Manager(`e2e_m2`).
- **M3 (완료)**: Design B 순수 Rust `egui`/`eframe` UI(`Aura Orb` + `420×468` `Spatial Sheet`), 적응형 독, 기본 탐색기 선택기, Dark/Light/System 테마, KO/EN 전환, WARP 폴백, 자동 PNG 캡처.
- **M4 (완료)**: `crates/update`(`bsdiff+zstd` 델타 패치 + 자동 전체 폴백 + Ed25519 서명 정적 피드) + `crates/updater`(`tinpack-updater.exe`) + `tinpack keygen/release`(`e2e_m4`).
- **M5 (완료)**: `crates/studio`(`TinPack Studio` — 6개 편집 탭, 실시간 내장 Design B 미리보기, Ed25519 키 생성 및 원클릭 `Setup.exe` 패키징을 갖춘 시각적 GUI 빌더).

