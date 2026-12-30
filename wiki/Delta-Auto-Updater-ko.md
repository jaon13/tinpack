<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater">English</a> · <strong>한국어</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater-ja">日本語</a></p>

# 델타 자동 업데이터

TinPack은 `crates/update`(`tinpack-update`)에 정적 피드 기반, Ed25519 검증, `bsdiff+zstd` 델타 자동 업데이트 파이프라인을 완비하고 있으며, **`tinpack.exe`(`keygen`, `release`, `build --updater`)** 및 독립 **`tinpack-updater.exe`** CLI/JSON 사이드카 런타임으로 제공합니다.

동적 업데이트 서버나 데이터베이스가 필요하지 않습니다. HTTPS 오브젝트 스토리지, Windows `\\UNC` 네트워크 공유, `file://` 또는 로컬 디렉터리에 정적 파일을 호스팅하면 됩니다.

---

## 1. 릴리스 서명 키 (`tinpack keygen`)

OS 암호학적 RNG로 Ed25519 키쌍을 생성합니다.

```powershell
tinpack.exe keygen --out .\keys
```

이 명령은 Base64로 인코딩된 두 개의 키 파일을 생성합니다.
- `keys\release.key` — 32바이트 Ed25519 **비밀 키**(오프라인 또는 CI 시크릿에 보관하고, 설치 프로그램에는 절대 포함하지 마세요).
- `keys\release.pub` — 32바이트 Ed25519 **공개 키**(`tinpack.toml`의 `[update].public_key_ed25519`에 내장).

CLI는 바로 붙여 넣을 수 있는 `public_key_ed25519 = "..."` 줄도 함께 출력합니다.

---

## 2. 서명된 릴리스 배포 (`tinpack release`)

단 한 번의 명령으로 서명된 정적 릴리스 번들을 빌드합니다.

```powershell
tinpack.exe release `
  --manifest .\my-app\tinpack.toml `
  --stub .\target\release\tinpack-stub.exe `
  --updater .\target\release\tinpack-updater.exe `
  --prev-dir .\releases\v1.0.0 `
  --prev-version 1.0.0 `
  --sign-key .\keys\release.key `
  --out .\feed `
  --channel stable `
  --notes-ko "안정성 개선 및 델타 업데이트 지원" `
  --notes-en "Stability improvements and delta update support" `
  --level 6
```

### 주요 옵션
| 플래그 | 설명 |
|---|---|
| `--manifest <TOML>` | `tinpack.toml` 경로(기본값: `tinpack.toml`) |
| `--stub <EXE>` | 사전 빌드된 `tinpack-stub.exe` 런타임 |
| `--updater <EXE>` | `FLAG_HAS_UPDATER`와 함께 `tinpack-updater.exe`로 번들되는 선택적 업데이터 실행 파일 |
| `--prev-dir <DIR>` / `--prev-version <VER>` | 선택적 쌍. 지정한 이전 버전으로부터 `bsdiff+zstd` 델타 패치 생성 |
| `--sign-key <KEY>` | 분리된 Ed25519 서명을 위한 `release.key` 경로 |
| `--out <DIR>` | 출력 정적 피드 디렉터리 |
| `--channel <NAME>` | 릴리스 채널(기본값: `stable`) |
| `--notes-ko` / `--notes-en` | `releases.json` 내부에 저장되는 다국어 릴리스 노트 |
| `--level <N>` | Zstd 압축 수준(기본값: `6`) |
| `--sign-cmd <CMD>` | 선택적 외부 Authenticode 서명 명령 템플릿 |

### 생성되는 정적 피드 구조
```text
feed/
├── Setup-1.1.0.exe                         # Single self-extracting installer
├── releases.json                           # Schema v1 static feed metadata
├── releases.json.sig                       # Detached Base64 Ed25519 signature
└── 1.1.0/
    ├── MyProduct-1.1.0-full.tar.zst        # Full fallback archive
    └── delta-1.0.0-to-1.1.0.tar.zst        # Optional bsdiff+zstd delta archive
```

---

## 3. 피드 스키마 및 Ed25519 서명 검증

`releases.json`(`schema_version = 1`)은 릴리스 메타데이터, 릴리스 노트, 전체 아카이브 설명자 및 버전별 선택적 델타 설명자를 선언합니다.

```json
{
  "schema_version": 1,
  "app_id": "com.example.myproduct",
  "channel": "stable",
  "latest_version": "1.1.0",
  "published_at_utc": "2027-01-10T06:00:00Z",
  "min_supported_version": "1.0.0",
  "notes_ko": "안정성 개선 및 델타 업데이트 지원",
  "notes_en": "Stability improvements and delta update support",
  "full": {
    "url": "1.1.0/MyProduct-1.1.0-full.tar.zst",
    "sha256": "...",
    "size": 48234496
  },
  "deltas": [
    {
      "from_version": "1.0.0",
      "algo": "bsdiff+zstd",
      "url": "1.1.0/delta-1.0.0-to-1.1.0.tar.zst",
      "sha256": "...",
      "size": 1945600
    }
  ]
}
```

> **보안 불변식:** `fetch_verified_feed`는 `releases.json`을 구문 분석하기 **전에** 분리된 Base64 Ed25519 서명(`releases.json.sig`)을 검증합니다. 변조된 JSON, 잘못된 서명 키 또는 누락된 `.sig` 파일은 즉시 `SignatureInvalid`로 거부됩니다.

---

## 4. `bsdiff+zstd` 델타 및 자동 전체 폴백

모든 델타 아카이브에는 파일별 작업(`added`, `patched`, `deleted`, `unchanged`)을 기록하는 `delta-manifest.json`이 포함됩니다.

업데이트 스테이징(`stage_update`) 시:
1. TinPack은 `feed.find_delta_for(current_version)`로 일치하는 `bsdiff+zstd` 아티팩트를 확인합니다.
2. 각 `patched` 항목에 대해 설치된 기준 파일의 SHA-256을 `old_sha256`과 대조 검증하고, `bsdiff::patch`를 적용한 뒤 결과물의 SHA-256을 `new_sha256`과 대조 검증합니다.
3. 경로 순회(path traversal) 시도(예: `../escape.txt`)는 `UnsafePath`로 거부됩니다.
4. 설치된 버전에 맞는 델타가 없거나 설치된 기준 파일 중 하나라도 SHA-256 검증(`BaseHashMismatch`)에 실패하면, TinPack은 **자동으로 서명된 전체 아카이브 다운로드 및 압축 해제로 폴백합니다**(`fell_back_to_full: true`).
5. 보호된 내부 파일(`tinpack-updater.exe`, `install-receipt.json` 등)은 업데이트 중 보존됩니다.

---

## 5. 지원되는 피드 전송 방식

`FeedSource::parse`는 다음 정적 소스를 모두 허용합니다.
- **HTTP / HTTPS**: `https://updates.example.com/myproduct`(또는 `.../releases.json` 직접 링크. 메타데이터 제한 4 MiB, 아티팩트 제한 512 MiB, 타임아웃 120초)
- **Windows UNC 공유**: `\\nas\share\updates\myproduct`
- **`file://` URI**: `file:///E:/updates/my%20app` 또는 `file://nas/share/updates`
- **로컬 디렉터리**: `D:\Releases\MyProduct`

### 오프라인 설치 프로그램 검사 (`--installer`)
오프라인 환경에서는 `check`, `diff`, `apply`에 `--installer <Setup.exe>`를 전달하세요. `check_installer_exe`는 설치 바이너리를 **실행하지 않고** PE 오버레이 푸터(`TNPK`)를 검사해 내장 매니페스트를 읽습니다.

---

## 6. `tinpack-updater.exe` CLI 및 JSON 규약

`--dir`을 생략하면 `tinpack-updater.exe`가 위치한 디렉터리를 기본값으로 사용합니다. 구조화된 JSON 출력을 원하면 모든 명령에 `--json`을 추가하세요. 오류가 발생하면 0이 아닌 종료 코드로 종료하고 `stderr`에 `error: ...`를 출력합니다.

### 업데이트 수명 주기 명령

| 명령 | 플래그 | 동작 |
|---|---|---|
| `check` | `--dir`, `--source` \| `--installer`, `--pubkey`, `--json` | 피드 서명(또는 PE 오버레이)을 검증하고 새 버전 사용 가능 여부, 모드(`delta`/`full`), 바이트 크기 및 다국어 노트를 보고합니다. |
| `diff` | `--dir`, `--source` \| `--installer` \| `--snapshot`, `--pubkey`, `--backup-dir`, `--json` | 업데이트 또는 스냅샷 복원 전에 통합 `ChangePreview`를 출력합니다. 스테이징 메타데이터가 있으면 기본으로 사용합니다. |
| `stage` | `--dir`, `--source`, `--pubkey`, `--json` | 업데이트를 다운로드 및 검증하여 `.tinpack-staging/`에 압축 해제합니다(델타 우선, 전체 자동 폴백). JSON 출력에는 `"staged": true`와 `StagedUpdateMeta`가 포함됩니다. |
| `apply` | `--dir`, `--source` \| `--installer`, `--pubkey`, `--wait-pid`, `--now`, `--relaunch`, `--no-backup`, `--backup-dir`, `--allow-downgrade`, `--json` | `--wait-pid` 종료를 대기하고, 필요 시 Restart Manager(`--now`)로 잠금 앱을 종료하며, `--no-backup`이 아니면 업그레이드 전 자동 `.tpbak` 스냅샷을 생성합니다. 이후 원자적 `ActionJournal` 교체를 수행하고 `install-receipt.json`을 업데이트하며, 선택적으로 앱을 재실행합니다. |
| `rollback` | `--dir`, `--backup-dir`, `--json` | 백업 저장소에서 가장 최근의 `.tpbak` 스냅샷을 복원합니다. |

### 스냅샷 백업 하위 명령 (`tinpack-updater backup`)

모든 `backup` 하위 명령은 `--dir`, `--backup-dir`, `--json`을 허용합니다.

| 하위 명령 | 예시 |
|---|---|
| `create` | `tinpack-updater.exe backup create --tag "pre-patch" --lock --json` |
| `list` | `tinpack-updater.exe backup list --json` |
| `lock` | `tinpack-updater.exe backup lock <ID> --json` |
| `unlock` | `tinpack-updater.exe backup unlock <ID> --json` |
| `restore` | `tinpack-updater.exe backup restore <ID_OR_TPBAK_FILE> --json` |
| `export` | `tinpack-updater.exe backup export <ID> --out D:\usb --json` |
| `import` | `tinpack-updater.exe backup import D:\usb\snapshot.tpbak --json` |

### 종단 간 업데이트 워크플로 예시

```powershell
# 1. 업데이트 확인
.\tinpack-updater.exe check --dir "C:\Apps\MyProduct" --json

# 2. 파일/설정/DB 변경 사항 미리보기
.\tinpack-updater.exe diff --dir "C:\Apps\MyProduct" --json

# 3. 백그라운드 스테이징 (델타 우선, 전체 자동 폴백)
.\tinpack-updater.exe stage --dir "C:\Apps\MyProduct" --json

# 4. 잠금 프로세스 종료, .tpbak 자동 백업, 원자적 교체 및 재실행
.\tinpack-updater.exe apply --dir "C:\Apps\MyProduct" --now --relaunch --json

# 5. 필요 시 이전 .tpbak 스냅샷으로 롤백
.\tinpack-updater.exe rollback --dir "C:\Apps\MyProduct" --json
```

### `Setup.exe`에 `tinpack-updater.exe` 번들링하기
`tinpack build`(또는 `tinpack release`)에 `--updater`를 전달합니다.

```powershell
tinpack.exe build `
  --manifest .\my-app\tinpack.toml `
  --stub .\target\release\tinpack-stub.exe `
  --updater .\target\release\tinpack-updater.exe `
  --out .\dist\MyProduct-Setup-1.0.0.exe
```

이렇게 하면 `tinpack-updater.exe`가 설치 루트에 직접 번들되고, 64바이트 `TNPK` PE 오버레이 푸터에 `FLAG_HAS_UPDATER`가 설정됩니다. `manifest.update.enabled`가 `true`이면 `install-receipt.json`에 `update_feed_url`, `update_channel`, `update_public_key_ed25519`가 기록되므로 이후 `tinpack-updater.exe`를 추가 플래그 없이 실행할 수 있습니다.

