#!/usr/bin/env python3
"""Generate editable Graphviz (.dot) diagrams and render SVG + PNG assets."""

from __future__ import annotations

import pathlib
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
DIAG_DIR = ROOT / "docs" / "diagrams"
IMG_DIR = ROOT / "docs" / "images"

HEADER = """
  rankdir=LR;
  bgcolor="#ffffff";
  pad="0.25";
  nodesep="0.38";
  ranksep="0.55";
  fontname="Helvetica Neue,Helvetica,Arial,sans-serif";
  node [shape=box, style="rounded,filled", fillcolor="#f8fafc", color="#334155", fontname="Helvetica Neue,Helvetica,Arial,sans-serif", fontsize=11, margin="0.14,0.09"];
  edge [color="#475569", fontname="Helvetica Neue,Helvetica,Arial,sans-serif", fontsize=9.5, arrowsize=0.8];
"""

HEADER_TB = HEADER.replace("rankdir=LR;", "rankdir=TB;")

DIAGRAMS: dict[str, str] = {
    "system_architecture": f"""digraph SystemArchitecture {{
{HEADER_TB}
  subgraph cluster_core {{
    label="Deterministic Simulation Core";
    color="#94a3b8"; style="dashed";
    math [label="ss-math\\nQ28.35 Fixed, CORDIC, ChaCha8, Stats", fillcolor="#eef2ff"];
    rules [label="ss-rules\\nBoardSpec, ICF FSM, CSN, Puzzles", fillcolor="#eef2ff"];
    physics [label="ss-physics\\nSwept TOI, PGS Passivity, Spin", fillcolor="#eef2ff"];
  }}
  subgraph cluster_research {{
    label="Oracle, Calibration & Decision Layers";
    color="#94a3b8"; style="dashed";
    oracle [label="ss-oracle\\nClosed-Form & RK4 Reference", fillcolor="#ecfeff"];
    calibrate [label="ss-calibrate\\nOrigin Isolation & DLT Fit", fillcolor="#ecfeff"];
    search [label="ss-search\\nCandidates, CRN CEM, Endgame DP", fillcolor="#f0fdf4"];
    learn [label="ss-learn\\nDeepSets Value/Success Critic", fillcolor="#f0fdf4"];
  }}
  subgraph cluster_delivery {{
    label="Verification, Network & UI";
    color="#94a3b8"; style="dashed";
    verify [label="ss-verify\\nG01-G06 Campaign & Neg Controls", fillcolor="#fff7ed"];
    net [label="ss-net\\nHTTP/WS Rooms & Append Journal", fillcolor="#fff7ed"];
    cli [label="ss-cli\\nstriker-slate Binary", fillcolor="#fef2f2"];
    web [label="web/\\nTypeScript Canvas & Coach UI", fillcolor="#fef2f2"];
  }}
  math -> rules;
  math -> physics;
  rules -> physics;
  physics -> oracle;
  physics -> calibrate;
  physics -> search;
  rules -> search;
  search -> learn;
  learn -> search [style=dashed, label="heuristic priors"];
  oracle -> verify;
  calibrate -> verify;
  learn -> verify;
  search -> verify;
  rules -> net;
  physics -> net;
  search -> net;
  verify -> cli;
  net -> cli;
  net -> web [label="HTTP JSON + WS"];
}}""",

    "fixed_point_determinism": f"""digraph FixedPointDeterminism {{
{HEADER}
  input [label="JSON / f64 ShotIntent\\nfrom_f64_checked", fillcolor="#eef2ff"];
  q28 [label="Q28.35 Signed Fixed\\n1 raw = 2^-35 cm (~2.91e-11)", fillcolor="#ecfeff"];
  cordic [label="60-Iteration Integer CORDIC\\nsin / cos / atan2 / sqrt", fillcolor="#ecfeff"];
  step [label="State & Impulse Updates\\ni128 Multiply/Divide Round", fillcolor="#f0fdf4"];
  hash [label="Canonical Serialization\\nFNV-1a Step + SHA-256 Digest", fillcolor="#fff7ed"];
  cross [label="Bit-Identical Replay\\nx86_64 == arm64", fillcolor="#fef2f2"];
  input -> q28 -> cordic -> step -> hash -> cross;
}}""",

    "pgs_passivity_step": f"""digraph PgsPassivityStep {{
{HEADER_TB}
  start [label="Active Moving Bodies\\n(vx, vy, omega)", fillcolor="#eef2ff"];
  toi [label="Swept Disk-Disk & Disk-Wall TOI\\nSpatial Grid Broadphase", fillcolor="#ecfeff"];
  cluster [label="Build Contact Cluster\\n20-micron Touch Tolerance", fillcolor="#ecfeff"];
  pgs [label="Projected Gauss-Seidel Iterations\\nNormal Restitution + Coulomb Friction", fillcolor="#f0fdf4"];
  passivity [label="Thermodynamic Passivity Check\\nScale Post-Impulse Velocities if dKE > 0", fillcolor="#fff7ed"];
  friction [label="Powdered Surface Deceleration\\nStriker & Coin Kinetic-to-Static Stop", fillcolor="#f0fdf4"];
  pockets [label="Pocket Lip & Bevel Drop Test\\n4.45 cm ICF Pocket Threshold", fillcolor="#fef2f2"];
  start -> toi -> cluster -> pgs -> passivity -> friction -> pockets;
  pockets -> start [label="substep while KE > 0", style=dashed];
}}""",

    "icf_turn_fsm": f"""digraph IcfTurnFsm {{
{HEADER_TB}
  break [label="Board Opening\\nUp to 3 Break Attempts", fillcolor="#eef2ff"];
  moon [label="Validate Placement\\nICF Rejects Moon-Cut Obstruction", fillcolor="#ecfeff"];
  shot [label="Simulate Deterministic Shot", fillcolor="#f0fdf4"];
  foul [label="Striker Pocketed\\nRecord Due Piece + Return Own Coin", fillcolor="#fef2f2"];
  queen [label="Queen Pocketed\\nEnter PendingCover State", fillcolor="#fff7ed"];
  cover_ok [label="Immediate Cover Made\\nAward Queen (+3) if Score < 22", fillcolor="#f0fdf4"];
  cover_fail [label="Cover Missed or Foul\\nReturn Queen to Center Circle", fillcolor="#fef2f2"];
  continue [label="Own Coin Pocketed\\nSame Seat Retains Turn", fillcolor="#ecfeff"];
  rotate [label="Pass Turn\\nRight-Hand Counter-Clockwise Seat", fillcolor="#eef2ff"];
  break -> moon -> shot;
  shot -> foul [label="striker dropped"];
  shot -> queen [label="queen dropped"];
  shot -> continue [label="own coin dropped"];
  shot -> rotate [label="no drop / opp only"];
  queen -> cover_ok [label="own coin in same or next shot"];
  queen -> cover_fail [label="no valid cover"];
  foul -> rotate;
  cover_ok -> continue;
  cover_fail -> rotate;
}}""",

    "doubles_rotation_order": f"""digraph DoublesRotationOrder {{
{HEADER}
  s0 [label="Seat 0: Team A1\\n(South Baseline)", fillcolor="#eef2ff"];
  s1 [label="Seat 1: Team B1\\n(East Baseline)", fillcolor="#fff7ed"];
  s2 [label="Seat 2: Team A2\\n(North Baseline)", fillcolor="#eef2ff"];
  s3 [label="Seat 3: Team B2\\n(West Baseline)", fillcolor="#fff7ed"];
  s0 -> s1 [label="counter-clockwise"];
  s1 -> s2 [label="counter-clockwise"];
  s2 -> s3 [label="counter-clockwise"];
  s3 -> s0 [label="counter-clockwise"];
  s0 -> s2 [dir=both, style=dashed, label="Team A Partners"];
  s1 -> s3 [dir=both, style=dashed, label="Team B Partners"];
}}""",

    "search_crn_pipeline": f"""digraph SearchCrnPipeline {{
{HEADER}
  board [label="MatchState\\nLegal Baseline & Active Team", fillcolor="#eef2ff"];
  gen [label="Candidate Generator\\nDirect, Follow, Cut, Rail Bank, Carom", fillcolor="#ecfeff"];
  dp [label="Endgame Transition\\nExact Depth-2 Solver if <= 5 Pieces", fillcolor="#f0fdf4"];
  crn [label="Common Random Numbers (CRN)\\nShared Noise Draws Across Candidates", fillcolor="#fff7ed"];
  cem [label="Cross-Entropy Refinement\\nSequential Halving Budget", fillcolor="#f0fdf4"];
  best [label="Robust Selected ShotIntent\\nUtility + Foul Margin", fillcolor="#fef2f2"];
  board -> gen -> crn -> cem -> best;
  board -> dp [label="endgame branch"];
  dp -> best;
}}""",

    "deepsets_critic_arch": f"""digraph DeepSetsCriticArch {{
{HEADER}
  pieces [label="Up to 19 Piece Tokens\\n(x, y, dist_pocket, on_board, color)", fillcolor="#eef2ff"];
  encoder [label="Shared MLP Token Encoder\\nLayerNorm + SiLU", fillcolor="#ecfeff"];
  pool [label="Permutation-Invariant Pooling\\nMean + Max + Cross-Attention", fillcolor="#f0fdf4"];
  ctx [label="Match Context Features\\nTurn, Queen State, Scores, Fouls", fillcolor="#fff7ed"];
  heads [label="Dual Heads\\nState Value (-1..1) & Success Prob", fillcolor="#fef2f2"];
  pieces -> encoder -> pool -> heads;
  ctx -> pool;
  ctx -> heads;
}}""",

    "frozen_split_leakage": f"""digraph FrozenSplitLeakage {{
{HEADER}
  corpus [label="Procedural Board Layouts\\n(Opening, Midgame, Queen, Endgame)", fillcolor="#eef2ff"];
  hash [label="Canonical State Hash + Bucket\\nDeduplicate Symmetries", fillcolor="#ecfeff"];
  train [label="Frozen Train Split\\nMulti-Seed PPO/TD-Lambda", fillcolor="#f0fdf4"];
  val [label="Frozen Validation Split\\nEarly Stopping & Ablations", fillcolor="#fff7ed"];
  test [label="Frozen Held-Out Split\\nStrict Zero-Overlap G04 Eval", fillcolor="#fef2f2"];
  audit [label="Cross-Split Overlap Assert\\n0 Shared Hashes Verified", fillcolor="#f0fdf4"];
  corpus -> hash;
  hash -> train;
  hash -> val;
  hash -> test;
  train -> audit;
  val -> audit;
  test -> audit;
}}""",

    "calibration_origin_isolation": f"""digraph CalibrationOriginIsolation {{
{HEADER_TB}
  synth [label="MeasurementOrigin::Synthetic\\nRendered Calibration Clips", fillcolor="#ecfeff"];
  real [label="MeasurementOrigin::RealPhysicalTrial\\nLocked Optional Field Import", fillcolor="#fff7ed"];
  homog [label="Homography Calibration\\nRANSAC DLT + Corner Targets", fillcolor="#f0fdf4"];
  track [label="Savitzky-Golay Filter\\nStop Distance & Deceleration", fillcolor="#f0fdf4"];
  fit [label="Grid Search + Huber Fit\\nPowdered Friction & Rail Restitution", fillcolor="#eef2ff"];
  gate [label="G05 Zero-Future-Info Check\\nStrict Origin Isolation Verified", fillcolor="#fef2f2"];
  synth -> homog -> track -> fit -> gate;
  real -> gate [style=dashed, label="never mixed silently"];
}}""",

    "multiplayer_ws_journal": f"""digraph MultiplayerWsJournal {{
{HEADER}
  client [label="Browser UI / API Client\\nseq_id + Room Auth Token", fillcolor="#eef2ff"];
  rate [label="Sliding-Window Rate Limiter\\n+ Idempotency Cache", fillcolor="#ecfeff"];
  room [label="Authoritative Room State\\nss-rules + ss-physics", fillcolor="#f0fdf4"];
  journal [label="Append-Only Frame Journal\\nCRC + Truncated-Tail Recovery", fillcolor="#fff7ed"];
  ws [label="WebSocket / Poll Broadcast\\n+ Delayed Spectator Feed", fillcolor="#fef2f2"];
  client -> rate -> room -> journal;
  room -> ws -> client;
}}""",

    "acceptance_gate_dag": f"""digraph AcceptanceGateDag {{
{HEADER_TB}
  g01 [label="G01: ICF Rules & CSN\\n19-Piece Rack, Queen Cover, Replay Hash", fillcolor="#eef2ff"];
  g02 [label="G02: 30,000+ Physics Oracles\\nAnalytic + RK4 Substep Error Check", fillcolor="#ecfeff"];
  g03 [label="G03: Headless Match & Tournament\\nDue Faults + Multi-Seat Integrity", fillcolor="#f0fdf4"];
  g04 [label="G04: 3-Seed ML Training & Eval\\nHeld-Out 200+ Layouts vs Random & Heuristic", fillcolor="#f0fdf4"];
  g05 [label="G05: Calibration & Origin Audit\\nZero-Future-Info Stop-Distance Fit", fillcolor="#fff7ed"];
  g06 [label="G06: Merkle Evidence Index\\nSHA-256 Manifest + Verifier Check", fillcolor="#fef2f2"];
  g01 -> g06;
  g02 -> g06;
  g03 -> g06;
  g04 -> g06;
  g05 -> g06;
}}""",

    "negative_control_rejection": f"""digraph NegativeControlRejection {{
{HEADER}
  valid [label="Verified Acceptance Bundle\\nmanifest.json SHA-256 Valid", fillcolor="#f0fdf4"];
  tamper [label="4 Semantic Tampering Attacks\\n1: Fake Queen Claim\\n2: Future Noise Peek\\n3: Invalid Rail Bank Path\\n4: Altered Pocket Drop Threshold", fillcolor="#fef2f2"];
  rehash [label="Recompute All manifest.json\\nSHA-256 Digests (Naive Bypass)", fillcolor="#fff7ed"];
  verifier [label="ss-verify Semantic Auditor\\nRe-executes Physics, Rules & Leakage Rules", fillcolor="#ecfeff"];
  reject [label="4 / 4 Rejected\\nCryptographic Digests Alone Insufficient", fillcolor="#eef2ff"];
  valid -> tamper -> rehash -> verifier -> reject;
}}""",

    "csn_replay_pipeline": f"""digraph CsnReplayPipeline {{
{HEADER}
  intent [label="Authoritative ShotIntent\\nbase_x, angle, speed, claim_queen", fillcolor="#eef2ff"];
  csn [label="Carrom Shot Notation (CSN)\\nReadable Text + Turn Metadata", fillcolor="#ecfeff"];
  quant [label="Frame Quantization\\n0.01 mm Replay Scrubbing Stream", fillcolor="#f0fdf4"];
  verify [label="Deterministic Re-simulation\\nCheck Final Board SHA-256", fillcolor="#fff7ed"];
  ui [label="Web Replay Inspector\\nScrubbable Canvas & Foul Log", fillcolor="#fef2f2"];
  intent -> csn -> verify;
  intent -> quant -> ui;
  verify -> ui;
}}""",

    "pocket_jaw_bevel": f"""digraph PocketJawBevel {{
{HEADER_TB}
  approach [label="Coin Center Within Pocket Quadrant\\nx, y near +/-34.40 cm", fillcolor="#eef2ff"];
  fillet [label="Corner Jaw Fillet Geometry\\n2.60 cm Inner Corner Fillet", fillcolor="#ecfeff"];
  drop [label="Pocket Capture Check\\nRadius < 2.225 cm and Speed < Lip Cap", fillcolor="#f0fdf4"];
  lip [label="High-Speed Grazing Shot\\nBevel Deflection & Velocity Bounce", fillcolor="#fff7ed"];
  potted [label="Piece Marked Pocketed\\nTriggered Rule FSM Update", fillcolor="#fef2f2"];
  live [label="Piece Stays On Board\\nUpdated Spin & Trajectory", fillcolor="#eef2ff"];
  approach -> fillet -> drop;
  drop -> potted [label="captured"];
  drop -> lip [label="rim grazing"];
  lip -> live;
}}""",
}


def main() -> int:
    dot_bin = shutil.which("dot")
    if not dot_bin:
        print("render_diagrams: graphviz `dot` not found on PATH", file=sys.stderr)
        return 1

    DIAG_DIR.mkdir(parents=True, exist_ok=True)
    IMG_DIR.mkdir(parents=True, exist_ok=True)

    for name, src in DIAGRAMS.items():
        dot_path = DIAG_DIR / f"{name}.dot"
        svg_path = IMG_DIR / f"{name}.svg"
        png_path = IMG_DIR / f"{name}.png"
        dot_path.write_text(src.strip() + "\n", encoding="utf-8")
        subprocess.run([dot_bin, "-Tsvg", str(dot_path), "-o", str(svg_path)], check=True)
        subprocess.run([dot_bin, "-Tpng", "-Gdpi=160", str(dot_path), "-o", str(png_path)], check=True)

    print(f"render_diagrams: rendered {len(DIAGRAMS)} diagrams to SVG and PNG.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
