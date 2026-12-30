<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring">English</a> · <strong>한국어</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring-ja">日本語</a></p>

# 빠른 시작 및 패키징

이 가이드는 소스에서 TinPack을 빌드하고, `tinpack.toml` 매니페스트를 작성하며, 스텁 실행 파일을 다시 컴파일하지 않고 단일 자동 압축 해제 `Setup.exe`를 생성하는 과정을 안내합니다.

---

## 1. 소스에서 빌드하기

요구 사항:
- Windows 10/11 (x64)
- Rust stable 툴체인 (edition `2024`, resolver `3`)

```powershell
cargo build --workspace
cargo test --workspace
```

빌드 결과물:
- `target\debug\tinpack.exe` — CLI 패커, 유효성 검사기, 스키마 생성기 및 검사기
- `target\debug\tinpack-stub.exe` — 자동 압축 해제 설치 프로그램 및 독립 유지보수 런타임(Design B UI 내장)

---

## 2. 매니페스트 초기화 및 검증

```powershell
.\target\debug\tinpack.exe init --dir .\my-app --name MyProduct
.\target\debug\tinpack.exe validate --manifest .\my-app\tinpack.toml
.\target\debug\tinpack.exe schema --out .\my-app\tinpack.schema.json
```

---

## 3. 주석이 포함된 `tinpack.toml` 레퍼런스

TinPack은 구성되지 않은 UI 기능을 자동으로 숨깁니다. `config_updates`가 비어 있으면 설정 diff 탭과 병합 토글이 표시되지 않으며, `db_migrations`가 비어 있으면 DB 제어 항목이 숨겨지고, `backup.enabled = false`이면 백업 탭이 사라집니다.

```toml
[app]
id = "com.example.myproduct"
name = "MyProduct"
version = "1.4.0"
publisher = "Example Corp."

[install]
scope = "selectable"          # "per_user" | "per_machine" | "selectable"
default_scope = "per_user"
launch_exe = "MyProduct.exe"
required_space_mb = 148
license_ko = "assets/EULA.ko.txt"
license_en = "assets/EULA.en.txt"

[ui]
mode = "floating_pod"         # Floating Aura Orb & Spatial Sheet
style = "aura_orb"
always_on_top = true
keep_open_on_input = true
auto_collapse_on_run = true

[branding]
accent_color = "#2563EB"
theme = "system"              # "light" | "dark" | "system"

[i18n]
default_locale = "ko"         # "ko" | "en" (auto-detects Windows locale if unset)

[backup]
enabled = true
auto_before_upgrade = true
auto_before_uninstall = true
max_snapshots = 5
allow_ui_store_dir_edit = true
allow_ui_retention_edit = true
include_db = true

[update]
enabled = true

[[components]]
id = "core"
name_ko = "핵심 프로그램"
name_en = "Core Application"
source = "dist/core"
required = true

[[components]]
id = "agent_service"
name_ko = "백그라운드 서비스"
name_en = "Background Service"
source = "dist/service"
required = false
default_selected = true

[[config_updates]]
id = "app_cfg"
path = "config/appsettings.json"
format = "json"               # "json" | "yaml" | "toml" | "ini" | "xml"
source = "config/defaults.json"

[[db_migrations]]
id = "main_db"
engine = "sqlite"
db_path = "${install_dir}\\data\\app.db"
migrations_dir = "migrations/db"

[[services]]
id = "agent"
name = "MyProductAgent"
binary = "${install_dir}\\agent.exe"
```

---

## 4. `Setup.exe` 빌드, 서명 및 검사

```powershell
# 스텁 + 매니페스트 + 압축 페이로드 + 보조 파일 패키징
.\target\debug\tinpack.exe build `
  --manifest .\my-app\tinpack.toml `
  --stub .\target\debug\tinpack-stub.exe `
  --out .\dist\MyProduct-Setup-1.4.0.exe `
  --level 6

# 실행하지 않고 푸터 메타데이터 및 페이로드 SHA-256 검사
.\target\debug\tinpack.exe inspect .\dist\MyProduct-Setup-1.4.0.exe --json
```

### 외부 Authenticode 서명 (`--sign-cmd`)

TinPack은 패키징 직후 외부 서명 도구(`signtool.exe` 또는 SignPath CLI 등)를 호출할 수 있습니다. `inspect_container`가 PE Authenticode 인증서 테이블 오프셋을 고려하므로, 빌드 후 서명을 적용해도 `TNPK` 푸터 무결성 검사가 정상적으로 유지됩니다.

```powershell
.\target\debug\tinpack.exe build `
  --manifest .\my-app\tinpack.toml `
  --stub .\target\debug\tinpack-stub.exe `
  --out .\dist\MyProduct-Setup-1.4.0.exe `
  --sign-cmd "signtool sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 {file}"
```

`{file}`은 출력 EXE 경로로 치환됩니다(생략 시 끝에 추가). 명령어를 환경 변수에 저장하고 `manifest.signing.command_env`에서 참조할 수도 있습니다.

---

## 5. 디스크 변경 없이 패키징된 UI 미리보기

```powershell
# 신규 설치 화면
.\target\debug\tinpack-stub.exe --ui-demo

# 이미 설치된 화면 (관리 / 옵션 / 백업 / 업데이트)
.\target\debug\tinpack-stub.exe --ui-demo-installed

# 선택적 테마/언어 재정의
.\target\debug\tinpack-stub.exe --ui-demo --lang en --theme dark
```

