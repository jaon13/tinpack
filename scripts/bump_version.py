#!/usr/bin/env python3
"""Bump and synchronize TinPack version metadata across Cargo.toml, Cargo.lock, and packaging."""

from __future__ import annotations

import argparse
import re
import sys
from collections.abc import Sequence
from pathlib import Path

WORKSPACE_CRATES: frozenset[str] = frozenset(
    {
        "tinpack",
        "tinpack-core",
        "tinpack-ui",
        "tinpack-update",
        "tinpack-stub",
        "tinpack-updater",
        "tinpack-studio",
    }
)
WORKSPACE_DEP_CRATES: tuple[str, ...] = ("tinpack-core", "tinpack-ui", "tinpack-update")
SEMVER_RE = re.compile(r"^(\d+)\.(\d+)\.(\d+)$")


def parse_semver(raw: str) -> tuple[int, int, int]:
    """Parse strict X.Y.Z semver string."""
    cleaned = raw.strip().lstrip("vV")
    match = SEMVER_RE.fullmatch(cleaned)
    if not match:
        raise ValueError(f"Expected X.Y.Z semver, got {raw!r}")
    return int(match.group(1)), int(match.group(2)), int(match.group(3))


def compute_next_version(current: str, bump: str, explicit: str | None) -> str:
    """Resolve target version from bump mode or explicit override."""
    if explicit and explicit.strip():
        major, minor, patch = parse_semver(explicit)
        return f"{major}.{minor}.{patch}"

    major, minor, patch = parse_semver(current)
    if bump == "none":
        return f"{major}.{minor}.{patch}"
    if bump == "patch":
        return f"{major}.{minor}.{patch + 1}"
    if bump == "minor":
        return f"{major}.{minor + 1}.0"
    if bump == "major":
        return f"{major + 1}.0.0"
    raise ValueError(f"Unsupported bump mode: {bump!r}")


def read_cargo_version(cargo_toml: Path) -> str:
    """Read [workspace.package] version from Cargo.toml."""
    text = cargo_toml.read_text(encoding="utf-8")
    in_section = False
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("[") and stripped.endswith("]"):
            in_section = stripped == "[workspace.package]"
            continue
        if in_section:
            match = re.match(r'^version\s*=\s*"(\d+\.\d+\.\d+)"', stripped)
            if match:
                return match.group(1)
    raise ValueError(f"Could not find [workspace.package] version in {cargo_toml}")


def update_cargo_toml(path: Path, new_version: str) -> None:
    """Update [workspace.package] version and internal [workspace.dependencies] versions."""
    lines = path.read_text(encoding="utf-8").splitlines(keepends=True)
    section = ""
    pkg_updated = False
    deps_updated = 0
    out: list[str] = []

    for line in lines:
        stripped = line.strip()
        if stripped.startswith("[") and stripped.endswith("]"):
            section = stripped
            out.append(line)
            continue
        if section == "[workspace.package]" and not pkg_updated and re.match(r'^version\s*=\s*"[^"]+"', stripped):
            out.append(re.sub(r'"[^"]+"', f'"{new_version}"', line, count=1))
            pkg_updated = True
        elif section == "[workspace.dependencies]":
            dep_match = re.match(r"^([A-Za-z0-9_-]+)\s*=", stripped)
            if dep_match and dep_match.group(1) in WORKSPACE_DEP_CRATES:
                replaced, count = re.subn(
                    r'(version\s*=\s*)"[^"]+"',
                    rf'\1"{new_version}"',
                    line,
                    count=1,
                )
                deps_updated += count
                out.append(replaced)
            else:
                out.append(line)
        else:
            out.append(line)

    if not pkg_updated:
        raise ValueError(f"Failed to update [workspace.package] version in {path}")
    if deps_updated != len(WORKSPACE_DEP_CRATES):
        raise ValueError(
            f"Expected to update {len(WORKSPACE_DEP_CRATES)} workspace dep versions in {path}, got {deps_updated}"
        )
    path.write_text("".join(out), encoding="utf-8")


def update_cargo_lock(path: Path, new_version: str) -> int:
    """Update version only for local workspace crates (no source field) in Cargo.lock."""
    if not path.is_file():
        return 0

    text = path.read_text(encoding="utf-8")
    newline = "\r\n" if "\r\n" in text else "\n"
    blocks = re.split(r"(?m)(?=^\[\[package\]\]\s*$)", text)
    updated_count = 0
    new_blocks: list[str] = []

    for block in blocks:
        if not block.startswith("[[package]]"):
            new_blocks.append(block)
            continue
        name_match = re.search(r'(?m)^name\s*=\s*"([^"]+)"\s*$', block)
        has_source = re.search(r"(?m)^source\s*=", block) is not None
        if name_match and name_match.group(1) in WORKSPACE_CRATES and not has_source:
            replaced, count = re.subn(
                r'(?m)^(version\s*=\s*)"[^"]+"',
                rf'\1"{new_version}"',
                block,
                count=1,
            )
            if count != 1:
                raise ValueError(f"Failed to update version for crate {name_match.group(1)} in {path}")
            updated_count += 1
            new_blocks.append(replaced)
        else:
            new_blocks.append(block)

    result = "".join(new_blocks)
    if newline == "\r\n":
        result = result.replace("\r\n", "\n").replace("\n", "\r\n")
    path.write_text(result, encoding="utf-8")
    return updated_count


def update_tinpack_manifest(path: Path, new_version: str) -> None:
    """Update [app] version inside packaging/tinpack.toml."""
    if not path.is_file():
        return
    text = path.read_text(encoding="utf-8")
    updated, count = re.subn(
        r'(?m)^(version\s*=\s*)"[^"]+"',
        rf'\1"{new_version}"',
        text,
        count=1,
    )
    if count != 1:
        raise ValueError(f"Failed to update version in {path}")
    path.write_text(updated, encoding="utf-8")


def parse_args(argv: Sequence[str] | None = None) -> argparse.Namespace:
    """Parse CLI arguments."""
    parser = argparse.ArgumentParser(description="Bump TinPack version metadata.")
    parser.add_argument(
        "--bump",
        choices=("patch", "minor", "major", "none"),
        default="patch",
        help="Semver component to increment (default: patch)",
    )
    parser.add_argument("--version", help="Explicit target X.Y.Z version (overrides --bump)")
    parser.add_argument("--print-only", action="store_true", help="Print resolved version without writing files")
    return parser.parse_args(argv)


def main(argv: Sequence[str] | None = None) -> int:
    """CLI entry point."""
    args = parse_args(argv)
    repo_root = Path(__file__).resolve().parent.parent
    cargo_toml = repo_root / "Cargo.toml"

    try:
        current = read_cargo_version(cargo_toml)
        target = compute_next_version(current, args.bump, args.version)
        if not args.print_only:
            update_cargo_toml(cargo_toml, target)
            update_cargo_lock(repo_root / "Cargo.lock", target)
            update_tinpack_manifest(repo_root / "packaging" / "tinpack.toml", target)
    except (FileNotFoundError, ValueError, OSError) as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1

    print(target)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
