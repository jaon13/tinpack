<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio">English</a> · <strong>한국어</strong> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-ja">日本語</a></p>

# TinPack Studio

**TinPack Studio**(`tinpack-studio.exe`, `crates/studio`)는 `tinpack.toml` 작성, 내장 **Design B (Aura Orb & Spatial Sheet)** 스테이지에서의 실시간 설치 프로그램 미리보기, Ed25519 릴리스 서명 키 생성, 원클릭 단일 자동 압축 해제 `Setup.exe` 빌드를 지원하는 순수 Rust 시각적 GUI 빌더입니다.

Sealed Tin Pack 앱 아이콘, 하드웨어 `wgpu` 렌더링 및 자동 **Microsoft WARP** 소프트웨어 폴백을 갖춘 크기 조절 가능 `1220×760` 데스크톱 창(최소 `1040×660`)으로 실행됩니다.

---

## 1. 화면 미리보기

| 앱 & 브랜딩 (Dark) | 자동 업데이트 (Light) |
| :---: | :---: |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/ko/dark/studio_branding.png" width="460" alt="TinPack Studio 브랜딩 다크" /><br /><sub>실시간 Design B 미리보기를 보며 앱 이름, 버전, 포인트 색상, 테마를 편집합니다.</sub> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/ko/light/studio_update.png" width="460" alt="TinPack Studio 업데이트 라이트" /><br /><sub>업데이트 피드·채널을 설정하고 한 번의 클릭으로 Ed25519 서명 키를 생성합니다.</sub> |
| **타임머신 백업 / 스냅샷 백업 (`.tpbak`) (Dark)** | **빌드 & TOML (Dark)** |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/ko/dark/studio_backup.png" width="460" alt="TinPack Studio 백업 다크" /><br /><sub>`.tpbak` 스냅샷 백업, 자동 백업 시점, 최대 보관 개수를 설정합니다.</sub> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/ko/dark/studio_build.png" width="460" alt="TinPack Studio 빌드 다크" /><br /><sub>생성된 `tinpack.toml`을 확인하고 실시간 로그와 함께 `Setup.exe`를 빌드합니다.</sub> |

---

## 2. 쉬운 4단계로 첫 `Setup.exe` 만들기

1. **앱 정보와 디자인 입력 (`앱 & 브랜딩`)**: 앱 이름, 앱 ID, 버전, 배포사, 포인트 색상, 테마를 입력하면 오른쪽 실시간 Design B 미리보기가 즉시 바뀝니다.
2. **파일과 선택 기능 지정**: **`파일 & 구성요소`**에서 배포할 소스 폴더를 선택합니다. 필요하면 안전한 설정 병합과 SQLite 마이그레이션(**`설정 & DB`**)을 추가하거나, 타임머신 백업 / 스냅샷 백업(`.tpbak`)(**`백업 (.tpbak)`**)을 켜고, **`자동 업데이트`**에서 **`Ed25519 키 생성`** 버튼으로 서명 업데이트를 한 번에 구성합니다.
3. **사용자 화면 실시간 확인**: 오른쪽 미리보기에서 **`신규`**, **`설치됨`**, **`오브`** 모드를 전환하며 실제 사용자에게 보일 화면을 점검합니다. 꺼 둔 기능은 자동으로 숨겨집니다.
4. **원클릭 빌드 (`빌드 & TOML`)**: 상단 바에 초록색 **`유효함`** 표시가 떠 있는지 확인하고, 생성된 `tinpack.toml`을 검토하거나 복사한 뒤 출력 `Setup.exe` 경로를 고르고 **`Setup.exe 빌드`**를 클릭합니다.

---

## 3. 레이아웃 및 상단 바

- **상단 도구 모음**: `새로`, `열기`, `저장`, `다른 이름`, 검증 오류를 보여주는 실시간 **`유효함` / `오류` 호버 필**, 실시간 **`KO / EN`** 전환기, **`다크 / 라이트`** 테마 토글 및 주요 **`Setup.exe 빌드`** 실행 버튼.
- **왼쪽 사이드바 (`172px`)**: 6개 편집 탭 간 전환.
- **중앙 편집기**: 정렬된 2열 컨트롤과 기본 Windows 탐색기 찾아보기 대화 상자(`rfd`)를 갖춘 스크롤 가능 폼 패널.
- **오른쪽 실시간 미리보기 창 (`448px`)**: 안전한 `embedded_preview` 모드로 실제 `tinpack-ui` Design B 렌더러를 내장합니다(Studio 내부에서는 창 드래그/닫기/실행 동작이 비활성화됩니다).

---

## 4. 6개 편집 탭

| # | 탭 | 주요 설정 |
|---|---|---|
| 1 | **앱 & 브랜딩** | 앱 ID, 이름, SemVer 버전, 게시자, 실행 EXE, 6가지 프리셋 강조 색상 스와치 및 hex 선택기, 매니페스트 테마, 기본 로케일, UI 모드(`플로팅 오브` / `일반 창`), `always_on_top`, `auto_collapse_on_run`, KO/EN EULA 파일 경로. |
| 2 | **파일 & 구성요소** | 설치 범위 모드, 기본 범위, 필요 디스크 공간(MB), 동적 `[[components]]` 목록(추가/삭제, ID, KO/EN 이름, 소스 폴더 선택기, 필수 및 기본 선택 플래그). |
| 3 | **설정 & DB** | 대상 경로 및 소스 파일/폴더 선택기를 갖춘 동적 `[[config_updates]]`(`json`, `yaml`, `toml`, `ini`, `xml`) 및 `[[db_migrations]]`(`sqlite`, `external`) 항목. |
| 4 | **백업 (`.tpbak`)** | 타임머신 백업 / 스냅샷 백업(`.tpbak`) 기능 활성화/비활성화, 업그레이드/제거 전 자동 백업, 데이터베이스 포함 토글, 백업 저장 폴더, 최대 스냅샷 보관 개수(`전체` 또는 N), UI에서 최종 사용자가 저장 폴더/보관 개수를 변경할 수 있는지 여부 토글. |
| 5 | **자동 업데이트** | 자동 업데이트 탭 활성화/비활성화, 피드 URL, 채널, Base64 Ed25519 공개 키, 업데이터 사이드카 번들링 토글, 선택한 폴더에 `release.key`와 `release.pub`을 기록하고 `public_key_ed25519`를 자동 입력하는 원클릭 **`Ed25519 키 생성`** 버튼. |
| 6 | **빌드 & TOML** | 스텁 EXE 경로, 선택적 업데이터 EXE 경로(`FLAG_HAS_UPDATER`), 출력 `Setup.exe` 경로, Zstd 압축 수준, 선택적 Authenticode 서명 명령, 복사 버튼이 있는 실시간 읽기 전용 **`tinpack.toml` 미리보기**(`[app]`가 항상 선두에 배치됨), 스트리밍 백그라운드 빌드 진행률 및 로그 출력. |

---

## 5. 실시간 내장 Design B 미리보기

오른쪽 미리보기 창은 격리된 범위 지정 `egui::Visuals`로 실제 `crates/ui` 렌더러를 실행하므로, Studio의 외부 테마가 라이트여도 다크 Design B 미리보기가 깨끗하게 렌더링됩니다(반대의 경우도 동일).

### 미리보기 모드
- **신규**: 신규 PC 설치 시뮬레이션(`설치`, `옵션`).
- **설치됨**: 이미 설치된 제품 시뮬레이션(`관리`, `옵션`, 매니페스트에서 활성화된 경우 `백업` / `업데이트` / `비교` 적응형 표시).
- **오브**: 도트 그리드 스테이지 위에 접힌 **`156×64` Aura Orb** 실행 중 필을 렌더링.

구성되지 않은 기능(`backup` 또는 `update` 비활성화 등)은 런타임 적응형 가시성과 동일하게 미리보기 화면에서 즉시 사라집니다.

---

## 6. 원클릭 `Setup.exe` 빌드

**`Setup.exe 빌드`**를 클릭하면 UI가 계속 응답할 수 있도록 `mpsc` 채널로 연결된 백그라운드 스레드가 실행됩니다.
1. 매니페스트를 검증하고 구성 요소 파일과 보조 파일(`config_updates`, `db_migrations`, 브랜딩/EULA)을 수집합니다.
2. 선택적으로 `tinpack-updater.exe`를 설치 루트에 번들하고 `FLAG_HAS_UPDATER`를 설정합니다.
3. `tar+zstd` 페이로드 아카이브(`build_payload_archive_with_aux`)를 생성하고 `tinpack-stub.exe`에 패키징합니다(`pack_single_exe`).
4. 출력 파일의 SHA-256을 검증합니다(`verify_payload_sha256`).
5. 선택적 외부 코드 서명 명령을 실행합니다(`run_sign_command`).
6. 상태 줄과 완료 토스트를 **빌드 & TOML** 탭 내부에 실시간으로 스트리밍합니다.

---

## 7. CLI 플래그

```powershell
tinpack-studio.exe `
  --open .\my-app\tinpack.toml `
  --theme dark `
  --lang en
```

| 플래그 | 기본값 | 설명 |
|---|---|---|
| `--open <PATH>` | *(데모 매니페스트)* | 실행 시 기존 `tinpack.toml` 파일 열기. |
| `--theme <dark\|light\|system>` | `dark` | 초기 Studio 외부 테마. |
| `--lang <ko\|en>` | `ko` | 초기 Studio UI 로케일(데모 매니페스트의 `default_locale`도 함께 설정). |
| `--force-warp` | `false` | 하드웨어 GPU 대신 소프트웨어 Microsoft WARP 렌더링 강제 사용(`TINPACK_FORCE_WARP=1`로도 활성화 가능). |
| `--smoke-exit-ms <MS>` | *(없음)* | `N`밀리초 후 정상 자동 종료(자동화 스모크 테스트용). |
| `--capture-dir <DIR>` | *(없음)* | 4개의 무손실 PNG 스크린샷(`studio_branding.png`, `studio_backup.png`, `studio_update.png`, `studio_build.png`)을 `<DIR>`에 캡처하고 정상 종료. |

### 스크린샷 캡처 예시
```powershell
tinpack-studio.exe --lang en --theme dark --force-warp --capture-dir .\docs\screenshots\studio\en\dark
tinpack-studio.exe --lang ko --theme light --force-warp --capture-dir .\docs\screenshots\studio\ko\light
```

