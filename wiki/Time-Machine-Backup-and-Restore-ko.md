<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Time-Machine-Backup-and-Restore">English</a> · <strong>한국어</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Time-Machine-Backup-and-Restore-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Time-Machine-Backup-and-Restore-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Time-Machine-Backup-and-Restore-ja">日本語</a></p>

# 타임머신 백업 및 복원 (`.tpbak`)

데스크톱 앱, 워크스테이션, 오프라인 PC 모두를 위해 TinPack은 앱 파일, 사용자 데이터, 설정 및 실행 중인 SQLite 데이터베이스를 단일 검증 아카이브에 저장하는 선택적 **타임머신 스냅샷 엔진**(`crates/core/src/backup.rs`)을 포함합니다.

---

## 1. 아카이브 형식 (`.tpbak`)

각 스냅샷은 독립적인 **`.tpbak`** 아카이브(`tar + zstd`)로 저장되며, 아카이브를 압축 해제하지 않고도 UI에서 즉시 목록을 표시할 수 있도록 경량 `<id>.meta.json` 인덱스 파일이 함께 제공됩니다.

내부 구조:
```text
snapshot.json             # schema_version, SnapshotMeta, install_dir, file SHA-256 list, registry/service meta
files/<rel_path>          # Installed program files tracked by InstallReceipt
include/<rel_path>        # Extra user/app paths specified in manifest.backup.include_paths
db/<db_filename>          # Consistent online SQLite backup via backup_sqlite_safe
meta/registry.json        # Captured registry entries (when enabled)
meta/services.json        # Captured Windows service configs (when enabled)
```

아카이브된 모든 항목과 외부 `.tpbak` 파일은 **SHA-256**으로 검증됩니다. 위변조되거나 손상된 아카이브는 디스크의 어떤 파일도 덮어쓰기 전에 거부됩니다.

---

## 2. 안전 스냅샷 및 보관 정책

- **업그레이드 전 자동 스냅샷**: `auto_before_upgrade = true`이면 업그레이드 전에 자동으로 생성됩니다(UI에서는 이미 설치된 제품에만 활성화됨).
- **제거 전 자동 스냅샷**: `auto_before_uninstall = true`이면 애플리케이션을 제거하기 전에 상태를 저장합니다.
- **복원 전 자동 스냅샷**: 이전 스냅샷으로 롤백하기 전에 TinPack이 *현재* 상태를 자동으로 캡처하므로 복원 작업 자체도 되돌릴 수 있습니다.
- **잠금 스냅샷 (`locked = true`)**: 보호된 스냅샷(예: *"안정 버전"*)은 자동 보관 개수 정리 대상에서 제외됩니다.
- **보관 개수 정리 (`max_snapshots`)**: 잠기지 않은 최신 스냅샷을 `3`, `5`, `10`개 또는 무제한(`0`)으로 유지합니다. `tinpack.toml`에서 설정할 수 있으며, `allow_ui_retention_edit = true`이면 UI에서도 선택적으로 조정할 수 있습니다.

---

## 3. CLI 사용법 및 오프라인 전송

```powershell
# 수동 잠금 스냅샷 생성 (자동 정리 제외)
Setup.exe --backup `
  --dir "C:\Apps\MyProduct" `
  --backup-dir "D:\Backups\MyProduct" `
  --backup-tag "stable-release" `
  --backup-lock

# 스냅샷 ID 또는 외부 .tpbak 파일에서 복원
Setup.exe --restore "1798614131-000000-stable-release" `
  --dir "C:\Apps\MyProduct" `
  --backup-dir "D:\Backups\MyProduct"

# 스크립트화된 CI 업그레이드 중 자동 스냅샷 건너뛰기
Setup.exe /S --no-auto-backup --dir "C:\Apps\MyProduct"
```

### 오프라인 내보내기 / 가져오기
Design B UI의 **백업** 탭에서:
- **내보내기(Export)**는 `.tpbak` 아카이브와 메타데이터를 이동식 매체 또는 네트워크 공유 폴더로 복사합니다.
- **가져오기(Import)**는 기본 Windows 탐색기로 임의의 `.tpbak` 파일을 열어 즉시 **복원 Diff 미리보기**를 계산하며, 복원 전에 파일/설정/DB 차이를 확인할 수 있습니다.

