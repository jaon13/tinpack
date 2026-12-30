<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Config-Merge-and-DB-Migrations">English</a> · <strong>한국어</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Config-Merge-and-DB-Migrations-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Config-Merge-and-DB-Migrations-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Config-Merge-and-DB-Migrations-ja">日本語</a></p>

# 설정 병합 및 DB 마이그레이션

데스크톱 애플리케이션과 워크스테이션은 업그레이드 시 빈 상태에서 시작하는 경우가 드뭅니다. TinPack은 디스크를 변경하기 전에 설정 파일을 위한 **형식 인식 딥 머지**, **WAL 안전 SQLite 마이그레이션**, 그리고 통합 **3탭 사전 Diff**(`ChangePreview`)를 제공합니다.

---

## 1. 5종 형식 설정 딥 머지 (`config_merge.rs`)

지원 형식:
- **JSON** (`.json`) — 이름 변경/제거 규칙을 포함한 깊은 재귀 객체 병합
- **YAML** (`.yaml`, `.yml`) — 사용자 재정의 값을 유지하는 중첩 매핑 병합
- **TOML** (`.toml`) — 관련 없는 섹션을 그대로 두는 키 단위 패치
- **INI** (`.ini`, `.cfg`) — 사용자 주석과 기존 값 보존
- **XML** (`.xml`) — 키 기반 `<add key="..."/>` 항목을 매칭하는 재귀 요소 병합

### 안전 보장
- **사용자 값 우선**: 벤더의 새 키는 추가되고, 명시적으로 마이그레이션하지 않는 한 사용자가 수정한 기존 값은 보존됩니다.
- **`preserve_if_modified`**: 사용자가 일반 스키마 규칙 밖에서 템플릿/설정 파일을 수정한 경우, TinPack은 사용자 사본을 유지하고 새 버전은 안전하게 검토할 수 있도록 사이드카 파일로 기록합니다.
- **민감 키 마스킹**: password, secret, token, api_key, credential 패턴(대소문자 구분 없음)과 일치하는 키는 diff 미리보기와 로그에서 자동으로 마스킹됩니다.
- **원자적 저널 롤백**: 모든 병합된 설정 쓰기는 `ActionJournal`에 기록되며, 이후 단계가 실패하면 원본 설정 파일을 바이트 단위로 복원합니다.

---

## 2. 데이터베이스 마이그레이션 (`db_migrate.rs`)

### 번들 SQLite 마이그레이션
- 번들 `rusqlite` `0.41`을 사용합니다(외부 `sqlite3.dll` 불필요).
- 실행된 스크립트를 `_tinpack_migrations` 테이블에 기록합니다.
- 마이그레이션을 SQLite 트랜잭션으로 감싸 오류가 발생해도 부분적인 스키마 변경 없이 깔끔하게 롤백합니다.
- **비변경 스키마 미리보기**: `preview_sqlite_migration`은 읽기 전용 뷰/사본에 대해 대기 중인 SQL 스크립트를 검사하며, 실제 데이터베이스를 변경하지 않고 테이블/인덱스 변경 사항을 나열합니다.
- **일관된 온라인 백업**: `backup_sqlite_safe`는 SQLite의 온라인 백업 API를 사용해 활성 WAL 모드 데이터베이스를 `.tpbak` 아카이브에 안전하게 스냅샷합니다.

### 외부 마이그레이션 러너
PostgreSQL, MySQL 또는 사용자 정의 CLI 마이그레이션 도구의 경우, TinPack은 정렬된 SQL 스크립트 미리보기와 따옴표/공백 안전한 인자 분할을 통한 외부 명령줄 실행을 지원합니다.

---

## 3. 통합 3탭 사전 Diff (`diff.rs`)

헤드리스 CLI(`--diff` / `--json-progress`)와 Design B GUI(*변경 내용 보기* 모달)는 모두 동일한 `ChangePreview` 엔진을 공유합니다.

| 탭 | 내용 |
|---|---|
| **Summary** | 버전 전환(`from -> to`), 추가/수정/제거/보존 파일 개수 및 파일 목록 |
| **Config** | 비밀 값 마스킹이 적용된 색상 구분 키 단위 diff(`Added`, `Modified`, `Kept`, `Removed`) |
| **DB** | 대기 중인 스키마/인덱스/데이터 작업(`CreateTable`, `CreateIndex` 등) |

Diff 모달은 두 가지 컨텍스트를 지원합니다.
- **설치 / 업그레이드 Diff**: 패키징된 페이로드를 현재 설치된 영수증(receipt), 설정 파일, 데이터베이스와 비교합니다.
- **복원 Diff**: 롤백하기 전에 선택한 `.tpbak` 스냅샷(로컬 또는 가져온 파일)을 현재 설치 상태와 비교합니다.

