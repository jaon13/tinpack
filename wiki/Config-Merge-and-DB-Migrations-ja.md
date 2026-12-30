<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Config-Merge-and-DB-Migrations">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Config-Merge-and-DB-Migrations-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Config-Merge-and-DB-Migrations-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Config-Merge-and-DB-Migrations-zh-CN">简体中文</a> · <strong>日本語</strong></p>

# 設定マージと DB マイグレーション

デスクトップアプリケーションやワークステーションのアップグレードでは、まっさらな状態から始まることは稀です。TinPack は、ディスクへ書き込む前に **形式認識型のディープマージ**、**WAL 安全な SQLite マイグレーション**、および統合 **3 タブ実行前差分プレビュー (Pre-Flight Diff)**（`ChangePreview`）を提供します。

---

## 1. 5 形式の設定ディープマージ (`config_merge.rs`)

対応形式:
- **JSON** (`.json`) — リネーム / 削除ルールに対応した再帰的ディープオブジェクトマージ
- **YAML** (`.yaml`, `.yml`) — ユーザーの上書き設定を保持するネストされたマッピングマージ
- **TOML** (`.toml`) — 無関係なセクションをそのまま保つキー単位のパッチ適用
- **INI** (`.ini`, `.cfg`) — ユーザーのコメントおよび既存値を保持
- **XML** (`.xml`) — キー付きの `<add key="..."/>` エントリに一致する再帰的要素マージ

### 安全性保証
- **ユーザー値を優先**: 新しいベンダーキーを追加しつつ、明示的にマイグレーション指定されない限りユーザーがカスタマイズした既存値を保持します。
- **`preserve_if_modified`**: ユーザーが通常のスキーマルール外でテンプレート / 設定ファイルを変更していた場合、TinPack はユーザー側のコピーを維持し、新しいバージョンを安全な確認用のサイドカーファイルとして書き出します。
- **機密キーマスキング**: password、secret、token、api_key、credential のパターンに一致するキー（大文字・小文字を区別しない）は、差分プレビューおよびログ内で自動的にマスクされます。
- **アトミックジャーナルロールバック**: マージされた設定ファイルの書き込みはすべて `ActionJournal` に記録され、後続のステップで失敗した場合は元の設定ファイルがバイト単位で復元されます。

---

## 2. データベースマイグレーション (`db_migrate.rs`)

### バンドル済み SQLite マイグレーション
- バンドルされた `rusqlite` `0.41` を使用します（外部 `sqlite3.dll` 不要）。
- 実行済みスクリプトを `_tinpack_migrations` テーブル内で追跡します。
- マイグレーションを SQLite トランザクションでラップし、エラー時は部分的なスキーマ変更を残さずクリーンにロールバックします。
- **非破壊スキーマプレビュー**: `preview_sqlite_migration` は読み取り専用のビュー / コピーに対して未適用の SQL スクリプトを検査し、本番データベースを変更せずにテーブル / インデックスの変更内容を一覧表示します。
- **整合性のあるオンラインバックアップ**: `backup_sqlite_safe` は SQLite のオンラインバックアップ API を使用し、稼働中の WAL モードデータベースを安全に `.tpbak` アーカイブへスナップショット保存します。

### 外部マイグレーションランナー
PostgreSQL、MySQL、またはカスタム CLI マイグレーションツール向けに、ソートされた SQL スクリプトのプレビューと、引用符や空白を安全に分割した外部コマンドラインの実行をサポートしています。

---

## 3. 統合 3 タブ実行前差分プレビュー (`diff.rs`)

ヘッドレス CLI（`--diff` / `--json-progress`）と Design B GUI（`View Changes` モーダル）の両方が、まったく同じ `ChangePreview` エンジンを共有しています。

| タブ | 内容 |
|---|---|
| **Summary** | バージョン遷移（`from -> to`）、追加 / 変更 / 削除 / 保持ファイル数、ファイル一覧 |
| **Config** | 機密情報マスキング付きの色分けキー単位差分（`Added`、`Modified`、`Kept`、`Removed`） |
| **DB** | 未適用のスキーマ / インデックス / データ操作（`CreateTable`、`CreateIndex` など） |

Diff モーダルは以下の 2 つのコンテキストをサポートします:
- **Install / Upgrade Diff**: パックされたペイロードと、現在インストール済みのレシート、設定ファイル、およびデータベースを比較します。
- **Restore Diff**: ロールバック前に、選択した `.tpbak` スナップショット（ローカルまたはインポート済み）と現在のインストール状態を比較します。
