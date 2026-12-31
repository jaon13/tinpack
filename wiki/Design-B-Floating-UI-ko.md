<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI">English</a> · <strong>한국어</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-ja">日本語</a></p>

# Design B 플로팅 UI (`crates/ui`)

TinPack은 **Design B: Aura Orb & Spatial Sheet** 레이아웃을 사용하는 순수 Rust **`egui`/`eframe` 0.31** 데스크톱 인터페이스(`tinpack-ui`)를 제공합니다. 외부 런타임 종속성 없이(WebView2 없음, Electron 없음, VC++ 재배포 가능 패키지 없음) 단일 `Setup.exe` 바이너리에서 곧바로 실행됩니다.

---

## 1. 스크린샷 갤러리

### 다크 테마 (전체 7개 화면)

| 설치 (신규) | 플로팅 Aura Orb (`156×64`) |
| :---: | :---: |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/ko/dark/ui_install.png" width="320" alt="TinPack 설치 화면 (다크)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/ko/dark/ui_orb.png" width="180" alt="TinPack 플로팅 Aura Orb (다크)" /> |
| **옵션** | **관리 (이미 설치됨)** |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/ko/dark/ui_options.png" width="320" alt="TinPack 옵션 화면 (다크)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/ko/dark/ui_manage.png" width="320" alt="TinPack 관리 화면 (다크)" /> |
| **타임머신 백업 / 스냅샷 백업 (`.tpbak`)** | **업데이트** |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/ko/dark/ui_backup.png" width="320" alt="TinPack 백업 화면 (다크)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/ko/dark/ui_update.png" width="320" alt="TinPack 업데이트 화면 (다크)" /> |
| **변경 내용 사전 비교** | |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/ko/dark/ui_diff.png" width="320" alt="TinPack 변경 내용 비교 모달 (다크)" /> | |

### 라이트 테마 미리보기

| 설치 (라이트) | 백업 (라이트) | 변경 내용 사전 비교 (라이트) |
| :---: | :---: | :---: |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/ko/light/ui_install.png" width="260" alt="TinPack 설치 화면 (라이트)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/ko/light/ui_backup.png" width="260" alt="TinPack 백업 화면 (라이트)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/ko/light/ui_diff.png" width="260" alt="TinPack 변경 내용 비교 모달 (라이트)" /> |

---

## 2. 쉬운 단계별 사용 가이드

### A. 처음 설치하기
1. **`Setup.exe` 실행**: 대상 드라이브의 실시간 여유 공간과 함께 깔끔한 `[설치 | 옵션]` 화면이 나타납니다.
2. **설치 폴더 선택**: **`변경`**을 클릭해 Windows 기본 탐색기 대화 상자에서 설치 폴더를 고릅니다(탐색기가 창 뒤에 숨지 않도록 TinPack이 자동으로 물러납니다).
3. **옵션 조정 (선택)**: **`옵션`** 탭에서 프리셋(`표준 | 서비스 포함 | 기본만`)을 고르거나 선택 구성 요소를 켜고 끕니다.
4. **설치 시작 및 다른 작업 계속하기**: 이용 약관이 설정된 경우 동의한 뒤 **`설치 시작`**을 클릭합니다. 창이 자동으로 **`156×64` 플로팅 Aura Orb**로 접히며 진행률을 보여 주므로, 작업에 방해되지 않는 곳으로 드래그해 두거나 클릭해 다시 펼칠 수 있습니다.
5. **실행**: 설치가 끝나면 **`앱 시작하기`**를 클릭해 프로그램을 열고 설치 창을 깔끔하게 닫습니다.

### B. 설치 후 관리 및 안전한 업데이트
1. **`Setup.exe` 다시 실행 (또는 Windows 앱 목록에서 열기)**: 하단 바가 자동으로 **`[관리 | 옵션 | 백업 | 업데이트]`**로 전환됩니다(`설치` 탭은 사라집니다).
2. **변경 내용 먼저 미리보기**: **`업데이트`** 탭에서 **`변경 내용 보기`**를 클릭하면 3탭 비교 모달(`요약 | 설정 비교 | DB 비교`)이 열려, 실제로 디스크를 바꾸기 전에 파일·설정·데이터베이스 변경 사항을 미리 확인할 수 있습니다.
3. **안전하게 업데이트**: **`변경 내용 확인 후 적용`**을 클릭합니다. 백업이 활성화되어 있으면 TinPack이 변경 사항을 적용하기 전에 `.tpbak` 스냅샷 백업을 자동으로 만듭니다.

### C. 타임머신 백업 / 스냅샷 백업 및 복원 (`.tpbak`)
1. **복원 시점 저장**: **`백업`** 탭을 열고 간단한 메모(예: `업데이트 전 저장`)를 입력한 뒤 **`저장`**을 클릭합니다.
2. **중요한 스냅샷 보호**: 꼭 남겨야 할 복원 시점의 잠금 아이콘(**`보호`**)을 켜 두면 자동 보관 개수 제한(`3 | 5 | 10 | 무제한`)에 의해 삭제되지 않습니다.
3. **안전하게 되돌리기**: 이전 스냅샷에서 **`되돌리기`**를 클릭하면 이전 상태로 복원됩니다. TinPack이 현재 상태를 먼저 저장하므로 복원 자체도 다시 되돌릴 수 있습니다.
4. **다른 PC로 옮기기**: **`내보내기`** / **`불러오기`**를 사용하면 `.tpbak` 스냅샷 파일을 오프라인으로 저장하거나 불러올 수 있습니다.

### D. 창 조작 및 실시간 미리보기 팁
- **드래그 핸들 (상단 중앙 바)**: 펼쳐진 시트나 접힌 Orb를 주 모니터 어디든 드래그해 옮길 수 있습니다.
- **`KO / EN`**: 헤더에서 UI 언어를 즉시 전환합니다.
- **`고정` (`Pin`)**: 플로팅 창을 다른 앱 위에 항상 표시하거나, 해제해 일반 창처럼 동작하게 합니다.
- **`—` (작게 접기)**: 언제든 `156×64` Aura Orb로 작게 접어둘 수 있습니다.
- **`×` (닫기)**: 설치 프로그램을 안전하게 종료합니다.
- **디스크를 건드리지 않고 미리보기**:
  ```powershell
  tinpack-stub.exe --ui-demo            # 신규 설치 미리보기
  tinpack-stub.exe --ui-demo-installed  # 설치된 앱 미리보기 (관리 / 백업 / 업데이트)
  ```

---

## 3. 시각적 아키텍처 및 스마트 모핑

- **접힌 Aura Orb (`64×64` 또는 `156×64` 와이드 필)**: 긴 작업이 진행되는 동안 회전하는 궤도 호, 진행률 백분율 및 Sealed Tin Pack 아이콘을 표시합니다.
- **펼쳐진 Spatial Sheet (`420×468` 통일 크기)**: 모든 탭과 모달(`Diff`, `Log`, `EULA`)에 고정 크기를 적용하므로 *변경 내용 보기*나 *로그*를 열어도 창이 튀거나 크기가 변하지 않습니다.
- **고정 하단 독(Locked Bottom Dock)**: 하단 필 트랙 내비게이션 바는 탭 콘텐츠 높이와 관계없이 고정된 Y 위치에 유지됩니다.
- **3단계 상태 기반 스마트 모핑**: `Interactive` (`Install`, `Options`, `Backup`, `Update`, `Manage`, `Modify`, `Uninstall`) → `Running` (오브로 접기, 단계 상태, 로그 뷰어) → `Attention` (`Lock`, `Error`, `Done` — 실행 후 종료 또는 재부팅 안내 포함).

---

## 4. 엄격한 적응형 가시성

TinPack은 최종 사용자 화면에 불필요한 제어 항목을 절대 표시하지 않습니다.

| 설치 상태 | 표시되는 하단 독 탭 | 자동 백업 토글 |
|---|---|---|
| **신규 설치** (`existing_receipt == None`) | `[Install \| Options]` | 숨김 |
| **이미 설치됨** (`existing_receipt.is_some()`) | `[Manage \| Options \| Backup? \| Update?]` | `backup.enabled = true`일 때 표시 |

매니페스트 수준 적응:
- `config_updates` 비어 있음 → 설정 병합 토글 및 Diff `Config` 탭 숨김
- `db_migrations` 비어 있음 → DB 마이그레이션 토글 및 Diff `DB` 탭 숨김
- `services` 비어 있음 → 포트 구성 행 숨김
- `license_ko` 및 `license_en` 비어 있음 → EULA 체크박스 및 모달 숨김
- `backup.enabled = false` → `Backup` 탭 및 토글 숨김
- `update.enabled = false` → `Update` 탭 숨김

---

## 5. 일관된 컨트롤, 테마 및 접근성

- **`folder_card`**: `Install Folder`, `Data Folder`, `Backup Folder`에서 공유하는 2행 경로 레이아웃입니다. 1행에는 차분한 라벨과 오른쪽 정렬된 외곽선 버튼(`Change`, 선택적 `Import`)을 두고, 2행에는 전체 너비 한 줄 말줄임 경로와 전체 경로 호버 툴팁을 표시합니다.
- **`segmented_pill_track`**: `Options` 프리셋, `Backup` 보관 개수(`3 | 5 | 10 | Unlimited`), Diff 모달 탭(`Summary | Config | DB`), 하단 독 전반에 공통으로 사용하는 둥근 필 트랙입니다.
- **기본 Windows 탐색기 선택기 (`rfd::FileDialog`)**: `with_native_dialog`는 탐색기가 열린 동안 `HWND_TOPMOST`를 일시 해제하고 닫힐 때 복원하므로 대화 상자가 플로팅 창 뒤에 숨지 않습니다.
- **페인터 기반 창 컨트롤**: 사용자 정의 원형 벡터 `×`, `—`, `Pin` 버튼을 그려 다양한 Windows 글꼴에서 깨진 유니코드 글리프 박스가 나타나는 문제를 방지합니다.
- **전문 용어 배제 보장**: `crates/ui/src/i18n.rs`의 단위 테스트는 최종 사용자 문자열에 내부 용어(`bsdiff`, `zstd`, `CRC32`, `PE overlay` 등)가 노출되지 않음을 검증합니다.
- **동적 시스템 글꼴**: 런타임에 `malgun.ttf` / `segoeui.ttf`(및 볼드 변형)를 로드해 선명한 한글 및 영문 타이포그래피를 제공합니다.
- **Dark / Light / System 테마**: 명시적 `dark`, `light` 또는 OS 설정을 따르는 `system` 모드를 지원하며, 불투명 RGB 표면과 Win32 `CreateRoundRectRgn` / `SetWindowRgn` 둥근 클리핑을 사용해 DX12 검은 모서리 아티팩트를 방지합니다.
- **하드웨어 GPU + 자동 WARP 폴백**: 먼저 하드웨어 GPU에서 `wgpu`를 초기화하고, 실패하면 자동으로 Microsoft WARP 소프트웨어 렌더링으로 전환합니다(`--force-warp` 또는 `TINPACK_FORCE_WARP=1`).

---

## 6. 자동화된 화면 캡처 (`--capture-dir`)

문서화, QA 및 CI 시각 검증을 위해 `tinpack-stub.exe`에는 내장 프레임버퍼 스크린샷 시퀀서가 포함되어 있습니다.

```powershell
tinpack-stub.exe --ui-demo --lang ko --theme dark --capture-dir .\docs\screenshots\ko\dark
tinpack-stub.exe --ui-demo --lang ko --theme light --capture-dir .\docs\screenshots\ko\light
tinpack-stub.exe --ui-demo --lang en --theme dark --capture-dir .\docs\screenshots\en\dark
tinpack-stub.exe --ui-demo --lang en --theme light --capture-dir .\docs\screenshots\en\light
```

각 실행은 엄선된 6개 화면(`ui_install.png`, `ui_options.png`, `ui_manage.png`, `ui_backup.png`, `ui_update.png`, `ui_diff.png`)과 접힌 `156×64` 플로팅 Aura Orb(`ui_orb.png`)를 구성하고, `egui::ViewportCommand::Screenshot`으로 선명한 무손실 PNG를 캡처한 뒤 정상 종료합니다.

