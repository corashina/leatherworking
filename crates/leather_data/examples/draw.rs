//! Draws the patterns of one item as an SVG image, to examine them by eye.
//! `cargo run -p leather_data --example draw -- folding_wallet veg_tan > wallet.svg`
//! The first value can also be a file: `path/to/item.json`.

use leather_core::Point;
use leather_data::{Catalog, Job, Line, Piece, shape::bounds};

fn path(points: impl IntoIterator<Item = Point>, close: bool) -> String {
    let points: Vec<String> =
        points.into_iter().map(|p| format!("{:.2},{:.2}", p.x, -p.y)).collect();
    format!("M{}{}", points.join(" L"), if close { "Z" } else { "" })
}

fn draw_piece(job: &Job, piece: &Piece, map: &dyn Fn(Point) -> Point, fill: &str) -> String {
    let shape = |points: &[Point], style: &str| {
        format!("<path d='{}' {style}/>\n", path(points.iter().map(|p| map(*p)), true))
    };
    let mut out = String::new();
    if job.cut_outline(piece) != &piece.outline.0[..] {
        out += &shape(job.cut_outline(piece), "fill='none' stroke='#888' stroke-dasharray='2 1'");
    }
    out += &shape(&piece.outline.0, &format!("fill='{fill}' stroke='#402000'"));
    for cut in &piece.cutouts {
        let moved: Vec<Point> = cut
            .outline
            .0
            .iter()
            .map(|p| Point { x: p.x + cut.at[0], y: p.y + cut.at[1] })
            .collect();
        out += &shape(&moved, "fill='#fff' stroke='#402000'");
    }
    for hole in &piece.holes {
        let p = map(Point { x: hole.at[0], y: hole.at[1] });
        out += &format!(
            "<circle cx='{}' cy='{}' r='{}' fill='#fff' stroke='#402000'/>\n",
            p.x,
            -p.y,
            hole.mm / 2.0
        );
    }
    for seam in job.seams() {
        for (i, line) in seam.lines.iter().enumerate() {
            let id = match line {
                Line::AlongEdge(e) => &e.piece,
                Line::Free(f) => &f.piece,
            };
            if *id == piece.id {
                for (n, hole) in job.holes(seam, i).iter().enumerate() {
                    let p = map(hole.at);
                    // The first hole is large, so the direction is visible.
                    let r = if n == 0 { 1.6 } else { 0.7 };
                    out += &format!(
                        "<circle cx='{}' cy='{}' r='{r}' fill='#c00000' stroke='none'/>\n",
                        p.x, -p.y
                    );
                }
            }
        }
    }
    for fold in job.folds().filter(|f| f.piece == piece.id) {
        let ends = fold.line.map(|[x, y]| map(Point { x, y }));
        out += &format!(
            "<path d='{}' stroke='#0050c0' fill='none' stroke-dasharray='4 2'/>\n",
            path(ends, false)
        );
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, item, leather] = &args[..] else { panic!("use: draw <item> <leather>") };
    let mut catalog = Catalog::load().unwrap();
    let mut id = item.clone();
    if item.ends_with(".json") {
        let text = std::fs::read_to_string(item).unwrap();
        let item: leather_data::Item = serde_json::from_str(&text).unwrap();
        id = item.id.clone();
        catalog.items = vec![item];
    }
    let job = catalog.job(&id, leather).unwrap();
    let (mut body, mut y, mut widest) = (String::new(), 0.0, 0.0f32);
    let label = |y: f32, text: &str| {
        format!("<text x='0' y='{y}' font-size='5' stroke='none' fill='#000'>{text}</text>\n")
    };
    // All placed pieces on the base piece.
    let mut placed: Vec<&Piece> = job.pieces().filter(|p| p.place.is_some()).collect();
    placed.sort_by_key(|p| p.place.map(|place| place.layer));
    let mut all = Vec::new();
    for piece in &placed {
        all.extend(piece.outline.0.iter().map(|p| piece.place.unwrap().to_base(*p)));
    }
    if !all.is_empty() {
        let (low, high) = bounds(&all);
        body += &label(6.0, &format!("{} in {}: assembled", job.item.name, job.leather.name));
        for piece in &placed {
            let place = piece.place.unwrap();
            let map = |p| {
                let p = place.to_base(p);
                Point { x: p.x - low.x, y: p.y - high.y - 10.0 }
            };
            body += &draw_piece(&job, piece, &map, "rgba(200,140,80,0.35)");
        }
        y = high.y - low.y + 22.0;
        widest = high.x - low.x;
    }
    for piece in job.pieces() {
        let (low, high) = bounds(job.cut_outline(piece));
        body += &label(
            y,
            &format!(
                "{} ({}) {:.0} x {:.0} x {:.1} mm",
                piece.name,
                piece.id,
                high.x - low.x,
                high.y - low.y,
                job.thickness_mm(piece)
            ),
        );
        let map = |p: Point| Point { x: p.x - low.x, y: p.y - high.y - y - 4.0 };
        body += &draw_piece(&job, piece, &map, "#e0b080");
        y += high.y - low.y + 14.0;
        widest = widest.max(high.x - low.x);
    }
    let widest = widest.max(120.0);
    println!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='-8 -4 {} {}' width='{}' stroke-width='0.4' font-family='sans-serif'><rect x='-8' y='-4' width='100%' height='100%' fill='#fff'/>\n{body}</svg>",
        widest + 16.0,
        y + 6.0,
        (widest + 16.0) * 4.0
    );
}
