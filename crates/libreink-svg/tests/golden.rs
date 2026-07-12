//! Golden-image tests: fixture SVG → strokes/text runs → a half-scale
//! grayscale snapshot → byte-compared against a checked-in PNG.
//!
//! The geometry tests (tests/geometry.rs) prove structural invariants;
//! these prove the *pixels* — glyph shapes, hatching, stroke weight —
//! don't drift when the renderer changes.
//!
//! On mismatch the actual image is written next to the golden as
//! `<name>.actual.png` for eyeballing. To accept new goldens after an
//! intentional change:  LIBREINK_BLESS=1 cargo test -p libreink-svg
//!
//! Determinism: everything in the pipeline is pure Rust with embedded
//! fonts (Hershey tables, fontdue over vendored TTFs), so the output is
//! identical across hosts. If a rasterizer bump changes coverage, the
//! test fails and the diff is a deliberate bless.

use libreink_core::png;
use libreink_page::Page;
use libreink_svg::{parse, PiFont};
use std::path::PathBuf;

const FIXTURES: &[(&str, PiFont, &str)] = &[
    (
        "math-sans",
        PiFont::Sans,
        r#"<svg viewBox="0 0 1404 1872">
            <text x="120" y="300" font-size="40">loss ≈ E + a·N^−α + b·D^−β</text>
            <text x="120" y="420" font-size="40">∫ f(x) dx,  Δx → 0,  π ≠ τ</text>
            <text x="120" y="540" font-size="40">\sqrt{2} \le \sum_{i} x_i</text>
        </svg>"#,
    ),
    (
        "script-note",
        PiFont::Script,
        r#"<svg viewBox="0 0 1404 1872">
            <text x="150" y="400" font-size="46">looks like a sine wave</text>
            <path d="M 150 480 C 300 400 450 560 600 480 S 900 400 1050 480"/>
            <line x1="150" y1="620" x2="1050" y2="620"/>
        </svg>"#,
    ),
    (
        "shapes-and-fills",
        PiFont::Serif,
        r#"<svg viewBox="0 0 1404 1872">
            <rect x="200" y="200" width="500" height="300"/>
            <circle cx="1000" cy="350" r="120"/>
            <polygon points="600,700 660,700 630,760" fill="black"/>
            <polyline points="200,900 400,850 600,950 800,880"/>
            <ellipse cx="450" cy="1200" rx="200" ry="90"/>
        </svg>"#,
    ),
    (
        "garamond-typeset",
        PiFont::Garamond,
        r#"<svg viewBox="0 0 1404 1872">
            <text x="150" y="400" font-size="42">Typeset in true Garamond,</text>
            <text x="150" y="470" font-size="42">not plotter strokes.</text>
            <text x="150" y="600" font-size="34" font-family="script">mixed with cursive ink</text>
        </svg>"#,
    ),
];

fn golden_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(format!("{name}.png"))
}

#[test]
fn golden_images() {
    let bless = std::env::var("LIBREINK_BLESS").is_ok();
    let mut failures = Vec::new();

    for (name, font, svg) in FIXTURES {
        let (strokes, texts, _notes) =
            parse(svg, 1.0, *font).unwrap_or_else(|e| panic!("{name}: parse failed: {e}"));
        let mut page = Page::default();
        page.add_patch(strokes, texts);
        let (w, h, gray) = page.snapshot(2); /* half scale, like pi's view */
        let actual = png::encode_gray(w as u32, h as u32, &gray);

        let path = golden_path(name);
        if bless {
            std::fs::write(&path, &actual).unwrap();
            println!("blessed {name} ({} bytes)", actual.len());
            continue;
        }
        match std::fs::read(&path) {
            Ok(expected) if expected == actual => {}
            Ok(_) => {
                let ap = path.with_extension("actual.png");
                std::fs::write(&ap, &actual).unwrap();
                failures.push(format!("{name}: pixels differ — see {}", ap.display()));
            }
            Err(_) => {
                failures.push(format!(
                    "{name}: no golden at {} — run LIBREINK_BLESS=1 cargo test -p libreink-svg",
                    path.display()
                ));
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}
