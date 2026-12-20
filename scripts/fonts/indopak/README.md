# IndoPak compatibility font

Version 4 is integrated into both IndoPak reader modes. Default Uthmani stays unchanged.
It is built on SIL Lateef SemiBold (OFL, South Asian letterforms) to match Quran.com's IndoPak
look. Versions 2–3 (Noto Naskh base) stay packaged for cached clients. Status, verification,
Quran.com comparison and source discrepancies: [`docs/contracts/indopak.md`](../../../docs/contracts/indopak.md).

Run from repository root with Python 3.9+ and bun dependencies:

```sh
python3 -m venv .cache/indopak-venv
.cache/indopak-venv/bin/pip install -r scripts/fonts/indopak/requirements.txt
.cache/indopak-venv/bin/python scripts/fonts/indopak/build.py
.cache/indopak-venv/bin/python scripts/fonts/indopak/audit.py \
  --font web/static/fonts/indopak-reader-compat-v4.ttf \
  --font web/static/fonts/indopak-reader-compat-v4.woff2
.cache/indopak-venv/bin/python -m unittest discover -s scripts/fonts/indopak -p 'test_*.py'
.cache/indopak-venv/bin/python scripts/fonts/indopak/validate.py \
  --upstream .cache/fonts/indopak/Lateef-SemiBold.ttf
```

Equivalent commands when pinned Python dependencies are installed globally:
`bun run font:indopak:preview` (accepts `--preview`),
`bun run font:indopak:audit`, `bun run font:indopak:test`.

The build verifies font/license checksums and pinned dependency versions. It rejects
unresolved/conflicting mappings, absent glyphs, altered original cmaps and inventory/context
mismatches. An unapproved manifest is rejected before downloading/writing production output.
It has no Quran DB input and never hashes Quran data.

Inventory/mapping files are tracked; immutable Quran DBs are separately provisioned under
ignored `db/`. Audit/validation open SQLite `mode=ro&immutable=1`. All three PUA ranges are
inventoried. No DB, restricted font, outlines or reference layout enter this package.

`production_approved` denotes technical integration, not printed-edition provenance
or recitation approval. Lateef's letterforms resemble, but are not, Quran.com's restricted font.
E004 intrinsic positioning is scoped to its one immutable corpus context and actual browser
bidi runs; forced whole-verse shaping is not a substitute for browser position verification.

Files:
- `build.py` — deterministic font builder (supports `--preview`)
- `audit.py` — packaged font integrity and repertoire audit
- `validate.py` — upstream/DB validation (opens SQLite `mode=ro&immutable=1`)
- `test_compat.py` — unit tests for compatibility mappings and build invariants
- `upstream.json` — input pins and provenance
- `inventory.json` — complete repertoire and context counts
- `mapping.json` — symbol identities and constructions
- `outputs.json` — packaged font metadata
- `requirements.txt` — pinned build/test dependencies
- `FONTLOG.txt` — font modification log
