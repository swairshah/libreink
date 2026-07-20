//! Geometry invariants over representative agent SVG — the fast, always-on
//! layer of the test story (the golden-image comparisons build on top).

use libreink_svg::{parse, PiFont};

const PAGE_W: f32 = 1404.0;
const PAGE_H: f32 = 1872.0;

fn assert_sane(strokes: &[libreink_core::geom::Stroke]) {
    for s in strokes {
        assert!(!s.pts.is_empty(), "empty stroke");
        for p in &s.pts {
            assert!(p.x.is_finite() && p.y.is_finite() && p.r.is_finite(), "non-finite point");
            assert!(
                (-1.0..=PAGE_W + 1.0).contains(&p.x) && (-1.0..=PAGE_H + 1.0).contains(&p.y),
                "point off page: ({}, {})",
                p.x,
                p.y
            );
        }
    }
}

#[test]
fn shapes_and_text_produce_strokes() {
    let svg = r#"<svg viewBox="0 0 1404 1872">
        <rect x="100" y="100" width="300" height="200"/>
        <circle cx="700" cy="300" r="80"/>
        <line x1="100" y1="500" x2="900" y2="500"/>
        <path d="M 100 600 C 200 550 300 650 400 600 L 500 700 Z"/>
        <text x="100" y="800" font-size="36">strokes from plotter text</text>
    </svg>"#;
    let (strokes, texts, _notes) = parse(svg, 1.0, PiFont::Serif).unwrap();
    assert!(strokes.len() > 10, "expected many strokes, got {}", strokes.len());
    assert!(texts.is_empty(), "plotter faces must not emit TextRuns");
    assert_sane(&strokes);
}

#[test]
fn garamond_family_emits_text_runs_not_strokes() {
    let svg = r#"<svg viewBox="0 0 1404 1872">
        <text x="100" y="400" font-size="40" font-family="Garamond">typeset, not plotted</text>
    </svg>"#;
    let (strokes, texts, _notes) = parse(svg, 1.0, PiFont::Serif).unwrap();
    assert_eq!(texts.len(), 1, "expected one TextRun");
    assert!(texts[0].text.contains("typeset"));
    assert!(strokes.is_empty(), "garamond text must not also emit strokes");
}

#[test]
fn garamond_default_applies_to_unstyled_text() {
    let svg = r#"<svg viewBox="0 0 1404 1872">
        <text x="100" y="400" font-size="40">follows the default face</text>
    </svg>"#;
    let (_s, texts, _n) = parse(svg, 1.0, PiFont::Garamond).unwrap();
    assert_eq!(texts.len(), 1);
}

#[test]
fn alien_viewbox_is_remapped_onto_the_page() {
    let svg = r#"<svg viewBox="0 0 100 100">
        <line x1="0" y1="0" x2="100" y2="100"/>
        <circle cx="50" cy="50" r="10"/>
    </svg>"#;
    let (strokes, _t, _n) = parse(svg, 1.0, PiFont::Serif).unwrap();
    assert!(!strokes.is_empty());
    assert_sane(&strokes);
    /* the diagonal must actually span the page, not huddle in a corner */
    let max_x = strokes.iter().flat_map(|s| &s.pts).map(|p| p.x).fold(0.0f32, f32::max);
    let max_y = strokes.iter().flat_map(|s| &s.pts).map(|p| p.y).fold(0.0f32, f32::max);
    assert!(max_x > PAGE_W * 0.8 && max_y > PAGE_H * 0.8, "remap did not span page");
}

#[test]
fn small_closed_fill_hatches_big_fill_stays_outline() {
    let small = r#"<svg viewBox="0 0 1404 1872"><polygon points="100,100 140,100 120,140" fill="black"/></svg>"#;
    let (hatched, _t, _n) = parse(small, 1.0, PiFont::Serif).unwrap();
    let big = r#"<svg viewBox="0 0 1404 1872"><rect x="0" y="0" width="1200" height="1600" fill="black"/></svg>"#;
    let (outline, _t, _n) = parse(big, 1.0, PiFont::Serif).unwrap();
    /* a filled arrowhead needs interior strokes; a page-sized fill must not
     * bury the page in ink */
    assert!(hatched.len() > 1, "small fill should hatch");
    assert!(outline.len() < hatched.len() * 20, "big fill exploded into hatches");
    assert_sane(&hatched);
    assert_sane(&outline);
}

#[test]
fn math_and_greek_render() {
    let svg = r#"<svg viewBox="0 0 1404 1872">
        <text x="100" y="300" font-size="34">loss ≈ E + a·N^−α + b·D^−β</text>
        <text x="100" y="400" font-size="34">∫ f(x) dx, Δx → 0, π ≠ τ</text>
    </svg>"#;
    let (strokes, _t, _n) = parse(svg, 1.0, PiFont::Sans).unwrap();
    assert!(strokes.len() > 20, "math text produced too few strokes: {}", strokes.len());
    assert_sane(&strokes);
}

#[test]
fn leading_underscore_is_literal_but_attached_subscript_still_works() {
    let width_of = |svg: &str| {
        let (strokes, _t, _n) = parse(svg, 1.0, PiFont::Serif).unwrap();
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for s in &strokes {
            for p in &s.pts {
                lo = lo.min(p.x);
                hi = hi.max(p.x);
            }
        }
        hi - lo
    };
    // a code identifier: `_prev` must render the underscore literally, i.e.
    // the same geometry as the explicitly escaped `\_prev`
    let bare = width_of(r#"<svg><text x="100" y="400" font-size="36">_prev: closure</text></svg>"#);
    let escaped =
        width_of(r#"<svg><text x="100" y="400" font-size="36">\_prev: closure</text></svg>"#);
    assert!(
        (bare - escaped).abs() < 1.0,
        "bare leading underscore should render literally (bare {bare} vs escaped {escaped})"
    );
    // ...while a real subscript (attached to an identifier) still shrinks
    let sub = width_of(r#"<svg><text x="100" y="400" font-size="36">x_0</text></svg>"#);
    let lit = width_of(r#"<svg><text x="100" y="400" font-size="36">x\_0</text></svg>"#);
    assert!(
        sub < lit - 1.0,
        "x_0 must subscript (narrower than literal x_0: {sub} vs {lit})"
    );
}
