#!/usr/bin/env python3
"""Verify that every string routed through the UI translator has KK/UZ translations."""
from pathlib import Path
import re
import sys

src = Path("src/app.rs").read_text(encoding="utf-8")
main = src.split("#[cfg(test)]", 1)[0]

pairs = []
for match in re.finditer(
    r'\.tr(?:_static)?\(\s*"((?:\\.|[^"\\])*)"\s*,\s*"((?:\\.|[^"\\])*)"',
    main,
    re.S,
):
    russian = match.group(1)
    if russian not in {item[0] for item in pairs}:
        pairs.append((russian, match.group(2)))


def translation_keys(function_name: str) -> set[str]:
    start = src.index(f"fn {function_name}")
    end = src.index("\n}\n", start)
    body = src[start:end]
    return set(re.findall(r'^\s*"((?:\\.|[^"\\])*)"\s*=>', body, re.M))

kazakh = translation_keys("kazakh_text")
uzbek = translation_keys("uzbek_text")
missing_kk = sorted({russian for russian, _ in pairs} - kazakh)
missing_uz = sorted({russian for russian, _ in pairs} - uzbek)

if missing_kk or missing_uz:
    if missing_kk:
        print("Missing Kazakh translations:")
        print("\n".join(f"  {item}" for item in missing_kk))
    if missing_uz:
        print("Missing Uzbek translations:")
        print("\n".join(f"  {item}" for item in missing_uz))
    sys.exit(1)


# Guard against new runtime notices/errors that bypass the localization helpers.
lines = main.splitlines()
unlocalized = []
for index, line in enumerate(lines):
    if ".show_notice(" not in line and ".show_error(" not in line:
        continue
    window = "\n".join(lines[index : index + 5])
    if re.search(r"[А-Яа-яЁё]", window) and not any(
        helper in window
        for helper in (
            "localized_interface_text",
            "localized_format",
            "self.tr(",
            "this.tr(",
        )
    ):
        unlocalized.append(f"line {index + 1}: {line.strip()}")
if unlocalized:
    print("Unlocalized runtime notice/error calls:")
    print("\n".join(f"  {item}" for item in unlocalized))
    sys.exit(1)

print(
    f"i18n coverage ok: {len(pairs)} translated UI strings, "
    f"{len(kazakh)} Kazakh entries, {len(uzbek)} Uzbek entries"
)
