<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Troubleshooting-and-FAQ">English</a> · <strong>한국어</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Troubleshooting-and-FAQ-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Troubleshooting-and-FAQ-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Troubleshooting-and-FAQ-ja">日本語</a></p>

# 문제 해결 및 FAQ

### 1. GPU 드라이버가 없는 VM 또는 헤드리스 PC에서 GUI가 열리지 않거나 종료됩니다
TinPack은 먼저 하드웨어 GPU로 `wgpu`를 초기화하고, 실패하면 자동으로 **Microsoft WARP** 소프트웨어 렌더링으로 폴백합니다. 아래와 같이 소프트웨어 렌더링을 명시적으로 강제할 수도 있습니다.

```powershell
Setup.exe --force-warp
# 또는 환경 변수로 지정:
$env:TINPACK_FORCE_WARP = "1"
.\Setup.exe
```

### 2. 다른 프로그램이 파일을 잠그고 있어 설치에 실패합니다
TinPack은 Windows **Restart Manager**를 사용해 파일을 잠그는 프로세스를 식별합니다.
- **Design B UI**에서는 **잠금(Lock)** 화면에 차단 중인 애플리케이션 목록과 **앱 종료 후 계속** 동작이 표시됩니다.
- **무인 CLI 모드**에서는 `--close-apps` 옵션을 전달하세요.

### 3. 종료 코드 `1638` ("더 높은 버전이 이미 설치되어 있습니다")
TinPack은 `existing_receipt.version > package.version`일 때 실수로 다운그레이드되는 것을 방지합니다. 이전 설치 패키지로 의도적으로 롤백하려면 `--allow-downgrade` 옵션을 전달하거나 **백업** 탭의 `.tpbak` 타임머신 복원 기능을 사용하세요.

### 4. 종료 코드 `1618` ("다른 설치가 진행 중입니다")
`SingleInstanceGuard`가 동일한 `app.id`에 대한 활성 설치 프로그램 뮤텍스를 감지했습니다. 다른 설치/업데이터 창이 종료될 때까지 기다린 후 다시 시도하세요.

### 5. 기본 Windows 탐색기 폴더 선택기가 설치 창 뒤에 가려집니다
`always_on_top` 플로팅 모드에서 TinPack은 `rfd::FileDialog`를 호출하기 전에 `with_native_dialog`를 통해 `HWND_TOPMOST`를 일시 해제하고, 대화 상자가 닫힌 직후 다시 복원합니다. M3 이상 빌드의 `tinpack-ui`를 사용하고 있는지 확인하세요.

### 6. 무결성 불일치로 `.tpbak` 복원이 거부됩니다
모든 `.tpbak` 아카이브는 `snapshot.json`, 아카이브된 모든 파일, 그리고 외부 아카이브 전체에 대한 SHA-256 해시값을 저장합니다. 전송 중 파일이 잘리거나 수동으로 수정된 경우, TinPack은 설치 환경을 보호하기 위해 복원을 거부합니다. 아카이브를 다시 내보내거나 다른 스냅샷을 선택하세요.

### 7. 설치 로그는 어디에 저장되나요?
기본적으로 TinPack은 `default_log_path("tinpack-stub")`를 통해 사용자의 임시/앱 데이터 로그 폴더 아래에 구조화된 JSONL 로그를 기록합니다. `--log C:\path\to\install.jsonl` 옵션으로 경로를 명시적으로 재정의하거나, Design B UI의 실행/오류 화면에서 **로그 보기**를 클릭해 확인할 수 있습니다.

### 8. TinPack은 WebView2, .NET 또는 VC++ 재배포 가능 패키지가 필요한가요?
아니요. `tinpack.exe`와 `tinpack-stub.exe`(Design B UI 포함)는 모두 번들 SQLite(`rusqlite` `bundled` 기능)가 포함된 순수 Rust로 컴파일됩니다. 외부 프레임워크가 전혀 필요하지 않습니다.

