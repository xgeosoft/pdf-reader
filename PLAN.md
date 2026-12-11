# HopeDF — Project Plan

**HopeDF**: a PDF reader for Ubuntu, written in Rust.
Target environment: Ubuntu 24.04 LTS (x86_64 first; arm64 best-effort). Toolchain: Rust stable (1.100 available), Cargo workspace.

## 0. Confirmed decisions

| Decision | Choice | Rationale |
|---|---|---|
| GUI toolkit | **egui / eframe** | Pure Rust, zero system deps, fastest path to a solid viewer; pages rendered as textures |
| PDF engine | **PDFium via `pdfium-render`** | Chromium-grade fidelity, text extraction with coordinates (search/highlight later), MIT/Apache license, prebuilt Linux binaries |
| v1.0 scope | **Reader only** | Open, render, zoom, navigate, search, outline, dark mode, `.deb`. Annotations/encryption deferred to v1.x |

## 1. Vision & non-goals

**Vision**: a fast, keyboard-driven, no-frills PDF reader that feels native on Ubuntu/GNOME and never crashes on malformed files.

**Non-goals for v1.0** (YAGNI): editing, form filling, annotations, DRM, cloud sync, Windows/macOS (architecture keeps the door open).

## 2. Architecture

Single crate at first (KISS), with strict module boundaries mirroring hexagonal layout. Split into a Cargo workspace only if/when a library consumer appears.

```text
hopedf/
├── src/
│   ├── main.rs              # entry point: arg parsing, logging init, launch eframe app
│   ├── config.rs            # XDG config/state paths, load/save (toml)
│   ├── domain/              # pure logic, no I/O, fully unit-testable
│   │   ├── document.rs      # DocumentMeta, page count, outline tree model
│   │   ├── navigation.rs    # page index math, zoom levels, scroll position
│   │   └── search.rs        # query normalization, match model (page + quad rects)
│   ├── services/            # use-cases orchestrating domain + infrastructure
│   │   ├── library.rs       # open/close documents, recent files list
│   │   ├── renderer.rs      # page -> RGBA bitmap service (background threads)
│   │   └── indexer.rs       # lazy per-page text extraction + search index
│   ├── infrastructure/      # all I/O and FFI lives here
│   │   ├── pdfium.rs        # safe wrapper around pdfium-render (unsafe isolated)
│   │   └── persistence.rs   # config/state files under XDG dirs
│   └── ui/                  # egui widgets only; no PDF logic
│       ├── app.rs           # top-level state machine, keyboard/mouse handling
│       ├── viewer.rs        # page canvas, zoom, scroll modes
│       ├── sidebar.rs       # outline/bookmarks, search results, thumbnails (later)
│       └── theme.rs         # light/dark palettes
├── tests/
│   ├── unit/                # domain logic (navigation math, search normalization)
│   ├── integration/         # open fixture PDFs headless: page count, text extraction
│   └── fixtures/            # small committed PDFs (valid, encrypted-lite, malformed)
├── Cargo.toml               # deps pinned via `cargo add` at M0; [profile.release] lto
├── deny.toml                # cargo-deny policy
├── .github/workflows/ci.yml
└── README.md
```

**Dependency rules** (enforced by review, later by `cargo public-api`/custom test):
`ui → services → domain ← infrastructure`. Domain never imports egui, pdfium, or std::fs. Infrastructure implements traits defined in services where it aids testing.

## 3. Key dependencies (verify exact versions at M0 with `cargo add`, never guess APIs)

| Crate | Role |
|---|---|
| `eframe` / `egui` | GUI + immediate-mode rendering |
| `pdfium-render` | PDFium bindings: rasterize pages, extract text w/ quads, outline |
| `image` | bitmap handling between renderer and egui textures |
| `clap` (derive) | CLI: `hopedf [file.pdf] [--page N]` |
| `serde` + `toml` | config & persisted state |
| `logging` via `tracing` + `tracing-subscriber` | structured logs to file (`~/.local/share/hopedf/logs/`) — **no `println!` in production paths** |
| dev: `cargo-audit`, `cargo-deny`, `clippy`, `rustfmt`, `criterion` (bench render pipeline later) | quality gates |

PDFium binary strategy: use `pdfium-render`'s prebuilt/bundled PDFium for linux-x86_64; document fallback to system-provided library if packaging requires it. **Decision checkpoint at M1**: confirm which feature set the crate exposes on Ubuntu 24.04 before writing the viewer.

## 4. Feature spec — v1.0 (MVP)

1. **Open**: CLI arg, `Ctrl+O` file dialog, recent files menu (last 10, XDG state).
2. **Render**: continuous vertical scroll + single-page mode; zoom 25%–800%, fit-width / fit-page presets; rotation per document.
3. **Navigate**: `PgUp/PgDn`, arrows, `Home/End`, `G` go-to-page, page counter editable, outline sidebar when present.
4. **Search** (`Ctrl+F`): case/diacritic-insensitive normalized query; results list with page jumps; highlight matched quads on the visible page (pdfium text extraction gives coordinates).
5. **Theme**: light/dark following system preference override; night-shift invert option (cheap win, later if time permits).
6. **State persistence**: window geometry, last page per document (keyed by path hash), zoom mode, theme — all under XDG (`~/.config/hopedf/`, `~/.local/share/hopedf/`).
7. **Robustness**: malformed PDF → error dialog + log, never panic; encrypted PDFs → clear "not supported in v1.0" message (graceful, not a crash).

## 5. Performance design

- Page rasterization on a bounded thread pool (`std::thread` + mpsc channels first; `rayon` only if profiling demands).
- LRU cache of rendered page bitmaps as egui textures (~20 pages max, evict by memory budget).
- Lazy text extraction: extract page text on first search/open, cache per document in memory.
- Budget: open a 500-page text PDF < 2 s to first paint; scroll stays ≥ 30 fps on x86_64. Measured with a simple bench script at M2 (evidence over vibes).

## 6. Quality gates (every commit)

- `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test` — all green before "done".
- Tests: domain unit tests (navigation math, query normalization), integration tests opening fixture PDFs headless (page count, extracted text contains known string, malformed file returns typed error not panic).
- Bug policy: failing test first → root cause → fix + full suite green. No silent `unwrap()` on I/O or FFI paths; typed errors (`thiserror`) at boundaries.

## 7. Security review checklist (per milestone, auditor mindset)

1. **Untrusted input**: every PDF is hostile. PDFium has a real CVE history → pin/track updates, run `cargo audit` in CI, keep the FFI surface minimal inside `infrastructure/pdfium.rs` (the only module allowed `unsafe`).
2. **No secrets** anywhere; config files contain no credentials (v1.0 has none by design).
3. **DoS via file**: guard against decompression bombs / gigantic pages — cap rendered bitmap dimensions, timeout-aware render requests.
4. **Dependencies**: `cargo-deny` (licenses, advisories, bans) in CI; license check: PDFium is BSD-style → compatible with MIT project.
5. **Future hardening (post-v1.0)**: out-of-process renderer sandbox, `cargo-fuzz` harness on the pdfium wrapper boundary.

## 8. Packaging & delivery

- **M3**: `.deb` via `cargo-deb` (Ubuntu 24.04 target), desktop file + icon (XDG standards), CI builds it on every tag.
- Later: Flatpak (needs PDFium bundling strategy — investigate at v1.x), AppImage as fallback.
- Git: Conventional Commits (`feat:`, `fix:`, `refactor:`, `test:`, `docs:`, `chore:`), atomic commits per milestone task; tag releases `v0.1.0`…

## 9. Milestones & acceptance criteria

| # | Milestone | Acceptance (evidence required) |
|---|---|---|
| M0 | Scaffold: crate, module tree, CI green, logging, config paths | `cargo clippy -D warnings` + `cargo test` pass in CI on ubuntu-latest |
| M1 | Viewer core: open, render pages, scroll, zoom, navigate | Screenshot/video of 500-page PDF scrolling ≥ 30 fps; malformed fixture shows error dialog |
| M2 | Search + outline sidebar + theme + state persistence | Integration test: search finds known string in fixture; app restores last page after restart |
| M3 | Packaging: `.deb`, desktop entry, icon, release workflow | `sudo dpkg -i hopedf_*.deb` launches from GNOME menu on clean Ubuntu 24.04 VM |
| M4 | Polish & security pass: perf bench, audit report, README, v1.0 tag | Bench numbers recorded; `cargo audit`/`deny` clean; code-review verdict documented |

## 10. Risks & open questions

- **pdfium-render on Linux**: prebuilt binary availability for x86_64 must be verified at M0/M1 — fallback: build PDFium from source in CI or use system lib. *Checkpoint before M1.*
- **egui text/search UX**: quad highlighting needs care with rotated/clipped pages; keep v1.0 highlight simple (rect overlay), refine later.
- **arm64 support**: deferred unless user needs it; PDFium prebuilds for aarch64 Linux to be confirmed.
- **Scope creep**: annotations/forms stay out until v1.0 ships.

## 11. Review workflow (per dev-code-review)

Each milestone ends with: read the diff → classify findings (blocker/major/minor/nit) with file:line + fix → check tests/error handling/input validation → verdict (approve / changes requested) + top-3 risks recorded in `docs/reviews/M<n>.md`.
