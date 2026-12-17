# Bundled UI fonts

Inter 4.1 static TTFs (`Regular`, `Medium`, `SemiBold`, `Bold`) are bundled so the Cyrillic interface has the same metrics on Linux, macOS and Windows instead of depending on platform fallback fonts.

License: SIL Open Font License 1.1, see `Inter-LICENSE.txt`.

The copies in this directory are subsetted with `pyftsubset` to Latin, Cyrillic, punctuation, symbols and arrows used by the desktop UI. This keeps the release binary smaller while preserving the interface glyph coverage. Rebuild them from upstream Inter before changing the subset command; do not drop hinting, because small sidebar and settings labels rely on it.

After subsetting, typographic name IDs 16/17 are normalized to family `Inter` plus `Regular/Medium/SemiBold/Bold`. Without that metadata font databases treat `Inter Medium` and `Inter SemiBold` as unrelated families and weight-aware UI text silently falls back to Regular/Bold.
