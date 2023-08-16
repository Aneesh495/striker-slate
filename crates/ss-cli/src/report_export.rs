use std::fmt::Write;
use std::fs;
use std::path::Path;

use ss_verify::{build_evidence_index, format_acceptance_markdown_summary};

/// Exports a self-contained static HTML scorecard summarizing G01-G06 acceptance
/// results, Merkle root, and per-artifact SHA-256 checksums without external CSS/JS.
pub fn export_acceptance_html_report(bundle_dir: &Path, out_html: &Path) -> Result<(), String> {
    let idx = build_evidence_index(bundle_dir).map_err(|e| e.to_string())?;
    let md_summary = format_acceptance_markdown_summary(bundle_dir).map_err(|e| e.to_string())?;

    let mut rows_html = String::new();
    for g in &idx.gates {
        let badge = if g.passed {
            "<span class='pass'>PASS</span>"
        } else {
            "<span class='fail'>FAIL</span>"
        };
        writeln!(
            rows_html,
            "<tr><td>{}</td><td>{}</td><td>{}</td></tr>",
            escape_html(&g.gate),
            badge,
            escape_html(&g.summary)
        )
        .unwrap();
    }

    let mut files_html = String::new();
    for f in &idx.files {
        let status = if f.matches_manifest { "OK" } else { "MISMATCH" };
        writeln!(
            files_html,
            "<tr><td><code>{}</code></td><td>{}</td><td><code>{}</code></td><td>{}</td></tr>",
            escape_html(&f.relative_path),
            f.byte_len,
            escape_html(&f.sha256),
            status
        )
        .unwrap();
    }

    let html = format!(
        "<!doctype html><html lang='en'><head><meta charset='utf-8'/>\
         <title>Striker Slate Acceptance Report</title>\
         <style>body{{font-family:system-ui,sans-serif;max-width:960px;margin:24px auto;padding:0 16px;background:#101419;color:#e6edf3;}}\
         table{{width:100%;border-collapse:collapse;margin:16px 0;font-size:14px;}}\
         th,td{{border:1px solid #2b3440;padding:8px;text-align:left;}}\
         .pass{{color:#5ce098;font-weight:700;}}.fail{{color:#ff6b6b;font-weight:700;}}\
         code,pre{{background:#18202a;padding:2px 6px;border-radius:4px;font-size:12px;}}\
         pre{{padding:12px;overflow:auto;}}</style></head><body>\
         <h1>Striker Slate Verification Scorecard</h1>\
         <p>Revision: <code>{}</code> | Merkle Root: <code>{}</code> | Artifacts: <b>{}</b></p>\
         <h2>Gate Outcomes</h2>\
         <table><thead><tr><th>Gate</th><th>Status</th><th>Summary</th></tr></thead><tbody>{}</tbody></table>\
         <h2>Artifact Manifest</h2>\
         <table><thead><tr><th>File</th><th>Bytes</th><th>SHA-256</th><th>Check</th></tr></thead><tbody>{}</tbody></table>\
         <h2>Raw Markdown Summary</h2><pre>{}</pre></body></html>",
        escape_html(&idx.source_revision),
        escape_html(&idx.merkle_root_sha256),
        idx.total_files,
        rows_html,
        files_html,
        escape_html(&md_summary),
    );

    if let Some(p) = out_html.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    fs::write(out_html, html).map_err(|e| e.to_string())
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
