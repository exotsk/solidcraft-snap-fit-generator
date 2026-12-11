pub type Pt = [f64; 2];
pub type Poly = Vec<Pt>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motif {
    Hex,
    Diamond,
    Slot,
    SlantedSlot,
    Voronoi,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Grid,
    Contour,
    Poisson,
    BlueNoise,
    BetweenGuides,
}

#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub motif: Motif,
    pub layout: Layout,
    pub trim: bool,
    pub hole_size: f64,
    pub web: f64,
    pub border: f64,
    pub density: f64,
    pub angle_deg: f64,
    pub seed: u64,
    pub size_variation: f64,
    pub size_gradient: f64,
    pub vertical_axis: Option<Pt>,
    pub nozzle_diameter: f64,
    pub web_lines: f64,
    pub max_bridge_span: f64,
}

fn point2(value: &serde_json::Value) -> Result<Pt, String> {
    let a = value.as_array().ok_or("missing sketch point")?;
    if a.len() != 2 {
        return Err("sketch point must have two coordinates".into());
    }
    Ok([
        a[0].as_f64().ok_or("invalid sketch x")?,
        a[1].as_f64().ok_or("invalid sketch y")?,
    ])
}

fn curve_points(curve: &serde_json::Value) -> Result<Poly, String> {
    match curve["type"].as_str().unwrap_or("") {
        "line" => Ok(vec![point2(&curve["start_at"])?, point2(&curve["end_at"])?]),
        "circle" => {
            let center = point2(&curve["center_at"])?;
            let radius = curve["radius"].as_f64().ok_or("circle has no radius")?;
            Ok(regular(center, radius, 64, 0.0))
        }
        "arc" => {
            let center = point2(&curve["center_at"])?;
            let start = point2(&curve["start_at"])?;
            let end = point2(&curve["end_at"])?;
            let r = ((start[0] - center[0]).powi(2) + (start[1] - center[1]).powi(2)).sqrt();
            let first = (start[1] - center[1]).atan2(start[0] - center[0]);
            let last = (end[1] - center[1]).atan2(end[0] - center[0]);
            let mut sweep = last - first;
            while sweep > std::f64::consts::PI {
                sweep -= std::f64::consts::TAU;
            }
            while sweep < -std::f64::consts::PI {
                sweep += std::f64::consts::TAU;
            }
            let steps = ((sweep.abs() / std::f64::consts::TAU) * 64.0)
                .ceil()
                .max(4.0) as usize;
            Ok((0..=steps)
                .map(|i| {
                    let a = first + sweep * i as f64 / steps as f64;
                    [center[0] + r * a.cos(), center[1] + r * a.sin()]
                })
                .collect())
        }
        "ellipse" => {
            let center = point2(&curve["center_at"])?;
            let major = point2(&curve["major_at"])?;
            let minor_radius = curve["minor_radius"]
                .as_f64()
                .ok_or("ellipse has no minor radius")?;
            let axis = [major[0] - center[0], major[1] - center[1]];
            let major_radius = (axis[0] * axis[0] + axis[1] * axis[1]).sqrt();
            if major_radius < 1e-8 {
                return Err("ellipse major axis is zero".into());
            }
            let u = [axis[0] / major_radius, axis[1] / major_radius];
            Ok((0..64)
                .map(|i| {
                    let a = std::f64::consts::TAU * i as f64 / 64.0;
                    [
                        center[0] + u[0] * major_radius * a.cos() - u[1] * minor_radius * a.sin(),
                        center[1] + u[1] * major_radius * a.cos() + u[0] * minor_radius * a.sin(),
                    ]
                })
                .collect())
        }
        kind => Err(format!(
            "unsupported sketch curve `{kind}`; use lines, arcs, circles or ellipses"
        )),
    }
}

pub fn sketch_guide(sketch: &serde_json::Value, id: &str) -> Result<Poly, String> {
    let curves = sketch["curves"].as_array().ok_or("sketch has no curves")?;
    let curve = curves
        .iter()
        .find(|c| c["id"].as_str() == Some(id))
        .ok_or_else(|| format!("guide curve `{id}` not found in zone sketch"))?;
    if matches!(curve["type"].as_str(), Some("circle" | "ellipse")) {
        return Err("guides must be open lines or arcs".into());
    }
    curve_points(curve)
}

pub fn sketch_loop(
    sketch: &serde_json::Value,
    curve_ids: &[serde_json::Value],
) -> Result<Poly, String> {
    let curves = sketch["curves"].as_array().ok_or("sketch has no curves")?;
    if curve_ids.is_empty() {
        return Err("selected sketch profile has no boundary".into());
    }
    let mut segments = Vec::new();
    for id in curve_ids {
        let name = id.as_str().ok_or("invalid sketch curve id")?;
        let curve = curves
            .iter()
            .find(|c| c["id"].as_str() == Some(name))
            .ok_or_else(|| format!("sketch curve `{name}` not found"))?;
        segments.push(curve_points(curve)?);
    }
    if segments.len() == 1 && matches!(segments[0].len(), 64) {
        return Ok(segments.remove(0));
    }
    let mut best = None;
    for reverse_first in [false, true] {
        let mut result: Poly = Vec::new();
        for (i, segment) in segments.iter().enumerate() {
            let mut part = segment.clone();
            if i == 0 {
                if reverse_first {
                    part.reverse();
                }
            } else if let Some(&last) = result.last() {
                let dist_start =
                    ((last[0] - part[0][0]).powi(2) + (last[1] - part[0][1]).powi(2)).sqrt();
                let end = part[part.len() - 1];
                let dist_end = ((last[0] - end[0]).powi(2) + (last[1] - end[1]).powi(2)).sqrt();
                if dist_end < dist_start {
                    part.reverse();
                }
            }
            if i > 0 {
                part.remove(0);
            }
            result.extend(part);
        }
        if result.len() >= 3 {
            let first = result[0];
            let last = result[result.len() - 1];
            let gap = ((first[0] - last[0]).powi(2) + (first[1] - last[1]).powi(2)).sqrt();
            if best
                .as_ref()
                .is_none_or(|(old_gap, _): &(f64, Poly)| gap < *old_gap)
            {
                best = Some((gap, result));
            }
        }
    }
    let (gap, mut result) = best.ok_or("sketch contour is not closed")?;
    if gap > 0.05 {
        return Err("sketch contour is not closed".into());
    }
    result.pop();
    Ok(result)
}

fn bounds(poly: &Poly) -> (Pt, Pt) {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for p in poly {
        for axis in 0..2 {
            lo[axis] = lo[axis].min(p[axis]);
            hi[axis] = hi[axis].max(p[axis]);
        }
    }
    (lo, hi)
}

fn signed_area(poly: &Poly) -> f64 {
    (0..poly.len())
        .map(|i| {
            let a = poly[i];
            let b = poly[(i + 1) % poly.len()];
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        * 0.5
}

fn contains(poly: &Poly, p: Pt) -> bool {
    let mut inside = false;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
    }
    inside
}

fn edge_distance(p: Pt, a: Pt, b: Pt) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 1e-12 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    ((p[0] - a[0] - t * dx).powi(2) + (p[1] - a[1] - t * dy).powi(2)).sqrt()
}

fn distance_to_boundary(poly: &Poly, p: Pt) -> f64 {
    (0..poly.len())
        .map(|i| edge_distance(p, poly[i], poly[(i + 1) % poly.len()]))
        .fold(f64::INFINITY, f64::min)
}

fn segments_cross(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    let cross = |p: Pt, q: Pt, r: Pt| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    let ab_c = cross(a, b, c);
    let ab_d = cross(a, b, d);
    let cd_a = cross(c, d, a);
    let cd_b = cross(c, d, b);
    ab_c * ab_d < -1e-12 && cd_a * cd_b < -1e-12
}

fn fits(candidate: &Poly, zone: &Poly, exclusions: &[Poly], border: f64) -> bool {
    if candidate.len() < 3 || signed_area(candidate).abs() < 0.1 {
        return false;
    }
    for i in 0..candidate.len() {
        let a = candidate[i];
        let b = candidate[(i + 1) % candidate.len()];
        if (0..zone.len()).any(|j| segments_cross(a, b, zone[j], zone[(j + 1) % zone.len()])) {
            return false;
        }
        if exclusions.iter().any(|hole| {
            (0..hole.len()).any(|j| segments_cross(a, b, hole[j], hole[(j + 1) % hole.len()]))
        }) {
            return false;
        }
        for p in [a, [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]] {
            if !contains(zone, p) || distance_to_boundary(zone, p) < border - 1e-6 {
                return false;
            }
            if exclusions
                .iter()
                .any(|hole| contains(hole, p) || distance_to_boundary(hole, p) < border - 1e-6)
            {
                return false;
            }
        }
    }
    if exclusions
        .iter()
        .any(|hole| hole.iter().any(|&p| contains(candidate, p)))
    {
        return false;
    }
    true
}

fn regular(center: Pt, radius: f64, sides: usize, rotation: f64) -> Poly {
    (0..sides)
        .map(|i| {
            let angle = rotation + std::f64::consts::TAU * i as f64 / sides as f64;
            [
                center[0] + radius * angle.cos(),
                center[1] + radius * angle.sin(),
            ]
        })
        .collect()
}

fn capsule(center: Pt, length: f64, width: f64, angle: f64) -> Poly {
    let radius = width / 2.0;
    let straight = (length - width).max(0.0) / 2.0;
    let mut pts = Vec::new();
    for i in 0..=8 {
        let theta = -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * i as f64 / 8.0;
        pts.push([straight + radius * theta.cos(), radius * theta.sin()]);
    }
    for i in 0..=8 {
        let theta = std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * i as f64 / 8.0;
        pts.push([-straight + radius * theta.cos(), radius * theta.sin()]);
    }
    let (c, s) = (angle.cos(), angle.sin());
    pts.into_iter()
        .map(|p| {
            [
                center[0] + c * p[0] - s * p[1],
                center[1] + s * p[0] + c * p[1],
            ]
        })
        .collect()
}

fn clip_half_plane(poly: &Poly, f: impl Fn(Pt) -> f64) -> Poly {
    let mut out = Vec::new();
    if poly.is_empty() {
        return out;
    }
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        let (fa, fb) = (f(a), f(b));
        if fa >= -1e-9 {
            out.push(a);
        }
        if (fa < -1e-9 && fb > 1e-9) || (fa > 1e-9 && fb < -1e-9) {
            let t = fa / (fa - fb);
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    out
}

fn inset_convex(poly: &Poly, margin: f64) -> Poly {
    let mut result = poly.clone();
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-8 {
            continue;
        }
        result = clip_half_plane(&result, |p| {
            (dx * (p[1] - a[1]) - dy * (p[0] - a[0])) / len - margin
        });
        if result.len() < 3 {
            break;
        }
    }
    result
}

fn hash01(seed: u64, x: i32, y: i32) -> f64 {
    let mut z = seed
        ^ (x as i64 as u64).wrapping_mul(0x9e3779b97f4a7c15)
        ^ (y as i64 as u64).wrapping_mul(0xbf58476d1ce4e5b9);
    z ^= z >> 30;
    z = z.wrapping_mul(0xbf58476d1ce4e5b9);
    z ^= z >> 27;
    z = z.wrapping_mul(0x94d049bb133111eb);
    z ^= z >> 31;
    z as f64 / u64::MAX as f64
}

fn is_convex(poly: &Poly) -> bool {
    let sign = signed_area(poly).signum();
    (0..poly.len()).all(|i| {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        let c = poly[(i + 2) % poly.len()];
        ((b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])) * sign >= -1e-8
    })
}

fn clip_to_zone(candidate: &Poly, zone: &Poly, border: f64) -> Poly {
    let mut result = candidate.clone();
    let sign = signed_area(zone).signum();
    for i in 0..zone.len() {
        let a = zone[i];
        let b = zone[(i + 1) % zone.len()];
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let length = (dx * dx + dy * dy).sqrt();
        if length < 1e-8 {
            continue;
        }
        result = clip_half_plane(&result, |p| {
            sign * (dx * (p[1] - a[1]) - dy * (p[0] - a[0])) / length - border - 0.01
        });
        if result.len() < 3 {
            break;
        }
    }
    result
}

fn hole_at(center: Pt, settings: Settings) -> Poly {
    match settings.motif {
        Motif::Hex => regular(center, settings.hole_size / 2.0, 6, 0.0),
        Motif::Diamond => regular(
            center,
            settings.hole_size / 2.0,
            4,
            std::f64::consts::FRAC_PI_4,
        ),
        Motif::Slot => capsule(
            center,
            settings.hole_size * 1.8,
            settings.hole_size * 0.4,
            0.0,
        ),
        Motif::SlantedSlot => capsule(
            center,
            settings.hole_size * 1.8,
            settings.hole_size * 0.4,
            settings.angle_deg.to_radians(),
        ),
        Motif::Voronoi => unreachable!(),
    }
}

fn envelope(settings: Settings) -> f64 {
    if matches!(settings.motif, Motif::Slot | Motif::SlantedSlot) {
        settings.hole_size * 1.8
    } else {
        settings.hole_size
    }
}

fn arc_point(path: &Poly, fraction: f64) -> Pt {
    if path.len() == 1 {
        return path[0];
    }
    let lengths: Vec<f64> = path
        .windows(2)
        .map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt())
        .collect();
    let mut remaining = fraction.clamp(0.0, 1.0) * lengths.iter().sum::<f64>();
    for (i, &length) in lengths.iter().enumerate() {
        if remaining <= length || i + 1 == lengths.len() {
            let t = if length > 1e-8 {
                (remaining / length).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return [
                path[i][0] + (path[i + 1][0] - path[i][0]) * t,
                path[i][1] + (path[i + 1][1] - path[i][1]) * t,
            ];
        }
        remaining -= length;
    }
    *path.last().unwrap()
}

fn path_length(path: &Poly) -> f64 {
    path.windows(2)
        .map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt())
        .sum()
}

fn horizontal_span(poly: &Poly, vertical: Pt) -> f64 {
    let vertical_length = vertical[0].hypot(vertical[1]);
    if vertical_length < 1e-8 { return f64::INFINITY; }
    let up = [vertical[0] / vertical_length, vertical[1] / vertical_length];
    let projected: Poly = poly.iter().map(|p| [p[0] * up[1] - p[1] * up[0], p[0] * up[0] + p[1] * up[1]]).collect();
    let mut levels: Vec<f64> = projected.iter().map(|p| p[1]).collect();
    levels.sort_by(f64::total_cmp);
    levels.dedup_by(|a, b| (*a - *b).abs() < 1e-8);
    let mut samples = levels.clone();
    samples.extend(levels.windows(2).map(|w| (w[0] + w[1]) / 2.0));
    let mut maximum: f64 = 0.0;
    for level in samples {
        let mut crossings = Vec::new();
        for i in 0..projected.len() {
            let a = projected[i];
            let b = projected[(i + 1) % projected.len()];
            if (a[1] - b[1]).abs() < 1e-9 {
                if (level - a[1]).abs() < 1e-8 { crossings.extend([a[0], b[0]]); }
            } else if level >= a[1].min(b[1]) - 1e-8 && level <= a[1].max(b[1]) + 1e-8 {
                let t = (level - a[1]) / (b[1] - a[1]);
                crossings.push(a[0] + (b[0] - a[0]) * t);
            }
        }
        if crossings.len() >= 2 {
            maximum = maximum.max(crossings.iter().copied().fold(f64::NEG_INFINITY, f64::max)
                - crossings.iter().copied().fold(f64::INFINITY, f64::min));
        }
    }
    maximum
}

fn print_safe(hole: &Poly, settings: Settings) -> bool {
    settings.vertical_axis.is_none_or(|axis| horizontal_span(hole, axis) <= settings.max_bridge_span + 1e-8)
}

fn regular_candidates(
    zone: &Poly,
    settings: Settings,
    guides: Option<(&Poly, &Poly)>,
    pitch: f64,
) -> Result<Vec<Pt>, String> {
    let (lo, hi) = bounds(zone);
    let mut points = Vec::new();
    match settings.layout {
        Layout::Grid | Layout::BlueNoise => unreachable!(),
        Layout::Poisson => {
            // Deterministic dart throwing. The bounding-diameter check is conservative for slots.
            let min_distance =
                (envelope(settings) + settings.web) * (100.0 / settings.density).sqrt();
            let target = (((hi[0] - lo[0]) * (hi[1] - lo[1])) / (min_distance * min_distance) * 1.8)
                .ceil()
                .min(120.0) as usize;
            for attempt in 0..(target * 100).min(12000) {
                let center = [
                    lo[0] + (hi[0] - lo[0]) * hash01(settings.seed, attempt as i32, 0),
                    lo[1] + (hi[1] - lo[1]) * hash01(settings.seed, attempt as i32, 1),
                ];
                if points
                    .iter()
                    .all(|p: &Pt| (p[0] - center[0]).hypot(p[1] - center[1]) >= min_distance)
                {
                    points.push(center);
                }
                if points.len() >= target {
                    break;
                }
            }
        }
        Layout::Contour => {
            let orientation = signed_area(zone).signum();
            let max_level = ((hi[0] - lo[0]).min(hi[1] - lo[1]) / (2.0 * pitch))
                .ceil()
                .min(32.0) as usize;
            for level in 0..max_level {
                let inset = settings.border + envelope(settings) / 2.0 + level as f64 * pitch;
                for i in 0..zone.len() {
                    let a = zone[i];
                    let b = zone[(i + 1) % zone.len()];
                    let dx = b[0] - a[0];
                    let dy = b[1] - a[1];
                    let length = dx.hypot(dy);
                    if length < 1e-8 {
                        continue;
                    }
                    let count = (length / pitch).floor().max(1.0) as usize;
                    for j in 0..count {
                        let t = (j as f64 + 0.5) / count as f64;
                        points.push([
                            a[0] + t * dx - orientation * dy / length * inset,
                            a[1] + t * dy + orientation * dx / length * inset,
                        ]);
                    }
                }
            }
        }
        Layout::BetweenGuides => {
            let (a, b) = guides.ok_or("select two open sketch curves as guides")?;
            if a.len() < 2 || b.len() < 2 {
                return Err("guides must contain at least two points".into());
            }
            let same = (a[0][0] - b[0][0]).hypot(a[0][1] - b[0][1])
                + (a[a.len() - 1][0] - b[b.len() - 1][0])
                    .hypot(a[a.len() - 1][1] - b[b.len() - 1][1]);
            let reversed = (a[0][0] - b[b.len() - 1][0]).hypot(a[0][1] - b[b.len() - 1][1])
                + (a[a.len() - 1][0] - b[0][0]).hypot(a[a.len() - 1][1] - b[0][1]);
            let reversed_b = if reversed < same {
                Some(b.iter().copied().rev().collect::<Poly>())
            } else {
                None
            };
            let b = reversed_b.as_ref().unwrap_or(b);
            let along = path_length(a).max(path_length(b));
            let columns = (along / pitch).floor().max(1.0).min(120.0) as usize;
            let across = (0..=10)
                .map(|i| {
                    let t = i as f64 / 10.0;
                    let pa = arc_point(a, t);
                    let pb = arc_point(b, t);
                    (pb[0] - pa[0]).hypot(pb[1] - pa[1])
                })
                .fold(f64::INFINITY, f64::min);
            let rows = (across / pitch).floor().max(1.0).min(32.0) as usize;
            for row in 0..rows {
                let across_t = (row as f64 + 0.5) / rows as f64;
                for col in 0..columns {
                    let along_t = (col as f64 + 0.5) / columns as f64;
                    let pa = arc_point(a, along_t);
                    let pb = arc_point(b, along_t);
                    points.push([
                        pa[0] + (pb[0] - pa[0]) * across_t,
                        pa[1] + (pb[1] - pa[1]) * across_t,
                    ]);
                }
            }
        }
    }
    if points.len() > 2000 {
        return Err("too many pattern candidates; increase hole size or reduce density".into());
    }
    Ok(points)
}

pub fn generate(zone: &Poly, exclusions: &[Poly], settings: Settings) -> Result<Vec<Poly>, String> {
    generate_with_guides(zone, exclusions, settings, None)
}

pub fn generate_with_guides(
    zone: &Poly,
    exclusions: &[Poly],
    settings: Settings,
    guides: Option<(&Poly, &Poly)>,
) -> Result<Vec<Poly>, String> {
    if zone.len() < 3 || signed_area(zone).abs() < 1.0 {
        return Err("zone must be a closed region".into());
    }
    if !(1.0..=100.0).contains(&settings.density)
        || settings.hole_size < 0.8
        || settings.web < 0.4
        || settings.border < 0.0
    {
        return Err("invalid hole size, density, web, or border".into());
    }
    if !(0.0..=100.0).contains(&settings.size_variation)
        || !(-100.0..=100.0).contains(&settings.size_gradient)
    {
        return Err("size variation must be 0..100% and gradient -100..100%".into());
    }
    if let Some(axis) = settings.vertical_axis {
        if axis[0].hypot(axis[1]) < 0.2 { return Err("vertical FDM mode needs an upright sketch plane".into()); }
        if settings.nozzle_diameter < 0.2 || !(2.0..=8.0).contains(&settings.web_lines) || settings.max_bridge_span < 0.8 {
            return Err("invalid vertical FDM nozzle, web lines or span".into());
        }
        let required = settings.nozzle_diameter * settings.web_lines;
        if settings.web + 1e-8 < required {
            return Err(format!("vertical FDM needs a web of at least {required:.2} mm for the selected nozzle and line count"));
        }
    }
    if settings.trim && !is_convex(zone) {
        return Err(
            "trim to boundary currently needs a convex zone; use whole holes for this contour"
                .into(),
        );
    }
    if settings.motif == Motif::Voronoi && settings.layout != Layout::Grid {
        return Err("Voronoi cells define their own distribution; choose Grid layout".into());
    }
    let (lo, hi) = bounds(zone);
    let scale = (100.0 / settings.density).sqrt();
    let pitch = (settings.hole_size + settings.web) * scale;
    let mut holes = Vec::new();
    if settings.motif == Motif::Voronoi {
        let nx = ((hi[0] - lo[0]) / pitch).ceil() as i32 + 4;
        let ny = ((hi[1] - lo[1]) / pitch).ceil() as i32 + 4;
        if nx * ny > 256 {
            return Err("too many cells; increase hole size or reduce density".into());
        }
        let mut seeds = Vec::new();
        for iy in -2..ny - 2 {
            for ix in -2..nx - 2 {
                let center = [
                    lo[0]
                        + (ix as f64 + 0.5 + 0.3 * (2.0 * hash01(settings.seed, ix, iy) - 1.0))
                            * pitch,
                    lo[1]
                        + (iy as f64 + 0.5 + 0.3 * (2.0 * hash01(settings.seed + 1, ix, iy) - 1.0))
                            * pitch,
                ];
                seeds.push(center);
            }
        }
        for &seed in &seeds {
            if seed[0] < lo[0] || seed[0] > hi[0] || seed[1] < lo[1] || seed[1] > hi[1] {
                continue;
            }
            let mut cell = vec![lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]];
            for &other in &seeds {
                if seed == other {
                    continue;
                }
                let delta = [other[0] - seed[0], other[1] - seed[1]];
                let half = (other[0] * other[0] + other[1] * other[1]
                    - seed[0] * seed[0]
                    - seed[1] * seed[1])
                    * 0.5;
                cell = clip_half_plane(&cell, |p| half - p[0] * delta[0] - p[1] * delta[1]);
                if cell.len() < 3 {
                    break;
                }
            }
            if cell.len() < 3 {
                continue;
            }
            let hole = inset_convex(&cell, settings.web / 2.0);
            let hole = if settings.trim {
                clip_to_zone(&hole, zone, settings.border)
            } else {
                hole
            };
            if fits(&hole, zone, exclusions, settings.border) && print_safe(&hole, settings) {
                holes.push(hole);
            }
        }
    } else if settings.layout == Layout::BlueNoise {
        let mut placed: Vec<(Pt, f64)> = Vec::new();
        for attempt in 0..12000 {
            let center = [
                lo[0] + (hi[0] - lo[0]) * hash01(settings.seed, attempt, 0),
                lo[1] + (hi[1] - lo[1]) * hash01(settings.seed, attempt, 1),
            ];
            let x_fraction = if hi[0] - lo[0] > 1e-8 {
                (center[0] - lo[0]) / (hi[0] - lo[0])
            } else {
                0.5
            };
            let trend = if settings.size_gradient >= 0.0 {
                x_fraction
            } else {
                1.0 - x_fraction
            };
            let blend = settings.size_gradient.abs() / 100.0;
            let size_fraction = (1.0 - blend) * hash01(settings.seed, attempt, 2) + blend * trend;
            let size = (settings.hole_size
                * (1.0 - settings.size_variation / 100.0 * (1.0 - size_fraction)))
                .max(0.8);
            let local = Settings {
                hole_size: size,
                ..settings
            };
            let radius = envelope(local) / 2.0;
            if placed.iter().any(|(p, r)| {
                (p[0] - center[0]).hypot(p[1] - center[1]) < (radius + r + settings.web) * scale
            }) {
                continue;
            }
            let hole = hole_at(center, local);
            let hole = if settings.trim {
                clip_to_zone(&hole, zone, settings.border)
            } else {
                hole
            };
            if fits(&hole, zone, exclusions, settings.border) && print_safe(&hole, settings) {
                placed.push((center, radius));
                holes.push(hole);
            }
            if holes.len() == 120 {
                break;
            }
        }
    } else if settings.layout != Layout::Grid {
        let min_distance = (envelope(settings) + settings.web) * scale;
        let candidates = regular_candidates(zone, settings, guides, min_distance)?;
        let mut centers: Vec<Pt> = Vec::new();
        for center in candidates {
            if centers
                .iter()
                .any(|p| (p[0] - center[0]).hypot(p[1] - center[1]) < min_distance - 1e-8)
            {
                continue;
            }
            let hole = hole_at(center, settings);
            let hole = if settings.trim {
                clip_to_zone(&hole, zone, settings.border)
            } else {
                hole
            };
            if fits(&hole, zone, exclusions, settings.border) && print_safe(&hole, settings) {
                centers.push(center);
                holes.push(hole);
            }
        }
    } else {
        let (step_x, step_y) = match settings.motif {
            Motif::Slot | Motif::SlantedSlot => {
                let angle = if settings.motif == Motif::Slot {
                    0.0
                } else {
                    settings.angle_deg.to_radians()
                };
                let (c, s) = (angle.cos().abs(), angle.sin().abs());
                let length = settings.hole_size * 1.8;
                let width = settings.hole_size * 0.4;
                (
                    (length * c + width * s + settings.web) * scale,
                    (length * s + width * c + settings.web) * scale,
                )
            }
            _ => (pitch, pitch),
        };
        let nx = ((hi[0] - lo[0]) / step_x).ceil() as i32 + 1;
        let ny = ((hi[1] - lo[1]) / step_y).ceil() as i32 + 1;
        if nx * ny > 256 {
            return Err("too many cells; increase hole size or reduce density".into());
        }
        for iy in 0..ny {
            for ix in 0..nx {
                let stagger = if settings.motif == Motif::Hex && iy % 2 == 1 {
                    0.5
                } else {
                    0.0
                };
                let center = [
                    lo[0] + (ix as f64 + 0.5 + stagger) * step_x,
                    lo[1] + (iy as f64 + 0.5) * step_y,
                ];
                let hole = hole_at(center, settings);
                let hole = if settings.trim {
                    clip_to_zone(&hole, zone, settings.border)
                } else {
                    hole
                };
                if fits(&hole, zone, exclusions, settings.border) && print_safe(&hole, settings) {
                    holes.push(hole);
                }
            }
        }
    }
    if holes.len() > 120 {
        return Err("more than 120 holes; increase hole size or reduce density".into());
    }
    if holes.is_empty() {
        return Err("no holes fit inside the selected contour and print limits; reduce hole size, border or vertical span restrictions".into());
    }
    Ok(holes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn zone() -> Poly {
        vec![[0.0, 0.0], [40.0, 0.0], [40.0, 30.0], [0.0, 30.0]]
    }

    fn settings(motif: Motif) -> Settings {
        Settings {
            motif,
            layout: Layout::Grid,
            trim: false,
            hole_size: 4.0,
            web: 1.0,
            border: 1.0,
            density: 80.0,
            angle_deg: 45.0,
            seed: 7,
            size_variation: 65.0,
            size_gradient: 0.0,
            vertical_axis: None,
            nozzle_diameter: 0.4,
            web_lines: 4.0,
            max_bridge_span: 5.0,
        }
    }

    #[test]
    fn every_motif_generates_closed_holes_inside_the_zone() {
        for motif in [
            Motif::Hex,
            Motif::Diamond,
            Motif::Slot,
            Motif::SlantedSlot,
            Motif::Voronoi,
        ] {
            let holes = generate(&zone(), &[], settings(motif)).unwrap();
            assert!(!holes.is_empty(), "{motif:?}");
            assert!(
                holes.iter().all(|h| h.len() >= 3
                    && h.iter()
                        .all(|&p| p[0] > 0.0 && p[0] < 40.0 && p[1] > 0.0 && p[1] < 30.0)),
                "{motif:?}"
            );
        }
    }

    #[test]
    fn density_changes_hole_count_and_exclusions_stay_solid() {
        let many = generate(&zone(), &[], settings(Motif::Hex)).unwrap();
        let few = generate(
            &zone(),
            &[],
            Settings {
                density: 35.0,
                ..settings(Motif::Hex)
            },
        )
        .unwrap();
        assert!(many.len() > few.len());
        let blocked = vec![[15.0, 10.0], [25.0, 10.0], [25.0, 20.0], [15.0, 20.0]];
        let holes = generate(&zone(), &[blocked], settings(Motif::Hex)).unwrap();
        assert!(holes.len() < many.len());
    }

    #[test]
    fn new_distributions_stay_inside_zone_and_are_repeatable() {
        for layout in [Layout::Contour, Layout::Poisson, Layout::BetweenGuides] {
            let s = Settings {
                layout,
                ..settings(Motif::Hex)
            };
            let a = vec![[2.0, 3.0], [38.0, 3.0]];
            let b = vec![[2.0, 27.0], [38.0, 27.0]];
            let guides = if layout == Layout::BetweenGuides {
                Some((&a, &b))
            } else {
                None
            };
            let first = generate_with_guides(&zone(), &[], s, guides).unwrap();
            let second = generate_with_guides(&zone(), &[], s, guides).unwrap();
            assert_eq!(first, second, "{layout:?}");
            assert!(!first.is_empty(), "{layout:?}");
            assert!(
                first.iter().all(|h| fits(h, &zone(), &[], s.border)),
                "{layout:?}"
            );
        }
    }

    #[test]
    fn trim_keeps_partial_holes_inside_convex_zone() {
        let s = Settings {
            trim: true,
            border: 0.5,
            ..settings(Motif::Hex)
        };
        let trimmed = generate(&zone(), &[], s).unwrap();
        let whole = generate(&zone(), &[], Settings { trim: false, ..s }).unwrap();
        assert!(trimmed.len() >= whole.len());
        assert!(trimmed.iter().all(|h| fits(h, &zone(), &[], s.border)));
    }

    #[test]
    fn blue_noise_varies_hole_sizes_and_respects_spacing() {
        let s = Settings {
            layout: Layout::BlueNoise,
            size_variation: 80.0,
            size_gradient: 100.0,
            ..settings(Motif::Hex)
        };
        let holes = generate(&zone(), &[], s).unwrap();
        assert!(holes.len() > 5);
        let widths: Vec<f64> = holes
            .iter()
            .map(|h| bounds(h).1[0] - bounds(h).0[0])
            .collect();
        assert!(
            widths.iter().copied().fold(f64::NEG_INFINITY, f64::max)
                - widths.iter().copied().fold(f64::INFINITY, f64::min)
                > 0.5
        );
        assert!(holes.iter().all(|h| fits(h, &zone(), &[], s.border)));
    }

    #[test]
    fn vertical_fdm_rejects_thin_webs_and_caps_opening_spans() {
        let unsafe_settings = Settings {
            vertical_axis: Some([0.0, 1.0]),
            ..settings(Motif::Voronoi)
        };
        assert!(generate(&zone(), &[], unsafe_settings).unwrap_err().contains("web of at least"));
        let safe_settings = Settings { web: 1.6, ..unsafe_settings };
        let holes = generate(&zone(), &[], safe_settings).unwrap();
        assert!(holes.iter().all(|h| horizontal_span(h, [0.0, 1.0]) <= 5.0 + 1e-8));
    }

    #[test]
    fn reads_closed_sketch_line_loop() {
        let sketch = json!({"curves": [
            {"id":"a","type":"line","start_at":[0,0],"end_at":[10,0]},
            {"id":"b","type":"line","start_at":[10,0],"end_at":[10,5]},
            {"id":"c","type":"line","start_at":[10,5],"end_at":[0,5]},
            {"id":"d","type":"line","start_at":[0,5],"end_at":[0,0]}
        ]});
        let ids = vec![json!("a"), json!("b"), json!("c"), json!("d")];
        assert_eq!(
            sketch_loop(&sketch, &ids).unwrap(),
            vec![[0.0, 0.0], [10.0, 0.0], [10.0, 5.0], [0.0, 5.0]]
        );
    }
}
