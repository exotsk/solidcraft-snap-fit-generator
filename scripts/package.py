#!/usr/bin/env python3
"""Create a release ZIP from a built SolidCraft plugin package."""

import json
import sys
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile


def main() -> None:
    if len(sys.argv) != 3:
        raise SystemExit("usage: package.py PACKAGE_DIR OUTPUT.zip")
    package = Path(sys.argv[1]).resolve()
    output = Path(sys.argv[2]).resolve()
    manifest_path = package / "plugin.json"
    manifest = json.loads(manifest_path.read_text())
    if package.name != manifest["id"]:
        raise SystemExit("package directory must match plugin id")
    module = package / manifest["runtime"]["module"]
    files = [manifest_path, module]
    for path in package.rglob("*"):
        if "tests" in path.relative_to(package).parts:
            continue
        if path.is_file() and path.suffix.lower() in {".svg", ".png", ".jpg", ".jpeg"}:
            files.append(path)
    for path in files:
        if not path.is_file() or package not in path.resolve().parents:
            raise SystemExit(f"missing or unsafe package file: {path}")
    license_path = package.parent / "LICENSE"
    if not license_path.is_file():
        raise SystemExit(f"missing license file: {license_path}")
    output.parent.mkdir(parents=True, exist_ok=True)
    with ZipFile(output, "w", compression=ZIP_DEFLATED, compresslevel=9) as archive:
        for path in sorted(set(files)):
            archive.write(path, path.relative_to(package))
        archive.write(license_path, "LICENSE")
    print(f"{output}: {len(set(files)) + 1} files, {output.stat().st_size} bytes")


if __name__ == "__main__":
    main()
