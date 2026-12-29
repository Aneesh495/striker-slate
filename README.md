# Striker Slate

Deterministic continuous-contact Carrom simulation engine, Indian Carrom Federation (ICF) tournament adjudicator, noise-aware shot planner, self-play critic trainer, and full-stack browser tabletop arena.

![Striker Slate Browser Tabletop Arena](docs/images/ui_tabletop_arena.png)

## Key Capabilities

- **Bit-Identical Fixed-Point Physics (`ss-math`, `ss-physics`)**: Simulates swept disk-disk and disk-wall continuous collision detection (`TOI`) using signed `Q28.35` fixed-point coordinates (`2^-35 cm` quantum) and 60-iteration integer CORDIC trigonometry. Multi-disk clusters solve simultaneously through Projected Gauss-Seidel (PGS) restitution and Coulomb friction with explicit thermodynamic passivity clamping (`dKE <= 0`).
- **Official ICF Adjudication (`ss-rules`)**: Enforces exact competition board specifications (`74.00 cm` surface, `4.45 cm` pockets, `3.10 cm` carrommen, `4.10 cm` / `15.0 g` striker), moon-cut obstruction rejection, `3` break attempts, Queen pocket + pending cover resolution (`+3` pts below the `22`-pt cap), `29`-pt / `8`-board match rules, due coin return, and right-hand counter-clockwise doubles rotation alongside labeled casual profiles (`is_competition_official = false`).
- **Noise-Aware Search and DeepSets Critic (`ss-search`, `ss-learn`)**: Enumerates direct cuts, two-rail banks, and two-coin caroms evaluated with Common Random Numbers (CRN) motor dispersion, switching to exact depth-2 endgame planning at `<= 5` pieces remaining. Pairs search with a permutation-invariant DeepSets critic trained over hash-disjoint frozen splits.
- **Oracle Validation, Origin-Isolated Calibration, and Semantic Audits (`ss-oracle`, `ss-calibrate`, `ss-verify`)**: Benchmarks physics against `30,000` analytical and RK4 scenarios, separates `Synthetic` from `RealPhysicalTrial` calibration measurements, and audits verification bundles semantically against four tamper controls whose SHA-256 hashes are deliberately recomputed.
- **Authoritative Tabletop Server and TypeScript Arena (`ss-net`, `web/`)**: Serves all 5 play modes (`local-hot-seat` singles & doubles, `private-online-pvp`, `solo-pve`, `training-puzzle`, `bot-vs-bot`) over HTTP/WebSocket with idempotent `seq` deduplication, crash-safe CRC journals, tactical coach analysis, and live Carrom Shot Notation (CSN) replay inspection.

## Browser-native doubles arena

The Pages build in `web/browser/` compiles the original `ss-math`, `ss-physics` and `ss-rules` crates into WebAssembly. It supports local four-seat ICF doubles, native striker placement, deterministic strokes, rule adjudication and downloadable shot receipts. It is separate from the full network-enabled tabletop service; AI, rooms and tournament verification are not exposed. Build with `sh web/browser/build.sh` after installing Rust's `wasm32-unknown-unknown` target and wasm-bindgen CLI 0.2.105, then serve `web/browser/site/` with any static HTTP server.

## System Architecture

![Striker Slate Layered System Architecture](docs/images/system_architecture.svg)

See [docs/architecture.md](docs/architecture.md), [docs/rules-matrix.md](docs/rules-matrix.md), and the 13 architectural decision records under [docs/adr/](docs/adr/ADR-001.md) for boundary contracts and rationale.

## Quickstart

```bash
# Build release binary and run full test suite
cargo build --workspace --release
cargo test --workspace --release

# Compile TypeScript web bundle
tsc -p web/tsconfig.json

# Verify board specifications and launch interactive tabletop server
./target/release/striker-slate doctor
./target/release/striker-slate serve --host 127.0.0.1 --port 8788 --web-dir web
```

Open `http://127.0.0.1:8788/` in any modern browser. You can play directly via mouse drag along the baseline, touch input, keyboard (`A`/`D` slide, `Q`/`E` angle, `W`/`S` speed, `Enter`/`Space` shoot), or inspect bot hints and CSN turn telemetry.

![Tactical Coach and CSN Replay Inspector](docs/images/ui_coach_and_csn.png)

## Verification Summary and Honest Results

Running the standalone verification pipeline (`striker-slate acceptance`, `verify`, and `neg-controls`):

- **Workspace Tests**: `128 / 128` unit and integration tests passed in release mode across `9` crates (`0` failed).
- **G01 ICF Rules and CSN**: `5` mode replays (singles/doubles ICF and casual variants) and `6` puzzle packs verified deterministically.
- **G02 30,000-Scenario Physics vs Oracle**: `95.41%` overall pocket outcome agreement (`100.00%` on `head-on-two-body` and `pocket-jaw-grazing`; `0.0470 cm` median RMSE; `max_E_res = 3.34e-6`). Dense cascading breaks (`full-break-rack`, `78.72%` pocket agreement, `14.52 cm` mean RMSE) show expected Lyapunov sensitivity across multi-contact impulse ordering differences relative to fixed-step RK4.

![G02 Oracle Agreement Across Regimes](docs/images/plot_g02_oracle_regimes.png)

- **G04 3-Seed DeepSets Evaluation (`200` Held-Out Layouts)**: `63.5%` / `62.5%` / `61.3%` deterministic held-out win rate across seeds `101`, `202`, `303`, dropping honestly to `53.3%` (`58.3%` combined mean across all 12 seed/regime checks) under `noisy-club` execution dispersion where 1-ply value approximations concede edge to explicit multi-sample Monte Carlo search (`36` adverse losses retained in `g04_ml_report.json`).

![G04 Held-Out Win Rates Across Seeds](docs/images/plot_g04_heldout_winrates.png)

- **G03/G05 Calibration & Negative Controls**: Synthetic slide calibration recovers `mu_striker = 0.0850`, `mu_coin = 0.1150`, and `e_rail = 0.8400` (`4.16e-5 cm` mean stop-distance error) with zero implicit mixing (`physical_fit = null`). All `4 / 4` re-hashed semantic tampering cases (`AlteredQueenClaim`, `HiddenFutureAimNoise`, `InvalidBankReflectionPath`, `AlteredPocketCollision`) are rejected by `neg-controls`.
- **Browser & API E2E**: Live `striker-slate serve` verified across `6` game room types, idempotent shot retry (`deduplicated = true`), CSN analysis, and Playwright Chromium UI interactions with `0` console/page/HTTP errors.

Full empirical tables, ablation scores, and throughput benchmarks are documented in [docs/results.md](docs/results.md).

## CLI Command Reference

Run `./target/release/striker-slate --help` or any subcommand directly:

- `doctor` / `preflight`: Validate ICF geometry, surface friction profiles, puzzles, and git metadata.
- `oracle-check` / `train` / `tournament` / `calibrate`: Run standalone sub-campaigns for physics, ML, bot leagues, or calibration.
- `acceptance` / `verify` / `neg-controls`: Execute the G01-G06 evidence bundle campaign, audit it semantically, and confirm tamper rejection.
- `inspect-bundle` / `bundle-audit` / `export-html`: Generate Merkle root verification summaries, markdown scorecards, and standalone HTML reports.
- `play` / `puzzle` / `ablation` / `fuzz` / `bench` / `match-sim` / `swiss-tourney`: Run headless simulations, ablations, stress fuzzers, and throughput benchmarks.
- `replay-inspect` / `export-csn` / `coach` / `serve`: Inspect or convert replays to CSN, run single-board Tactical Coach ranking, or launch the HTTP/WS arena.

## Documentation Index

- Architecture & Data Contracts: [docs/architecture.md](docs/architecture.md), [docs/data-contracts.md](docs/data-contracts.md), [docs/rules-matrix.md](docs/rules-matrix.md)
- Decision Records (`ADR-001` .. `ADR-013`): [docs/adr/](docs/adr/ADR-001.md)
- Source-Linked Walkthroughs:
  - [Break Physics and PGS Passivity](docs/walkthroughs/break-physics-and-passivity.md)
  - [Queen Cover and Foul State Machine](docs/walkthroughs/queen-cover-and-fouls.md)
  - [Noise-Aware Search and CRN](docs/walkthroughs/noise-aware-search-and-crn.md)
  - [Replay Verification and Negative Controls](docs/walkthroughs/replay-verification-and-neg-controls.md)
- Experiments, Operations & Reproduction: [docs/experiment-plan.md](docs/experiment-plan.md), [docs/results.md](docs/results.md), [docs/runbook.md](docs/runbook.md), [docs/reproduction.md](docs/reproduction.md)

## Known Limitations

- Multi-coin dense rack breaks amplify sub-micron collision resolution differences between event-driven PGS impulses and tiny-dt RK4 time stepping (`full-break-rack` mean RMSE `14.52 cm`).
- No physical overhead camera dataset is bundled in-repo; all calibration metrics (`g03_calibration.json`) derive exclusively from synthetic trials until an operator attaches real trial logs.
- Shallow 1-ply neural value scoring trails multi-rollout Monte Carlo search under high club motor noise on tight clusters.

## License

Released under the [MIT License](LICENSE).
