<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/CLI-and-Silent-Deployment">English</a> · <strong>한국어</strong> · <a href="https://github.com/jaon13/tinpack/wiki/CLI-and-Silent-Deployment-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/CLI-and-Silent-Deployment-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/CLI-and-Silent-Deployment-ja">日本語</a></p>

# CLI 및 무인 배포

TinPack은 패키징 도구(`tinpack.exe`)와 설치/유지보수 런타임(`tinpack-stub.exe` / 패키징된 `Setup.exe`)을 분리합니다.

---

## 1. 패커 CLI (`tinpack.exe`)

| 명령 | 설명 |
|---|---|
| `tinpack init --dir <DIR> --name <NAME>` | 기본 `tinpack.toml` 매니페스트 생성 |
| `tinpack validate --manifest <FILE>` | 매니페스트 규칙, 버전 및 중복 ID 구문 분석 및 검증 |
| `tinpack schema [--out <FILE>]` | `schemars`로 생성된 JSON Schema 출력 또는 저장 |
| `tinpack build --manifest <FILE> --stub <EXE> --out <EXE> [--level 6] [--skip-uninstall-stub] [--sign-cmd <CMD>]` | 선택적 외부 서명을 포함해 단일 EXE 설치 프로그램 패키징 |
| `tinpack inspect <SETUP_EXE> [--json]` | PE 오버레이 푸터, 매니페스트 요약 및 페이로드 SHA-256 검사 |

---

## 2. 설치 및 유지보수 런타임 (`Setup.exe` / `tinpack-stub.exe`)

| 플래그 | 설명 |
|---|---|
| `/S`, `-q`, `--quiet` | 대화형 UI 없이 무인 실행 |
| `--dir <PATH>` | 설치 디렉터리 재정의 |
| `--scope <per_user\|per_machine>` | 설치 범위 재정의 |
| `--components <a,b,c>` | 쉼표로 구분된 선택적 구성 요소 ID 목록 |
| `--set <KEY=VAL>` | 마법사 응답값 재정의(반복 지정 가능) |
| `--answers <FILE>` | `.toml` 또는 `.json` 파일에서 응답값 불러오기 |
| `--dry-run` | 디스크를 변경하지 않고 계획된 실행 단계 출력 |
| `--diff` | 통합 파일/설정/DB `ChangePreview` diff 출력 |
| `--modify` | 업그레이드 버전 검사 없이 설치된 구성 요소 변경 |
| `--repair` | 영수증 해시와 설치된 파일을 검증하고 불일치 항목 복구 |
| `--uninstall` | 기존 설치 제거(독립 스텁의 기본 동작은 제거) |
| `--allow-downgrade` | 더 높은 버전 위에 이전 버전 설치 허용 |
| `--close-apps` | Windows Restart Manager를 통해 대상 파일을 잠근 앱을 정상 종료 |
| `--backup` | 수동 `.tpbak` 스냅샷 생성 |
| `--backup-dir <PATH>` | 스냅샷 저장 디렉터리 재정의 |
| `--backup-tag <TAG>` | 수동 스냅샷에 태그 지정(기본값: `manual`) |
| `--backup-lock` | 보관 개수 정리에서 제외되도록 수동 스냅샷 잠금 |
| `--restore <ID_OR_PATH>` | 스냅샷 ID 또는 `.tpbak` 파일 경로에서 복원 |
| `--no-auto-backup` | 업그레이드 전 / 제거 전 자동 스냅샷 건너뛰기 |
| `--log <PATH>` | 사용자 지정 JSONL 로그 파일 경로 |
| `--json-progress` | 구조화된 NDJSON 진행률/결과 이벤트를 stdout으로 출력 |
| `--ui-demo` | Design B UI 미리보기 실행(신규 설치, 디스크 쓰기 없음) |
| `--ui-demo-installed` | Design B UI 미리보기 실행(이미 설치된 상태) |
| `--theme <dark\|light\|system>` | 데모 모드에서 UI 테마 재정의 |
| `--lang <ko\|en>` | 데모 모드에서 UI 로케일 재정의 |
| `--force-warp` | UI에 Microsoft WARP 소프트웨어 렌더러 강제 사용 |
| `--smoke-exit-ms <MS>` | 지정된 밀리초 후 UI 자동 종료 |
| `--capture-dir <DIR>` | 엄선된 6개 RGB PNG 스크린샷을 캡처하고 종료 |

---

## 3. 무인 배포 예시

```powershell
# 운영 PC에 배포하기 전에 정확한 변경 사항 미리보기
.\MyProduct-Setup-1.4.0.exe --diff --dir "C:\Apps\MyProduct"

# 드라이런 계획 확인
.\MyProduct-Setup-1.4.0.exe --dry-run --scope per_machine --dir "C:\Program Files\MyProduct"

# JSON 응답 파일 및 Restart Manager 앱 종료를 사용한 무인 설치
.\MyProduct-Setup-1.4.0.exe /S `
  --dir "C:\Program Files\MyProduct" `
  --answers .\deploy-answers.json `
  --close-apps `
  --json-progress `
  --log "C:\Logs\myproduct-install.jsonl"
```

---

## 4. MSI 호환 종료 코드

TinPack은 `std::process::exit`를 통해 표준 Windows Installer 종료 코드를 반환하므로 SCCM, Intune, Ansible 및 사용자 지정 자동화 스크립트에서 결과를 정확하게 처리할 수 있습니다.

| 코드 | 상수 | 의미 |
|---:|---|---|
| `0` | `SUCCESS` | 정상 완료 |
| `1602` | `USER_CANCELLED` | 사용자가 취소함 |
| `1603` | `FATAL_ERROR` | 치명적 오류(가능한 경우 저널 롤백 수행) |
| `1618` | `ANOTHER_INSTALL_IN_PROGRESS` | 다른 설치 프로그램 프로세스가 단일 인스턴스 뮤텍스를 점유 중 |
| `1638` | `HIGHER_VERSION_INSTALLED` | 더 높은 버전이 이미 설치됨(`--allow-downgrade`로 재정의 가능) |
| `3010` | `SUCCESS_REBOOT_REQUIRED` | 성공했으나 완료를 위해 Windows 재시작 필요 |

