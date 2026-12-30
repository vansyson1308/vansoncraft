use super::*;
use crate::formats::{Format, WriteOptions, read, write};
use crate::pattern::Cmd;

const RED: Rgb = Rgb::new(200, 30, 40);
const BLUE: Rgb = Rgb::new(30, 60, 200);

fn rect(x: f64, y: f64, w: f64, h: f64) -> Vec<Point> {
    vec![Point::new(x, y), Point::new(x + w, y), Point::new(x + w, y + h), Point::new(x, y + h)]
}

fn area(color: Rgb, rings: Vec<Vec<Point>>) -> Art {
    Art { color, ink: Ink::Area(Rings { rings, even_odd: false }), clips: vec![] }
}

fn stroke(color: Rgb, points: Vec<Point>, width: f64) -> Art {
    Art { color, ink: Ink::Line { points, closed: false, width }, clips: vec![] }
}

fn sewn(art: &[Art]) -> Sewn {
    digitize(art, &Options::default()).unwrap()
}

/// The needle points sewn in `color`.
fn needles(s: &Sewn, color: Rgb) -> Vec<Point> {
    let mut out = vec![];
    let mut block = 0;
    for st in &s.pattern.stitches {
        match st.cmd {
            Cmd::ColorChange => block += 1,
            Cmd::Stitch if s.pattern.thread(block).color == color => out.push(st.pos()),
            _ => {}
        }
    }
    out
}

fn kinds(s: &Sewn) -> Vec<&'static str> {
    s.design
        .objects
        .iter()
        .map(|o| match &o.kind {
            ObjectKind::Fill(f) if f.params.kind == FillKind::Satin => "satin",
            ObjectKind::Fill(_) => "fill",
            ObjectKind::Satin(_) => "line",
            ObjectKind::Run(r) if r.params.kind == RunKind::Triple => "triple",
            ObjectKind::Run(_) => "run",
            _ => "other",
        })
        .collect()
}

#[test]
fn a_shape_gets_the_stitch_type_of_its_size() {
    let at = |y: f64| vec![Point::new(0.0, y), Point::new(30.0, y)];
    assert_eq!(kinds(&sewn(&[area(RED, vec![rect(0.0, 0.0, 30.0, 20.0)])])), ["fill"]);
    assert_eq!(kinds(&sewn(&[area(RED, vec![rect(0.0, 0.0, 30.0, 4.0)])])), ["satin"]);
    assert_eq!(kinds(&sewn(&[stroke(RED, at(0.0), 3.0)])), ["line"]);
    assert_eq!(kinds(&sewn(&[stroke(RED, at(0.0), 0.8)])), ["triple"]);
    assert_eq!(kinds(&sewn(&[stroke(RED, at(0.0), 0.3)])), ["run"]);
    // Wider than satin goes: the area the line covers.
    assert_eq!(kinds(&sewn(&[stroke(RED, at(0.0), 12.0)])), ["fill"]);
}

#[test]
fn stitches_stay_on_the_shape_and_cover_it() {
    let s = sewn(&[area(RED, vec![rect(10.0, 5.0, 40.0, 25.0)])]);
    let shape = Polygon::from_ring(rect(10.0, 5.0, 40.0, 25.0));
    let grown = poly::offset(&[shape], 0.6);
    let pts = needles(&s, RED);
    assert!(pts.iter().all(|p| grown.iter().any(|g| g.contains(*p))), "a needle point off the shape");
    // Every 2 mm square of the shape is crossed by thread.
    let segs: Vec<(Point, Point)> = pts.windows(2).map(|w| (w[0], w[1])).collect();
    for gx in 0..19 {
        for gy in 0..12 {
            let c = Point::new(11.0 + f64::from(gx) * 2.0, 6.0 + f64::from(gy) * 2.0);
            assert!(segs.iter().any(|(a, b)| polyline::distance_to_segment(c, *a, *b) < 0.6), "bare fabric at {c:?}");
        }
    }
}

#[test]
fn art_under_other_art_is_not_sewn() {
    let below = area(RED, vec![rect(0.0, 0.0, 60.0, 40.0)]);
    let above = area(BLUE, vec![rect(15.0, 10.0, 30.0, 20.0)]);
    let alone = needles(&sewn(std::slice::from_ref(&below)), RED).len();
    let s = sewn(&[below, above]);
    let hidden = Polygon::from_ring(rect(17.0, 12.0, 26.0, 16.0));
    let red = needles(&s, RED);
    let inside = red.iter().filter(|p| hidden.contains(**p)).count();
    // Travel between the parts of a fill may cross the hole; rows of stitches may not.
    assert!(inside * 50 < red.len(), "{inside} of {} red stitches are hidden", red.len());
    assert!((red.len() as f64) < alone as f64 * 0.92, "{} against {alone}", red.len());
    // The one below is sewn first, and runs on under the one above.
    assert_eq!(s.pattern.thread(0).color, RED);
    let edge = Polygon::from_ring(rect(15.05, 10.05, 29.9, 19.9));
    assert!(red.iter().any(|p| edge.contains(*p)), "no margin under the blue shape");
}

#[test]
fn art_covered_up_to_its_edge_leaves_no_strip_there() {
    // The upper shape covers the left half of the lower one, edges and all.
    let s = sewn(&[area(BLUE, vec![rect(0.0, 0.0, 50.0, 30.0)]), area(RED, vec![rect(0.0, 0.0, 25.0, 30.0)])]);
    let blue = needles(&s, BLUE);
    let hidden = blue.iter().filter(|p| p.x < 23.5).count();
    assert!(hidden * 50 < blue.len(), "{hidden} of {} blue stitches are under the red shape", blue.len());
    assert!(blue.iter().any(|p| p.x < 24.8), "no margin under the red shape");
}

#[test]
fn shapes_of_one_thread_that_meet_are_one_shape() {
    // Bands of nearly the same red side by side, and one over another.
    let near = Rgb::new(201, 30, 40);
    let bands =
        [area(RED, vec![rect(0.0, 0.0, 10.0, 20.0)]), area(near, vec![rect(9.0, 0.0, 11.0, 20.0)]), area(RED, vec![rect(3.0, 5.0, 1.0, 10.0)])];
    let s = sewn(&bands);
    let one = sewn(&[area(RED, vec![rect(0.0, 0.0, 20.0, 20.0)])]);
    assert_eq!((s.design.objects.len(), s.stats.trims), (1, one.stats.trims));
    assert!((s.stats.stitches as f64 / one.stats.stitches as f64 - 1.0).abs() < 0.05, "{} and {}", s.stats.stitches, one.stats.stitches);
    // Shapes apart stay apart, and so do two with another thread's between them.
    assert_eq!(sewn(&[area(RED, vec![rect(0.0, 0.0, 10.0, 10.0)]), area(near, vec![rect(12.0, 0.0, 10.0, 10.0)])]).design.objects.len(), 2);
    let s = sewn(&[
        area(RED, vec![rect(0.0, 0.0, 30.0, 30.0)]),
        area(BLUE, vec![rect(5.0, 5.0, 20.0, 20.0)]),
        area(near, vec![rect(20.0, 10.0, 20.0, 10.0)]),
    ]);
    let mut order: Vec<usize> = s.design.objects.iter().map(|o| o.color).collect();
    order.dedup();
    assert_eq!(order, [0, 1, 0]);
}

/// The most needle holes in any square millimeter.
fn densest(s: &Sewn) -> usize {
    let mut cells = std::collections::HashMap::new();
    for p in s.pattern.stitches.iter().filter(|p| p.cmd == Cmd::Stitch) {
        *cells.entry((p.x.floor() as i64, p.y.floor() as i64)).or_insert(0usize) += 1;
    }
    cells.into_values().max().unwrap_or(0)
}

#[test]
fn no_third_layer_is_sewn_where_two_cover_it() {
    // Three shapes meet under one outline: at the seam the lowest runs on under the others no
    // further than a narrow margin.
    let green = Rgb::new(40, 150, 60);
    let seam = [
        area(BLUE, vec![rect(0.0, 0.0, 40.0, 30.0)]),
        area(green, vec![rect(20.0, 0.0, 20.0, 30.0)]),
        stroke(RED, vec![Point::new(20.0, 0.0), Point::new(20.0, 30.0)], 1.4),
    ];
    let s = sewn(&seam);
    let blue = needles(&s, BLUE);
    assert!(blue.iter().any(|p| p.x > 19.4), "no margin under the outline");
    let far = blue.iter().filter(|p| p.x > 20.45).count();
    assert!(far * 50 < blue.len(), "{far} of {} blue stitches are two layers down", blue.len());
}

#[test]
fn a_line_under_the_same_thread_is_sewn_once() {
    let edge = || vec![Point::new(20.0, 0.0), Point::new(20.0, 30.0)];
    let gray = Rgb::new(150, 150, 150);
    let once = [area(gray, vec![rect(0.0, 0.0, 20.0, 30.0)]), area(BLUE, vec![rect(20.0, 0.0, 20.0, 30.0)]), stroke(RED, edge(), 1.4)];
    // Each shape drawn with an outline of its own, as folds and tiles are.
    let twice = [once[0].clone(), stroke(RED, edge(), 1.4), once[1].clone(), once[2].clone()];
    let (once, twice) = (sewn(&once), sewn(&twice));
    assert_eq!(needles(&twice, RED).len(), needles(&once, RED).len());
    assert!(densest(&twice) <= densest(&once), "{} and {}", densest(&twice), densest(&once));
}

#[test]
fn a_shape_wholly_under_thin_ones_is_not_sewn() {
    let lines: Vec<Art> = (0..4).map(|i| stroke(RED, vec![Point::new(0.0, f64::from(i)), Point::new(30.0, f64::from(i))], 1.6)).collect();
    let mut art = vec![area(BLUE, vec![rect(5.0, 0.5, 20.0, 2.0)])];
    art.extend(lines);
    assert_eq!(sewn(&art).design.palette.len(), 1);
}

#[test]
fn a_thin_shape_sits_on_top_of_what_is_under_it() {
    let below = area(RED, vec![rect(0.0, 0.0, 60.0, 40.0)]);
    let line = area(BLUE, vec![rect(5.0, 20.0, 50.0, 1.0)]);
    let s = sewn(&[below, line]);
    let ObjectKind::Fill(f) = &s.design.objects[0].kind else { panic!("not a fill") };
    assert!((f.shape.polygon(0.05).area() - 2400.0).abs() < 1.0, "the red fill was cut");
}

#[test]
fn holes_follow_the_fill_rule() {
    let outer = rect(0.0, 0.0, 40.0, 40.0);
    let same_way = rect(10.0, 10.0, 20.0, 20.0);
    let total = |even_odd: bool| {
        let art = Art { color: RED, ink: Ink::Area(Rings { rings: vec![outer.clone(), same_way.clone()], even_odd }), clips: vec![] };
        let s = sewn(&[art]);
        s.design.objects.iter().flat_map(engine::object_polygons).map(|p| p.area()).sum::<f64>()
    };
    assert!((total(false) - 1600.0).abs() < 1.0);
    assert!((total(true) - 1200.0).abs() < 1.0);
}

#[test]
fn clips_cut_areas_and_lines() {
    let clip = Arc::new(Rings { rings: vec![rect(0.0, 0.0, 20.0, 40.0)], even_odd: false });
    let art = Art { clips: vec![clip.clone()], ..area(RED, vec![rect(0.0, 0.0, 60.0, 40.0)]) };
    let run = Art { clips: vec![clip], ..stroke(BLUE, vec![Point::new(5.0, 60.0), Point::new(5.0, 20.0), Point::new(50.0, 20.0)], 0.3) };
    let s = sewn(&[art, run]);
    assert!(s.pattern.extents().max.x < 20.6, "{:?}", s.pattern.extents());
    assert!(s.pattern.extents().max.y < 40.6, "{:?}", s.pattern.extents());
}

#[test]
fn colors_too_close_to_tell_apart_are_one_thread() {
    let near = Rgb::new(201, 31, 40);
    let s = sewn(&[area(RED, vec![rect(0.0, 0.0, 20.0, 20.0)]), area(near, vec![rect(30.0, 0.0, 20.0, 20.0)])]);
    assert_eq!(s.stats.color_changes, 0);
    assert!(s.warnings.is_empty(), "{:?}", s.warnings);
}

#[test]
fn threads_are_joined_down_to_the_limit() {
    let art: Vec<Art> = (0..10u8).map(|i| area(Rgb::new(i * 25, 60, 255 - i * 25), vec![rect(f64::from(i) * 12.0, 0.0, 10.0, 10.0)])).collect();
    let s = digitize(&art, &Options { max_threads: 4, ..Options::default() }).unwrap();
    assert_eq!(s.pattern.threads.len(), 4);
    assert_eq!(s.stats.color_changes, 3);
    assert!(s.warnings.iter().any(|w| w.contains("10 colors") && w.contains("4 threads")), "{:?}", s.warnings);
}

#[test]
fn shapes_apart_are_sewn_thread_by_thread() {
    let art: Vec<Art> = (0..8).map(|i| area(if i % 2 == 0 { RED } else { BLUE }, vec![rect(f64::from(i) * 15.0, 0.0, 10.0, 10.0)])).collect();
    // In paint order it would take seven.
    assert_eq!(sewn(&art).stats.color_changes, 1);
}

#[test]
fn art_in_the_fabrics_color_leaves_it_bare() {
    let white = Rgb::new(255, 255, 255);
    let art = [area(RED, vec![rect(0.0, 0.0, 60.0, 40.0)]), area(white, vec![rect(15.0, 10.0, 30.0, 20.0)])];
    let s = digitize(&art, &Options { bare: Some(white), ..Options::default() }).unwrap();
    assert_eq!(s.pattern.threads.len(), 1);
    let hole = Polygon::from_ring(rect(17.0, 12.0, 26.0, 16.0));
    let crossing = needles(&s, RED).iter().filter(|p| hole.contains(**p)).count();
    assert!(crossing * 50 < s.stats.stitches, "{crossing} stitches in the bare part");
    let all = [area(white, vec![rect(0.0, 0.0, 10.0, 10.0)])];
    assert!(digitize(&all, &Options { bare: Some(white), ..Options::default() }).unwrap_err().contains("fabric's color"));
}

#[test]
fn small_details_are_reported() {
    let art =
        [area(RED, vec![rect(0.0, 0.0, 20.0, 20.0)]), area(BLUE, vec![rect(30.0, 0.0, 0.3, 0.3)]), area(BLUE, vec![rect(40.0, 0.0, 0.2, 10.0)])];
    let s = sewn(&art);
    assert_eq!(s.warnings, ["1 detail too small to sew was left out", "1 detail thinner than 0.5 mm was widened"]);
}

#[test]
fn nothing_or_too_much_is_an_error() {
    assert!(digitize(&[], &Options::default()).is_err());
    assert!(digitize(&[area(RED, vec![vec![Point::new(0.0, f64::NAN); 4]])], &Options::default()).is_err());
    assert!(digitize(&[area(RED, vec![rect(0.0, 0.0, 0.1, 0.1)])], &Options::default()).unwrap_err().contains("too small"));
    assert!(digitize(&[area(RED, vec![rect(0.0, 0.0, 2000.0, 2000.0)])], &Options::default()).unwrap_err().contains("square meter"));
}

#[test]
fn a_design_wider_than_home_hoops_is_noted() {
    let s = sewn(&[stroke(RED, vec![Point::new(0.0, 0.0), Point::new(400.0, 0.0)], 0.3)]);
    assert!(s.warnings.iter().any(|w| w.contains("larger than the hoops")), "{:?}", s.warnings);
}

#[test]
fn every_format_holds_what_was_sewn() {
    let art = [
        area(RED, vec![rect(0.0, 0.0, 60.0, 40.0)]),
        area(BLUE, vec![rect(15.0, 10.0, 30.0, 20.0)]),
        stroke(RED, vec![Point::new(0.0, 50.0), Point::new(30.0, 60.0), Point::new(60.0, 50.0)], 2.5),
    ];
    let s = sewn(&art);
    for format in Format::ALL {
        let bytes = write(format, &s.pattern, &WriteOptions::default()).unwrap();
        let back = read(format, &bytes).unwrap();
        assert_eq!(back.count(Cmd::ColorChange), s.stats.color_changes, "{format}");
        let (a, b) = (s.pattern.bounds(), back.bounds());
        assert!((a.width() - b.width()).abs() < 0.25 && (a.height() - b.height()).abs() < 0.25, "{format}: {a:?} {b:?}");
        assert!(back.stitch_count().abs_diff(s.stats.stitches) * 50 < s.stats.stitches, "{format}: {} of {}", back.stitch_count(), s.stats.stitches);
    }
}
