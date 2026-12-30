# 표준 인스톨러 & 델타 자동 업데이터 설계 명세서 (`TinPack`, 가칭)

> [!NOTE]
> 이 문서는 `/grill-me` 인터뷰를 통해 확정된 **15개 핵심 설계 결정**을 기반으로 작성된 **아키텍처 및 기술 명세서(SPEC v1.0)** 입니다. 구현 착수 전 검토용이며, 승인 즉시 Milestone 1부터 순차 구현합니다.

---

## 1. 개요 및 확정 요구사항 요약

**목표:** 여러 제품(데스크톱 앱, Windows 서비스, 설정 파일, 번들 런타임)에 공통으로 적용할 수 있는 **제로 의존성 Rust 네이티브 표준 인스톨러 & 델타 자동 업데이터 플랫폼**을 밑바닥부터 구축한다.

| 항목 | 확정 결정 | 설계 반영 사항 |
|---|---|---|
| **적용 범위** | 다중 제품 범용 Windows 표준 | 데스크톱 앱 + Windows 서비스 + 설정 + 런타임 포함, 매니페스트로 기능 On/Off |
| **타깃 OS / 네트워크** | Windows 10/11 x64, 오프라인(폐쇄망) + 온라인 | 외부 런타임 0개, 오프라인 기본 전제 + 온라인 다운로드 옵션 |
| **구현 스택** | 100% Rust 단일 네이티브 바이너리 | Cargo 6-Crate 워크스페이스, Win32 API 직접 제어 |
| **GUI 엔진** | 순수 Rust GUI (`egui` / `eframe`, MIT/Apache) | Windows 시스템 폰트 동적 로드 + WARP 소프트웨어 렌더링 폴백 |
| **패키징 방식** | 무조건 단일 Self-Extracting EXE (Zstd) | Stub 재컴파일 없이 즉시 패킹, PE 서명 호환 오프셋 구조 |
| **권한 모델** | 매니페스트 선언 + 동적 UAC 승격 | `per_user` / `per_machine` / `selectable` (`asInvoker` → `runas`) |
| **v1 표준 액션** | 6대 확장 기능 전부 1급 액션 내장 | Files/Shortcuts/Registry/Env/ARP + **SCM 서비스**, **방화벽**, **사전 요구사항**, **컴포넌트·설정 마법사(템플릿)**, **전/후 훅**, **파일 확장자·URL 프로토콜** |
| **라이프사이클** | Receipt 기반 스마트 업그레이드 + 유지보수 | `install-receipt.json` Diff, `preserve_if_modified`, Restart Manager, `Modify`/`Repair`/`Uninstall`, 역순 롤백 |
| **UI/UX & 브랜딩** | Design B (Aura Orb & Spatial Sheet) + 공식 브랜드 아이콘 | 클릭 토글 원형 오브 + 상태 기반 3단계 자동 전환, 기술 용어 제거, 기본 아이콘은 `TinBox` 자매 브랜드인 **Family 2 "Sealed Tin Pack (밀봉 박스)"** (`assets/tinpack.svg`, `tinpack.ico`, `tinpack-256.png`, `tinpack-64.png`), 커스텀 이미지 업로드 대체 지원 |
| **장비 백업 & 복원** | `.tpbak` 타임머신 스냅샷 시스템 | 업그레이드/델타/제거 직전 자동 백업, 바이너리·레시피·캘리브레이션·**DB 스냅샷**·레지스트리·서비스 구성 포함, 골든 잠금(`🔒` 자동 삭제 면제), 1-Click 복원, 오프라인 USB 이관 |
| **설정 병합 & DB 마이그레이션** | 구조화 딥머지 + 트랜잭션 마이그레이션 | `JSON`/`TOML`/`INI`/`XML`/`YAML` 사용자 값 보존 병합, SQLite 내장 마이그레이션(`_tinpack_migrations`) 및 외부 RDBMS 훅, 사전 백업·롤백 통합 |
| **사전 변경·Diff 미리보기** | `ChangePreview` 통합 엔진 | 업데이트·복구 전 파일/설정 키-값/DB 스키마 변경 내역 시각화 및 CLI `--dry-run --diff` / `tinpack-updater.exe diff --json` |
| **무인 CLI & 자동화** | 풀 무인 CLI + 응답 파일 + 자동 로그 | `--quiet`/`/S`, `--dir`, `--scope`, `--components`, `--set`, `--answers`, `--dry-run --diff`, MSI 호환 종료 코드 |
| **보안 & 서명** | PE 서명 호환 + 선택적 서명 훅 | SHA-256, 경로 탈출 차단, ACL 전용 스테이징, `--sign-cmd` (`signtool`), 서명 보존형 `uninstall.exe` 내장 |
| **매니페스트 DX** | TOML (`tinpack.toml`) + JSON Schema | 주석/중첩 테이블 지원, `packer schema`로 IDE 자동완성 스키마 출력 |
| **자동 업데이트** | `bsdiff+zstd` 델타 패치 통합 설계 | 동일 Core Action Journal/Receipt/Restart Manager 공유 |
| **업데이트 피드 & 연동** | 정적 피드 + 오프라인 단일 파일 + 사이드카 | `releases.json`(`HTTPS`/`\\UNC`/로컬) + `--source` + 단일 `--installer <Setup.exe>` PE 직접 검사 + `tinpack-updater.exe` CLI/JSON |
| **업데이트 보안 & 적용** | Ed25519 서명 + 채널 + 스테이징 | `stable`/`beta` 채널, 백그라운드 스테이징 후 재시작 원자적 적용(즉시 적용 옵션 포함) |

---

## 2. Cargo 워크스페이스 및 크레이트 경계

UI, 코어 엔진, 업데이트 로직, 패키저 CLI를 엄격히 분리해 **단일 설치/업그레이드/롤백 엔진(`crates/core`)** 을 `stub`, `updater`, `packer`가 모두 공유하도록 설계합니다.

```mermaid
flowchart TD
    STUDIO["crates/studio (TinPack Studio GUI Builder)"]
    PACKER["crates/packer (Packer & Release CLI)"]
    STUB["crates/stub (Setup.exe & uninstall.exe)"]
    UPDATER["crates/updater (tinpack-updater.exe Sidecar)"]
    UI["crates/ui (egui Pure-Rust GUI)"]
    UPDATE["crates/update (Ed25519 & bsdiff+zstd)"]
    CORE["crates/core (Zero-UI Engine & Win32)"]

    STUDIO --> CORE
    STUDIO --> UPDATE
    STUDIO --> UI
    PACKER --> CORE
    PACKER --> UPDATE
    STUB --> UI
    STUB --> CORE
    STUB --> UPDATE
    UPDATER --> UPDATE
    UPDATER --> CORE
    UI --> CORE
    UPDATE --> CORE
```

| 크레이트 | 산출물 | 책임 범위 |
|---|---|---|
| `crates/core` | 라이브러리 | `tinpack.toml` 파싱·변수 보간·JSON Schema 생성, PE 호환 컨테이너 리더/라이터, Zstd/Tar 안전 해제, `Action` 트레이트 & `ActionJournal`, 6대 표준 액션, `install-receipt.json` Diff, Restart Manager, 동적 UAC 승격, 구조화 로깅, MSI 종료 코드 |
| `crates/update` | 라이브러리 | Ed25519 키 생성·서명·검증, `releases.json` 파서/빌더, 파일 단위 `bsdiff+zstd` 델타 생성/적용, 정적 피드 전송 계층(`https`, `\\UNC`, `file://`/로컬), 백그라운드 스테이징 및 원자적 스왑 코디네이터 |
| `crates/ui` | 라이브러리 | `eframe`/`egui` 기반 모던 하이브리드 UX, 매니페스트 브랜딩 테마, KO/EN i18n, 시스템 폰트 동적 로드, WARP 소프트웨어 렌더러 폴백, 잠금 프로세스 해제·로그 뷰어 다이얼로그 |
| `crates/stub` | `tinpack-stub.exe` | 배포 시 페이로드가 결합되어 `Setup.exe`로 동작하며, 설치 후 `uninstall.exe`로 배치되어 유지보수(`Modify`/`Repair`/`Uninstall`)까지 수행하는 단일 런타임 바이너리 |
| `crates/updater` | `tinpack-updater.exe` | 대상 앱과 함께 설치되는 경량 CLI/JSON 업데이트 사이드카 (`check`, `download`, `stage`, `apply`, `rollback`) |
| `crates/studio` | `tinpack-studio.exe` | 제작자용 비주얼 GUI 빌더 (`tinpack.toml` 생성/편집, 실시간 Design B 미리보기, 1-Click `Setup.exe` 빌드 — `tinpack.exe`와 동일 매니페스트 공유) |
| `crates/packer` | `tinpack.exe` | 제작자·CI용 CLI (`init`, `validate`, `schema`, `build`, `keygen`, `release`) — Stub 재컴파일 없이 단일 EXE와 델타 피드를 생성 |

### Rust 거버넌스 기준
- 워크스페이스 루트에 `deny.toml`, `rustfmt.toml`, `clippy.toml`(`allow-unwrap-in-tests = true`), `[workspace.lints]`를 고정합니다.
- 프로덕션 코드에서 `.unwrap()`, `todo!()`, `unimplemented!()`, `dbg!()`를 금지하고 `Result` / `?` 및 구조화된 에러 타입(`thiserror`)을 사용합니다.
- 모든 `unsafe { ... }` Win32 FFI 호출 블록에는 바로 인접한 `// SAFETY: ...` 주석으로 포인터 수명·버퍼 크기·스레드 안전성 불변식을 명시합니다.

---

## 3. 단일 EXE 페이로드 & PE Authenticode 서명 호환 포맷

### 3.1 Authenticode EOF 함정 방지
단순히 파일 끝(`EOF - footer_size`)에서 푸터를 읽는 오버레이 구조는 `signtool.exe`가 파일 끝에 Authenticode 인증서 테이블(`WIN_CERTIFICATE`)을 덧붙이는 순간 깨집니다. 이를 피하기 위해 **PE Optional Header의 Security Data Directory(`IMAGE_DIRECTORY_ENTRY_SECURITY`, index 4)** 를 기준으로 유효 파일 끝(`effective_eof`)을 계산합니다.

### 3.2 바이너리 레이아웃

```text
+-----------------------------------------------------------------------+ 0x00000000
|  PE SetupStub.exe (컴파일 완료, --sign-cmd 지정 시 사전 서명됨)        |
+-----------------------------------------------------------------------+ payload_offset
|  Zstd-Compressed Tar Payload Stream                                   |
|   ├─ manifest.json (컴파일/검증된 tinpack.toml + 해결된 메타)       |
|   ├─ internal/uninstall.exe (서명 보존된 경량 Stub 사본)              |
|   ├─ internal/tinpack-updater.exe (선택, [update] 활성화 시 포함)             |
|   ├─ branding/ (logo.png, banner.png, icon.ico)                       |
|   ├─ prereqs/ (오프라인 번들 런타임 인스톨러)                         |
|   └─ payload/<component_id>/... (실제 앱 파일 및 설정 템플릿)         |
+-----------------------------------------------------------------------+ payload_offset + payload_len
|  Container Footer (72 bytes, Little-Endian 고정 크기)                 |
+-----------------------------------------------------------------------+ effective_eof
|  [Optional] PE Authenticode Certificate Table (signtool 추가 영역)    |
+-----------------------------------------------------------------------+ file_len
```

### 3.3 72-Byte Container Footer 구조 (Little-Endian)

| 오프셋 | 크기 | 필드명 | 설명 |
|---|---|---|---|
| `0..8` | 8 B | `magic` | 고정 시그니처 `b"TNPK0001"` |
| `8..12` | 4 B | `format_version` | 컨테이너 포맷 버전 (`1`) |
| `12..16` | 4 B | `flags` | 예약 비트플래그 (예: `0x01 = has_updater`, `0x02 = has_prereqs`) |
| `16..24` | 8 B | `payload_offset` | 파일 시작 기준 Zstd 페이로드 바이트 오프셋 |
| `24..32` | 8 B | `payload_len` | 압축된 페이로드 바이트 길이 |
| `32..64` | 32 B | `payload_sha256` | 압축된 페이로드 원시 바이트의 SHA-256 해시 |
| `64..68` | 4 B | `header_crc32` | 바이트 `0..64`에 대한 IEEE CRC-32 체크섬 |
| `68..72` | 4 B | `reserved` | 향후 확장용 (`0`) |

### 3.4 Stub 컨테이너 해석 알고리즘
1. 실행 중인 자기 자신(`std::env::current_exe()`)의 PE 헤더(`DOS Header` → `NT Headers` → `Optional Header64`)를 파싱합니다.
2. `DataDirectory[IMAGE_DIRECTORY_ENTRY_SECURITY]`(`VirtualAddress`, `Size`)를 읽습니다.
   - `VirtualAddress != 0`이면 `effective_eof = VirtualAddress` (서명 테이블 시작 직전).
   - `VirtualAddress == 0`이면 `effective_eof = file_len` (무서명 파일).
3. `effective_eof - 72` 위치에서 Footer를 읽어 `magic == b"TNPK0001"`, `format_version == 1`, `header_crc32`를 검증합니다.
   - 매직이 없으면 **패킹되지 않은 단독 `uninstall.exe` 모드**로 판별하고, 같은 폴더의 `install-receipt.json`을 읽어 유지보수(`Modify`/`Repair`/`Uninstall`) 화면 또는 CLI로 진입합니다.
4. `payload_offset + payload_len == effective_eof - 72` 경계식을 검사합니다.
5. 압축 스트림 전체의 SHA-256을 계산해 `payload_sha256`과 일치할 때만 추출을 시작합니다.

### 3.5 `uninstall.exe` Authenticode 서명 보존 흐름
`Setup.exe`의 끝을 잘라 `uninstall.exe`로 만들면 서명이 깨집니다. 대신 Packer가 아래 순서로 패키징합니다.
1. (선택) `--sign-cmd`가 설정되어 있으면 먼저 순수 `tinpack-stub.exe`와 `tinpack-updater.exe`에 서명합니다.
2. 서명된 `tinpack-stub.exe`를 페이로드 내부 `internal/uninstall.exe`로 압축 포함합니다.
3. `tinpack-stub.exe` 뒤에 페이로드 + 72B Footer를 붙여 `Setup.exe`를 생성합니다.
4. (선택) `--sign-cmd`로 최종 `Setup.exe`에 서명합니다. (PE 서명 테이블이 Footer 뒤에 안전하게 기록됨)

---

## 4. 선언적 매니페스트 스펙 (`tinpack.toml`)

제품마다 Rust 코드를 수정하거나 재컴파일하지 않고, 아래 `tinpack.toml` 하나로 모든 설치·업그레이드·브랜딩·업데이트 정책을 선언합니다. `tinpack.exe schema` 명령은 동일한 정의에서 JSON Schema를 출력해 VS Code 등 IDE 자동완성·오타 검증을 제공합니다.

```toml
[app]
id = "com.example.myproduct"          # 전역 고유 식별자 (Receipt, 레지스트리, 뮤텍스 키)
name = "MyProduct Suite"
version = "1.4.0"
publisher = "Example Corp."
description_ko = "장비 제어 및 모니터링 통합 솔루션"
description_en = "Integrated equipment control and monitoring suite"
homepage = "https://example.com"
support_url = "https://example.com/support"

[install]
scope = "selectable"                  # "per_user" | "per_machine" | "selectable"
default_scope = "per_machine"
default_dir_per_machine = "${scope_program_files}\\Example\\MyProduct"
default_dir_per_user = "${scope_local_app_data}\\Example\\MyProduct"
launch_exe = "MyProduct.exe"          # 완료 시 [앱 시작하기]가 실행할 대상 바이너리
launch_args = []                      # 선택, 앱 실행 인자
launch_elevated = false               # 기본 false: 관리자 설치 후에도 일반 사용자 권한(de-elevated)으로 실행
min_os_build = 19041                  # 최소 Windows 10/11 빌드 번호 (19041 = 2004)
required_space_mb = 148               # 기본 필요 용량 (자동 백업 활성화 시 버퍼 자동 가산)
allow_downgrade = false
license_ko = "assets/EULA.ko.txt"     # 선택, 미지정 시 설치 화면에서 약관 줄 자동 숨김
license_en = "assets/EULA.en.txt"
single_instance_mutex = "Global\\MyProductInstaller"
arp_icon = "assets/app.ico"           # 미지정 시 기본 Sealed Tin Pack (assets/tinpack.ico) 사용

[ui]
mode = "floating_pod"                 # "floating_pod" (기본) | "window" (전통 프레임 창)
style = "spatial_hud"                 # 이중 링 오비탈 게이지 · 사전 점검 헬스 칩 · 4단계 파이프라인
always_on_top = true
expand_trigger = "click"
keep_open_on_input = true             # 설정/유지보수/백업 단계 바깥 클릭으로 닫히지 않음
auto_collapse_on_run = true           # 설치/복원/스테이징 시작 시 캡슐로 자동 축소
edge_snap_px = 16
default_corner = "top_right"

[backup]
enabled = false                       # 기본 false (장비 백업은 제품별 선택 옵트인, 아래는 활성화 예시)
auto_before_upgrade = true
auto_before_uninstall = true
store_dir = "${scope_program_data}\\Example\\MyProduct\\backups"
allow_ui_store_dir_edit = true        # 현장 인스톨러 UI에서 백업 저장 폴더 변경 허용
max_snapshots = 5                     # 0 = 무제한, locked = true 골든 스냅샷은 자동 삭제 면제
allow_ui_retention_edit = true        # 현장 인스톨러 UI에서 최대 보관 개수 변경 허용
include_paths = ["config/**", "recipes/**", "calibration/**"]
exclude_globs = ["*.tmp", "logs/**"]
include_db = true
db_backup_mode = "sqlite_safe"        # "sqlite_safe" (VACUUM INTO) | "external_dump" (pre_dump_cmd)
backup_before_restore = true          # 과거 시점 복원 직전 현재 상태 자동 이중 백업
include_registry = true
include_service_config = true
compression_level = 6

[branding]
accent_color = "#2563EB"
theme = "system"                      # "light" | "dark" | "system"
# logo / arp_icon 미지정 시 공식 기본 아이콘인 Family 2 Sealed Tin Pack (밀봉 박스) 사용
# (assets/tinpack.svg, assets/tinpack.ico, assets/tinpack-256.png, assets/tinpack-64.png)
logo = "assets/logo.png"
banner = "assets/banner.png"

[i18n]
default_locale = "auto"               # "auto" | "ko" | "en"
supported = ["ko", "en"]

[[components]]
id = "core"
name_ko = "핵심 애플리케이션"
name_en = "Core Application"
description_ko = "필수 실행 파일 및 기본 설정"
description_en = "Required binaries and baseline configuration"
source = "dist/core"
required = true
default_selected = true

[[components]]
id = "agent_service"
name_ko = "백그라운드 에이전트 서비스"
name_en = "Background Agent Service"
source = "dist/service"
required = false
default_selected = true
requires_elevation = true

[[wizard.fields]]
id = "http_port"
kind = "port"                         # "text" | "password" | "number" | "port" | "path" | "bool" | "select"
label_ko = "서비스 수신 포트"
label_en = "Service Listen Port"
default = "8080"
validation_regex = "^[0-9]{1,5}$"
component = "agent_service"           # 해당 컴포넌트 선택 시에만 표시

[[wizard.fields]]
id = "data_dir"
kind = "path"
label_ko = "데이터 저장 폴더"
label_en = "Data Storage Folder"
default = "${scope_program_data}\\Example\\MyProduct\\data"

[[templates]]
source = "templates/appsettings.json.tmpl"
target = "config/appsettings.json"
component = "core"
preserve_if_modified = true           # 사용자가 수정한 설정은 업그레이드 시 보존하고 .new 생성

[[config_updates]]
id = "app_settings_merge"
path = "config/appsettings.json"
format = "json"                       # "json" | "toml" | "ini" | "xml" | "yaml"
strategy = "deep_merge"               # "deep_merge" (권장) | "patch" | "preserve_if_modified"
source = "migrations/config/v1.5_defaults.json"
rename_keys = { "Sensor.Retry" = "Sensor.MaxRetries" }
remove_keys = ["Legacy.OldFlag"]
component = "core"

[[db_migrations]]
id = "equipment_sqlite"
engine = "sqlite"                     # "sqlite" (내장 트랜잭션) | "external" (PostgreSQL/MSSQL/MariaDB)
db_path = "${field.data_dir}\\equipment.db"
migrations_dir = "migrations/db"      # 예: 0001_init.sql, 0002_alarm_summary.sql
backup_before_migrate = true
component = "core"
# engine = "external" 예시:
# connection_env = "MYPRODUCT_DB_URL"
# runner_program = "${install_dir}\\tools\\db-migrate.exe"
# pre_dump_cmd = "${install_dir}\\tools\\db-dump.exe --out ${backup_file}"
# rollback_cmd = "${install_dir}\\tools\\db-restore.exe --in ${backup_file}"

[[prerequisites]]
id = "vc_redist_x64"
name = "Visual C++ 2015-2022 Redistributable (x64)"
# 지원 감지 규칙 4종 중 하나 선택:
check_registry = { hive = "HKLM", path = "SOFTWARE\\Microsoft\\VisualStudio\\14.0\\VC\\Runtimes\\x64", name = "Installed", min_dword = 1 }
# check_dotnet = { runtime = "Microsoft.WindowsDesktop.App", min_version = "8.0.0" }
# check_file_version = { path = "C:\\Windows\\System32\\vcruntime140.dll", min_version = "14.30" }
# check_cmd = { program = "dotnet", args = ["--version"], expect_exit = 0 }
bundled_file = "prereqs/vc_redist.x64.exe"
download_url = ""                     # 오프라인 전용 시 비움
sha256 = "<hex>"
args = ["/install", "/quiet", "/norestart"]
reboot_codes = [3010]

[[autostart]]
id = "myproduct_autostart"
name = "MyProduct Suite"
target = "${install_dir}\\MyProduct.exe"
args = ["--minimized"]
scope = "auto"                        # "auto" (install scope 연동) | "machine" | "user"
component = "core"

[[services]]
id = "myproduct_agent"
name = "MyProductAgent"
display_name = "MyProduct Background Agent"
binary = "${install_dir}\\agent.exe"
args = ["--config", "${install_dir}\\config\\appsettings.json"]
start_type = "auto_delayed"           # "auto" | "auto_delayed" | "manual" | "disabled"
component = "agent_service"
stop_timeout_sec = 30
restart_on_failure = true

[[firewall]]
id = "agent_http_in"
name = "MyProduct Agent HTTP (${field.http_port})"
direction = "inbound"
protocol = "tcp"
port = "${field.http_port}"
program = "${install_dir}\\agent.exe"
profiles = ["private", "domain"]
component = "agent_service"

[[shortcuts]]
location = "start_menu"               # "desktop" | "start_menu"
name = "MyProduct Suite"
target = "${install_dir}\\MyProduct.exe"
working_dir = "${install_dir}"
icon = "${install_dir}\\MyProduct.exe"
component = "core"

[[registry]]
hive = "auto"                         # "auto" (scope 연동) | "HKLM" | "HKCU"
path = "Software\\Example\\MyProduct"
name = "InstallDir"
value_type = "sz"                     # "sz" | "expand_sz" | "dword" | "multi_sz"
value = "${install_dir}"

[[env]]
scope = "auto"                        # "auto" (scope 연동) | "machine" | "user"
name = "PATH"
mode = "append_path"                  # "set" | "append_path" | "prepend_path"
value = "${install_dir}\\bin"

[[associations]]
kind = "extension"                    # "extension" | "url_protocol"
pattern = ".mproj"
prog_id = "Example.MyProduct.Project"
description = "MyProduct Project File"
open_command = "\"${install_dir}\\MyProduct.exe\" \"%1\""
component = "core"

[[hooks]]
phase = "post_install"                # "pre_install" | "post_install" | "pre_uninstall" | "post_uninstall" | "post_upgrade"
program = "${install_dir}\\tools\\migrate.exe"
args = ["--data-dir", "${field.data_dir}"]
timeout_sec = 120
fail_on_nonzero = true
expected_exit_codes = [0]

[signing]
# CLI --sign-cmd / 환경변수 TINPACK_SIGN_CMD 로 오버라이드 가능
command_env = "TINPACK_SIGN_CMD"

[update]
enabled = true
feed_url = "https://updates.example.com/myproduct/releases.json"
channel = "stable"                    # "stable" | "beta" 등
public_key_ed25519 = "<base64-pubkey>"
install_updater_sidecar = true
```

### 지원 변수 보간 토큰
- `${install_dir}`, `${app_id}`, `${app_name}`, `${app_version}`
- `${scope_program_files}`, `${scope_program_data}`, `${scope_local_app_data}`
- `${field.<wizard_field_id>}` (위저드 입력값 또는 CLI `--set` / `--answers` 값)

---

## 5. 코어 트랜잭션 엔진, Receipt 업그레이드 & 잠금 해제

### 5.1 `Action` 트레이트와 `ActionJournal`
모든 설치·업그레이드·제거·델타 업데이트 단계는 동일한 `Action` 트레이트를 구현합니다.

```rust
pub trait Action: Send + Sync {
    fn id(&self) -> &str;
    fn describe(&self, locale: Locale) -> String;
    fn preflight(&self, ctx: &ExecutionContext) -> Result<(), ActionError>;
    fn execute(&mut self, ctx: &mut ExecutionContext) -> Result<ActionOutcome, ActionError>;
    fn rollback(&mut self, ctx: &mut ExecutionContext) -> Result<(), ActionError>;
    fn uninstall(&mut self, ctx: &mut ExecutionContext) -> Result<(), ActionError>;
}
```

실행 파이프라인:
1. **Plan:** 현재 `install-receipt.json`과 대상 `manifest.json` + 사용자 선택/입력값을 비교해 순서가 확정된 `Vec<Box<dyn Action>>` 계획을 생성합니다 (`--dry-run`은 여기서 계획만 출력하고 종료).
2. **Preflight:** 디스크 여유 공간, 경로 권한, 사전 요구사항 상태, Restart Manager 파일 잠금, 서비스 상태를 사전 검증합니다.
3. **Execute + Journal:** 각 액션 실행 직전 백업 상태(덮어쓸 파일 스냅샷, 기존 레지스트리 값, 이전 서비스 상태)를 스테이징 디렉터리에 기록한 뒤 실행합니다.
4. **Commit 또는 역순 Rollback:**
   - 모두 성공하면 새 `install-receipt.json`을 원자적 교체(`write temp` → `fsync` → `rename`)하고 스테이징 백업을 정리합니다.
   - 어느 한 단계라도 실패하거나 사용자가 취소하면 완료된 액션 스택을 **역순으로 `rollback()`** 해 시스템을 설치 직전 상태로 복원합니다.

### 5.2 `install-receipt.json` 스키마
설치 루트(또는 `per_machine` 시 `%ProgramData%\<AppId>\receipt.json`)에 영구 기록되며, 업그레이드·복구·제거·델타 업데이트가 모두 이 파일을 단일 진실 공급원(SSOT)으로 사용합니다.

```json
{
  "schema_version": 1,
  "app_id": "com.example.myproduct",
  "version": "1.4.0",
  "scope": "per_machine",
  "install_dir": "C:\\Program Files\\Example\\MyProduct",
  "installed_at_utc": "2026-12-30T02:00:00Z",
  "selected_components": ["core", "agent_service"],
  "wizard_answers": {
    "http_port": "8080",
    "data_dir": "C:\\ProgramData\\Example\\MyProduct\\data"
  },
  "files": [
    {
      "rel_path": "MyProduct.exe",
      "component": "core",
      "sha256": "<hex>",
      "preserve_if_modified": false
    },
    {
      "rel_path": "config/appsettings.json",
      "component": "core",
      "sha256": "<hex>",
      "preserve_if_modified": true
    }
  ],
  "services": ["MyProductAgent"],
  "firewall_rules": ["MyProduct Agent HTTP (8080)"],
  "registry_entries": [{ "hive": "HKLM", "path": "Software\\Example\\MyProduct", "name": "InstallDir", "prev": null }],
  "env_vars": [{ "scope": "machine", "name": "PATH", "added_entry": "C:\\Program Files\\Example\\MyProduct\\bin" }],
  "shortcuts": ["C:\\ProgramData\\Microsoft\\Windows\\Start Menu\\Programs\\MyProduct Suite.lnk"],
  "associations": [".mproj"],
  "update": {
    "feed_url": "https://updates.example.com/myproduct/releases.json",
    "channel": "stable",
    "public_key_ed25519": "<base64-pubkey>"
  }
}
```

### 5.3 스마트 업그레이드 Diff 규칙

| 구버전 Receipt | 신버전 Manifest | 현재 디스크 상태 | 처리 동작 |
|---|---|---|---|
| 없음 | 있음 | 비어 있음 | 신규 설치 |
| 없음 | 있음 | 파일 존재 | 백업 후 덮어쓰기 (롤백 보장) |
| 있음 (해시 A) | 있음 (해시 B) | 해시 A (`preserve=true/false`) | 백업 후 신버전으로 교체 |
| 있음 (해시 A) | 있음 (해시 B) | 해시 C (`preserve=true`, 사용자 수정) | **기존 파일 보존**, 신버전 기본본은 `<file>.new`로 저장 |
| 있음 (해시 A) | 있음 (해시 A) | 해시 A | 건너뜀 (Repair 모드일 때는 무결성 재확인) |
| 있음 (해시 A) | 있음 (해시 A) | 손상/누락 | 신버전으로 복구 |
| 있음 | **삭제됨** | 해시 A | 자동 삭제 (사용자 수정된 `preserve=true` 파일은 보존) |

### 5.4 유지보수 모드 (`Modify` / `Repair` / `Uninstall`) & 자기 삭제
- 동일 버전 `Setup.exe` 재실행 또는 제어판(`uninstall.exe`) 실행 시 유지보수 화면 진입:
  - **Modify:** 컴포넌트 체크박스 및 설정 마법사 변경 → Diff 계산 후 증분 적용
  - **Repair:** Receipt 해시 기준 누락·손상 파일 복구 + 서비스/방화벽/바로가기/레지스트리 재등록
  - **Uninstall:** 등록된 서비스 중지 → 역순 제거 (사용자 데이터 폴더/수정 설정은 기본 보존, 옵션으로 삭제 가능)
- Windows에서 실행 중인 `uninstall.exe` 자기 삭제 처리: `uninstall.exe`가 자기 자신을 `%TEMP%`의 ACL 보호 경로로 복제해 `--self-delete <target_exe> --wait-pid <pid>`로 분리 실행한 뒤 종료, 보조 프로세스가 원본을 삭제하고 잔여 빈 폴더를 정리합니다.

### 5.5 Restart Manager & Windows 서비스 제어
- `rstrtmgr.dll` (`RmStartSession` → `RmRegisterResources` → `RmGetList` → `RmShutdown` / `RmRestart`)로 설치 폴더의 실행 파일·DLL을 점유 중인 프로세스를 정확히 식별합니다.
- GUI에서는 점유 앱 이름·PID 목록을 보여주고 **자동 종료 후 계속 / 다시 확인 / 취소**를 선택하게 하며, Silent CLI에서는 `--close-apps` 정책 또는 실패(`1618`/`1603`)를 따릅니다.
- Windows 서비스는 일반 프로세스보다 먼저 **SCM `ControlService(SERVICE_CONTROL_STOP)`** 로 정상 중지시키고, 설치·교체 후 원래 시작 상태였다면 재기동합니다.

### 5.6 장비용 백업 & 타임머신 스냅샷 시스템 (`.tpbak`)
산업/장비 SW 운영 중 업그레이드·패치·오조작으로 문제가 생겼을 때 **몇 초 안에 직전 정상 상태로 되돌릴 수 있도록**, 단일 압축 아카이브(`.tpbak`) 기반 스냅샷 시스템을 코어 엔진에 내장합니다.

- **스냅샷 포함 범위:**
  - 현재 설치된 실행 바이너리(Receipt 추적 파일) + `install-receipt.json`
  - `[backup].include_paths`에 지정된 **장비 고유 데이터**(설정 `config/**`, 레시피 `recipes/**`, 캘리브레이션 `calibration/**` 등, `exclude_globs` 제외)
  - `include_registry = true` 시 관련 `HKLM`/`HKCU` 키 스냅샷, `include_service_config = true` 시 Windows 서비스 시작 유형/인자/복구 정책 메타데이터
  - **데이터베이스 안전 스냅샷:** SQLite DB는 단순 파일 복사 대신 WAL 체크포인트 및 `VACUUM INTO`로 일관된 단일 사본을 포함하고, 외부 RDBMS(`engine = "external"`)는 `pre_dump_cmd` 덤프를 아카이브에 포함
  - 내부 `snapshot.json`(버전, 태그, 생성 시각, `locked`, 파일별 SHA-256)과 Zstd 압축 + 전체 `.tpbak` SHA-256 검증
- **자동 백업 & 골든 잠금 (`🔒`):**
  - 업그레이드, 델타 업데이트 적용, 제거(`uninstall`) 직전 자동으로 스냅샷을 생성합니다 (`--no-auto-backup`으로 생략 가능).
  - `max_snapshots`(기본 `5`) 초과 시 가장 오래된 일반 스냅샷부터 자동 정리되지만, **`locked = true` (양산 골든 백업)** 로 지정된 스냅샷은 자동 삭제에서 영구 면제됩니다.
- **1-Click 타임머신 복원 & 오프라인 USB 이관:**
  - 복원 시 동일한 `ActionJournal` 위에서 **서비스 정상 중지 → 스냅샷 SHA-256 검증 → 바이너리·레시피·DB·레지스트리·서비스 구성 원자적 복원 → 서비스 재기동**을 수행하며, 실패 시 직전 상태로 롤백됩니다.
  - `.tpbak` 파일 하나를 USB로 **내보내기(`export`) / 가져오기(`import`)** 해 폐쇄망 장비 교체·동일 라인 복제에도 그대로 활용할 수 있습니다.

### 5.7 설정 파일 스마트 병합, DB 마이그레이션 & 사전 Diff 미리보기 (`ChangePreview`)
`Setup.exe` 업그레이드, `tinpack-updater.exe` 델타 업데이트, 타임머신 복원 모두 아래 공통 파이프라인을 공유합니다.

- **설정 파일 스마트 병합 (`[[config_updates]]`):**
  - **`deep_merge` (권장):** 기존 사용자의 커스텀 값(포트·IP·라인 설정 등)은 그대로 보존하고, 새 버전에서 추가된 키·기본값만 구조화 병합합니다 (`rename_keys` / `remove_keys` 지원).
  - **`patch`:** 지정된 키 경로만 정밀 치환합니다.
  - **`preserve_if_modified`:** 기존 파일 보존 + 신버전 기본본 `<file>.new` 생성.
  - 민감 키(`password`, `token`, `secret`, `connectionString` 등)는 로그·Diff 출력 시 자동 마스킹(`***`)합니다.
- **DB 마이그레이션 (`[[db_migrations]]`):**
  - **SQLite 내장 엔진:** `_tinpack_migrations` 이력 테이블로 미적용 `*.sql`을 순서대로 트랜잭션 실행하고, `backup_before_migrate = true` 시 사전 스냅샷(`VACUUM INTO`)으로 실패 시 즉시 원상복구합니다.
  - **외부 RDBMS(PostgreSQL/MSSQL/MariaDB 등):** `pre_dump_cmd` 백업 → `runner_program` 마이그레이션 → 실패 시 `rollback_cmd` 호출로 동일한 안전성을 보장합니다.
- **사전 변경·Diff 미리보기 (`ChangePreview`):**
  - **파일 Diff:** 추가·수정·삭제 파일 목록과 크기 변화.
  - **설정 Diff:** 병합 시뮬레이션 결과(추가 `+`, 변경 `~`, 유지 `=`, 제거 `-`)를 키-값 단위로 시각화.
  - **DB Diff:** SQLite의 경우 임시 복제본에 마이그레이션을 **드라이런**해 추가/변경될 테이블·컬럼·인덱스를 계산하고, 스냅샷 복원 시에는 기준 시각과 이후 기록된 데이터 건수 차이를 안내(복원 직전 현재 상태는 자동 백업에 별도 보관).

---

## 6. 권한 승격 및 보안 경계

### 6.1 동적 UAC 승격 흐름 (`asInvoker` → `runas`)
1. `Setup.exe`는 기본적으로 `asInvoker` 매니페스트로 실행됩니다 (UAC 팝업 없이 즉시 기동).
2. `per_machine` 선택, Windows 서비스/방화벽 액션, 또는 관리자 전용 컴포넌트가 활성화된 경우에만 승격이 필요하다고 판단합니다.
3. 현재 수집된 선택 상태(설치 경로, 컴포넌트, 위저드 입력값, 로케일, 로그 경로)를 ACL로 현재 사용자·`SYSTEM`·`Administrators`만 접근 가능한 임시 상태 파일에 JSON으로 직렬화합니다.
4. `ShellExecuteExW` (`lpVerb = "runas"`, `SEE_MASK_NOCLOSEPROCESS`)로 자기 자신을 `--elevated-state <path>` 인자와 함께 재실행합니다.
5. 부모 프로세스는 자식 종료를 대기하고 동일한 종료 코드를 반환한 뒤 임시 상태 파일을 삭제합니다.

### 6.2 보안 하드닝 체크리스트
- **경로 탈출 차단:** Tar/Zstd 항목의 `..`, 드라이브 레터, UNC, 예약 장치명(`CON`, `NUL` 등), NTFS Alternate Data Stream(`:`), 심볼릭 링크/정션 탈출을 추출 단계에서 원천 거부합니다.
- **전용 ACL 스테이징:** 공용 `%TEMP%` 하이재킹을 막기 위해 승격 시 `%ProgramData%\<AppId>\.staging\<session_id>`, 일반 사용자 시 `%LOCALAPPDATA%\<AppId>\.staging\<session_id>`에 제한된 DACL을 적용해 사용합니다.
- **실행 전 무결성 검증:** 페이로드 전체 SHA-256 검증을 통과하기 전에는 어떤 훅이나 사전 요구사항 바이너리도 실행하지 않습니다.
- **다운그레이드 보호:** `allow_downgrade = false` 기본값으로 하위 버전 덮어쓰기를 차단합니다.
- **업데이트 암호 검증:** 정적 피드(`HTTPS`/`\\UNC`/로컬) 모두 Ed25519 서명 + 아카이브 SHA-256 이중 검증을 통과해야 적용합니다.

---

## 7. 순수 Rust `egui` UI 아키텍처

### 7.1 플로팅 파드 윈도우 모델 & 상태 기반 자동 전환 (State-Driven Morphing)
중앙을 가로막는 기존 모달 창 대신, **항상 위(`AlwaysOnTop`)·자유 드래그·엣지 스냅**이 가능한 플로팅 파드(`floating_pod`)를 기본 UI 모델로 채택합니다. 단, 설정 입력 중 불편함을 없애기 위해 단순 호버나 무조건적인 클릭 열기가 아니라 **3단계 상태 기반 자동 전환**으로 동작합니다.

| UX 단계 | 포함 상태 | 기본 형태 | 바깥 클릭 시 동작 |
|---|---|---|---|
| **1. Interactive (입력)** | `준비`, `사용자 지정`, `장비 백업`, `유지보수`, `업데이트 대기` | **펼쳐진 Spatial Command Deck**로 시작 | **닫히지 않고 유지** (다른 창에서 경로·포트 복사 가능, `-` 버튼으로 수동 접기) |
| **2. Running (진행)** | `설치 중`, `복원 중`, `복구/제거 중`, `델타 스테이징` | 시작 직후 **이중 링 오비탈 캡슐**로 자동 축소 | 클릭해 콘솔/파이프라인 확인 후 바깥 클릭 시 **다시 캡슐로 접힘** (`Pin` 시 펼침 고정) |
| **3. Attention (개입·완료)** | `잠금 감지`, `오류(롤백)`, `완료`, `재시작 대기` | **자동으로 다시 펼쳐짐** | 조치/확인 전까지 유지 |

- **미래지향 Spatial HUD UX 요소:**
  - **이중 링 오비탈 게이지:** 접힌 캡슐의 외부 진행률 아크 + 실행 중 회전하는 내부 오비탈 링 + 자동 백업 보호 방패 배지.
  - **사전 점검 헬스 칩(`준비` 화면):** `UAC 권한`, `디스크 여유`, `수신 포트 점유 여부`를 설치 버튼 클릭 전 1초 안에 표시.
  - **원클릭 프리셋(`사용자 지정` 화면):** `표준 양산` / `에이전트 풀` / `최소 설치` 프리셋 칩으로 컴포넌트·포트를 즉시 세팅.
  - **4단계 비주얼 파이프라인(`설치`/`복원` 화면):** `검증 → 스냅샷 백업 → 배포/복원 → 서비스 기동` 단계별 활성 글로우와 실시간 콘솔 토글.
  - **네이티브 폴더 트리 선택기 (`IFileOpenDialog` / `FOS_PICKFOLDERS`):** `설치 경로`, `kind = "path"` 위저드 필드, `.tpbak` USB 내보내기/가져오기 경로마다 수동 타이핑 대신 Windows 탐색기 폴더 트리 창으로 지정합니다. 선택한 드라이브의 여유 공간을 `GetDiskFreeSpaceExW`로 실시간 재계산해 필요 용량과 함께 표시(부족 시 설치 차단/경고)하며, 제품 하위 폴더(`\MyProduct`) 자동 보정 및 새 폴더 생성을 지원합니다.
  - **사전 변경·Diff 미리보기 시트 (업데이트·복원):** `요약 / 설정 비교 / DB 비교` 3탭으로 적용 전 변경 내역을 쉬운 언어로 미리 확인하고, 내부 기술 용어(`bsdiff+zstd`, `Ed25519`, `SHA-256`, `SCM` 등)는 일반 사용자 화면에서 숨깁니다.
  - **완료 후 앱 실행 & 자동 종료 (De-elevation):** `앱 시작하기` 클릭 시 관리자 권한으로 설치했더라도 기본적으로 원래 일반 사용자 권한으로 앱을 독립 실행하고(`launch_elevated = true` 옵션 지원), 인스톨러는 즉시 깔끔하게 종료됩니다.
  - **타임머신 백업 타임라인(`장비 백업` 화면):** 스냅샷 즉시 생성(태그 지정), 골든 잠금(`🔒`), 비교(Diff), USB 내보내기(`.tpbak`), **외부 USB `.tpbak` 파일 불러오기(`파일에서 불러오기` → Diff 미리보기 → 1-Click 복원)**.
  - **오류(롤백) 화면 & 로그 뷰어:** 실패 시 자동 롤백 완료를 쉬운 문장으로 안내하고, `상세 로그 보기` 모달에서 타임스탬프 로그(민감 정보 `***` 마스킹 적용) 확인·복사를 지원합니다.
  - **재부팅 필요 완료 상태(MSI `3010`):** 드라이버/런타임/잠금 파일 교체로 재시작이 필요하면 `지금 재시작` / `나중에 재시작` 안내 화면으로 자동 전환됩니다.
  - **선택형 이용 약관(EULA):** `license_ko`/`license_en` 지정 시에만 `설치` 화면에 1줄 동의 체크박스 + `보기` 모달이 나타나며, 미동의 시 `설치 시작` 버튼이 비활성화됩니다.
  - **실시간 디스크 여유 공간 차단:** 선택 드라이브 여유 공간이 `required_space_mb` (+ 자동 백업 활성화 시 버퍼)보다 부족하면 `저장 공간 부족` 경고와 함께 설치 시작을 차단합니다.
  - **단일 인스턴스 포커스 전환 & 멀티 모니터 클램핑:** 이미 실행 중인 동일 인스톨러가 있으면 새 창을 띄우지 않고 기존 창을 최상단으로 가져오며(`SetForegroundWindow`), 해상도 변경·다중 모니터 분리 시 오브/시트가 화면 작업 영역 밖으로 벗어나지 않도록 `MonitorFromPoint` / `SPI_GETWORKAREA` 기준으로 위치를 클램핑합니다.
- **Rust `eframe`/`egui` 구현 매핑:** `with_decorations(false)`, `with_transparent(true)`, `WindowLevel::AlwaysOnTop`, 드래그 시 `ViewportCommand::StartDrag`, 접힘/펼침 전환 시 `ViewportCommand::InnerSize` + 모서리 클램핑/사분면 전개 방향을 계산한 `OuterPosition` 조정.
- 특정 제품이 기존 스타일을 명시적으로 원하면 `[ui] mode = "window"`로 일반 프레임 창 전환도 지원합니다.

### 7.2 렌더링 안정성 & 폰트 전략
- **렌더링 백엔드:** `eframe` + `wgpu` 사용. GPU 초기화 실패, 원격 데스크톱(RDP), 가상 머신(VM), 구형 Win10 LTSC 환경을 감지하면 **Microsoft WARP 소프트웨어 어댑터**로 자동 폴백해 어떤 Windows 10/11 환경에서도 창이 반드시 열리게 보장합니다.
- **한글/영문 폰트:** 수 MB짜리 폰트를 바이너리에 통째로 내장하지 않고, 런타임에 Windows 기본 폰트(`C:\Windows\Fonts\malgun.ttf`, `malgunbd.ttf`, `segoeui.ttf`, `segoeuib.ttf`)를 동적 로드합니다. 누락 시 내장 초경량 폴백 폰트(ASCII)와 경고 로그로 안전하게 저하됩니다.

### 7.3 화면 흐름 (Modern Hybrid UX + Floating Pod)

```mermaid
flowchart TD
    START["Setup.exe 기동"] --> DETECT{"기존 Receipt 감지?"}
    DETECT -- "동일 버전" --> MAINT["[Interactive] 유지보수 카드 (Modify / Repair / Uninstall)"]
    DETECT -- "미설치 또는 구버전" --> HOME["[Interactive] 원클릭 빠른 설치 카드 (펼침 유지)"]

    HOME -- "설치 클릭" --> LOCK{"잠금/사전점검 이슈?"}
    HOME -- "사용자 지정" --> WIZ1["[Interactive] Step 1: 약관 동의"]
    WIZ1 --> WIZ2["[Interactive] Step 2: 설치 범위/경로 & 컴포넌트"]
    WIZ2 --> WIZ3["[Interactive] Step 3: 환경 설정 마법사 (wizard.fields)"]
    WIZ3 --> LOCK

    MAINT -- "Modify" --> WIZ2
    MAINT -- "Repair / Uninstall" --> LOCK

    LOCK -- "감지됨" --> LOCKDLG["[Attention] 잠금 프로세스 카드 (자동 펼침)"]
    LOCKDLG --> PROGRESS["[Running] 컴팩트 진행 캡슐 (자동 축소 / 클릭 시 로그)"]
    LOCK -- "정상" --> PROGRESS

    PROGRESS -- "성공" --> DONE["[Attention] 완료 카드 (자동 펼침 / 앱 실행)"]
    PROGRESS -- "실패 (롤백 완료)" --> ERR["[Attention] 오류 카드 (자동 펼침 / 로그 열기)"]
```

### 7.4 매니페스트 기반 브랜딩 & i18n
- `[branding]`의 `accent_color`, `theme`(`light`/`dark`/`system`), `logo`, `banner`를 실행 시 `egui::Visuals`와 텍스처로 주입합니다.
- 별도 `logo`/`arp_icon`을 지정하지 않으면 `TinBox`의 Open Tin Box 아이콘과 패밀리를 이루는 **공식 Family 2 "Sealed Tin Pack (밀봉 박스)"** 아이콘(`assets/tinpack.svg`, `assets/tinpack.ico`, `assets/tinpack-256.png`, `assets/tinpack-64.png`)을 기본 아이콘으로 사용하며, 클립아트 프리셋 없이 **기본 아이콘 ↔ 커스텀 이미지 업로드** 2가지로 단순화합니다.
- 시스템 로케일(`GetUserDefaultUILanguage`)로 `ko`/`en`을 자동 선택하고, 상단 헤더의 작은 전환 토글(`KO / EN`)로 실시간 전환이 가능합니다.

### 7.5 조건부 UI 자동 숨김 (Adaptive Visibility)
사용하지 않는 기능까지 인스톨러에 노출하지 않도록, **`tinpack.toml`에 정의되지 않거나 비활성화된 항목은 모든 화면과 Diff 탭에서 자동으로 숨깁니다.**
- **`[[config_updates]]` 없음:** `옵션`의 설정 병합 토글 및 `변경 내용 보기`의 `설정 비교` 탭 숨김.
- **`[[db_migrations]]` 없음:** `옵션`의 DB 업데이트 토글 및 `변경 내용 보기`의 `DB 비교` 탭 숨김. *(설정·DB 둘 다 없으면 `요약` 단일 화면으로 표시)*
- **`[backup].enabled = false`:** `설치`의 자동 백업 토글 및 하단 독의 `백업` 탭 숨김.
- **`[update].enabled = false`:** 하단 독의 `업데이트` 탭 숨김.
- **`[[services]]` 없음:** `옵션`의 연결 포트 등 서비스 관련 입력 숨김.

---

## 8. 무인 CLI, 종료 코드 및 로깅 규격

### 8.1 `Setup.exe` CLI 플래그

| 플래그 | 별칭 | 설명 |
|---|---|---|
| `--quiet` | `/S`, `-q` | GUI 없이 완전 무인 실행 (기본값·응답 파일 적용) |
| `--dir <PATH>` | — | 설치 경로 오버라이드 |
| `--scope <MODE>` | — | `per_user` 또는 `per_machine` |
| `--components <CSV>` | — | 설치할 컴포넌트 ID 목록 (예: `core,agent_service`) |
| `--set <KEY=VAL>` | — | 위저드 필드 개별 지정 (반복 가능) |
| `--answers <FILE>` | — | TOML 또는 JSON 응답 파일 로드 |
| `--dry-run` | — | 시스템 변경 없이 실행 계획(`Action` 목록)만 출력 |
| `--diff` | — | `--dry-run`과 함께 파일/설정/DB 변경 Diff(`ChangePreview`)를 JSON/표로 출력 |
| `--uninstall` | — | 무인 제거 실행 |
| `--repair` | — | 무인 복구 실행 |
| `--modify` | — | 컴포넌트/설정 증분 변경 |
| `--allow-downgrade` | — | 하위 버전 설치 허용 |
| `--close-apps` | — | Restart Manager 감지 앱 자동 정상 종료 허용 |
| `--log <PATH>` | — | 로그 파일 저장 경로 지정 |
| `--json-progress` | — | 진행률/이벤트를 stdout NDJSON 라인으로 스트리밍 |
| `--backup` | — | 설치/변경 없이 현재 상태의 `.tpbak` 장비 스냅샷 즉시 생성 |
| `--backup-dir <PATH>` | — | 백업 저장 폴더 지정 (`install-receipt.json`에 저장되어 이후 자동 백업·복원·업데이터에 공통 적용) |
| `--backup-tag <TEXT>` | — | 생성할 스냅샷 태그 지정 |
| `--restore <ID\|FILE>` | — | 지정 스냅샷 ID 또는 외부 `.tpbak` 파일로 1-Click 복원 |
| `--no-auto-backup` | — | 업그레이드/제거 직전 자동 스냅샷 생성 생략 |

### 8.2 MSI 호환 종료 코드

| 코드 | 상수명 | 의미 |
|---|---|---|
| `0` | `SUCCESS` | 설치/업그레이드/복구/제거 성공 |
| `1602` | `USER_CANCELLED` | 사용자 취소 (롤백 완료) |
| `1603` | `FATAL_ERROR` | 치명적 오류 (로그 확인 필요, 롤백 완료) |
| `1618` | `ANOTHER_INSTALL_IN_PROGRESS` | 동일 `single_instance_mutex` 중복 실행 중 |
| `1638` | `HIGHER_VERSION_INSTALLED` | 상위 버전이 이미 설치되어 있음 (다운그레이드 차단) |
| `3010` | `SUCCESS_REBOOT_REQUIRED` | 작업 성공, 적용 완료를 위해 재부팅 필요 |

### 8.3 자동 로깅
- 모든 GUI/CLI 실행은 자동으로 타임스탬프 로그를 기록합니다 (`%ProgramData%\<AppId>\logs\` 또는 `%LOCALAPPDATA%\<AppId>\logs\`, 파일명: `setup-YYYYMMDD-HHMMSS.log`).
- 오류 화면에서 **“로그 폴더/파일 열기”** 버튼으로 즉시 접근할 수 있으며, `password` 타입 위저드 필드는 로그에 자동 마스킹(`***`)됩니다.

---

## 9. 델타 패치 자동 업데이트 아키텍처 (`tinpack-updater.exe` & `releases.json`)

### 9.1 정적 피드 스키마 (`releases.json` + `releases.json.sig`)
`HTTPS`, 사내 `\\server\share\updates\`, 로컬 USB 폴더(`file:///E:/updates/`) 어디에나 그대로 올려 쓸 수 있습니다. 함께 배포되는 `releases.json.sig`는 `releases.json` 원문 바이트에 대한 **Ed25519 분리 서명**입니다.

```json
{
  "schema_version": 1,
  "app_id": "com.example.myproduct",
  "channel": "stable",
  "latest_version": "1.5.0",
  "published_at_utc": "2027-01-10T06:00:00Z",
  "min_supported_version": "1.0.0",
  "notes_ko": "센서 통신 안정화 및 메모리 누수 수정",
  "notes_en": "Improved sensor stability and fixed a memory leak",
  "full": {
    "url": "1.5.0/MyProduct-1.5.0-full.tar.zst",
    "sha256": "<hex>",
    "size": 48234496
  },
  "deltas": [
    {
      "from_version": "1.4.0",
      "algo": "bsdiff+zstd",
      "url": "1.5.0/delta-1.4.0-to-1.5.0.tar.zst",
      "sha256": "<hex>",
      "size": 1945600
    }
  ]
}
```

> **델타 아카이브 내부 구조:** `delta-manifest.json`(추가/수정/삭제/패치 대상 파일 목록, 사전·사후 SHA-256) + 신규 파일 원시 바이트 + 수정 파일별 `bsdiff` 패치 파일(`*.bsdiff`)을 Zstd로 묶은 단일 패키지입니다.

### 9.2 백그라운드 스테이징 & 원자적 적용 시퀀스

```mermaid
sequenceDiagram
    participant App as "Target App (C#/Rust/C++)"
    participant Upd as "tinpack-updater.exe"
    participant Feed as "Static Feed (HTTPS / UNC / Local)"
    participant Core as "Core Action Journal"

    App->>Upd: "tinpack-updater.exe check --json"
    Upd->>Feed: "Fetch releases.json & releases.json.sig"
    Feed-->>Upd: "manifest + Ed25519 signature"
    Upd->>Upd: "Verify Ed25519 with embedded pubkey"
    Upd-->>App: "{ update_available: true, version: 1.5.0, delta_size }"

    App->>Upd: "tinpack-updater.exe stage"
    Upd->>Feed: "Download delta (fallback to full if missing/base mismatch)"
    Upd->>Upd: "Verify SHA-256 & apply bsdiff+zstd to .staging/"
    Upd->>Upd: "Verify every staged output file SHA-256"
    Upd-->>App: "{ staged: true, version: 1.5.0 }"

    Note over App,Upd: "사용자 재시작 승인 또는 --apply-now"
    App->>Upd: "tinpack-updater.exe apply --wait-pid <pid> --relaunch"
    Upd->>Core: "Wait PID exit, stop services, Restart Manager check"
    Core->>Core: "Atomic swap with backup + update install-receipt.json"
    alt "Apply succeeded"
        Core->>Core: "Restart services & relaunch app"
    else "Any failure"
        Core->>Core: "Reverse Action Journal rollback to 1.4.0"
    end
```

### 9.3 `tinpack-updater.exe` CLI/JSON 계약 (언어 무관)

| 명령 | 출력 / 동작 |
|---|---|
| `tinpack-updater.exe check [--source <URL\|UNC\|DIR>] --json` | 피드 서명 검증 후 `{ update_available, current_version, latest_version, channel, notes_ko, notes_en, size_bytes, mode: "delta"\|"full" }` 반환 (`--source`로 사내 NAS/USB 피드 지정 가능) |
| `tinpack-updater.exe check --installer <Setup.exe> --json` | `Setup.exe`를 **실행하지 않고** PE Footer/Manifest만 읽어 `app_id` 일치·버전 비교·릴리스 노트를 반환 (USB 단일 파일 오프라인 업데이트 검사) |
| `tinpack-updater.exe diff [--source <PATH>\|--installer <EXE>\|--snapshot <ID>] --json` | 업데이트 또는 복원 전 파일·설정 키-값·DB 스키마 변경 Diff(`ChangePreview`) 반환 |
| `tinpack-updater.exe stage [--source <URL\|UNC\|DIR>] --json` | 델타(불가 시 풀) 다운로드 → SHA-256 검증 → 스테이징 디렉터리에 완성본 복원 및 전체 파일 해시 검증 |
| `tinpack-updater.exe apply [--source <PATH>\|--installer <EXE>] --wait-pid <PID> [--relaunch] [--json]` | 지정 앱 종료 대기 후 자동 백업·서비스 중지·원자적 스왑·설정 병합·DB 마이그레이션·Receipt 갱신·재실행 (권한 필요 시 동적 UAC 승격) |
| `tinpack-updater.exe apply --now [--relaunch] [--json]` | 즉시 적용 (실행 중인 앱은 Restart Manager로 종료 유도) |
| `tinpack-updater.exe rollback --json` | 직전 백업 스냅샷이 남아 있는 경우 이전 버전으로 수동 롤백 |
| `tinpack-updater.exe backup create [--tag <TEXT>] [--lock] [--json]` | 현재 장비 상태의 `.tpbak` 스냅샷 수동 생성 |
| `tinpack-updater.exe backup list [--json]` | 보관 중인 스냅샷 목록(`id`, `version`, `tag`, `locked`, `size`, `sha256`) 조회 |
| `tinpack-updater.exe backup lock\|unlock <ID> [--json]` | 골든 잠금 설정/해제 (`max_snapshots` 자동 삭제 면제) |
| `tinpack-updater.exe backup restore <ID\|FILE> [--json]` | 지정 스냅샷 또는 외부 `.tpbak` 파일로 원자적 복원 |
| `tinpack-updater.exe backup export\|import <ID\|FILE> [--json]` | 폐쇄망 USB 이관용 `.tpbak` 파일 내보내기/가져오기 |

### 9.4 Packer 릴리스 워크플로우
- `tinpack.exe keygen --out keys/` — Ed25519 키쌍 생성 (비밀키는 CI 시크릿/오프라인 보관, 공개키만 `tinpack.toml`에 기재)
- `tinpack.exe release --manifest tinpack.toml --prev-release dist/1.4.0/ --sign-key keys/release.key --out dist/1.5.0/`
  - `Setup-1.5.0.exe` (신규 설치용 단일 EXE)
  - `1.5.0/MyProduct-1.5.0-full.tar.zst` (풀 업데이트 패키지)
  - `1.5.0/delta-1.4.0-to-1.5.0.tar.zst` (`bsdiff+zstd` 델타 패치)
  - `releases.json` + `releases.json.sig` (Ed25519 서명 완료)

---

## 10. 단계별 구현 로드맵 (Milestones M1–M5)

| 마일스톤 | 구현 범위 | 완료 검증 기준 (Gate) |
|---|---|---|
| **M1. Foundation & Core CLI** | Cargo 6-Crate 워크스페이스 및 Rust 거버넌스(`deny.toml`, `clippy.toml`, `rustfmt.toml`) 초기화, `tinpack.toml` 파서/변수 보간/JSON Schema, 72B PE 서명 호환 컨테이너 리더·라이터, Zstd/Tar 안전 추출(경로 탈출 차단), `Action` + `ActionJournal` 롤백, `install-receipt.json`, `tinpack.exe (init/validate/schema/build)`, `Setup.exe` 무인 CLI(`--quiet`, `--dry-run`, `--uninstall`, `--repair`) | 샘플 앱 패키징 → 무인 설치 → 파일 해시·Receipt 검증 → 의도적 실패 시 역순 롤백 검증 → 무인 제거 후 잔여물 0 확인 |
| **M2. 6대 표준 액션, 백업, 설정/DB & Win32 통합** | SCM Windows 서비스 제어, Windows 방화벽 규칙, 사전 요구사항(번들/온라인 조건부 실행), 컴포넌트 선택 & 템플릿 치환(`preserve_if_modified`), 전/후 훅, 파일 확장자/URL 프로토콜, 바로가기·레지스트리·PATH·제어판 ARP, Restart Manager 잠금 감지, 동적 UAC 승격(`asInvoker` → `runas`), **`.tpbak` 장비 백업(DB 스냅샷 포함)/골든 잠금/타임머신 복원 엔진**, **`[[config_updates]]` 구조화 딥머지 & `[[db_migrations]]` SQLite/외부 RDBMS 마이그레이션**, **`ChangePreview` Diff 엔진**, 서명 보존형 `uninstall.exe` 내장 및 자기 삭제, `--sign-cmd` 훅 | 서비스/방화벽/확장자/템플릿/SQLite DB 포함 샘플 앱 설치 → 설정 수정·데이터 입력 후 상위 버전 업그레이드(자동 `.tpbak` + 설정 딥머지 + DB 마이그레이션 + Diff 일치 검증) → 골든 잠금/1-Click 복원 검증 → 잠금 프로세스 감지 → 제거/자기 삭제 통합 테스트 |
| **M3. 순수 Rust `egui` Floating UI** | `eframe` + `wgpu` (WARP 소프트웨어 폴백), Windows 시스템 폰트 동적 로드(`malgun`/`segoeui`), 매니페스트 브랜딩 테마, KO/EN 자동 감지 및 토글, **플로팅 파드 UI(Design A 캡슐 / Design B 오브 선택 확정본, 상태 기반 자동 전환, 기술 용어 제거)**, **변경 내용·설정/DB Diff 미리보기 시트**, **네이티브 폴더 트리 선택기(`IFileOpenDialog`) & 드라이브 여유/필요 용량 표시**, **타임머신 백업 타임라인 UI**, 완료 후 권한 강등 앱 실행·자동 종료 | GUI 설치/폴더 선택/Diff 미리보기/타임머신 복원/유지보수/오류 롤백 화면 실기 실행 확인 및 무GPU(WARP 강제) 기동 검증 |
| **M4. 델타 패치 & Ed25519 업데이터** | `crates/update` (Ed25519 서명/검증, `bsdiff+zstd` 생성/적용, `HTTPS`/`UNC`/로컬 정적 피드 전송, 스테이징 및 풀 폴백), `crates/updater` (`tinpack-updater.exe` CLI/JSON 계약 + `--source`/`--installer` 오프라인 검사 + `diff` + `backup` 서브커맨드), `tinpack.exe keygen/release` | v1.0 → v1.1 로컬/UNC 정적 피드 및 단일 `Setup.exe` 오프라인 업데이트 E2E: 서명 변조 차단, `diff` 출력 일치, 델타 패치·설정 병합·DB 마이그레이션 검증, 기본 파일 변조 시 풀 패키지 자동 폴백, 업데이트 실패/수동 `backup restore` 시 직전 버전 복원 검증 |
| **M5. TinPack Studio GUI, 보안 강화 & 릴리스 패키징** | **`crates/studio` (`tinpack-studio.exe` — 비주얼 매니페스트 빌더, 실시간 Design B 미리보기, Adaptive Visibility, 1-Click `Setup.exe` 빌드)**, ACL 스테이징 디렉터리 감사, Authenticode 서명 후 Footer 해석 회귀 테스트(더미 보안 디렉터리 포함), MSI 종료 코드·NDJSON 진행률 검증, `cargo deny`/`clippy`/`rustfmt` 최종 통과, 제작자용 Quickstart 가이드 문서 | Studio GUI로 샘플 매니페스트 작성 → 빌드 → 산출 `Setup.exe` 정상 동작, 전체 워크스페이스 단위·통합 테스트 통과, 빈 Windows 환경 시뮬레이션 스모크 테스트 완료 |
