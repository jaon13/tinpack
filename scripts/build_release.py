#!/usr/bin/env python3
"""Build TinPack self-packaged Setup.exe, Portable ZIP, and SHA256SUMS."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

BINARIES = [
    "tinpack.exe",
    "tinpack-stub.exe",
    "tinpack-updater.exe",
    "tinpack-studio.exe",
]
EXTRA_FILES = ["LICENSE-MIT", "LICENSE-APACHE", "README.md"]
TARGET_TRIPLE = "x86_64-pc-windows-msvc"


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def run(cmd: list[str], env: dict[str, str] | None = None, cwd: Path | None = None) -> subprocess.CompletedProcess[str]:
    print(f"+ {' '.join(cmd)}")
    proc = subprocess.run(cmd, env=env, cwd=cwd, text=True, capture_output=True)
    if proc.returncode != 0:
        if proc.stdout:
            print(proc.stdout)
        if proc.stderr:
            print(proc.stderr, file=sys.stderr)
        raise SystemExit(proc.returncode)
    return proc


def main() -> int:
    parser = argparse.ArgumentParser(description="Package TinPack release artifacts.")
    parser.add_argument("--version", required=True, help="Release version or tag (e.g. v0.1.0 or 0.1.0)")
    parser.add_argument("--skip-build", action="store_true", help="Reuse existing target/release binaries")
    parser.add_argument("--out-dir", default="dist", help="Output directory for release assets")
    parser.add_argument(
        "--crt-static",
        dest="crt_static",
        action="store_true",
        default=True,
        help="Build with -C target-feature=+crt-static (default: on)",
    )
    parser.add_argument(
        "--no-crt-static",
        dest="crt_static",
        action="store_false",
        help="Disable static CRT linking during build",
    )
    args = parser.parse_args()

    repo_root = Path(__file__).resolve().parent.parent
    raw_ver = args.version.strip()
    version = raw_ver[1:] if raw_ver.startswith(("v", "V")) else raw_ver
    if not re.fullmatch(r"\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.-]+)?", version):
        raise SystemExit(f"Invalid version: {raw_ver}")
    tag = f"v{version}"

    if not args.skip_build:
        env = os.environ.copy()
        if args.crt_static:
            existing = env.get("RUSTFLAGS", "").strip()
            flag = "-C target-feature=+crt-static"
            env["RUSTFLAGS"] = f"{existing} {flag}".strip() if flag not in existing else existing
        run(["cargo", "build", "--release", "--workspace"], env=env, cwd=repo_root)

    release_dir = repo_root / "target" / "release"
    for name in BINARIES:
        p = release_dir / name
        if not p.is_file():
            raise SystemExit(f"Missing release binary: {p}")

    out_dir = Path(args.out_dir)
    if not out_dir.is_absolute():
        out_dir = repo_root / out_dir
    out_dir.mkdir(parents=True, exist_ok=True)

    setup_name = f"tinpack-{tag}-{TARGET_TRIPLE}-setup.exe"
    zip_name = f"tinpack-{tag}-{TARGET_TRIPLE}.zip"
    setup_path = out_dir / setup_name
    zip_path = out_dir / zip_name

    template_path = repo_root / "packaging" / "tinpack.toml"
    manifest_template = template_path.read_text(encoding="utf-8")
    manifest_text, count = re.subn(
        r'(?m)^version\s*=\s*"[^"]*"',
        f'version = "{version}"',
        manifest_template,
        count=1,
    )
    if count != 1:
        raise SystemExit(f"Could not substitute version in {template_path}")

    with tempfile.TemporaryDirectory(prefix="tinpack-release-") as tmp:
        tmp_root = Path(tmp)
        payload_dir = tmp_root / "payload"
        payload_dir.mkdir(parents=True)

        for name in BINARIES:
            shutil.copy2(release_dir / name, payload_dir / name)
        for name in EXTRA_FILES:
            src = repo_root / name
            if src.is_file():
                shutil.copy2(src, payload_dir / name)

        assets_dir = tmp_root / "assets"
        assets_dir.mkdir(parents=True, exist_ok=True)
        for icon_name in ("tinpack.ico", "tinpack-64.png"):
            src = repo_root / "assets" / icon_name
            if src.is_file():
                shutil.copy2(src, assets_dir / icon_name)

        manifest_path = tmp_root / "tinpack.toml"
        manifest_path.write_text(manifest_text, encoding="utf-8", newline="\n")

        tinpack_exe = str(release_dir / "tinpack.exe")
        stub_exe = str(release_dir / "tinpack-stub.exe")

        run([tinpack_exe, "validate", "--manifest", str(manifest_path)])
        run(
            [
                tinpack_exe,
                "build",
                "--manifest",
                str(manifest_path),
                "--stub",
                stub_exe,
                "--out",
                str(setup_path),
                "--level",
                "19",
            ]
        )

        inspect_proc = run([tinpack_exe, "inspect", str(setup_path), "--json"])
        info = json.loads(inspect_proc.stdout)
        if info.get("app_id") != "jaon13.TinPack" or info.get("version") != version:
            raise SystemExit(f"Unexpected inspect output: {info}")
        print(f"Verified packed installer: {setup_name} ({setup_path.stat().st_size} bytes)")

        if zip_path.exists():
            zip_path.unlink()
        with zipfile.ZipFile(zip_path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
            for item in sorted(payload_dir.iterdir()):
                if item.is_file():
                    zf.write(item, arcname=item.name)
        print(f"Created portable archive: {zip_name} ({zip_path.stat().st_size} bytes)")

    sums_path = out_dir / "SHA256SUMS"
    lines = [
        f"{sha256_file(setup_path)}  {setup_name}",
        f"{sha256_file(zip_path)}  {zip_name}",
    ]
    sums_path.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print("SHA256SUMS:")
    for line in lines:
        print(f"  {line}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
