//! Pictures of bodies as SVG.
use engine::body::{bounds, marking_of, Kind, Marking, Part};
use engine::living::Creature;
use engine::maths::{cos, degrees, sin};
use engine::rules::Rules;
use std::fmt::Write;

#[rustfmt::skip]
const DRAW_ORDER: [Kind; 23] = [
    Kind::Flagellum, Kind::Threads, Kind::Root, Kind::Holdfast, Kind::Wood, Kind::Leaf, Kind::Fin, Kind::Claw, Kind::Limb, Kind::Spike, Kind::Fruit,
    Kind::Trunk, Kind::Scales, Kind::Gland, Kind::Gill, Kind::Armor, Kind::Tentacle, Kind::Antenna, Kind::Whisker, Kind::Ear, Kind::Filter, Kind::Mouth,
    Kind::Eye,
];
/// In the order of `SECRETIONS`.
const GLANDS: [&str; 6] = ["#e58fb0", "#9aa3ad", "#f2f2ea", "#b8d432", "#e0a53a", "#7a5a3a"];
/// The color of each variety in words.
pub const SHADES: [&str; 8] = ["red to orange", "yellow", "green", "blue-green", "blue", "indigo", "purple", "pink"];
/// How far a plant has been eaten down: 0 for whole, then this many steps of losing its leaves, then as many of losing its stem.
pub const GRAZED_STEPS: u32 = 3;

/// The color and markings of a body in words. They vary within a species.
pub fn looks(parts: &[Part], rules: &Rules) -> String {
    let shade = SHADES[(parts[0].hue * SHADES.len() as f64) as usize % SHADES.len()];
    match marking_of(parts[0].marking, rules) {
        Some(marking) => format!("{shade}, with {}", marking.name()),
        None => shade.to_string(),
    }
}

/// How far a plant has been eaten down, in the steps that it is drawn in.
pub fn grazed(c: &Creature) -> u32 {
    let (leafage, steps) = (c.vitals().leafage, GRAZED_STEPS as f64);
    if leafage == 0.0 || c.lost == 0.0 {
        0
    } else if c.lost < leafage {
        (c.lost / leafage * steps).ceil() as u32
    } else {
        GRAZED_STEPS + GRAZED_STEPS.min(((c.lost - leafage) / (1.0 - leafage) * steps).ceil() as u32)
    }
}

/// The square a body is drawn in, as (left, top, side) in body units.
pub fn frame(parts: &[Part]) -> (f64, f64, f64) {
    let [left, top, right, bottom] = bounds(parts);
    // Small creatures aren't blown up to fill the frame, so size still shows.
    let side = (right - left).max(bottom - top).max(70.0) + 32.0;
    ((left + right - side) / 2.0, (top + bottom - side) / 2.0, side)
}

fn circle(x: f64, y: f64, r: f64, look: &str) -> String {
    format!(r#"<circle cx="{x:.1}" cy="{y:.1}" r="{r:.1}" {look}/>"#)
}

fn line(from: (f64, f64), to: (f64, f64), look: &str) -> String {
    format!(r#"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" {look}/>"#, from.0, from.1, to.0, to.1)
}

/// The markings on a root trunk, which always lies flat.
fn paint(p: &Part, rules: &Rules) -> String {
    let Some(marking) = marking_of(p.marking, rules) else { return String::new() };
    let (x, y, length, width) = (p.x, p.y, p.length, p.width);
    // The second color drifts along with the value, so markings vary in color too.
    let hue = (p.hue + 2.0 * p.marking) % 1.0 * 360.0;
    let (light, dark) = (format!("hsl({hue:.0} 65% 80%)"), format!("hsl({hue:.0} 50% 28%)"));
    let count = |gap: f64| (length / (width * gap)).round_ties_even().max(2.0) as usize;
    let at = |i: usize, n: usize| x + length * (i as f64 + 0.5) / n as f64;
    let dots = |size: f64, gap: f64, color: &str, across: &[f64]| -> String {
        let n = count(gap);
        (0..n).map(|i| circle(at(i, n), y + width * across[i % across.len()], width * size, &format!(r#"fill="{color}""#))).collect()
    };
    match marking {
        Marking::Stripe => {
            line((x, y), (x + length, y), &format!(r#"stroke="{light}" stroke-width="{:.1}" stroke-linecap="round""#, width * 0.3))
        }
        Marking::DarkTail => {
            line((x, y), (x + length * 0.12, y), &format!(r#"stroke="{dark}" stroke-width="{width:.1}" stroke-linecap="round""#))
        }
        Marking::Bands => {
            let n = count(0.6);
            let look = format!(r#"stroke="{dark}" stroke-width="{:.1}""#, length / n as f64 * 0.4);
            (0..n).map(|i| line((at(i, n), y - width / 2.0), (at(i, n), y + width / 2.0), &look)).collect()
        }
        Marking::Spots => dots(0.17, 0.5, &dark, &[0.2, -0.22]),
        Marking::Speckles => dots(0.07, 0.2, &light, &[0.2, -0.22, 0.02, -0.3, 0.3]),
    }
}

fn colors(p: &Part) -> (String, String) {
    let hue = p.hue * 360.0;
    (format!("hsl({hue:.0} 45% 55%)"), format!("hsl({hue:.0} 45% 32%)"))
}

fn shape(p: &Part, rules: &Rules) -> String {
    let (x, y, (tx, ty)) = (p.x, p.y, p.along(1.0));
    let (fill, dark) = colors(p);
    // Unit vector across the part, times half its width, for shapes with a base.
    let (nx, ny) = (-sin(p.angle) * p.width / 2.0, cos(p.angle) * p.width / 2.0);
    let turn = degrees(p.angle);
    match p.kind {
        Kind::Trunk | Kind::Limb => {
            let part = |color: &str, width: f64| {
                line((x, y), (tx, ty), &format!(r#"stroke-linecap="round" stroke="{color}" stroke-width="{width:.1}""#))
            };
            part(&dark, p.width + 1.6) + &part(&fill, p.width) + &paint(p, rules)
        }
        Kind::Spike => {
            format!(r#"<path d="M{:.1} {:.1}L{tx:.1} {ty:.1}L{:.1} {:.1}Z" fill="{dark}"/>"#, x + nx, y + ny, x - nx, y - ny)
        }
        // Two jaws, open at the front.
        Kind::Mouth => [1.0, -1.0]
            .iter()
            .map(|s| {
                let (bx, by, fx, fy) = (x + s * nx * 1.6, y + s * ny * 1.6, tx + s * nx * 0.7, ty + s * ny * 0.7);
                format!(
                    r##"<path d="M{x:.1} {y:.1}L{bx:.1} {by:.1}L{fx:.1} {fy:.1}Z" fill="#c4473a" stroke="#6e1f18" stroke-width=".6"/>"##
                )
            })
            .collect(),
        // A comb of fine bristles, spread like a fan.
        Kind::Filter => [-1.0, -0.5, 0.0, 0.5, 1.0]
            .iter()
            .map(|s| {
                let to = (tx + s * nx * 1.6, ty + s * ny * 1.6);
                line((x + s * nx * 0.5, y + s * ny * 0.5), to, r##"stroke="#e8c06a" stroke-width=".9" stroke-linecap="round""##)
            })
            .collect(),
        // Drawn in its real shape, with the iris in the color it sees best.
        Kind::Eye => {
            let r = p.width / 2.0;
            let (px, py) = (x + cos(p.angle) * r * 0.35, y + sin(p.angle) * r * 0.35);
            let white = format!(
                r##"<ellipse cx="{x:.1}" cy="{y:.1}" rx="{:.1}" ry="{r:.1}" transform="rotate({turn:.0} {x:.1} {y:.1})" fill="#fff" stroke="#222" stroke-width=".7"/>"##,
                p.length / 2.0
            );
            white + &circle(px, py, r * 0.62, &format!(r#"fill="{fill}""#)) + &circle(px, py, r * 0.32, r##"fill="#111""##)
        }
        // A fan, widest at the far edge.
        Kind::Fin => format!(
            r#"<path d="M{x:.1} {y:.1}L{:.1} {:.1}Q{:.1} {:.1} {:.1} {:.1}Z" fill="{fill}" stroke="{dark}" fill-opacity=".8"/>"#,
            tx + nx * 2.0,
            ty + ny * 2.0,
            x * -0.15 + tx * 1.15,
            y * -0.15 + ty * 1.15,
            tx - nx * 2.0,
            ty - ny * 2.0
        ),
        Kind::Claw => format!(
            r##"<path d="M{:.1} {:.1}Q{:.1} {:.1} {:.1} {:.1}Q{tx:.1} {ty:.1} {:.1} {:.1}Z" fill="#3b3733"/>"##,
            x + nx,
            y + ny,
            tx + nx * 2.0,
            ty + ny * 2.0,
            tx - nx * 2.0,
            ty - ny * 2.0,
            x - nx,
            y - ny
        ),
        // Three slits across the body.
        Kind::Gill => [0.0, 0.3, 0.6]
            .iter()
            .map(|t| {
                let (gx, gy) = p.along(*t);
                line((gx + nx, gy + ny), (gx - nx, gy - ny), r##"stroke="#d0485f" stroke-width="1.6" stroke-linecap="round""##)
            })
            .collect(),
        Kind::Root => {
            let (mx, my) = p.along(0.5);
            format!(
                r##"<path d="M{x:.1} {y:.1}Q{:.1} {:.1} {tx:.1} {ty:.1}" fill="none" stroke="#8a6844" stroke-width="{:.1}" stroke-linecap="round"/>"##,
                mx + nx * 3.0,
                my + ny * 3.0,
                p.width * 0.6
            )
        }
        // A whip, waving from side to side.
        Kind::Flagellum => {
            let (dx, dy) = (tx - x, ty - y);
            let mut wave = String::new();
            for (t, s) in [(0.25, 1.0), (0.5, -1.0), (0.75, 1.0), (1.0, -1.0)] {
                let (bx, by) = (x + dx * (t - 0.125) + s * nx * 6.0, y + dy * (t - 0.125) + s * ny * 6.0);
                let _ = write!(wave, "Q{bx:.1} {by:.1} {:.1} {:.1}", x + dx * t, y + dy * t);
            }
            format!(r#"<path d="M{x:.1} {y:.1}{wave}" fill="none" stroke="{dark}" stroke-width="1.3" stroke-linecap="round"/>"#)
        }
        // A log with its grain showing.
        Kind::Wood => {
            line((x, y), (tx, ty), &format!(r##"stroke="#5b4028" stroke-width="{:.1}""##, p.width))
                + &line((x, y), (tx, ty), &format!(r##"stroke="#94704a" stroke-width="{:.1}" stroke-dasharray="7 2""##, p.width * 0.35))
        }
        // Overlapping plates along the body.
        Kind::Scales => [0.8, 0.55, 0.3, 0.05]
            .iter()
            .map(|t| {
                let (sx, sy) = p.along(*t);
                circle(sx, sy, p.width / 2.0, &format!(r#"fill="{fill}" stroke="{dark}" stroke-width=".8""#))
            })
            .collect(),
        Kind::Gland => {
            let (cx, cy) = p.along(0.5);
            let color = GLANDS[(p.hue * GLANDS.len() as f64 + 0.5) as usize % GLANDS.len()];
            circle(cx, cy, (p.length + p.width) / 4.0, &format!(r##"fill="{color}" stroke="#5a6a10""##))
                + &circle(cx, cy, 1.3, r##"fill="#5a6a10""##)
        }
        // A cup, open at the far end.
        Kind::Ear => {
            let (cx, cy) = p.along(0.6);
            let cup = |rx: f64, ry: f64, look: &str| {
                format!(
                    r#"<ellipse cx="{cx:.1}" cy="{cy:.1}" rx="{rx:.1}" ry="{ry:.1}" {look} transform="rotate({turn:.0} {cx:.1} {cy:.1})"/>"#
                )
            };
            cup(p.length * 0.6, p.width * 0.5, &format!(r#"fill="{fill}" stroke="{dark}""#))
                + &cup(p.length * 0.35, p.width * 0.25, r##"fill="#f3c6bd""##)
        }
        // A fine hair, bent by the flow.
        Kind::Whisker => format!(
            r##"<path d="M{x:.1} {y:.1}Q{:.1} {:.1} {tx:.1} {ty:.1}" fill="none" stroke="#d9d2c0" stroke-width=".7" stroke-linecap="round"/>"##,
            (x + tx) / 2.0 - ny * 4.0,
            (y + ty) / 2.0 + nx * 4.0
        ),
        // A fine web that forks as it goes.
        Kind::Threads => {
            let look = format!(r##"stroke="#cfc3a6" stroke-width="{:.1}" stroke-linecap="round""##, (p.width * 0.5).max(0.6));
            let mut web = line((x, y), (tx, ty), &look);
            for (t, s) in [(0.25, 1.0), (0.45, -1.0), (0.65, 1.0)] {
                let ((fx, fy), reach, bend) = (p.along(t), p.length * 0.4, p.angle + s * 0.6);
                web += &line((fx, fy), (fx + cos(bend) * reach, fy + sin(bend) * reach), &look);
            }
            web
        }
        // Round and bright, on a short stalk.
        Kind::Fruit => {
            let ((cx, cy), r) = (p.along(0.6), (p.length + p.width) / 4.0);
            line((x, y), (cx, cy), r##"stroke="#5b7a33" stroke-width="1.2""##)
                + &circle(cx, cy, r, &format!(r#"fill="hsl({:.0} 75% 55%)" stroke="{dark}" stroke-width=".8""#, p.hue * 360.0))
                + &circle(cx - r * 0.3, cy - r * 0.3, r * 0.22, r##"fill="#fff" fill-opacity=".7""##)
        }
        // A stalk that ends in a sucker.
        Kind::Holdfast => {
            let sucker = format!(r##"stroke="#6b5b43" stroke-width="{:.1}" stroke-linecap="round""##, (p.length * 0.25).max(1.0));
            line((x, y), (tx, ty), &format!(r##"stroke="#8c7a5e" stroke-width="{:.1}""##, p.width * 0.4))
                + &line((tx + nx, ty + ny), (tx - nx, ty - ny), &sucker)
        }
        // A trailing arm, curled at the end and beaded with stings.
        Kind::Tentacle => {
            let (mx, my) = p.along(0.6);
            let arm = |look: &str| {
                let (bx, by) = (mx + nx * 5.0, my + ny * 5.0);
                format!(r#"<path d="M{x:.1} {y:.1}Q{bx:.1} {by:.1} {tx:.1} {ty:.1}" fill="none" {look}/>"#)
            };
            arm(&format!(r#"stroke="{fill}" stroke-width="{:.1}" stroke-linecap="round""#, (p.width * 0.6).max(1.0)))
                + &arm(r##"stroke="#f0c8dc" stroke-width="1" stroke-linecap="round" stroke-dasharray="0 3.5""##)
        }
        Kind::Antenna => {
            line((x, y), (tx, ty), &format!(r#"stroke="{dark}" stroke-width="1.2""#))
                + &circle(tx, ty, p.width * 0.7, &format!(r#"fill="{fill}" stroke="{dark}" stroke-width=".6""#))
        }
        Kind::Leaf => {
            let (mx, my) = p.along(0.45);
            format!(
                r#"<path d="M{x:.1} {y:.1}Q{:.1} {:.1} {tx:.1} {ty:.1}Q{:.1} {:.1} {x:.1} {y:.1}Z" fill="{fill}" stroke="{dark}"/>"#,
                mx + nx * 2.0,
                my + ny * 2.0,
                mx - nx * 2.0,
                my - ny * 2.0
            )
        }
        // A plate lying across the direction it faces.
        Kind::Armor => {
            let (ax, ay) = (-sin(p.angle) * p.length / 2.0, cos(p.angle) * p.length / 2.0);
            let look = format!(r##"stroke="#777d85" stroke-width="{:.1}" stroke-linecap="round""##, p.width);
            line((x + ax, y + ay), (x - ax, y - ay), &look)
        }
    }
}

/// A leaf with only the share `left` of its length, a ragged edge, and its midrib showing.
fn bitten_leaf(p: &Part, left: f64) -> String {
    let ((fill, dark), x, y) = (colors(p), p.x, p.y);
    let (ux, uy) = (cos(p.angle), sin(p.angle));
    let (nx, ny) = (-uy * p.width / 2.0, ux * p.width / 2.0);
    let at = |forward: f64, across: f64| format!("{:.1} {:.1}", x + ux * forward + nx * across, y + uy * forward + ny * across);
    // Each side of a whole leaf is a curve from its base to its tip. This is the first part of both.
    let along = p.length * (0.9 * left * (1.0 - left) + left * left);
    let wide = 4.0 * left * (1.0 - left);
    let (bx, by) = (p.length * 0.45 * left, 2.0 * left);
    let tooth = p.length * 0.09;
    let bite = |i: i32| format!("L{}", at(along + if i % 2 == 1 { tooth } else { -tooth }, wide * (1.0 - i as f64 / 2.5)));
    let edge: String = (1..5).map(bite).collect();
    let rib = at(p.length * (0.5 + 0.4 * left), 0.0);
    let (first, one, other, last) = (at(bx, by), at(along, wide), at(along, -wide), at(bx, -by));
    format!(
        r#"<path d="M{x:.1} {y:.1}L{rib}" fill="none" stroke="{dark}" stroke-width="1.2" stroke-linecap="round"/><path d="M{x:.1} {y:.1}Q{first} {one}{edge}L{other}Q{last} {x:.1} {y:.1}Z" fill="{fill}" stroke="{dark}"/>"#
    )
}

/// The drawing with bites taken out of both sides of its stem, and the pale flesh showing at their edges.
fn bite_out(shapes: &str, trunk: &Part, count: u32) -> String {
    let (ux, uy, r) = (cos(trunk.angle), sin(trunk.angle), trunk.width * 0.34);
    let spots: Vec<(f64, f64)> = (0..count)
        .map(|i| {
            let forward = trunk.length * (0.08 + 0.84 * (i as f64 * 0.38 % 1.0));
            let side = trunk.width * if i % 2 == 1 { 0.52 } else { -0.52 };
            (trunk.x + ux * forward - uy * side, trunk.y + uy * forward + ux * side)
        })
        .collect();
    let circles =
        |radius: f64, color: &str| -> String { spots.iter().map(|(x, y)| circle(*x, *y, radius, &format!(r#"fill="{color}""#))).collect() };
    // Pictures on one page share their names, so each kind of cut needs its own.
    let name = format!("{spots:?}{r}").bytes().fold(0xcbf29ce484222325u64, |hash, b| (hash ^ b as u64).wrapping_mul(0x100000001b3));
    let (half, x, y) = (trunk.width / 2.0, trunk.x, trunk.y);
    format!(
        r##"<defs><mask id="m{name:x}" maskUnits="userSpaceOnUse" x="-999" y="-999" width="1998" height="1998"><rect x="-999" y="-999" width="1998" height="1998" fill="#fff"/>{}</mask><clipPath id="c{name:x}"><rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{half:.1}" transform="rotate({:.1} {x:.1} {y:.1})"/></clipPath></defs><g mask="url(#m{name:x})">{shapes}<g clip-path="url(#c{name:x})">{}</g></g>"##,
        circles(r, "#000"),
        x - half,
        y - half,
        trunk.length + trunk.width,
        trunk.width,
        degrees(trunk.angle),
        circles(r + trunk.width * 0.13, "#efe3bd")
    )
}

/// A picture of a body. `eaten` is how far it has been grazed, as `grazed` tells it.
pub fn svg(parts: &[Part], eaten: u32, rules: &Rules) -> String {
    draw(parts, eaten, frame(parts), rules)
}

/// The side of a square that a body fills, however small it is.
pub fn extent(parts: &[Part]) -> f64 {
    let [left, top, right, bottom] = bounds(parts);
    (right - left).max(bottom - top) * 1.2 + 4.0
}

/// A picture that a whole body fills, however small it is.
pub fn close_up(parts: &[Part], rules: &Rules) -> String {
    framed(parts, extent(parts), rules)
}

/// A picture of a body in the middle of a square with this side.
pub fn framed(parts: &[Part], side: f64, rules: &Rules) -> String {
    let [left, top, right, bottom] = bounds(parts);
    draw(parts, 0, ((left + right - side) / 2.0, (top + bottom - side) / 2.0, side), rules)
}

fn draw(parts: &[Part], eaten: u32, (left, top, side): (f64, f64, f64), rules: &Rules) -> String {
    let leaves = 1.0 - eaten.min(GRAZED_STEPS) as f64 / GRAZED_STEPS as f64 * 0.75; // buds always stay
    let mut shapes = String::new();
    for kind in DRAW_ORDER {
        for p in parts.iter().filter(|p| p.kind == kind) {
            shapes += &if eaten > 0 && kind == Kind::Leaf { bitten_leaf(p, leaves) } else { shape(p, rules) };
        }
    }
    if eaten > GRAZED_STEPS {
        shapes = bite_out(&shapes, &parts[0], 2 * (eaten - GRAZED_STEPS));
    }
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" viewBox="{left:.1} {top:.1} {side:.1} {side:.1}" aria-hidden="true">{shapes}</svg>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::body::grow;
    use engine::genome::split;
    use serde_json::Value;

    /// The text without its numbers, attributes in order of name, and the numbers. Names made from a checksum are left out.
    fn take_apart(svg: &str) -> (Vec<String>, Vec<f64>) {
        let (mut shapes, mut numbers) = (vec![], vec![]);
        for tag in svg.split('<').skip(1) {
            let mut words: Vec<&str> =
                tag.trim_end_matches('>').trim_end_matches('/').split("\" ").map(|w| w.trim_end_matches('"')).collect();
            words[1..].sort();
            for word in words {
                if word.contains("url(") || word.contains("id=") {
                    continue;
                }
                let digit = |c: char| c.is_ascii_digit() || c == '.' || c == '-';
                numbers.extend(word.split(|c| !digit(c)).filter_map(|n| n.parse::<f64>().ok()));
                shapes.push(word.replace(digit, ""));
            }
        }
        (shapes, numbers)
    }

    #[test]
    fn pictures_are_like_those_of_python() {
        let rules = Rules::usual();
        let found = std::fs::read_to_string("tests/pictures.json").expect("run `uv run app/export.py` first");
        let pictures: Vec<Value> = serde_json::from_str(&found).unwrap();
        assert!(pictures.len() >= 200);
        for (i, p) in pictures.iter().enumerate() {
            let dna: Vec<f64> = p["dna"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
            let parts = grow(&split(&dna), &rules);
            assert_eq!(looks(&parts, &rules), p["looks"], "picture {i}");
            let (own, theirs) =
                (take_apart(&svg(&parts, p["eaten"].as_u64().unwrap() as u32, &rules)), take_apart(p["svg"].as_str().unwrap()));
            assert_eq!(own.0, theirs.0, "picture {i}");
            assert_eq!(own.1.len(), theirs.1.len(), "picture {i}");
            // Rounding may go either way in the last digit.
            assert!(
                own.1.iter().zip(&theirs.1).all(|(a, b)| (a - b).abs() < 0.11 || (a - b).abs() == 1.0 && a.fract() == 0.0),
                "picture {i}"
            );
        }
    }
}
