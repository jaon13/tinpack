<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Home">English</a> · <strong>한국어</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Home-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Home-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Home-ja">日本語</a></p>

<p align="center">
  <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/assets/tinpack.svg" width="96" height="96" alt="TinPack 밀봉 박스 아이콘" />
</p>

<h1 align="center">TinPack</h1>

<p align="center">
  <strong>순수 Rust 기반 네이티브 Windows 표준 설치 프로그램, 타임머신 백업 (<code>.tpbak</code>) 및 델타 자동 업데이터</strong><br />
  단일 자동 압축 해제 <code>Setup.exe</code> · 5종 설정 파일 딥 머지 · SQLite WAL 안전 마이그레이션 · 플로팅 Design B UI · <code>TinPack Studio</code>
</p>

<p align="center">
  <a href="https://github.com/jaon13/tinpack/releases/latest"><img src="https://img.shields.io/github/v/release/jaon13/tinpack?style=flat-square&color=10b981&label=release" alt="Latest Release" /></a>
  <a href="https://crates.io/crates/tinpack"><img src="https://img.shields.io/crates/v/tinpack?style=flat-square&color=0ea5e9&label=tinpack" alt="crates.io tinpack" /></a>
  <a href="https://crates.io/crates/tinpack-studio"><img src="https://img.shields.io/crates/v/tinpack-studio?style=flat-square&color=0ea5e9&label=tinpack-studio" alt="crates.io tinpack-studio" /></a>
  <a href="https://github.com/jaon13/tinpack/blob/main/LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-f59e0b?style=flat-square" alt="라이선스" /></a>
  <a href="https://jaon13.github.io/tinpack/"><img src="https://img.shields.io/badge/site-GitHub%20Pages-6366f1?style=flat-square" alt="공식 사이트" /></a>
  <img src="https://img.shields.io/badge/built%20with-Rust-0ea5e9?style=flat-square" alt="Rust로 제작" />
</p>

<p align="center">
  <a href="https://jaon13.github.io/tinpack/"><strong>공식 사이트</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring-ko"><strong>빠른 시작 및 패키징</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-ko"><strong>Design B 플로팅 UI</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater-ko"><strong>델타 자동 업데이터</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-ko"><strong>TinPack Studio</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap-ko"><strong>아키텍처 및 로드맵</strong></a>
</p>

<p align="center">
  <a href="https://youtu.be/WAKdZBBhHw4">
    <img src="https://img.youtube.com/vi/WAKdZBBhHw4/maxresdefault.jpg" width="680" alt="YouTube에서 TinPack 24초 런치 데모 보기" />
  </a>
  <br />
  <sub>🎬 <strong>24초 런치 데모:</strong> <a href="https://youtu.be/WAKdZBBhHw4"><strong>한국어</strong></a> · <a href="https://youtu.be/Fm0Mc_HBOAE"><strong>English</strong></a></sub>
</p>

---

**TinPack**은 **순수 Rust**로 처음부터 개발된 네이티브 Windows 표준 설치 프로그램, 타임머신 백업(`.tpbak`), 델타 자동 업데이터로 [tinbox](https://github.com/jaon13/tinbox)의 자매 유틸리티입니다.

PE 오버레이 컨테이너(`TNPK` 푸터, CRC32 + SHA-256)를 통해 애플리케이션을 **단일 자동 압축 해제 `Setup.exe`**로 패키징하고, 사용자 설정을 잃지 않으면서 **5종 설정 형식**을 딥 머지하며, 통합 3탭 **사전 Diff(Pre-Flight Diff)**와 함께 **WAL 안전 SQLite 마이그레이션**을 수행합니다. 또한 위변조를 검증하는 **`.tpbak` 스냅샷**을 저장하며, **외부 런타임 의존성이 전혀 없는** 플로팅 **Design B (Aura Orb & Spatial Sheet)** 네이티브 `egui`/`eframe` UI를 제공합니다.

---

## 설치 매트릭스 (`v0.1.0`)

| 방식 | 명령어 / 다운로드 | 비고 |
|---|---|---|
| **Windows 설치 프로그램 (`Setup.exe`)** | [`tinpack-v0.1.0-x86_64-pc-windows-msvc-setup.exe`](https://github.com/jaon13/tinpack/releases/latest) | TinPack 자체 패키징 인스톨러(`+crt-static`), 사용자/전체 설치 선택, `PATH` + 시작 메뉴 `TinPack Studio` |
| **WinGet** | `winget install jaon13.TinPack` | PR [#522101](https://github.com/microsoft/winget-pkgs/pull/522101) 제출됨 (모더레이터 승인 대기) |
| **Cargo (`crates.io`)** | `cargo install tinpack tinpack-stub tinpack-updater tinpack-studio` | CLI·스텁·업데이터·TinPack Studio를 소스에서 설치 |
| **포터블 ZIP** | [GitHub Releases](https://github.com/jaon13/tinpack/releases/latest) | 정적 CRT 바이너리 4종(`+crt-static`) + 라이선스 + `SHA256SUMS` |

> [!TIP]
> 릴리스 바이너리는 MSVC CRT를 정적 링크(`+crt-static`)하여 **`VCRUNTIME140.dll`이나 Visual C++ 재배포 패키지가 필요 없습니다.**

---

## 기능 및 상태 매트릭스

| 영역 | 상태 | 주요 특징 |
|---|---|---|
| **M1: 기반 구조 및 단일 EXE 컨테이너** | 구현 및 테스트 완료 | `tinpack.toml` 스키마, `TNPK` 64바이트 PE 오버레이, `ActionJournal` 원자적 롤백, 무인 `/S` 런타임 |
| **M2: 핵심 액션, 병합, DB, 백업, Diff** | 구현 및 테스트 완료 | JSON/YAML/TOML/INI/XML 딥 머지, SQLite WAL 안전 마이그레이션, `.tpbak` 스냅샷, `ChangePreview` diff, Win32 서비스/바로가기/레지스트리/Restart Manager |
| **M3: Design B 플로팅 네이티브 UI (`crates/ui`)** | 구현 및 테스트 완료 | `420×468` Aura Orb & Spatial Sheet, 적응형 설치 상태 독, 기본 탐색기 선택기, Dark/Light/System 테마, KO/EN 실시간 전환, 자동 WARP 폴백 |
| **M4: 델타 자동 업데이터 (`crates/update`, `crates/updater`)** | 구현 및 테스트 완료 | 자동 전체 폴백을 지원하는 `bsdiff+zstd` 델타 패치, Ed25519 서명 정적 피드(`releases.json` + `.sig`), `tinpack keygen/release`, `tinpack-updater.exe` |
| **M5: 시각적 빌더 (`TinPack Studio`, `crates/studio`)** | 구현 및 테스트 완료 | `tinpack.toml`용 6탭 시각적 GUI 빌더, 실시간 내장 Design B 미리보기(`Fresh`/`Installed`/`Orb`), Ed25519 키 생성, 원클릭 `Setup.exe` 빌드 |

---

## 빠른 명령 매트릭스

| 작업 | 명령 |
|---|---|
| 기본 매니페스트 초기화 | `tinpack init --dir ./app --name MyProduct` |
| `tinpack.toml` 유효성 검사 | `tinpack validate --manifest tinpack.toml` |
| JSON Schema 내보내기 | `tinpack schema --out tinpack.schema.json` |
| 단일 `Setup.exe` 빌드 | `tinpack build --manifest tinpack.toml --stub tinpack-stub.exe --out Setup.exe` |
| 패키징된 EXE 검사 | `tinpack inspect Setup.exe --json` |
| Design B UI 미리보기 (신규 설치) | `tinpack-stub.exe --ui-demo` |
| Design B UI 미리보기 (설치됨) | `tinpack-stub.exe --ui-demo-installed` |
| 무인 자동 설치 | `Setup.exe /S --dir "C:\Apps\MyProduct" --answers answers.toml` |
| 수동 스냅샷 백업 | `Setup.exe --backup --dir "C:\Apps\MyProduct" --backup-tag "golden" --backup-lock` |
| Ed25519 키쌍 생성 | `tinpack keygen --out ./keys` |
| 서명된 델타 릴리스 빌드 | `tinpack release --manifest tinpack.toml --stub tinpack-stub.exe --updater tinpack-updater.exe --prev-dir ./v1.0.0 --prev-version 1.0.0 --sign-key ./keys/release.key --out ./feed` |
| 업데이트 확인/적용 (JSON) | `tinpack-updater.exe check --source https://updates.example.com/app --json` |
| 마지막 스냅샷으로 롤백 | `tinpack-updater.exe rollback --dir "C:\Apps\MyProduct" --json` |
| TinPack Studio 실행 | `tinpack-studio.exe --open tinpack.toml --lang en --theme dark` |

---

## 위키 페이지

1. **[[빠른 시작 및 패키징|Quickstart-and-Authoring-ko]]** — 소스 빌드, `tinpack.toml` 레퍼런스, 패키징, 검사 및 `--sign-cmd` Authenticode 서명.
2. **[[Design B 플로팅 UI|Design-B-Floating-UI-ko]]** — Aura Orb & Spatial Sheet(`420×468`), 스마트 모핑, 적응형 독 표시, 기본 탐색기 연동, Dark/Light 및 KO/EN.
3. **[[설정 병합 및 DB 마이그레이션|Config-Merge-and-DB-Migrations-ko]]** — 5종 형식 딥 머지, 민감 키 마스킹, SQLite 마이그레이션 및 통합 3탭 Diff 미리보기.
4. **[[타임머신 백업 및 복원|Time-Machine-Backup-and-Restore-ko]]** — `.tpbak` 아카이브 구조, SQLite 온라인 백업, 잠금 스냅샷, 보관 개수 정리 및 오프라인 내보내기/가져오기.
5. **[[CLI 및 무인 배포|CLI-and-Silent-Deployment-ko]]** — `tinpack` 및 `tinpack-stub` 전체 CLI 레퍼런스, MSI 종료 코드 및 JSONL 로깅.
6. **[[델타 자동 업데이터|Delta-Auto-Updater-ko]]** — `tinpack keygen/release`, `releases.json` + Ed25519 `.sig` 검증, `bsdiff+zstd` 델타 및 전체 폴백, `tinpack-updater.exe` CLI/JSON 규약.
7. **[[TinPack Studio|TinPack-Studio-ko]]** — 시각적 GUI 빌더(`tinpack-studio.exe`), 6개 편집 탭, 실시간 내장 Design B 미리보기, Ed25519 키 생성, 원클릭 `Setup.exe` 빌드 및 CLI 플래그.
8. **[[아키텍처 및 로드맵|Architecture-and-Roadmap-ko]]** — 7개 크레이트 구조, PE 오버레이 바이너리 형식, `ActionJournal` 롤백, Win32 연동 및 M1–M5 로드맵(71/71 테스트 통과).
9. **[[문제 해결 및 FAQ|Troubleshooting-and-FAQ-ko]]** — Restart Manager 잠금, WARP 폴백, UAC 권한 상승, 다운그레이드 방지 및 스냅샷 무결성.

