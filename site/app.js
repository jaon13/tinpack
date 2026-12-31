(() => {
  "use strict";

  const I18N = {
    en: {
      "nav.features": "Features",
      "nav.video": "Demo",
      "nav.ui": "UI",
      "nav.studio": "Studio",
      "nav.capabilities": "Compare",
      "nav.docs": "Docs",
      "nav.wiki": "Wiki",
      "nav.safety": "Safety",
      "hero.title": "Native Windows Installer with Time-Machine Backup & Delta Updater",
      "hero.sub": "Pack into one self-extracting Setup.exe with 5-format config deep-merge, WAL-safe SQLite migrations, .tpbak time-machine snapshots, Ed25519 bsdiff+zstd delta updates, TinPack Studio, and a floating Design B UI.",
      "hero.cta_download": "Download v0.1.0",
      "hero.cta_quick": "Quickstart",
      "hero.cta_video": "Watch Demo (24s)",
      "hero.cta_studio": "TinPack Studio",
      "hero.cta_ui": "Explore Design B UI",
      "hero.cta_updater": "Delta Updater",
      "stat.1": "TNPK PE Overlay · CRC32 + SHA-256",
      "stat.2": "JSON · YAML · TOML · INI · XML Merge",
      "stat.3": "Time-Machine Backup & Golden Lock",
      "stat.4": "Pure Rust egui + WARP Fallback",
      "hero.stage_label": "tinpack-ui · Real 420×468 Floating Design B Spatial Sheets",
      "hero.cap_orb": "Installing → Auto-collapses to 156×64 Floating Orb",
      "hero.cap_left": "Fresh Install · Adaptive [Install | Options]",
      "hero.cap_right": "Installed · .tpbak Snapshot Backup",
      "feat.kicker": "Architecture",
      "feat.title": "Zero recompilation packing. Atomic rollback on every step.",
      "feat.desc": "Author one tinpack.toml manifest, append a zstd payload to tinpack-stub.exe, and ship one signed Windows Setup.exe with full maintenance, backup, and diff engines built in.",
      "feat.c1.tag": "Packaging",
      "feat.c1.title": "Single-EXE PE Overlay",
      "feat.c1.body": "Appends tar+zstd archives and a 64-byte TNPK footer with CRC32 and SHA-256 checks. Authenticode signing via --sign-cmd stays intact.",
      "feat.c2.tag": "Safe Upgrades",
      "feat.c2.title": "5-Format Config Deep-Merge",
      "feat.c2.body": "Deep-merges JSON, YAML, TOML, INI, and XML while preserving user values, comments, sidecar backups, and masking sensitive keys.",
      "feat.c3.tag": "Databases",
      "feat.c3.title": "WAL-Safe SQLite Migrations",
      "feat.c3.body": "Bundled rusqlite 0.41 tracks scripts in _tinpack_migrations with transactional rollback, non-mutating preview, and online hot backups.",
      "feat.c4.tag": "Time-Machine",
      "feat.c4.title": ".tpbak Time-Machine Backups",
      "feat.c4.body": "Captures files, include paths, DBs, and registry/service metadata with golden locks, auto retention, and air-gap export/import.",
      "feat.c5.tag": "Native UX",
      "feat.c5.title": "Floating Aura Orb & Sheet",
      "feat.c5.body": "Unified 420×468 egui/eframe UI with adaptive install-state dock, native Explorer picker, KO/EN toggle, Dark/Light themes, and WARP fallback.",
      "feat.c6.tag": "Automation",
      "feat.c6.title": "Silent CLI & MSI Exit Codes",
      "feat.c6.body": "Full /S unattended mode, --answers, --dry-run, --diff, --close-apps Restart Manager shutdown, JSONL logs, and codes 0 / 1603 / 1618 / 1638 / 3010.",
      "video.kicker": "Launch Video",
      "video.title": "See TinPack in 24 Seconds",
      "video.desc": "Watch single-EXE packing, smart config merge, .tpbak time-machine snapshots, and the auto-collapsing floating Aura Orb in action. Switches automatically with the EN / KO toggle.",
      "video.open_yt": "Open on YouTube →",
      "video.link_en": "English Video",
      "video.link_ko": "Korean Video",
      "ui.kicker": "Design B UI",
      "ui.title": "Adaptive Floating Spatial Sheet (420×468)",
      "ui.desc": "Toggle KO/EN and Dark/Light in the header to switch all 7 real captured screenshots live between actual tinpack-stub.exe builds.",
      "studio.kicker": "TinPack Studio",
      "studio.title": "Visual Installer Builder with Live Design B Preview",
      "studio.desc": "Author tinpack.toml across 6 tabs, generate Ed25519 signing keys, preview your Fresh / Installed / Orb UI live, and pack Setup.exe in one click. Switches live with KO/EN and Dark/Light.",
      "cap.kicker": "Comparison",
      "cap.title": "Built for Safe Upgrades & Instant Rollback",
      "cap.desc": "How TinPack compares against traditional script-only Windows installers on safety, observability, and operator UX.",
      "cap.th1": "Capability",
      "cap.th3": "Traditional Script Installers",
      "cap.r1c1": "Single-EXE Packing",
      "cap.r1c2": "PE overlay + TNPK footer, zero stub recompile",
      "cap.r1c3": "Separate compiler/script rebuild required",
      "cap.r2c1": "Config Updates",
      "cap.r2c2": "Deep-merge JSON / YAML / TOML / INI / XML",
      "cap.r2c3": "Manual string replace or overwrite risk",
      "cap.r3c1": "DB Migration & Diff",
      "cap.r3c2": "WAL-safe SQLite + 3-tab Pre-Flight Diff",
      "cap.r3c3": "External scripts; no visual pre-flight diff",
      "cap.r4c1": "Snapshot Backup",
      "cap.r4c2": "Built-in .tpbak, golden lock, auto pre-upgrade",
      "cap.r4c3": "Not included; ad-hoc folder copy",
      "cap.r5c1": "Interactive UI",
      "cap.r5c2": "Floating 420×468 egui UI, 0 runtime deps",
      "cap.r5c3": "Rigid 1990s wizard or heavy WebView2/Electron",
      "cap.r6c1": "Failure Recovery",
      "cap.r6c2": "ActionJournal atomic reverse rollback",
      "cap.r6c3": "Partial state unless manually scripted",
      "docs.kicker": "Documentation",
      "docs.title": "Author, Pack & Deploy in Minutes",
      "docs.desc": "Copy ready-to-run commands below or dive into the full GitHub Wiki for architecture and silent deployment details.",
      "docs.t.quick": "Quickstart",
      "docs.t.toml": "tinpack.toml",
      "docs.t.cli": "CLI & Silent",
      "docs.t.backup": ".tpbak Backup",
      "docs.t.updater": "Delta Updater",
      "docs.t.roadmap": "Roadmap & Safety",
      "doc.q.title": "Install v0.1.0 or Build from Source",
      "doc.q.body": "Install prebuilt static-CRT binaries (+crt-static, zero VC++ runtime) via Setup.exe, WinGet, or Cargo — or build the pure Rust workspace yourself.",
      "doc.toml.title": "Declarative Manifest (Adaptive UI Visibility)",
      "doc.toml.body": "Any section omitted or disabled is automatically hidden from the end-user UI — zero clutter for simple desktop tools.",
      "doc.cli.title": "Silent Enterprise Deployment & Diff Checks",
      "doc.cli.body": "Preview changes with --diff, dry-run without disk writes, and deploy unattended using standard MSI-compatible exit codes.",
      "doc.bak.title": "Snapshot & Time-Machine Commands",
      "doc.bak.body": "Every .tpbak archive includes SHA-256 verification and consistent SQLite online backups. Restore automatically creates a pre-restore safety snapshot.",
      "doc.upd.title": "Signed Static Feeds, bsdiff+zstd Delta & tinpack-updater.exe",
      "doc.upd.body": "Generate Ed25519 keys, publish signed static feeds over HTTPS, \\\\UNC, file://, or local folders, and run delta updates with automatic full fallback and pre-upgrade .tpbak snapshots.",
      "doc.rm.title": "Project Roadmap & Safety Guarantees",
      "doc.rm.body": "All 5 milestones (M1–M5) are complete across a 7-crate Rust workspace with 71/71 automated unit and end-to-end tests passing.",
      "doc.rm.th2": "Status",
      "doc.rm.th3": "Deliverables",
      "safe.kicker": "Safety & Engineering",
      "safe.title": "Strict Rust Guardrails & Zero Silent Failure",
      "safe.c1.title": "Integrity Verified",
      "safe.c1.body": "CRC32 and SHA-256 verify PE overlay payloads and .tpbak snapshots. Tampered archives are rejected before modifying disk.",
      "safe.c2.title": "Denied Panics & Audits",
      "safe.c2.body": "Workspace lints deny unwrap(), panic!(), todo!(), and undocumented unsafe blocks. All unsafe Win32 code is isolated in win32.rs.",
      "safe.c3.title": "Permissive Licensing",
      "safe.c3.body": "MIT OR Apache-2.0 dual license checked by cargo-deny. Zero telemetry, zero external proxies, zero VC++/WebView2 runtimes.",
      "ui.s1.title": "Pick Folder & Install",
      "ui.s1.body": "Open Setup.exe, check free drive space, click Change to pick a folder via Windows Explorer, and start installing.",
      "ui.s2.title": "Auto-Collapse to Orb",
      "ui.s2.body": "While installing, the sheet shrinks into a draggable 156×64 Floating Aura Orb so you can keep working uninterrupted.",
      "ui.s3.title": "Preview Diff & Update",
      "ui.s3.body": "Re-open Setup.exe after install to switch to [Manage | Options | Backup | Update] and inspect file, config, and DB diffs first.",
      "ui.s4.title": "Save & Restore .tpbak",
      "ui.s4.body": "Save named snapshots, lock key restore points against auto-pruning, roll back safely, or export/import offline.",
      "ui.wiki_cta": "Full Design B UI Guide & All Screenshots →",
      "studio.s1.title": "Brand Your App",
      "studio.s1.body": "Set product name, App ID, version, accent color, and theme in App & Branding — the right preview updates live.",
      "studio.s2.title": "Add Files & Features",
      "studio.s2.body": "Pick your payload folder, then optionally enable config merge, DB migrations, .tpbak backup, or Ed25519 auto-updates.",
      "studio.s3.title": "Check Live Preview",
      "studio.s3.body": "Switch between Fresh, Installed, and Orb modes on the right to verify the exact UI users will see.",
      "studio.s4.title": "1-Click Build Setup.exe",
      "studio.s4.body": "Confirm the green Valid badge, inspect the generated tinpack.toml, and click Build Setup.exe to package immediately.",
      "studio.wiki_cta": "Full TinPack Studio Guide & CLI Flags →",
      "foot.note": "MIT OR Apache-2.0 · Pure Rust Windows Installer, Sibling to tinbox.",
    },
    ko: {
      "nav.features": "주요 기능",
      "nav.video": "데모 영상",
      "nav.ui": "UI",
      "nav.studio": "스튜디오",
      "nav.capabilities": "기능 비교",
      "nav.docs": "문서",
      "nav.wiki": "위키",
      "nav.safety": "안전성",
      "hero.title": "타임머신 백업과 델타 업데이트를 갖춘 네이티브 Windows 인스톨러",
      "hero.sub": "5종 설정 자동 병합, WAL 안전 SQLite 마이그레이션, .tpbak 타임머신 백업, Ed25519 bsdiff+zstd 델타 업데이트, TinPack Studio, 플로팅 Design B UI를 단일 Setup.exe에 담았습니다.",
      "hero.cta_download": "v0.1.0 다운로드",
      "hero.cta_quick": "빠른 시작",
      "hero.cta_video": "데모 영상 (24초)",
      "hero.cta_studio": "TinPack Studio",
      "hero.cta_ui": "UI 미리보기",
      "hero.cta_updater": "델타 업데이터",
      "stat.1": "TNPK PE 오버레이 · CRC32 + SHA-256",
      "stat.2": "JSON · YAML · TOML · INI · XML 병합",
      "stat.3": "타임머신 백업 및 골든 잠금",
      "stat.4": "순수 Rust egui + WARP 폴백",
      "hero.stage_label": "tinpack-ui · 실제 420×468 플로팅 Design B 화면",
      "hero.cap_orb": "설치 중 → 156×64 플로팅 오브로 축소",
      "hero.cap_left": "신규 설치 · [설치 | 옵션] 적응형 독",
      "hero.cap_right": "설치됨 · .tpbak 스냅샷 백업",
      "feat.kicker": "아키텍처",
      "feat.title": "재컴파일 없는 단일 패키징. 모든 단계 원자적 롤백.",
      "feat.desc": "tinpack.toml 하나만 작성하면 tinpack-stub.exe 뒤에 압축 페이로드를 붙여 설치·백업·비교 엔진이 포함된 서명 가능한 Setup.exe가 완성됩니다.",
      "feat.c1.tag": "패키징",
      "feat.c1.title": "단일 EXE PE 오버레이",
      "feat.c1.body": "tar+zstd 아카이브와 64바이트 TNPK 푸터(CRC32·SHA-256)를 부착합니다. --sign-cmd 외부 Authenticode 서명을 그대로 유지합니다.",
      "feat.c2.tag": "안전한 업그레이드",
      "feat.c2.title": "5종 설정 자동 병합",
      "feat.c2.body": "JSON, YAML, TOML, INI, XML에서 사용자 설정과 주석을 보존하며 병합하고, 민감 키는 비교 화면과 로그에서 자동 마스킹합니다.",
      "feat.c3.tag": "데이터베이스",
      "feat.c3.title": "WAL 안전 SQLite 마이그레이션",
      "feat.c3.body": "내장 rusqlite 0.41로 _tinpack_migrations 이력 관리, 트랜잭션 롤백, 무변경 사전 미리보기, 온라인 핫 백업을 제공합니다.",
      "feat.c4.tag": "타임머신 백업",
      "feat.c4.title": ".tpbak 타임머신 백업",
      "feat.c4.body": "프로그램·지정 폴더·DB·레지스트리/서비스 메타를 스냅샷으로 저장하며, 골든 잠금·보관 개수 정리·오프라인 내보내기/불러오기를 지원합니다.",
      "feat.c5.tag": "네이티브 UX",
      "feat.c5.title": "플로팅 아우라 오브 & 시트",
      "feat.c5.body": "420×468 통합 크기 egui/eframe UI, 설치 상태 적응형 독, Windows 기본 탐색기 연동, KO/EN 및 다크/라이트 전환, WARP 자동 폴백을 갖췄습니다.",
      "feat.c6.tag": "자동화",
      "feat.c6.title": "무인 CLI 및 MSI 종료 코드",
      "feat.c6.body": "/S 무인 설치, --answers, --dry-run, --diff, Restart Manager 종료(--close-apps), JSONL 로그 및 0/1603/1618/1638/3010 코드를 지원합니다.",
      "video.kicker": "소개 영상",
      "video.title": "24초로 보는 TinPack",
      "video.desc": "단일 EXE 패키징, 설정 자동 병합, .tpbak 타임머신 백업, 설치 중 플로팅 아우라 오브 자동 축소를 빠르게 확인하세요. 상단 KO/EN 전환에 맞춰 영상도 자동으로 바뀝니다.",
      "video.open_yt": "YouTube에서 보기 →",
      "video.link_en": "영문 영상",
      "video.link_ko": "한국어 영상",
      "ui.kicker": "Design B UI",
      "ui.title": "적응형 플로팅 스페이셜 시트 (420×468)",
      "ui.desc": "상단의 KO/EN 및 다크/라이트 버튼을 누르면 실제 tinpack-stub.exe에서 캡처한 7개 화면이 즉시 전환됩니다.",
      "studio.kicker": "TinPack Studio",
      "studio.title": "실시간 Design B 미리보기를 갖춘 시각적 인스톨러 빌더",
      "studio.desc": "6개 탭에서 tinpack.toml을 편집하고 Ed25519 서명 키 생성, 신규/설치됨/오브 UI 실시간 미리보기, 원클릭 Setup.exe 빌드를 제공합니다. KO/EN·다크/라이트 전환에 즉시 연동됩니다.",
      "cap.kicker": "비교",
      "cap.title": "안전한 업그레이드와 즉각 복구를 위한 설계",
      "cap.desc": "기존 스크립트 기반 Windows 인스톨러와 비교한 안전성·관측성·사용자 경험 차이입니다.",
      "cap.th1": "항목",
      "cap.th3": "기존 스크립트 인스톨러",
      "cap.r1c1": "단일 EXE 패키징",
      "cap.r1c2": "PE 오버레이 + TNPK 푸터 (스텁 재컴파일 불필요)",
      "cap.r1c3": "별도 컴파일러로 매번 재빌드 필요",
      "cap.r2c1": "설정 업데이트",
      "cap.r2c2": "JSON / YAML / TOML / INI / XML 자동 병합",
      "cap.r2c3": "수동 치환 또는 덮어쓰기 위험",
      "cap.r3c1": "DB 마이그레이션 · 비교",
      "cap.r3c2": "WAL 안전 SQLite + 3탭 변경 내용 미리보기",
      "cap.r3c3": "외부 스크립트 의존, 시각적 비교 없음",
      "cap.r4c1": "스냅샷 백업 · 복원",
      "cap.r4c2": ".tpbak 내장, 골든 잠금, 업그레이드 전 자동 백업",
      "cap.r4c3": "미지원 (수동 폴더 복사)",
      "cap.r5c1": "인터랙티브 UI",
      "cap.r5c2": "플로팅 420×468 egui UI, 런타임 의존 0",
      "cap.r5c3": "고정 마법사 또는 무거운 WebView2/Electron",
      "cap.r6c1": "실패 복구",
      "cap.r6c2": "ActionJournal 역순 원자적 롤백",
      "cap.r6c3": "직접 스크립트 작성 시에만 부분 복구",
      "docs.kicker": "문서",
      "docs.title": "몇 분 만에 작성·패키징·배포하기",
      "docs.desc": "자주 쓰는 명령어를 바로 복사하거나 전체 GitHub 위키에서 상세 구조와 무인 배포 옵션을 확인하세요.",
      "docs.t.quick": "빠른 시작",
      "docs.t.toml": "tinpack.toml",
      "docs.t.cli": "CLI · 무인 설치",
      "docs.t.backup": ".tpbak 백업",
      "docs.t.updater": "델타 업데이터",
      "docs.t.roadmap": "로드맵 · 안전성",
      "doc.q.title": "v0.1.0 설치 또는 소스 빌드",
      "doc.q.body": "정적 CRT(+crt-static, VC++ 런타임 불필요) 바이너리를 Setup.exe·WinGet·Cargo로 설치하거나, 순수 Rust 워크스페이스를 직접 빌드하세요.",
      "doc.toml.title": "선언형 매니페스트 (적응형 UI 자동 숨김)",
      "doc.toml.body": "정의하지 않거나 끈 기능은 최종 사용자 화면에서 자동으로 숨겨져 단순한 도구에서도 UI가 깔끔하게 유지됩니다.",
      "doc.cli.title": "무인 엔터프라이즈 배포 및 사전 비교",
      "doc.cli.body": "--diff로 변경 사항을 미리 확인하고, --dry-run 검증 후 표준 MSI 종료 코드와 함께 무인 배포할 수 있습니다.",
      "doc.bak.title": "스냅샷 및 타임머신 복원 명령",
      "doc.bak.body": "모든 .tpbak 아카이브는 SHA-256 무결성 검증과 온라인 SQLite 백업을 포함하며, 복원 직전 현재 상태도 자동으로 안전 저장합니다.",
      "doc.upd.title": "서명된 정적 피드, bsdiff+zstd 델타 및 tinpack-updater.exe",
      "doc.upd.body": "Ed25519 키를 생성해 HTTPS·\\\\UNC·file://·로컬 폴더에 서명된 피드를 배포하고, 자동 전체 폴백 및 업그레이드 전 .tpbak 안전 백업과 함께 델타 업데이트를 실행합니다.",
      "doc.rm.title": "개발 로드맵 및 안전성 원칙",
      "doc.rm.body": "7개 크레이트 워크스페이스에서 마일스톤 M1~M5가 모두 완료되었으며, 자동화 단위·E2E 테스트 71/71건이 통과했습니다.",
      "doc.rm.th2": "상태",
      "doc.rm.th3": "주요 항목",
      "safe.kicker": "안전성 및 엔지니어링",
      "safe.title": "엄격한 Rust 규칙과 무결성 검증",
      "safe.c1.title": "무결성 검증",
      "safe.c1.body": "CRC32와 SHA-256으로 PE 오버레이 페이로드와 .tpbak 스냅샷을 검증해 변조된 아카이브는 디스크 수정 전에 차단합니다.",
      "safe.c2.title": "패닉 차단 및 격리",
      "safe.c2.body": "워크스페이스 린트로 unwrap(), panic!(), todo!(), 문서화되지 않은 unsafe를 금지하며 Win32 unsafe는 win32.rs에 격리했습니다.",
      "safe.c3.title": "자유로운 라이선스",
      "safe.c3.body": "cargo-deny 검증을 통과한 MIT OR Apache-2.0 듀얼 라이선스이며, 텔레메트리·프록시·VC++/WebView2 의존이 전혀 없습니다.",
      "ui.s1.title": "폴더 선택 후 설치",
      "ui.s1.body": "Setup.exe를 열고 여유 용량을 확인한 뒤, 변경 버튼으로 기본 탐색기에서 폴더를 선택해 설치를 시작합니다.",
      "ui.s2.title": "플로팅 오브 자동 축소",
      "ui.s2.body": "설치가 시작되면 156×64 플로팅 아우라 오브로 작아집니다. 원하는 위치로 드래그해 다른 작업을 계속하세요.",
      "ui.s3.title": "변경 비교 후 업데이트",
      "ui.s3.body": "설치 후 다시 열면 [관리 | 옵션 | 백업 | 업데이트]로 바뀌며, 변경 내용 보기로 파일·설정·DB 차이를 먼저 확인합니다.",
      "ui.s4.title": ".tpbak 저장 및 복원",
      "ui.s4.body": "메모와 함께 스냅샷을 저장하고 중요 시점은 잠금으로 보호하며, 언제든 복원하거나 오프라인으로 내보내기/불러오기 합니다.",
      "ui.wiki_cta": "Design B UI 전체 가이드 및 스크린샷 보기 →",
      "studio.s1.title": "앱 정보와 테마 설정",
      "studio.s1.body": "앱 이름, ID, 버전, 포인트 색상, 테마를 입력하면 오른쪽 Design B 미리보기가 즉시 바뀝니다.",
      "studio.s2.title": "파일과 선택 기능 추가",
      "studio.s2.body": "배포 폴더를 고르고 필요할 때만 설정 병합, DB 마이그레이션, .tpbak 백업, Ed25519 자동 업데이트를 켭니다.",
      "studio.s3.title": "실시간 미리보기 확인",
      "studio.s3.body": "오른쪽에서 신규 설치·설치됨·오브 모드를 전환해 사용자에게 실제로 보일 화면을 미리 검증합니다.",
      "studio.s4.title": "원클릭 Setup.exe 빌드",
      "studio.s4.body": "상단의 Valid 배지를 확인하고 자동 생성된 tinpack.toml을 검토한 뒤 빌드 버튼으로 단일 Setup.exe를 만듭니다.",
      "studio.wiki_cta": "TinPack Studio 전체 가이드 및 CLI 옵션 보기 →",
      "foot.note": "MIT OR Apache-2.0 · tinbox 형제 프로젝트, 순수 Rust Windows 인스톨러.",
    },
  };

  const SHOTS = {
    install: {
      file: "ui_install.png",
      en: { label: "Install", cap: "Fresh install shows [Install | Options] only, with live drive free-space readout and native Explorer picker." },
      ko: { label: "설치", cap: "신규 설치 시 [설치 | 옵션]만 노출되며, 드라이브 여유 용량과 Windows 기본 탐색기 폴더 선택을 지원합니다." },
    },
    orb: {
      file: "ui_orb.png",
      en: { label: "Floating Orb", cap: "While installing, the sheet auto-collapses into a 156×64 floating pill — drag anywhere on screen or click to expand." },
      ko: { label: "설치 중 (플로팅)", cap: "설치·업데이트·복원이 시작되면 156×64 플로팅 알약으로 자동 축소되어, 다른 작업을 하며 자유롭게 이동하고 클릭해 펼칠 수 있습니다." },
    },
    options: {
      file: "ui_options.png",
      en: { label: "Options", cap: "Segmented preset bar, consistent folder card, scope/port controls, and adaptive merge/DB toggles." },
      ko: { label: "옵션", cap: "3등분 프리셋 트랙, 통일된 경로 카드, 설치 범위/포트 설정, 설정·DB 병합 토글을 한눈에 제공합니다." },
    },
    manage: {
      file: "ui_manage.png",
      en: { label: "Manage", cap: "Already-installed mode hides Install and presents [Manage | Options | Backup | Update]." },
      ko: { label: "관리", cap: "이미 설치된 상태에서는 설치 탭을 숨기고 [관리 | 옵션 | 백업 | 업데이트]로 자동 전환됩니다." },
    },
    backup: {
      file: "ui_backup.png",
      en: { label: "Backup", cap: ".tpbak snapshots with memo tag input, golden lock badges, retention segmented track, and Restore." },
      ko: { label: "백업", cap: "메모 태그 저장, 보호됨(골든 잠금) 배지, 보관 개수 트랙(3/5/10/무제한), 원클릭 되돌리기를 지원합니다." },
    },
    update: {
      file: "ui_update.png",
      en: { label: "Update", cap: "Clean update verification card with pre-upgrade auto-backup toggle, Diff trigger, and local package check." },
      ko: { label: "업데이트", cap: "검증 완료 카드, 업그레이드 전 자동 백업 토글, 변경 내용 비교, 로컬 패키지 검사 링크를 제공합니다." },
    },
    diff: {
      file: "ui_diff.png",
      en: { label: "Diff Preview", cap: "Same 420×468 window size with 3-tab [Summary | Settings | Database] pill track — zero window jump." },
      ko: { label: "변경 비교", cap: "동일한 420×468 창 크기에서 [요약 | 설정 비교 | DB 비교] 3탭이 창 크기 점프 없이 열립니다." },
    },
  };

  const STUDIO_SHOTS = {
    branding: {
      file: "studio_branding.png",
      en: { label: "Branding", cap: "App & Branding tab with accent swatches, locale/theme selectors, and a live embedded Fresh Install Design B preview." },
      ko: { label: "앱 & 브랜딩", cap: "포인트 색상 스와치, 언어/테마 설정과 함께 신규 설치 Design B 미리보기가 실시간으로 반영됩니다." },
    },
    backup: {
      file: "studio_backup.png",
      en: { label: "Backup", cap: ".tpbak Backup policy tab with auto-backup toggles, retention count, and isolated Design B Backup preview." },
      ko: { label: "백업 (.tpbak)", cap: "자동 백업 정책, 보관 개수 설정, 테마가 격리된 실시간 Design B 백업 미리보기를 제공합니다." },
    },
    update: {
      file: "studio_update.png",
      en: { label: "Auto-Update", cap: "Auto-Update tab with Ed25519 public key field, one-click Generate Ed25519 Keypair button, and live Update preview." },
      ko: { label: "자동 업데이트", cap: "Ed25519 공개키 입력, 원클릭 키페어 생성 버튼, 실시간 업데이트 화면 미리보기를 제공합니다." },
    },
    build: {
      file: "studio_build.png",
      en: { label: "Build & TOML", cap: "Build & TOML tab with live read-only tinpack.toml preview, one-click Setup.exe build log, and Aura Orb preview stage." },
      ko: { label: "빌드 & TOML", cap: "실시간 tinpack.toml 미리보기, 원클릭 Setup.exe 빌드 로그, 아우라 오브 미리보기 스테이지를 제공합니다." },
    },
  };

  const VIDEOS = {
    en: {
      id: "Fm0Mc_HBOAE",
      url: "https://youtu.be/Fm0Mc_HBOAE",
      poster: "assets/tinpack-thumb-en.png",
      title: "TinPack — Pure-Rust Windows Installer Launch Video (EN)",
    },
    ko: {
      id: "WAKdZBBhHw4",
      url: "https://youtu.be/WAKdZBBhHw4",
      poster: "assets/tinpack-thumb-ko.png",
      title: "TinPack — 순수 Rust Windows 인스톨러 소개 영상 (KO)",
    },
  };

  let state = {
    theme: document.documentElement.dataset.theme === "light" ? "light" : "dark",
    lang: document.documentElement.lang === "ko" ? "ko" : "en",
    shot: "install",
    studio: "branding",
    doc: "quick",
  };

  function applyI18n() {
    const dict = I18N[state.lang] || I18N.en;
    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const key = el.getAttribute("data-i18n");
      if (key && dict[key]) el.textContent = dict[key];
    });
    document.querySelectorAll("[data-shot-tab]").forEach((btn) => {
      const id = btn.getAttribute("data-shot-tab");
      if (id && SHOTS[id]) btn.textContent = SHOTS[id][state.lang].label;
    });
    document.querySelectorAll("[data-studio-tab]").forEach((btn) => {
      const id = btn.getAttribute("data-studio-tab");
      if (id && STUDIO_SHOTS[id]) btn.textContent = STUDIO_SHOTS[id][state.lang].label;
    });
    const langBtn = document.getElementById("lang-toggle");
    if (langBtn) langBtn.textContent = state.lang === "ko" ? "EN" : "KO";
    const themeBtn = document.getElementById("theme-toggle");
    if (themeBtn) themeBtn.textContent = state.theme === "dark" ? "Light" : "Dark";
    const uiWiki = document.getElementById("ui-wiki-link");
    if (uiWiki) uiWiki.href = state.lang === "ko" ? "https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-ko" : "https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI";
    const studioWiki = document.getElementById("studio-wiki-link");
    if (studioWiki) studioWiki.href = state.lang === "ko" ? "https://github.com/jaon13/tinpack/wiki/TinPack-Studio-ko" : "https://github.com/jaon13/tinpack/wiki/TinPack-Studio";
  }

  function updateImages() {
    const base = `assets/screenshots/${state.lang}/${state.theme}`;
    const heroL = document.getElementById("hero-shot-left");
    const heroR = document.getElementById("hero-shot-right");
    const heroOrb = document.getElementById("hero-shot-orb");
    const meta = document.getElementById("stage-meta");
    if (heroL) heroL.src = `${base}/ui_install.png`;
    if (heroR) heroR.src = `${base}/ui_backup.png`;
    if (heroOrb) heroOrb.src = `${base}/ui_orb.png`;
    if (meta) meta.textContent = `${state.lang} · ${state.theme}`;

    const info = SHOTS[state.shot] || SHOTS.install;
    const gImg = document.getElementById("gallery-img");
    const gAmb = document.getElementById("gallery-ambient");
    const gCap = document.getElementById("gallery-cap");
    const gFile = document.getElementById("gallery-file");
    if (gAmb) gAmb.classList.toggle("orb-mode", state.shot === "orb");
    if (gImg) gImg.src = `${base}/${info.file}`;
    if (gCap) gCap.textContent = info[state.lang].cap;
    if (gFile) gFile.textContent = `${state.lang}/${state.theme}/${info.file}`;

    const sInfo = STUDIO_SHOTS[state.studio] || STUDIO_SHOTS.branding;
    const sImg = document.getElementById("studio-img");
    const sCap = document.getElementById("studio-cap");
    const sFile = document.getElementById("studio-file");
    if (sImg) sImg.src = `assets/screenshots/studio/${state.lang}/${state.theme}/${sInfo.file}`;
    if (sCap) sCap.textContent = sInfo[state.lang].cap;
    if (sFile) sFile.textContent = `studio/${state.lang}/${state.theme}/${sInfo.file}`;

    const vid = VIDEOS[state.lang] || VIDEOS.en;
    const vPosterImg = document.getElementById("video-poster-img");
    const vYtLink = document.getElementById("video-yt-current");
    const vPosterBtn = document.getElementById("video-poster-btn");
    const vSlot = document.getElementById("video-iframe-slot");
    if (vPosterImg) vPosterImg.src = vid.poster;
    if (vYtLink) vYtLink.setAttribute("href", vid.url);
    if (vSlot && vPosterBtn && vSlot.dataset.lang !== state.lang) {
      vSlot.innerHTML = "";
      vSlot.hidden = true;
      vSlot.dataset.lang = state.lang;
      vPosterBtn.hidden = false;
    }
  }

  function setShot(id) {
    if (!SHOTS[id]) return;
    state.shot = id;
    document.querySelectorAll("[data-shot-tab]").forEach((btn) => {
      btn.classList.toggle("active", btn.getAttribute("data-shot-tab") === id);
    });
    updateImages();
  }

  function setStudioShot(id) {
    if (!STUDIO_SHOTS[id]) return;
    state.studio = id;
    document.querySelectorAll("[data-studio-tab]").forEach((btn) => {
      btn.classList.toggle("active", btn.getAttribute("data-studio-tab") === id);
    });
    updateImages();
  }

  function setDoc(id) {
    state.doc = id;
    document.querySelectorAll("[data-doc-tab]").forEach((btn) => {
      btn.classList.toggle("active", btn.getAttribute("data-doc-tab") === id);
    });
    document.querySelectorAll("[data-doc-panel]").forEach((panel) => {
      panel.hidden = panel.getAttribute("data-doc-panel") !== id;
    });
  }

  function sync() {
    document.documentElement.dataset.theme = state.theme;
    document.documentElement.lang = state.lang;
    try {
      localStorage.setItem("tinpack_site_theme", state.theme);
      localStorage.setItem("tinpack_site_lang", state.lang);
    } catch (_) {
      // Ignore storage restrictions
    }
    applyI18n();
    updateImages();
  }

  document.getElementById("theme-toggle")?.addEventListener("click", () => {
    state.theme = state.theme === "dark" ? "light" : "dark";
    sync();
  });

  document.getElementById("lang-toggle")?.addEventListener("click", () => {
    state.lang = state.lang === "ko" ? "en" : "ko";
    sync();
  });

  document.querySelectorAll("[data-shot-tab]").forEach((btn) => {
    btn.addEventListener("click", () => setShot(btn.getAttribute("data-shot-tab")));
  });

  document.querySelectorAll("[data-studio-tab]").forEach((btn) => {
    btn.addEventListener("click", () => setStudioShot(btn.getAttribute("data-studio-tab")));
  });

  document.querySelectorAll("[data-doc-tab]").forEach((btn) => {
    btn.addEventListener("click", () => setDoc(btn.getAttribute("data-doc-tab")));
  });

  document.querySelectorAll("[data-jump-doc]").forEach((el) => {
    el.addEventListener("click", () => setDoc(el.getAttribute("data-jump-doc")));
  });

  document.querySelectorAll("[data-copy-target]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const targetId = btn.getAttribute("data-copy-target");
      const code = targetId ? document.getElementById(targetId) : null;
      if (!code) return;
      const text = code.textContent || "";
      navigator.clipboard?.writeText(text).then(() => {
        const prev = btn.textContent;
        btn.textContent = state.lang === "ko" ? "복사됨!" : "Copied!";
        setTimeout(() => { btn.textContent = prev; }, 1400);
      }).catch(() => {});
    });
  });

  document.getElementById("video-poster-btn")?.addEventListener("click", () => {
    const vid = VIDEOS[state.lang] || VIDEOS.en;
    const vPosterBtn = document.getElementById("video-poster-btn");
    const vSlot = document.getElementById("video-iframe-slot");
    if (!vSlot || !vPosterBtn) return;
    vSlot.innerHTML = `<iframe src="https://www.youtube-nocookie.com/embed/${vid.id}?autoplay=1&rel=0" title="${vid.title}" allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture" allowfullscreen></iframe>`;
    vSlot.dataset.lang = state.lang;
    vSlot.hidden = false;
    vPosterBtn.hidden = true;
  });

  sync();
})();
