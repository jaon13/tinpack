<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI">English</a> · <strong>한국어</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-ja">日本語</a></p>

# Design B 플로팅 UI (`crates/ui`)

TinPack은 **Design B: Aura Orb & Spatial Sheet** 레이아웃을 사용하는 순수 Rust **`egui`/`eframe` 0.31** 데스크톱 인터페이스(`tinpack-ui`)를 제공합니다. 무거운 브라우저 런타임(WebView2 없음, Electron 없음)을 배제하고 단일 `Setup.exe` 바이너리에서 곧바로 실행됩니다.

---

## 1. 시각적 아키텍처

- **접힌 Aura Orb (`64×64` 또는 `156×64` 와이드 필)**: 긴 작업이 진행되는 동안 화면 위에 방해 없이 떠 있으며, 회전하는 궤도 호, 진행률 백분율 및 Sealed Tin Pack 아이콘을 표시합니다. 클릭하면 시트가 펼쳐지며, 드래그하여 주 모니터 작업 영역 내 어디든 재배치할 수 있습니다.
- **펼쳐진 Spatial Sheet (`420×468` 통일 크기)**: 모든 탭과 모달(`Diff`, `Log`, `EULA`)에 고정 `420×468` 크기를 적용하므로 *변경 내용 보기*나 *로그*를 열어도 창이 튀거나 크기가 변하지 않습니다.
- **고정 하단 독(Locked Bottom Dock)**: 하단 필 트랙 내비게이션 바는 탭 콘텐츠 높이와 관계없이 고정된 Y 위치에 유지됩니다.
- **3단계 상태 기반 스마트 모핑**:
  1. `Interactive` (`Install`, `Options`, `Backup`, `Update`, `Maintenance`, `Modify`, `Uninstall`)
  2. `Running` (진행률 호, 단계 상태, 오브로 최소화, 로그 뷰어)
  3. `Attention` (`Lock`, `Error`, `Done` — 실행 후 종료 또는 재부팅 안내 포함)

---

## 2. 엄격한 적응형 가시성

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

## 3. 일관된 컨트롤 및 기본 탐색기 선택기

- **`folder_card`**: `Install Folder`, `Data Folder`, `Backup Folder`에서 공유하는 2행 경로 레이아웃입니다. 1행은 차분한 라벨과 오른쪽 정렬된 외곽선 `compact_pill_button` 버튼(`Change`, 선택적 `Import`)을 배치하고, 2행은 긴 디렉터리 경로에서도 겹침을 방지하도록 전체 너비 한 줄 말줄임 경로와 전체 경로 호버 툴팁을 표시합니다.
- **`segmented_pill_track`**: `Options` 프리셋(`Standard | With Service | Minimal`), `Backup` 보관 개수(`3 | 5 | 10 | Unlimited`), Diff 모달 탭(`Summary | Config | DB`), 하단 독 전반에 일관되게 사용되는 둥근 필 트랙입니다.
- **기본 Windows 탐색기 선택기 (`rfd::FileDialog`)**: `Change`를 클릭하면 OS 기본 폴더 대화 상자가 직접 열립니다. `with_native_dialog`는 탐색기가 열린 동안 `HWND_TOPMOST`를 일시 해제하고 닫힐 때 복원하므로 대화 상자가 플로팅 창 뒤에 숨지 않습니다.
- **페인터 기반 창 컨트롤**: 사용자 정의 원형 벡터 `×`, `—`, `Pin` 버튼을 그려 다양한 Windows 글꼴에서 깨진 유니코드 글리프 박스가 나타나는 문제를 방지합니다.

---

## 4. 전문 용어 배제 보장, 테마 및 언어

- **한/영 실시간 전환 (`KO / EN`)**: 시작 시 Windows UI 로케일을 자동 감지하고 헤더에서 즉시 전환할 수 있습니다.
- **전문 용어 배제 테스트**: `crates/ui/src/i18n.rs`의 단위 테스트는 최종 사용자 문자열에 내부 용어(`bsdiff`, `zstd`, `CRC32`, `PE overlay` 등)가 노출되지 않음을 검증합니다.
- **동적 시스템 글꼴**: 런타임에 `malgun.ttf` / `segoeui.ttf`(및 볼드 변형)를 동적으로 로드해 선명한 한글 및 영문 타이포그래피를 제공합니다.
- **Dark / Light / System 테마**: 명시적 `dark`, `light` 또는 OS 설정을 따르는 `system` 모드를 지원하며, 불투명 RGB 표면과 Win32 `CreateRoundRectRgn` / `SetWindowRgn` 둥근 클리핑을 사용해 DX12 검은 모서리 아티팩트를 방지합니다.
- **하드웨어 GPU + 자동 WARP 폴백**: 먼저 하드웨어 GPU에서 `wgpu`를 초기화하며, 드라이버 초기화에 실패하면 자동으로 Microsoft WARP 소프트웨어 렌더링으로 재시도합니다(`--force-warp` 또는 `TINPACK_FORCE_WARP=1`로 WARP 강제 가능).

---

## 5. 자동화된 화면 캡처 (`--capture-dir`)

문서화, QA 및 CI 시각 검증을 위해 `tinpack-stub.exe`에는 내장 프레임버퍼 스크린샷 시퀀서가 포함되어 있습니다.

```powershell
tinpack-stub.exe --ui-demo --lang ko --theme dark --capture-dir .\docs\screenshots\ko\dark
tinpack-stub.exe --ui-demo --lang ko --theme light --capture-dir .\docs\screenshots\ko\light
tinpack-stub.exe --ui-demo --lang en --theme dark --capture-dir .\docs\screenshots\en\dark
tinpack-stub.exe --ui-demo --lang en --theme light --capture-dir .\docs\screenshots\en\light
```

각 실행은 엄선된 6개 화면(`ui_install.png`, `ui_options.png`, `ui_manage.png`, `ui_backup.png`, `ui_update.png`, `ui_diff.png`)과 접힌 `156×64` 플로팅 Aura Orb(`ui_orb.png`)를 구성하고, `egui::ViewportCommand::Screenshot`으로 선명한 무손실 PNG를 캡처한 뒤 정상 종료합니다.

