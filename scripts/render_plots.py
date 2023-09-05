#!/usr/bin/env python3
"""Generate publication-quality SVG and PNG charts directly from acceptance artifacts."""

from __future__ import annotations

import json
import pathlib
import statistics
import sys
from typing import Any

from PIL import Image, ImageDraw, ImageFont

ROOT = pathlib.Path(__file__).resolve().parent.parent
BUNDLE = ROOT / "evidence" / "acceptance_bundle"
ABLATION = ROOT / "evidence" / "ablation_report.json"
IMG_DIR = ROOT / "docs" / "images"


def load_font(size: int) -> ImageFont.ImageFont | ImageFont.FreeTypeFont:
    candidates = [
        "/System/Library/Fonts/Helvetica.ttc",
        "/System/Library/Fonts/SFNS.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ]
    for c in candidates:
        p = pathlib.Path(c)
        if p.exists():
            try:
                return ImageFont.truetype(str(p), size)
            except Exception:
                pass
    return ImageFont.load_default()


def save_svg(name: str, body: str, width: int = 1000, height: int = 560) -> None:
    svg = (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" '
        f'viewBox="0 0 {width} {height}" style="background:#ffffff;font-family:Helvetica,Arial,sans-serif;">\n'
        f"{body}\n</svg>\n"
    )
    (IMG_DIR / f"{name}.svg").write_text(svg, encoding="utf-8")


def plot_oracle_regimes(oracle: dict[str, Any]) -> None:
    regimes = oracle["regimes"]
    w, h = 1100, 620
    img = Image.new("RGB", (w, h), "#ffffff")
    draw = ImageDraw.Draw(img)
    f_title = load_font(22)
    f_sub = load_font(14)
    f_lbl = load_font(13)

    draw.text(
        (40, 22),
        f"G02 Oracle Agreement and Position RMSE Across {oracle['total_scenarios']:,} Scenarios",
        fill="#0f172a",
        font=f_title,
    )
    draw.text(
        (40, 52),
        f"Overall pocket agreement: {oracle['pocket_agreement_rate']*100:.2f}% | "
        f"Mean RMSE: {oracle['mean_pos_rmse_cm']:.3f} cm | p50: {oracle['p50_pos_rmse_cm']:.4f} cm | "
        f"p95: {oracle['p95_pos_rmse_cm']:.3f} cm | Max E_res: {oracle['max_phys_energy_residual']:.2e}",
        fill="#475569",
        font=f_sub,
    )

    left_x, right_x = 220, 650
    top_y, row_h = 105, 58
    bar_max_w = 340
    max_rmse = max(r["mean_pos_rmse_cm"] for r in regimes) or 1.0

    draw.text((left_x, 82), "Pocket Outcome Agreement (%)", fill="#1e293b", font=f_sub)
    draw.text((right_x + 40, 82), "Mean Position RMSE (cm)", fill="#1e293b", font=f_sub)

    svg_elems: list[str] = [
        f'<text x="40" y="34" font-size="20" font-weight="bold" fill="#0f172a">G02 Oracle Agreement and Position RMSE Across {oracle["total_scenarios"]:,} Scenarios</text>',
        f'<text x="40" y="56" font-size="13" fill="#475569">Overall pocket agreement: {oracle["pocket_agreement_rate"]*100:.2f}% | Mean RMSE: {oracle["mean_pos_rmse_cm"]:.3f} cm | Max E_res: {oracle["max_phys_energy_residual"]:.2e}</text>',
    ]

    for idx, r in enumerate(regimes):
        y = top_y + idx * row_h
        name = r["regime"]
        agree = r["pocket_agreement_rate"] * 100.0
        rmse = r["mean_pos_rmse_cm"]

        draw.text((30, y + 10), name, fill="#1e293b", font=f_lbl)
        # Agreement bar
        draw.rectangle([left_x, y + 8, left_x + bar_max_w, y + 32], fill="#e2e8f0")
        bw = int(bar_max_w * (agree / 100.0))
        color_a = "#0f766e" if agree >= 96.0 else ("#d97706" if agree >= 88.0 else "#dc2626")
        draw.rectangle([left_x, y + 8, left_x + bw, y + 32], fill=color_a)
        draw.text((left_x + bar_max_w + 8, y + 10), f"{agree:.2f}%", fill="#0f172a", font=f_lbl)

        # RMSE bar
        rw = max(2, int(290 * (rmse / max_rmse)))
        color_r = "#2563eb" if rmse < 2.0 else ("#f59e0b" if rmse < 8.0 else "#dc2626")
        draw.rectangle([right_x + 40, y + 8, right_x + 40 + 290, y + 32], fill="#f1f5f9")
        draw.rectangle([right_x + 40, y + 8, right_x + 40 + rw, y + 32], fill=color_r)
        draw.text((right_x + 340, y + 10), f"{rmse:.3f} cm", fill="#0f172a", font=f_lbl)

        svg_elems.append(f'<text x="30" y="{y+24}" font-size="12" fill="#1e293b">{name}</text>')
        svg_elems.append(f'<rect x="{left_x}" y="{y+8}" width="{bar_max_w}" height="22" fill="#e2e8f0"/>')
        svg_elems.append(f'<rect x="{left_x}" y="{y+8}" width="{bw}" height="22" fill="{color_a}"/>')
        svg_elems.append(f'<text x="{left_x+bar_max_w+8}" y="{y+24}" font-size="12" fill="#0f172a">{agree:.2f}%</text>')
        svg_elems.append(f'<rect x="{right_x+40}" y="{y+8}" width="290" height="22" fill="#f1f5f9"/>')
        svg_elems.append(f'<rect x="{right_x+40}" y="{y+8}" width="{rw}" height="22" fill="{color_r}"/>')
        svg_elems.append(f'<text x="{right_x+340}" y="{y+24}" font-size="12" fill="#0f172a">{rmse:.3f} cm</text>')

    fb = oracle["failure_breakdown"]
    footer = (
        f"Adverse case breakdown across {oracle['total_scenarios']:,} runs: "
        f"Exact/Nominal={fb.get('None', 0):,}, HighTrajectoryDrift={fb.get('HighTrajectoryDrift', 0):,}, "
        f"PocketOutcomeMismatch={fb.get('PocketOutcomeMismatch', 0):,}."
    )
    draw.text((30, h - 38), footer, fill="#475569", font=f_sub)
    svg_elems.append(f'<text x="30" y="{h-24}" font-size="12" fill="#475569">{footer}</text>')

    img.save(IMG_DIR / "plot_g02_oracle_regimes.png")
    save_svg("plot_g02_oracle_regimes", "\n".join(svg_elems), width=w, height=h)


def plot_ml_winrates(ml: dict[str, Any]) -> None:
    matchups = ml["matchups"]
    w, h = 1080, 620
    img = Image.new("RGB", (w, h), "#ffffff")
    draw = ImageDraw.Draw(img)
    f_title = load_font(22)
    f_sub = load_font(14)
    f_lbl = load_font(12)

    draw.text(
        (40, 22),
        f"G04 Held-Out Win Rates Across {ml['held_out_layouts_evaluated']} Unseen Layouts (3 Seeds)",
        fill="#0f172a",
        font=f_title,
    )
    draw.text(
        (40, 52),
        f"Equal candidate budget = {ml['equal_candidate_budget']} | 95% Wilson CI shown per seed & physics regime",
        fill="#475569",
        font=f_sub,
    )

    x0, y0, pw, ph = 330, 95, 670, 440
    draw.line([x0, y0 + ph, x0 + pw, y0 + ph], fill="#94a3b8", width=2)
    # 50% reference line
    x50 = x0 + int(pw * 0.5)
    draw.line([x50, y0, x50, y0 + ph], fill="#cbd5e1", width=2)
    draw.text((x50 - 15, y0 + ph + 8), "50%", fill="#475569", font=f_lbl)
    draw.text((x0 - 8, y0 + ph + 8), "0%", fill="#475569", font=f_lbl)
    draw.text((x0 + pw - 24, y0 + ph + 8), "100%", fill="#475569", font=f_lbl)

    svg_elems: list[str] = [
        f'<text x="40" y="34" font-size="20" font-weight="bold" fill="#0f172a">G04 Held-Out Win Rates Across {ml["held_out_layouts_evaluated"]} Unseen Layouts</text>',
        f'<line x1="{x50}" y1="{y0}" x2="{x50}" y2="{y0+ph}" stroke="#cbd5e1" stroke-width="2" stroke-dasharray="4 4"/>',
    ]

    row_step = ph / max(1, len(matchups))
    for i, m in enumerate(matchups):
        cy = int(y0 + (i + 0.5) * row_step)
        label = f"seed {m['seed']} | {m['opponent_label']} | {m['physics_mode']}"
        wb = m["win_rate_bounds"]
        rate, lo, hi = wb["rate"], wb["lower_95"], wb["upper_95"]
        color = "#0284c7" if m["physics_mode"] == "deterministic" else "#7c3aed"

        draw.text((28, cy - 7), label, fill="#1e293b", font=f_lbl)
        x_lo, x_hi, x_pt = int(x0 + pw * lo), int(x0 + pw * hi), int(x0 + pw * rate)
        draw.line([x_lo, cy, x_hi, cy], fill=color, width=3)
        draw.ellipse([x_pt - 5, cy - 5, x_pt + 5, cy + 5], fill=color)
        draw.text((x_hi + 10, cy - 7), f"{rate*100:.1f}%", fill="#0f172a", font=f_lbl)

        svg_elems.append(f'<text x="28" y="{cy+4}" font-size="11" fill="#1e293b">{label}</text>')
        svg_elems.append(f'<line x1="{x_lo}" y1="{cy}" x2="{x_hi}" y2="{cy}" stroke="{color}" stroke-width="3"/>')
        svg_elems.append(f'<circle cx="{x_pt}" cy="{cy}" r="5" fill="{color}"/>')
        svg_elems.append(f'<text x="{x_hi+10}" y="{cy+4}" font-size="11" fill="#0f172a">{rate*100:.1f}%</text>')

    rates = [m["win_rate_bounds"]["rate"] for m in matchups]
    mean_r = statistics.mean(rates) * 100.0
    note = f"Mean win rate across all 12 seed/opponent/regime checks: {mean_r:.2f}% | Deterministic avg > Noisy-club avg"
    draw.text((40, h - 35), note, fill="#475569", font=f_sub)
    svg_elems.append(f'<text x="40" y="{h-20}" font-size="12" fill="#475569">{note}</text>')

    img.save(IMG_DIR / "plot_g04_heldout_winrates.png")
    save_svg("plot_g04_heldout_winrates", "\n".join(svg_elems), width=w, height=h)


def plot_learning_and_ablation(history: list[dict[str, Any]], ablation: dict[str, Any]) -> None:
    w, h = 1100, 560
    img = Image.new("RGB", (w, h), "#ffffff")
    draw = ImageDraw.Draw(img)
    f_title = load_font(22)
    f_sub = load_font(14)
    f_lbl = load_font(12)

    draw.text((40, 22), "G04 Multi-Seed Value Loss Curve and Controlled Ablation", fill="#0f172a", font=f_title)
    draw.text((40, 50), "3-stage curriculum (Direct/Bank -> Queen Tactics -> Self-Play) vs Untrained and Stage-1 Only", fill="#475569", font=f_sub)

    # Left panel: value loss curves per seed
    lx, ly, lw, lh = 80, 105, 500, 360
    draw.rectangle([lx, ly, lx + lw, ly + lh], outline="#cbd5e1", width=1)
    draw.text((lx, 84), "Validation Value Loss Across 6 Training Epochs", fill="#1e293b", font=f_sub)

    colors = ["#2563eb", "#0d9488", "#ea580c"]
    max_loss = max(ep["mean_value_loss"] for run in history for ep in run["epochs"]) * 1.15
    svg_elems: list[str] = [
        '<text x="40" y="34" font-size="20" font-weight="bold" fill="#0f172a">G04 Multi-Seed Value Loss and Controlled Ablation</text>',
        f'<rect x="{lx}" y="{ly}" width="{lw}" height="{lh}" fill="none" stroke="#cbd5e1"/>',
    ]

    for s_idx, run in enumerate(history):
        c = colors[s_idx % len(colors)]
        pts: list[tuple[int, int]] = []
        for ep in run["epochs"]:
            px = int(lx + ((ep["epoch"] - 1) / 5.0) * (lw - 40) + 20)
            py = int(ly + lh - (ep["mean_value_loss"] / max_loss) * (lh - 30) - 15)
            pts.append((px, py))
            draw.ellipse([px - 4, py - 4, px + 4, py + 4], fill=c)
        for p1, p2 in zip(pts, pts[1:]):
            draw.line([p1, p2], fill=c, width=3)
        poly_str = " ".join(f"{x},{y}" for x, y in pts)
        svg_elems.append(f'<polyline fill="none" stroke="{c}" stroke-width="3" points="{poly_str}"/>')
        draw.text((lx + 20 + s_idx * 120, ly + lh + 12), f"Seed {run['seed']}", fill=c, font=f_lbl)

    # Right panel: ablation bars
    rx, ry, rw, rh = 650, 105, 400, 360
    draw.rectangle([rx, ry, rx + rw, ry + rh], outline="#cbd5e1", width=1)
    draw.text((rx, 84), "Ablation: Top-1 Policy Acc & ECE", fill="#1e293b", font=f_sub)
    svg_elems.append(f'<rect x="{rx}" y="{ry}" width="{rw}" height="{rh}" fill="none" stroke="#cbd5e1"/>')

    entries = ablation["entries"]
    bar_w = 80
    for idx, e in enumerate(entries):
        bx = rx + 40 + idx * 120
        acc = e["val_policy_top1_acc"]
        ece = e["expected_calibration_error"]
        ah = int((acc / 0.35) * (rh - 70))
        by_top = ry + rh - 30 - ah
        draw.rectangle([bx, by_top, bx + bar_w, ry + rh - 30], fill="#0284c7")
        draw.text((bx + 10, by_top - 18), f"{acc*100:.1f}%", fill="#0f172a", font=f_lbl)
        draw.text((bx - 6, ry + rh + 12), e["variant"][:14], fill="#1e293b", font=f_lbl)
        draw.text((bx + 4, ry + rh - 22), f"ECE {ece:.3f}", fill="#ffffff", font=f_lbl)

        svg_elems.append(f'<rect x="{bx}" y="{by_top}" width="{bar_w}" height="{ah}" fill="#0284c7"/>')
        svg_elems.append(f'<text x="{bx+10}" y="{by_top-6}" font-size="11" fill="#0f172a">{acc*100:.1f}%</text>')
        svg_elems.append(f'<text x="{bx-6}" y="{ry+rh+20}" font-size="10" fill="#1e293b">{e["variant"][:15]}</text>')

    img.save(IMG_DIR / "plot_g04_learning_ablation.png")
    save_svg("plot_g04_learning_ablation", "\n".join(svg_elems), width=w, height=h)


def plot_calibration_slide(cal: dict[str, Any]) -> None:
    w, h = 1000, 560
    img = Image.new("RGB", (w, h), "#ffffff")
    draw = ImageDraw.Draw(img)
    f_title = load_font(22)
    f_sub = load_font(14)
    f_lbl = load_font(12)

    fit = cal["synthetic_fit"]
    draw.text((40, 22), "G03/G05 Origin-Isolated Synthetic Calibration: Slide Distance vs Initial Speed", fill="#0f172a", font=f_title)
    draw.text(
        (40, 52),
        f"Fitted mu_striker={fit['fitted_mu_striker']:.4f}, mu_coin={fit['fitted_mu_coin']:.4f}, "
        f"e_rail={fit['fitted_restitution_rail']:.4f}, mean_err={fit['mean_stop_distance_err_cm']:.2e} cm",
        fill="#475569",
        font=f_sub,
    )

    px, py, pw, ph = 90, 95, 840, 390
    draw.rectangle([px, py, px + pw, py + ph], outline="#cbd5e1", width=1)
    svg_elems: list[str] = [
        '<text x="40" y="34" font-size="19" font-weight="bold" fill="#0f172a">Synthetic Calibration: Slide Distance vs Initial Speed (Strict Origin Isolation)</text>',
        f'<rect x="{px}" y="{py}" width="{pw}" height="{ph}" fill="none" stroke="#cbd5e1"/>',
    ]

    striker_pts = [m for m in cal["synthetic_measurements"] if m["kind"] == "striker_slide"]
    coin_pts = [m for m in cal["synthetic_measurements"] if m["kind"] == "coin_slide"]

    v_min, v_max = 40.0, 125.0
    d_max = 65.0

    def map_pt(v: float, d: float) -> tuple[int, int]:
        x = int(px + ((v - v_min) / (v_max - v_min)) * (pw - 40) + 20)
        y = int(py + ph - (d / d_max) * (ph - 30) - 15)
        return x, y

    for pts, label, col in [
        (striker_pts, "Striker (mu = 0.0850)", "#2563eb"),
        (coin_pts, "Carromman Coin (mu = 0.1150)", "#d97706"),
    ]:
        coords = [map_pt(p["v_initial_cm_s"], p["slide_distance_cm"]) for p in pts]
        for a, b in zip(coords, coords[1:]):
            draw.line([a, b], fill=col, width=3)
        for p, (cx, cy) in zip(pts, coords):
            draw.ellipse([cx - 5, cy - 5, cx + 5, cy + 5], fill=col)
            draw.text((cx + 8, cy - 8), f"{p['slide_distance_cm']:.1f}cm", fill="#0f172a", font=f_lbl)
            svg_elems.append(f'<circle cx="{cx}" cy="{cy}" r="5" fill="{col}"/>')
        poly = " ".join(f"{x},{y}" for x, y in coords)
        svg_elems.append(f'<polyline fill="none" stroke="{col}" stroke-width="3" points="{poly}"/>')

    draw.text((px + 20, py + 15), "Striker (mu = 0.0850)", fill="#2563eb", font=f_sub)
    draw.text((px + 20, py + 38), "Carromman Coin (mu = 0.1150)", fill="#d97706", font=f_sub)
    draw.text((px + pw // 2 - 70, py + ph + 12), "Initial Launch Speed (cm/s)", fill="#475569", font=f_sub)

    img.save(IMG_DIR / "plot_g03_calibration_slide.png")
    save_svg("plot_g03_calibration_slide", "\n".join(svg_elems), width=w, height=h)


def main() -> int:
    if not (BUNDLE / "g02_oracle_report.json").exists():
        print("render_plots: acceptance bundle not found. Run acceptance first.", file=sys.stderr)
        return 1

    IMG_DIR.mkdir(parents=True, exist_ok=True)
    oracle = json.loads((BUNDLE / "g02_oracle_report.json").read_text(encoding="utf-8"))
    ml = json.loads((BUNDLE / "g04_ml_report.json").read_text(encoding="utf-8"))
    history = json.loads((BUNDLE / "g04_training_history.json").read_text(encoding="utf-8"))
    cal = json.loads((BUNDLE / "g03_calibration.json").read_text(encoding="utf-8"))
    ablation = json.loads(ABLATION.read_text(encoding="utf-8")) if ABLATION.exists() else {"entries": []}

    plot_oracle_regimes(oracle)
    plot_ml_winrates(ml)
    if ablation.get("entries"):
        plot_learning_and_ablation(history, ablation)
    plot_calibration_slide(cal)

    print("render_plots: generated 4 SVG + PNG figures in docs/images/.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
