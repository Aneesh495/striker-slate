# Clean-Slate Reproduction Guide

Follow these steps from a fresh checkout to build, verify every mathematical and physical gate, render visuals, and launch the browser tabletop.

## Prerequisites

- Rust (`stable`, tested with `rustc` 1.80+ / Cargo)
- Python 3.10+ (`numpy`, `scipy`, `pillow` for diagram/plot rendering)
- Graphviz (`dot` executable on `PATH`)
- Node.js 20+ and TypeScript (`tsc`)

## Full Reproduction Pipeline

```bash
# 1. Verify toolchain availability
make bootstrap

# 2. Build release binary, run full workspace tests, and compile web UI
cargo build --workspace --release
cargo test --workspace --release
tsc -p web/tsconfig.json

# 3. Validate board specs, puzzles, and pre-release checks
./target/release/striker-slate doctor
./target/release/striker-slate preflight --out-dir evidence/preflight

# 4. Run full G01-G06 acceptance campaign (30,000+ oracle scenarios, 3-seed ML, calibration)
./target/release/striker-slate acceptance --out-dir evidence/acceptance_bundle

# 5. Independently verify the acceptance bundle and adversarial negative controls
./target/release/striker-slate verify --bundle evidence/acceptance_bundle --out evidence/verification_report.json
./target/release/striker-slate neg-controls --bundle evidence/acceptance_bundle --out evidence/neg_controls_report.json

# 6. Export Markdown scorecard, bundle summary, and standalone HTML report
./target/release/striker-slate inspect-bundle --bundle evidence/acceptance_bundle
./target/release/striker-slate bundle-audit --bundle evidence/acceptance_bundle --out evidence/acceptance_scorecard.md
./target/release/striker-slate export-html --bundle evidence/acceptance_bundle --out evidence/acceptance_report.html

# 7. Render diagrams, plots, and enforce documentation lint checks
python3 scripts/render_diagrams.py
python3 scripts/render_plots.py
python3 scripts/lint_docs.py
```

All outputs should report exit code `0`, `all_passed: true` in `evidence/verification_report.json`, and `all_rejected: true` across all four controls in `evidence/neg_controls_report.json`.
