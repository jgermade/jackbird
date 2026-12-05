# The Deck's faces, as TTF

The default theme's own files (`theme/default/fonts/*.woff2`, the same families and versions),
unpacked to TTF because Flutter reads no woff2. Each keeps its OFL licence beside it. Made with
fontTools (`pip install fonttools brotli`), from the repository's root:

```bash
for f in theme/default/fonts/*.woff2; do python3 -c 'import sys; from fontTools.ttLib import TTFont; t = TTFont(sys.argv[1]); t.flavor = None; t.save(sys.argv[2])' "$f" "apps/flutter/fonts/$(basename "${f%.woff2}").ttf"; done
```

Archivo is variable (its weight and width as axes: `DeckText.label` sets them); the others are one
weight per file.
