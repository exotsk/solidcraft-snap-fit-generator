wit_bindgen::generate!({ path: "wit", world: "command-plugin" });

mod core;
mod vent;

use core::*;
use craft::plugin::commands;
use craft::plugin::log;
use craft::plugin::types::{FieldFailure, PluginError};
use exports::craft::plugin::entry::Guest;
use serde_json::{json, Value};
use std::f64::consts::PI;

struct Plugin;

impl Guest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        log::log(log::Level::Info, &format!("SnapFit PLUGIN [{entry}]: {params}"));
        let params: Value = serde_json::from_str(&params).map_err(|e| invalid("params", e))?;
        match entry.as_str() {
            "snap-fit" | "snap_fit" => run_snap_fit(&params),
            "annular-snap" | "annular_snap" => run_annular_snap(&params),
            "snap-pin" | "snap_pin" => run_snap_pin(&params),
            "pcb-post" | "pcb_post" => run_pcb_post(&params),
            "lid-shell" | "lid_shell" => run_lid_shell(&params),
            "vent-field" | "vent_field" => run_vent_field(&params),
            _ => Err(invalid("entry", format!("unknown entry `{entry}`"))),
        }
    }
}

fn run_vent_field(params: &Value) -> Result<String, PluginError> {
    let target_info = parse_targets(params);
    let sketch_target = params["sketch"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(|s| json!(s))
        .or_else(|| {
            params["targets"].as_array().and_then(|items| {
                items.iter().find_map(|item| {
                    if matches!(
                        item["type"].as_str(),
                        Some("profile" | "sketch_profile" | "sketch")
                    ) {
                        item.get("sketch")
                            .filter(|v| v.is_string() || v.is_u64())
                            .cloned()
                            .or_else(|| item["name"].as_str().map(|s| json!(s)))
                    } else {
                        None
                    }
                })
            })
        })
        .or_else(|| get_all_sketches().last().map(|s| json!(s)))
        .ok_or_else(|| invalid("sketch", "draw a closed sketch on the wall first"))?;
    let inspect_str = commands::run(
        "sketch.inspect",
        &json!({"sketch": sketch_target}).to_string(),
    )?;
    let inspected: Value = serde_json::from_str(&inspect_str).map_err(|e| invalid("sketch", e))?;
    let sketch_name = inspected["name"].as_str().unwrap_or("selected sketch");
    let profiles = inspected["profiles"]
        .as_array()
        .ok_or_else(|| invalid("sketch", "sketch has no closed profiles"))?;
    let profile_index = params["targets"]
        .as_array()
        .and_then(|items| {
            items
                .iter()
                .find(|item| item["type"] == "profile" || item["type"] == "sketch_profile")
                .and_then(|item| item["index"].as_u64())
        })
        .or_else(|| params["profile_index"].as_u64())
        .unwrap_or(0) as usize;
    let profile = profiles
        .iter()
        .find(|p| p["index"].as_u64() == Some(profile_index as u64))
        .ok_or_else(|| invalid("profile_index", "closed sketch region not found"))?;
    let outer_ids = profile["curves"]
        .as_array()
        .ok_or_else(|| invalid("sketch", "region has no outline"))?;
    let zone = vent::sketch_loop(&inspected, outer_ids).map_err(|e| invalid("sketch", e))?;
    let mut exclusions = Vec::new();
    if let Some(holes) = profile["holes"].as_array() {
        for ids in holes {
            let loop_ids = ids
                .as_array()
                .ok_or_else(|| invalid("sketch", "invalid inner loop"))?;
            exclusions
                .push(vent::sketch_loop(&inspected, loop_ids).map_err(|e| invalid("sketch", e))?);
        }
    }
    let pattern = params["pattern"].as_str().unwrap_or("hex");
    let motif = match pattern {
        "hex" => vent::Motif::Hex,
        "diamond" => vent::Motif::Diamond,
        "slots" => vent::Motif::Slot,
        "slanted_slots" => vent::Motif::SlantedSlot,
        "voronoi" => vent::Motif::Voronoi,
        _ => {
            return Err(invalid(
                "pattern",
                "choose hex, diamond, slots, slanted_slots, or voronoi",
            ));
        }
    };
    let layout_name = params["layout"].as_str().unwrap_or("grid");
    let layout = match layout_name {
        "grid" => vent::Layout::Grid,
        "contour" => vent::Layout::Contour,
        "poisson" => vent::Layout::Poisson,
        "blue_noise" => vent::Layout::BlueNoise,
        "between_guides" => vent::Layout::BetweenGuides,
        _ => {
            return Err(invalid(
                "layout",
                "choose grid, contour, poisson, blue_noise, or between_guides",
            ));
        }
    };
    let vertical_axis = if params["vertical_fdm"].as_bool().unwrap_or(false) {
        let plane = &inspected["world_plane"];
        let px = parse_vec3_opt(plane.get("x_dir"))
            .ok_or_else(|| invalid("sketch", "missing sketch X axis"))?;
        let py = parse_vec3_opt(plane.get("y_dir"))
            .ok_or_else(|| invalid("sketch", "missing sketch Y axis"))?;
        Some([px.z(), py.z()])
    } else { None };
    let settings = vent::Settings {
        motif,
        layout,
        trim: params["trim_boundary"].as_bool().unwrap_or(false),
        hole_size: lid_number(params, "hole_size", 4.0, 0.8)?,
        web: lid_number(params, "web", 1.6, 0.4)?,
        border: lid_number(params, "border", 1.0, 0.0)?,
        density: lid_number(params, "density", 80.0, 1.0)?,
        angle_deg: lid_number(params, "angle_deg", 45.0, -180.0)?,
        seed: params["seed"].as_u64().unwrap_or(7),
        size_variation: lid_number(params, "size_variation", 65.0, 0.0)?,
        size_gradient: lid_number(params, "size_gradient", 0.0, -100.0)?,
        vertical_axis,
        nozzle_diameter: lid_number(params, "nozzle_diameter", 0.4, 0.2)?,
        web_lines: lid_number(params, "web_lines", 4.0, 2.0)?,
        max_bridge_span: lid_number(params, "max_bridge_span", 5.0, 0.8)?,
    };
    let guide_ids: Vec<&str> = params["guides"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| item["id"].as_str().or_else(|| item["curve"].as_str()))
        .collect();
    let guide_a = params["guide_a"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| guide_ids.first().copied());
    let guide_b = params["guide_b"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| guide_ids.get(1).copied());
    let guide_polys = if layout == vent::Layout::BetweenGuides {
        let a =
            guide_a.ok_or_else(|| invalid("guides", "select two open sketch curves as guides"))?;
        let b =
            guide_b.ok_or_else(|| invalid("guides", "select two open sketch curves as guides"))?;
        Some((
            vent::sketch_guide(&inspected, a).map_err(|e| invalid("guides", e))?,
            vent::sketch_guide(&inspected, b).map_err(|e| invalid("guides", e))?,
        ))
    } else {
        None
    };
    let guides = guide_polys.as_ref().map(|(a, b)| (a, b));
    let holes = vent::generate_with_guides(&zone, &exclusions, settings, guides)
        .map_err(|e| invalid("pattern", e))?;
    let body = extract_body_name(&params["body"])
        .or(target_info.body)
        .or_else(|| {
            let response = commands::run("inspect.measure", "{}").ok()?;
            let value: Value = serde_json::from_str(&response).ok()?;
            let bodies = value["bodies"].as_array()?;
            if bodies.len() == 1 {
                bodies[0]["name"].as_str().map(str::to_string)
            } else {
                None
            }
        })
        .ok_or_else(|| {
            invalid(
                "body",
                "select the wall body when the design has multiple bodies",
            )
        })?;
    let (bmin, bmax) =
        get_body_bbox(&body).ok_or_else(|| invalid("body", "cannot measure target body"))?;
    let plane = &inspected["world_plane"];
    let origin = parse_vec3_opt(plane.get("origin"))
        .ok_or_else(|| invalid("sketch", "missing sketch plane"))?;
    let x = parse_vec3_opt(plane.get("x_dir"))
        .ok_or_else(|| invalid("sketch", "missing sketch X axis"))?;
    let y = parse_vec3_opt(plane.get("y_dir"))
        .ok_or_else(|| invalid("sketch", "missing sketch Y axis"))?;
    let normal = x.cross(y).normalize()?;
    let center = Vec3::new(
        (bmin[0] + bmax[0]) / 2.0,
        (bmin[1] + bmax[1]) / 2.0,
        (bmin[2] + bmax[2]) / 2.0,
    );
    let inward_positive = center.sub(origin).dot(normal) >= 0.0;
    let flip = params["flip_direction"].as_bool().unwrap_or(false);
    let direction = if inward_positive != flip {
        "positive"
    } else {
        "negative"
    };
    let sketch_args = json!({"plane": {"origin": origin.to_array(), "x_dir": x.to_array(), "y_dir": y.to_array()},
        "name": format!("VentCuts_{}", get_all_sketches().len() + 1)});
    let sketch_res_str = commands::run("sketch.create", &sketch_args.to_string())?;
    let sketch_res: Value =
        serde_json::from_str(&sketch_res_str).map_err(|e| invalid("sketch.create", e))?;
    let cut_sketch = sketch_res["name"]
        .as_str()
        .ok_or_else(|| invalid("sketch.create", "missing sketch name"))?;
    for (i, polygon) in holes.iter().enumerate() {
        commands::run(
            "sketch.line",
            &json!({"sketch": cut_sketch, "points": polygon, "closed": true}).to_string(),
        )
        .map_err(|e| invalid("sketch.line", format!("vent {i}: {e}")))?;
    }
    let through_all = params["through_all"].as_bool().unwrap_or(false);
    let mut extrude = json!({"sketch": cut_sketch, "operation": "cut", "direction": direction,
        "targets": [body], "name": "Vent field"});
    if through_all {
        extrude["through_all"] = json!(true);
    } else {
        extrude["distance"] = json!(lid_number(params, "depth", 2.0, 0.2)?);
    }
    let result_str = commands::run("solid.extrude", &extrude.to_string())?;
    let result: Value =
        serde_json::from_str(&result_str).map_err(|e| invalid("solid.extrude", e))?;
    if !result["changed_bodies"]
        .as_array()
        .is_some_and(|bodies| bodies.iter().any(|b| b.as_str() == Some(&body)))
    {
        return Err(invalid(
            "sketch",
            "vent cuts did not intersect the target body; check plane and direction",
        ));
    }
    Ok(json!({"status": "success", "pattern": pattern, "layout": layout_name, "holes_count": holes.len(),
        "body": body, "sketch": sketch_name, "depth": if through_all { Value::Null } else { extrude["distance"].clone() },
        "through_all": through_all}).to_string())
}

// ---------------------------------------------------------------------------
// 3D Vector Math Helpers
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
struct Vec3([f64; 3]);

impl Vec3 {
    fn new(x: f64, y: f64, z: f64) -> Self {
        Vec3([x, y, z])
    }

    fn to_array(self) -> [f64; 3] {
        self.0
    }

    fn x(self) -> f64 { self.0[0] }
    fn y(self) -> f64 { self.0[1] }
    fn z(self) -> f64 { self.0[2] }

    fn add(self, o: Self) -> Self {
        Vec3([self.0[0] + o.0[0], self.0[1] + o.0[1], self.0[2] + o.0[2]])
    }

    fn sub(self, o: Self) -> Self {
        Vec3([self.0[0] - o.0[0], self.0[1] - o.0[1], self.0[2] - o.0[2]])
    }

    fn scale(self, s: f64) -> Self {
        Vec3([self.0[0] * s, self.0[1] * s, self.0[2] * s])
    }

    fn dot(self, o: Self) -> f64 {
        self.0[0] * o.0[0] + self.0[1] * o.0[1] + self.0[2] * o.0[2]
    }

    fn cross(self, o: Self) -> Self {
        Vec3([
            self.0[1] * o.0[2] - self.0[2] * o.0[1],
            self.0[2] * o.0[0] - self.0[0] * o.0[2],
            self.0[0] * o.0[1] - self.0[1] * o.0[0],
        ])
    }

    fn norm(self) -> f64 {
        self.dot(self).sqrt()
    }

    fn normalize(self) -> Result<Self, PluginError> {
        let n = self.norm();
        if n < 1e-9 {
            return Err(invalid("vector", "zero length vector"));
        }
        Ok(self.scale(1.0 / n))
    }

    fn perp(self) -> Self {
        let ref_v = if self.x().abs() < 0.9 {
            Vec3::new(1.0, 0.0, 0.0)
        } else {
            Vec3::new(0.0, 1.0, 0.0)
        };
        self.cross(ref_v).normalize().unwrap_or(Vec3::new(0.0, 0.0, 1.0))
    }

    fn rot(self, axis: Self, ang: f64) -> Self {
        let w = axis.cross(self);
        let c = ang.cos();
        let s = ang.sin();
        Vec3::new(
            self.x() * c + w.x() * s,
            self.y() * c + w.y() * s,
            self.z() * c + w.z() * s,
        )
    }
}

// ---------------------------------------------------------------------------
// SolidCraft CAD Operations
// ---------------------------------------------------------------------------

fn is_inside(body: &str, pt: Vec3) -> bool {
    let args = json!({
        "body": body,
        "points": [pt.to_array()],
    });
    if let Ok(res_str) = commands::run("inspect.classify_points", &args.to_string()) {
        if let Ok(val) = serde_json::from_str::<Value>(&res_str) {
            if let Some(results) = val["results"].as_array() {
                if let Some(first) = results.first() {
                    let cls = first["class"].as_str().unwrap_or("");
                    return cls == "inside" || cls == "on";
                }
            }
        }
    }
    false
}

fn get_body_bbox(body_name: &str) -> Option<([f64; 3], [f64; 3])> {
    let args = json!({ "bodies": [body_name] });
    let res_str = commands::run("inspect.measure", &args.to_string()).ok()?;
    let res: Value = serde_json::from_str(&res_str).ok()?;
    let bodies = res.get("bodies")?.as_array()?;
    let b = bodies.iter().find(|b| b.get("name").and_then(Value::as_str) == Some(body_name)).or_else(|| bodies.first())?;
    let bbox = b.get("bbox")?;
    let min = bbox.get("min")?.as_array()?;
    let max = bbox.get("max")?.as_array()?;
    if min.len() == 3 && max.len() == 3 {
        Some((
            [min[0].as_f64()?, min[1].as_f64()?, min[2].as_f64()?],
            [max[0].as_f64()?, max[1].as_f64()?, max[2].as_f64()?],
        ))
    } else {
        None
    }
}

fn clean_polygon(poly: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut cleaned: Vec<[f64; 2]> = Vec::new();
    for &pt in poly {
        if let Some(prev) = cleaned.last() {
            if (pt[0] - prev[0]).hypot(pt[1] - prev[1]) < 1e-5 {
                continue;
            }
        }
        cleaned.push(pt);
    }
    if cleaned.len() >= 2 {
        let first = cleaned[0];
        let last = cleaned[cleaned.len() - 1];
        if (first[0] - last[0]).hypot(first[1] - last[1]) < 1e-5 {
            cleaned.pop();
        }
    }
    cleaned
}

fn make_tool(
    anchor: Vec3,
    d: Vec3,
    n: Vec3,
    poly: &[[f64; 2]],
    w: f64,
    offset_t: f64,
    tool_name: &str,
) -> Result<String, PluginError> {
    let pts_closed = clean_polygon(poly);
    if pts_closed.len() < 3 {
        return Err(invalid("poly", "polygon must have at least 3 unique points"));
    }

    let t_dir = d.cross(n).normalize().unwrap_or(Vec3::new(0.0, 1.0, 0.0));
    let origin = anchor.add(t_dir.scale(offset_t));

    // Sketch plane with origin, X = d, Y = n
    let sketch_args = json!({
        "plane": {
            "origin": origin.to_array(),
            "x_dir": d.to_array(),
            "y_dir": n.to_array(),
        }
    });
    let sketch_res_str = commands::run("sketch.create", &sketch_args.to_string())?;
    let sketch_res: Value = serde_json::from_str(&sketch_res_str).map_err(|e| invalid("sketch", e))?;
    let sketch_name = sketch_res["name"]
        .as_str()
        .ok_or_else(|| invalid("sketch", "missing sketch name"))?;

    let line_args = json!({
        "sketch": sketch_name,
        "points": pts_closed,
        "closed": true,
    });
    commands::run("sketch.line", &line_args.to_string())?;

    let ext_args = json!({
        "sketch": sketch_name,
        "distance": w,
        "direction": "symmetric",
        "convention": "total_distance",
        "operation": "new",
        "body_name": tool_name,
    });
    let ext_res_str = commands::run("solid.extrude", &ext_args.to_string())?;
    let ext_res: Value = serde_json::from_str(&ext_res_str).map_err(|e| invalid("extrude", e))?;
    let body_name = ext_res["created_bodies"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|v| v.as_str())
        .unwrap_or(tool_name);

    Ok(body_name.to_string())
}

fn make_ring(
    center: Vec3,
    axis: Vec3,
    u: Vec3,
    poly_r: &[[f64; 2]],
    ring_name: &str,
) -> Result<String, PluginError> {
    let pts_closed = clean_polygon(poly_r);
    if pts_closed.len() < 3 {
        return Err(invalid("poly", "ring polygon must have at least 3 unique points"));
    }

    let sketch_args = json!({
        "plane": {
            "origin": center.to_array(),
            "x_dir": axis.to_array(),
            "y_dir": u.to_array(),
        }
    });
    let sketch_res_str = commands::run("sketch.create", &sketch_args.to_string())?;
    let sketch_res: Value = serde_json::from_str(&sketch_res_str).map_err(|e| invalid("sketch", e))?;
    let sketch_name = sketch_res["name"]
        .as_str()
        .ok_or_else(|| invalid("sketch", "missing sketch name"))?;

    let line_args = json!({
        "sketch": sketch_name,
        "points": pts_closed,
        "closed": true,
    });
    commands::run("sketch.line", &line_args.to_string())?;

    let rev_args = json!({
        "sketch": sketch_name,
        "axis": "x",
        "angle": "360 deg",
        "operation": "new",
        "body_name": ring_name,
    });
    let rev_res_str = commands::run("solid.revolve", &rev_args.to_string())?;
    let rev_res: Value = serde_json::from_str(&rev_res_str).map_err(|e| invalid("revolve", e))?;
    let body_name = rev_res["created_bodies"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|v| v.as_str())
        .unwrap_or(ring_name);

    Ok(body_name.to_string())
}

fn combine(target: &str, tool: &str, op: &str) -> Result<(), PluginError> {
    let args = json!({
        "target": target,
        "tools": [tool],
        "operation": op,
    });
    commands::run("solid.combine", &args.to_string())?;
    Ok(())
}

fn rename_body(body: &str, new_name: &str) -> Result<(), PluginError> {
    let args = json!({
        "body": body,
        "name": new_name,
    });
    let _ = commands::run("body.rename", &args.to_string());
    Ok(())
}

// ---------------------------------------------------------------------------
// Target & Selection parsing
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct TargetItem {
    kind: String,
    body: Option<String>,
    index: Option<usize>,
    point: Option<Vec3>,
}

#[derive(Default, Debug)]
struct SelectionInfo {
    body: Option<String>,
    body2: Option<String>,
    points: Vec<Vec3>,
    face_tools: Vec<Value>,
    targets: Vec<TargetItem>,
}

fn parse_vec3_opt(val: Option<&Value>) -> Option<Vec3> {
    let arr = val?.as_array()?;
    if arr.len() == 3 {
        let x = arr[0].as_f64()?;
        let y = arr[1].as_f64()?;
        let z = arr[2].as_f64()?;
        Some(Vec3::new(x, y, z))
    } else {
        None
    }
}

#[derive(Clone, Debug, Default)]
struct FaceData {
    index: usize,
    name: Option<String>,
    area: Option<f64>,
    centroid: Option<Vec3>,
    plane_normal: Option<Vec3>,
    point: Option<Vec3>,
    cylinder_axis: Option<Vec3>,
    cylinder_radius: Option<f64>,
    cylinder_point: Option<Vec3>,
}

#[derive(Clone, Debug, Default)]
struct EdgeData {
    index: usize,
    name: Option<String>,
    mid: Option<Vec3>,
    start: Option<Vec3>,
    end: Option<Vec3>,
}

fn get_body_faces(body: &str) -> Vec<FaceData> {
    let mut result = Vec::new();
    let args = json!({ "body": body });
    if let Ok(res_str) = commands::run("model.faces", &args.to_string()) {
        if let Ok(val) = serde_json::from_str::<Value>(&res_str) {
            let list = val.get("faces").and_then(Value::as_array).or_else(|| val.as_array());
            if let Some(faces) = list {
                for (i, f) in faces.iter().enumerate() {
                    let idx = f.get("index").and_then(Value::as_u64).map(|u| u as usize).unwrap_or(i);
                    let name = f.get("name").and_then(Value::as_str).map(|s| s.to_string());
                    let area = f.get("area").and_then(Value::as_f64);
                    let centroid = parse_vec3_opt(f.get("centroid"));
                    let plane_normal = parse_vec3_opt(f.get("plane_normal"));
                    let point = parse_vec3_opt(f.get("point"));
                    let mut cyl_axis = None;
                    let mut cyl_radius = None;
                    let mut cyl_pt = None;
                    if let Some(cyl) = f.get("cylinder").and_then(Value::as_object) {
                        cyl_axis = parse_vec3_opt(cyl.get("axis"));
                        cyl_radius = cyl.get("radius").and_then(Value::as_f64);
                        cyl_pt = parse_vec3_opt(cyl.get("point"));
                    }
                    result.push(FaceData {
                        index: idx,
                        name,
                        area,
                        centroid,
                        plane_normal,
                        point,
                        cylinder_axis: cyl_axis,
                        cylinder_radius: cyl_radius,
                        cylinder_point: cyl_pt,
                    });
                }
            }
        }
    }
    result
}

fn get_body_edges(body: &str) -> Vec<EdgeData> {
    let mut result = Vec::new();
    let args = json!({ "body": body });
    if let Ok(res_str) = commands::run("model.edges", &args.to_string()) {
        if let Ok(val) = serde_json::from_str::<Value>(&res_str) {
            let list = val.get("edges").and_then(Value::as_array).or_else(|| val.as_array());
            if let Some(edges) = list {
                for (i, e) in edges.iter().enumerate() {
                    let idx = e.get("index").and_then(Value::as_u64).map(|u| u as usize).unwrap_or(i);
                    let name = e.get("name").and_then(Value::as_str).map(|s| s.to_string());
                    let mid = parse_vec3_opt(e.get("mid"));
                    let start = parse_vec3_opt(e.get("start"));
                    let end = parse_vec3_opt(e.get("end"));
                    result.push(EdgeData {
                        index: idx,
                        name,
                        mid,
                        start,
                        end,
                    });
                }
            }
        }
    }
    result
}

fn project_to_edge(p: Vec3, start: Vec3, end: Vec3) -> (Vec3, Vec3, f64) {
    let seg = end.sub(start);
    let len_sq = seg.dot(seg);
    if len_sq < 1e-10 {
        return (start, Vec3::new(1.0, 0.0, 0.0), p.sub(start).norm());
    }
    let t = (p.sub(start).dot(seg) / len_sq).clamp(0.0, 1.0);
    let proj = start.add(seg.scale(t));
    let dir = seg.normalize().unwrap_or(Vec3::new(1.0, 0.0, 0.0));
    let dist = p.sub(proj).norm();
    (proj, dir, dist)
}

fn face_snap_placement(fnorm: Vec3, p_ref: Vec3, edges: &[EdgeData], body_cent: Vec3) -> SnapPlacement {
    if fnorm.z().abs() < 0.5 {
        // A side-face click specifies the wall, not the beam axis. A nearby
        // vertical corner edge must never turn a lid snap sideways.
        let rim = edges.iter().filter_map(|edge| {
            let (start, end) = (edge.start?, edge.end?);
            if (end.z() - start.z()).abs() > 1e-6
                || (start.sub(p_ref)).dot(fnorm).abs() > 1e-4
                || (end.sub(p_ref)).dot(fnorm).abs() > 1e-4 {
                return None;
            }
            Some(project_to_edge(p_ref, start, end))
        }).min_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
        let z = rim.map(|(point, _, _)| point.z()).unwrap_or(p_ref.z());
        return SnapPlacement {
            anchor: Vec3::new(p_ref.x(), p_ref.y(), z),
            dir: Vec3::new(0.0, 0.0, 1.0),
            norm: fnorm,
        };
    }

    let closest_edge = edges.iter().filter_map(|edge| {
        let (start, end) = (edge.start?, edge.end?);
        Some(project_to_edge(p_ref, start, end))
    }).min_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
    let (anchor, edge_dir) = closest_edge
        .map(|(point, dir, _)| (point, dir))
        .unwrap_or((p_ref, fnorm.perp()));
    let mut norm = fnorm.cross(edge_dir).normalize().unwrap_or_else(|_| fnorm.perp());
    if norm.dot(anchor.sub(body_cent)) < 0.0 {
        norm = norm.scale(-1.0);
    }
    SnapPlacement { anchor, dir: fnorm, norm }
}

fn edge_snap_placement(anchor: Vec3, edge_dir: Vec3, parting_dir: Vec3, body_cent: Vec3) -> SnapPlacement {
    let (dir, mut norm) = if parting_dir.z().abs() < 0.5 {
        (Vec3::new(0.0, 0.0, 1.0), parting_dir)
    } else {
        (parting_dir, parting_dir.cross(edge_dir).normalize().unwrap_or_else(|_| parting_dir.perp()))
    };
    if norm.dot(anchor.sub(body_cent)) < 0.0 {
        norm = norm.scale(-1.0);
    }
    SnapPlacement { anchor, dir, norm }
}

fn extract_body_name(val: &Value) -> Option<String> {
    if let Some(s) = val.as_str() {
        if !s.trim().is_empty() {
            return Some(s.trim().to_string());
        }
    }
    if let Some(arr) = val.as_array() {
        for item in arr {
            if let Some(s) = item.as_str() {
                if !s.trim().is_empty() {
                    return Some(s.trim().to_string());
                }
            }
            if let Some(s) = item.get("name").and_then(Value::as_str) {
                if !s.trim().is_empty() {
                    return Some(s.trim().to_string());
                }
            }
            if let Some(s) = item.get("body").and_then(Value::as_str) {
                if !s.trim().is_empty() {
                    return Some(s.trim().to_string());
                }
            }
        }
    }
    None
}

fn extract_face_tool(val: &Value) -> Option<Value> {
    let extract = |v: &Value| -> Option<Value> {
        let b = v.get("body").and_then(Value::as_str)?;
        let pt = v.get("point")?;
        Some(json!({ "body": b, "point": pt }))
    };

    if let Some(arr) = val.as_array() {
        for item in arr {
            if item.get("type").and_then(Value::as_str) == Some("face") {
                if let Some(tool) = extract(item) {
                    return Some(tool);
                }
            }
        }
    } else if val.is_object() {
        if val.get("type").and_then(Value::as_str) == Some("face") {
            return extract(val);
        }
    }
    None
}

fn parse_dir(val: &Value, default_dir: Vec3) -> Vec3 {
    if let Some(s) = val.as_str() {
        match s.trim().to_uppercase().as_str() {
            "+Z" | "Z" => Vec3::new(0.0, 0.0, 1.0),
            "-Z" => Vec3::new(0.0, 0.0, -1.0),
            "+X" | "X" => Vec3::new(1.0, 0.0, 0.0),
            "-X" => Vec3::new(-1.0, 0.0, 0.0),
            "+Y" | "Y" => Vec3::new(0.0, 1.0, 0.0),
            "-Y" => Vec3::new(0.0, -1.0, 0.0),
            _ => default_dir,
        }
    } else if let Some(arr) = val.as_array() {
        if arr.len() == 3 {
            let x = arr[0].as_f64().unwrap_or(default_dir.x());
            let y = arr[1].as_f64().unwrap_or(default_dir.y());
            let z = arr[2].as_f64().unwrap_or(default_dir.z());
            Vec3::new(x, y, z).normalize().unwrap_or(default_dir)
        } else {
            default_dir
        }
    } else {
        default_dir
    }
}

fn get_all_sketches() -> Vec<String> {
    let mut sketches = Vec::new();
    if let Ok(res_str) = commands::run("component.list", "{}") {
        if let Ok(val) = serde_json::from_str::<Value>(&res_str) {
            if let Some(comps) = val.get("components").and_then(Value::as_array) {
                for c in comps {
                    if let Some(s_arr) = c.get("sketches").and_then(Value::as_array) {
                        for s in s_arr {
                            if let Some(s_str) = s.as_str() {
                                sketches.push(s_str.to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    sketches
}

fn query_sketch_point_world(sketch: &Value, pt_id: &str) -> Option<Vec3> {
    let inspect_arg = json!({ "sketch": sketch });
    let res_str = commands::run("sketch.inspect", &inspect_arg.to_string()).ok()?;
    let val: Value = serde_json::from_str(&res_str).ok()?;
    let pts = val.get("points").and_then(Value::as_array)?;
    for p in pts {
        if p.get("id").and_then(Value::as_str) == Some(pt_id) {
            if let Some(w) = parse_vec3_opt(p.get("world")) {
                return Some(w);
            }
            if let (Some(at_arr), Some(plane)) = (p.get("at").and_then(Value::as_array), val.get("world_plane").or_else(|| val.get("plane"))) {
                if at_arr.len() == 2 {
                    let at_x = at_arr[0].as_f64()?;
                    let at_y = at_arr[1].as_f64()?;
                    let orig = parse_vec3_opt(plane.get("origin"))?;
                    let x_dir = parse_vec3_opt(plane.get("x_dir"))?;
                    let y_dir = parse_vec3_opt(plane.get("y_dir"))?;
                    return Some(orig.add(x_dir.scale(at_x)).add(y_dir.scale(at_y)));
                }
            }
        }
    }
    None
}

fn resolve_target_point(item: &Value) -> Option<Vec3> {
    if let Some(p) = parse_vec3_opt(item.get("point")) {
        return Some(p);
    }
    if let Some(p) = parse_vec3_opt(Some(item)) {
        return Some(p);
    }
    let item_type = item.get("type").and_then(Value::as_str).unwrap_or("").to_lowercase();
    if item_type == "sketch_point" || item_type == "external_sketch_point" {
        if let Some(pt_id) = item.get("id").and_then(Value::as_str) {
            if let Some(sk) = item.get("sketch") {
                if let Some(w) = query_sketch_point_world(sk, pt_id) {
                    return Some(w);
                }
            }
            for sk_name in get_all_sketches() {
                if let Some(w) = query_sketch_point_world(&Value::String(sk_name), pt_id) {
                    return Some(w);
                }
            }
        }
    }
    if item_type == "construction_point" {
        if let Some(name) = item.get("name").and_then(Value::as_str) {
            if let Ok(res_str) = commands::run("timeline.inspect", &json!({ "feature": name }).to_string()) {
                if let Ok(val) = serde_json::from_str::<Value>(&res_str) {
                    if let Some(pt) = parse_vec3_opt(val.pointer("/definition/point")) {
                        return Some(pt);
                    }
                }
            }
        }
    }
    None
}

fn parse_targets(params: &Value) -> SelectionInfo {
    let mut info = SelectionInfo::default();

    if let Some(b) = extract_body_name(&params["body"]) {
        info.body = Some(b);
    }
    if let Some(b2) = extract_body_name(&params["body2"]).or_else(|| extract_body_name(&params["pocket_body"])) {
        info.body2 = Some(b2);
    }
    if let Some(ft) = extract_face_tool(&params["cut_face"]).or_else(|| extract_face_tool(&params["split_tool"])) {
        info.face_tools.push(ft);
    }

    if let Some(targets) = params.get("targets").and_then(Value::as_array) {
        for item in targets {
            let item_type = item.get("type").and_then(Value::as_str).unwrap_or("").to_lowercase();
            let b_name = if item_type == "body" || item_type == "solid" {
                item.get("name").and_then(Value::as_str)
                    .or_else(|| item.get("body").and_then(Value::as_str))
                    .map(|s| s.trim().to_string())
            } else {
                item.get("body").and_then(Value::as_str)
                    .map(|s| s.trim().to_string())
            };
            let idx = item.get("index").and_then(Value::as_u64).map(|u| u as usize);
            let pt = resolve_target_point(item);

            if let Some(ref name) = b_name {
                if info.body.is_none() {
                    info.body = Some(name.clone());
                } else if (item_type == "body" || item_type == "solid")
                    && info.body2.is_none() && info.body.as_deref() != Some(name) {
                    info.body2 = Some(name.clone());
                }
            }

            if item_type == "face" {
                if let (Some(b), Some(p)) = (&b_name, &pt) {
                    info.face_tools.push(json!({
                        "body": b,
                        "point": p.to_array(),
                    }));
                }
            }

            if item_type != "face" && item_type != "body" && item_type != "solid" {
                if let Some(p) = pt {
                    info.points.push(p);
                }
            }

            info.targets.push(TargetItem {
                kind: if item_type.is_empty() { "unknown".to_string() } else { item_type },
                body: b_name,
                index: idx,
                point: pt,
            });
        }
    }
    info
}

struct SnapPlacement {
    anchor: Vec3,
    dir: Vec3,
    norm: Vec3,
}

fn matching_face<'a>(target: &TargetItem, faces: &'a [FaceData]) -> Option<&'a FaceData> {
    if let Some(index) = target.index {
        if let Some(face) = faces.iter().find(|face| face.index == index) {
            return Some(face);
        }
    }
    if let Some(point) = target.point {
        return faces.iter().min_by(|a, b| {
            let distance = |face: &FaceData| face.point.or(face.centroid)
                .map(|p| point.sub(p).norm()).unwrap_or(f64::INFINITY);
            distance(a).partial_cmp(&distance(b)).unwrap_or(std::cmp::Ordering::Equal)
        });
    }
    faces.first()
}

fn select_snap_targets<'a>(body: &str, targets: &'a [TargetItem], faces: &[FaceData]) -> Vec<&'a TargetItem> {
    let mut selected: Vec<&TargetItem> = targets.iter().filter(|target| {
        matches!(target.kind.as_str(), "face" | "edge" | "point" | "sketch_point" |
            "external_sketch_point" | "vertex" | "construction_point")
            && target.body.as_deref().map_or(true, |name| name == body)
    }).collect();
    let has_side_face = selected.iter().any(|target| {
        target.kind == "face" && matching_face(target, faces)
            .and_then(|face| face.plane_normal)
            .is_some_and(|normal| normal.z().abs() < 0.5)
    });
    if has_side_face {
        selected.retain(|target| target.kind != "face" || matching_face(target, faces)
            .and_then(|face| face.plane_normal)
            .is_none_or(|normal| normal.z().abs() < 0.5));
    }
    selected
}

fn guide_pin_anchors(snap: &SnapPlacement, p: &Params, res: &CalcResult) -> [Vec3; 2] {
    let tangent = snap.dir.cross(snap.norm).normalize().unwrap_or(Vec3::new(0.0, 1.0, 0.0));
    let offset = pin_offset(p, res);
    [snap.anchor.add(tangent.scale(offset)), snap.anchor.add(tangent.scale(-offset))]
}

fn resolve_snap_placements(
    body: &str,
    params: &Value,
    target_info: &SelectionInfo,
) -> Result<Vec<SnapPlacement>, PluginError> {
    let mut placements = Vec::new();
    let flip = params["flip"].as_bool().unwrap_or(false);

    // 1. Explicit snaps array
    if let Some(snaps_val) = params["snaps"].as_array() {
        for (i, snap) in snaps_val.iter().enumerate() {
            let a = snap["anchor"].as_array().ok_or_else(|| invalid(&format!("snaps[{i}].anchor"), "missing anchor"))?;
            let d = snap["dir"].as_array().ok_or_else(|| invalid(&format!("snaps[{i}].dir"), "missing dir"))?;
            let n = snap["normal"].as_array().ok_or_else(|| invalid(&format!("snaps[{i}].normal"), "missing normal"))?;

            if a.len() != 3 || d.len() != 3 || n.len() != 3 {
                return Err(invalid(&format!("snaps[{i}]"), "vectors must be length 3"));
            }

            let anchor = Vec3::new(a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(0.0), a[2].as_f64().unwrap_or(0.0));
            let mut dir = Vec3::new(d[0].as_f64().unwrap_or(0.0), d[1].as_f64().unwrap_or(0.0), d[2].as_f64().unwrap_or(0.0)).normalize()?;
            let norm = Vec3::new(n[0].as_f64().unwrap_or(0.0), n[1].as_f64().unwrap_or(0.0), n[2].as_f64().unwrap_or(0.0)).normalize()?;
            if flip { dir = dir.scale(-1.0); }

            placements.push(SnapPlacement { anchor, dir, norm });
        }
        return Ok(placements);
    }

    let hook_dir_str = params["hook_direction"].as_str().unwrap_or("inward").trim().to_lowercase();
    let is_hook_outward = hook_dir_str == "outward";

    let faces = get_body_faces(body);
    let edges = get_body_edges(body);
    let specific_targets = select_snap_targets(body, &target_info.targets, &faces);
    let bbox = get_body_bbox(body);
    let body_cent = bbox.map(|(min, max)| {
        Vec3::new(
            (min[0] + max[0]) / 2.0,
            (min[1] + max[1]) / 2.0,
            (min[2] + max[2]) / 2.0,
        )
    }).unwrap_or(Vec3::new(0.0, 0.0, 0.0));

    if !specific_targets.is_empty() {
        for target in specific_targets {
            match target.kind.as_str() {
                "edge" => {
                    let matched_edge = if let Some(idx) = target.index {
                        edges.iter().find(|e| e.index == idx)
                    } else if let Some(p) = target.point {
                        edges.iter().min_by(|a, b| {
                            let da = a.mid.map(|m| p.sub(m).norm()).unwrap_or(f64::INFINITY);
                            let db = b.mid.map(|m| p.sub(m).norm()).unwrap_or(f64::INFINITY);
                            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                        })
                    } else {
                        edges.first()
                    };

                    if let Some(edge) = matched_edge {
                        let (start, end) = (
                            edge.start.unwrap_or(edge.mid.unwrap_or(body_cent)),
                            edge.end.unwrap_or(edge.mid.unwrap_or(body_cent)),
                        );
                        let p_ref = target.point.or(edge.mid).unwrap_or(start);
                        let (anchor, edge_dir, _) = project_to_edge(p_ref, start, end);

                        let mut parting_dir = Vec3::new(0.0, 0.0, 1.0);
                        let mut min_face_dist = f64::INFINITY;
                        for f in &faces {
                            if let Some(fnorm) = f.plane_normal {
                                if let Some(fpt) = f.point.or(f.centroid) {
                                    let dist = anchor.sub(fpt).dot(fnorm).abs();
                                    if dist < min_face_dist {
                                        min_face_dist = dist;
                                        parting_dir = fnorm;
                                    }
                                }
                            }
                        }

                        let SnapPlacement { mut dir, mut norm, .. } =
                            edge_snap_placement(anchor, edge_dir, parting_dir, body_cent);

                        if is_hook_outward {
                            norm = norm.scale(-1.0);
                        }
                        if flip {
                            dir = dir.scale(-1.0);
                        }

                        if params.get("direction").is_some() {
                            dir = parse_dir(&params["direction"], dir);
                        }
                        if params.get("hook_direction").is_some() && !is_hook_outward && hook_dir_str != "inward" {
                            norm = parse_dir(&params["hook_direction"], norm);
                        }

                        placements.push(SnapPlacement { anchor, dir, norm });
                    }
                }
                "face" => {
                    let p_click = target.point;
                    let matched_face = if let Some(idx) = target.index {
                        faces.iter().find(|f| f.index == idx)
                    } else if let Some(p) = p_click {
                        faces.iter().min_by(|a, b| {
                            let da = a.point.or(a.centroid).map(|pt| p.sub(pt).norm()).unwrap_or(f64::INFINITY);
                            let db = b.point.or(b.centroid).map(|pt| p.sub(pt).norm()).unwrap_or(f64::INFINITY);
                            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                        })
                    } else {
                        faces.first()
                    };

                    let fnorm = matched_face.and_then(|f| f.plane_normal).unwrap_or(Vec3::new(0.0, 0.0, 1.0));
                    let fcent = matched_face.and_then(|f| f.centroid).unwrap_or(body_cent);
                    let p_ref = p_click.unwrap_or(fcent);
                    let SnapPlacement { anchor, mut dir, mut norm } =
                        face_snap_placement(fnorm, p_ref, &edges, body_cent);

                    if is_hook_outward {
                        norm = norm.scale(-1.0);
                    }
                    if flip {
                        dir = dir.scale(-1.0);
                    }

                    if params.get("direction").is_some() {
                        dir = parse_dir(&params["direction"], dir);
                    }
                    if params.get("hook_direction").is_some() && !is_hook_outward && hook_dir_str != "inward" {
                        norm = parse_dir(&params["hook_direction"], norm);
                    }

                    placements.push(SnapPlacement { anchor, dir, norm });
                }
                "point" | "sketch_point" | "external_sketch_point" | "vertex" | "construction_point" => {
                    if let Some(p) = target.point {
                        let matched_face = faces.iter().min_by(|a, b| {
                            let da = a.point.or(a.centroid).map(|pt| p.sub(pt).norm()).unwrap_or(f64::INFINITY);
                            let db = b.point.or(b.centroid).map(|pt| p.sub(pt).norm()).unwrap_or(f64::INFINITY);
                            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                        }).or_else(|| faces.first());

                        let fnorm = matched_face.and_then(|f| f.plane_normal).unwrap_or(Vec3::new(0.0, 0.0, 1.0));
                        let SnapPlacement { mut anchor, mut dir, mut norm } =
                            face_snap_placement(fnorm, p, &edges, body_cent);
                        if fnorm.z().abs() >= 0.5 { anchor = p; }

                        if is_hook_outward { norm = norm.scale(-1.0); }
                        if flip { dir = dir.scale(-1.0); }
                        placements.push(SnapPlacement { anchor, dir, norm });
                    }
                }
                _ => {}
            }
        }
    } else if !target_info.points.is_empty() {
        for pt in &target_info.points {
            let closest_edge_proj = edges.iter().filter_map(|e| {
                if let (Some(s), Some(e_pt)) = (e.start, e.end) {
                    Some(project_to_edge(*pt, s, e_pt))
                } else {
                    None
                }
            }).min_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));

            let (anchor, edge_dir) = if let Some((p_edge, e_dir, _)) = closest_edge_proj {
                (p_edge, e_dir)
            } else {
                (*pt, Vec3::new(1.0, 0.0, 0.0))
            };

            let mut dir = parse_dir(&params["direction"], Vec3::new(0.0, 0.0, 1.0));
            let mut norm = dir.cross(edge_dir).normalize().unwrap_or_else(|_| dir.perp());
            if norm.dot(anchor.sub(body_cent)) < 0.0 {
                norm = norm.scale(-1.0);
            }
            if is_hook_outward {
                norm = norm.scale(-1.0);
            }
            if flip {
                dir = dir.scale(-1.0);
            }

            placements.push(SnapPlacement { anchor, dir, norm });
        }
    } else if let Some((min, max)) = bbox {
        let mid_x = (min[0] + max[0]) / 2.0;
        let mid_y = (min[1] + max[1]) / 2.0;
        let top_z = max[2];
        let dx = (max[0] - min[0]).abs();
        let dy = (max[1] - min[1]).abs();

        let count = params["count"].as_u64().unwrap_or(1) as usize;

        if count <= 1 {
            if dx >= dy {
                placements.push(SnapPlacement {
                    anchor: Vec3::new(mid_x, min[1], top_z),
                    dir: Vec3::new(0.0, 0.0, 1.0),
                    norm: Vec3::new(0.0, -1.0, 0.0),
                });
            } else {
                placements.push(SnapPlacement {
                    anchor: Vec3::new(min[0], mid_y, top_z),
                    dir: Vec3::new(0.0, 0.0, 1.0),
                    norm: Vec3::new(-1.0, 0.0, 0.0),
                });
            }
        } else {
            if dx >= dy {
                placements.push(SnapPlacement {
                    anchor: Vec3::new(mid_x, min[1], top_z),
                    dir: Vec3::new(0.0, 0.0, 1.0),
                    norm: Vec3::new(0.0, -1.0, 0.0),
                });
                placements.push(SnapPlacement {
                    anchor: Vec3::new(mid_x, max[1], top_z),
                    dir: Vec3::new(0.0, 0.0, 1.0),
                    norm: Vec3::new(0.0, 1.0, 0.0),
                });
            } else {
                placements.push(SnapPlacement {
                    anchor: Vec3::new(min[0], mid_y, top_z),
                    dir: Vec3::new(0.0, 0.0, 1.0),
                    norm: Vec3::new(-1.0, 0.0, 0.0),
                });
                placements.push(SnapPlacement {
                    anchor: Vec3::new(max[0], mid_y, top_z),
                    dir: Vec3::new(0.0, 0.0, 1.0),
                    norm: Vec3::new(1.0, 0.0, 0.0),
                });
            }
        }

        for p in &mut placements {
            if is_hook_outward {
                p.norm = p.norm.scale(-1.0);
            }
            if flip {
                p.dir = p.dir.scale(-1.0);
            }
            if params.get("direction").is_some() {
                p.dir = parse_dir(&params["direction"], p.dir);
            }
            if params.get("hook_direction").is_some() && !is_hook_outward && hook_dir_str != "inward" {
                p.norm = parse_dir(&params["hook_direction"], p.norm);
            }
        }
    } else {
        placements.push(SnapPlacement {
            anchor: Vec3::new(0.0, 0.0, 0.0),
            dir: Vec3::new(0.0, 0.0, 1.0),
            norm: Vec3::new(0.0, 1.0, 0.0),
        });
    }

    Ok(placements)
}

// ---------------------------------------------------------------------------
// Entry: snap_fit
// ---------------------------------------------------------------------------

fn auto_split_tool_with_bbox(
    body: &str,
    params: &Value,
    selection: &SelectionInfo,
    bbox: ([f64; 3], [f64; 3]),
) -> Result<Value, PluginError> {
    if !params["cut_plane"].is_null() {
        Ok(json!({ "body": body, "plane": params["cut_plane"] }))
    } else if let Some(face) = selection.face_tools.iter().find(|face| face["body"].as_str() != Some(body)) {
        Ok(json!({ "body": body, "tool": face, "tool_plane": true }))
    } else {
        let pct = params["split_height_pct"].as_f64().unwrap_or(50.0);
        if !pct.is_finite() || !(0.0..100.0).contains(&pct) || pct == 0.0 {
            return Err(invalid("split_height_pct", "cut height must be between 0 and 100 percent"));
        }
        let (min, max) = bbox;
        let z = min[2] + (max[2] - min[2]) * pct / 100.0;
        Ok(json!({ "body": body, "plane": {
            "origin": [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0, z],
            "normal": [0.0, 0.0, 1.0]
        }}))
    }
}

fn auto_split_tool(body: &str, params: &Value, selection: &SelectionInfo) -> Result<Value, PluginError> {
    let bbox = get_body_bbox(body).ok_or_else(|| invalid("body", "could not measure body for automatic split"))?;
    auto_split_tool_with_bbox(body, params, selection, bbox)
}

fn align_placements_to_horizontal_split(placements: &mut [SnapPlacement], _selection: &SelectionInfo, z: f64) {
    for snap in placements {
        snap.anchor = Vec3::new(snap.anchor.x(), snap.anchor.y(), z);
    }
}

fn direction_sign_for_body(positive_inside: bool, negative_inside: bool) -> f64 {
    if !positive_inside && negative_inside { -1.0 } else { 1.0 }
}

fn snap_body_roles<'a>(body: &'a str, body2: &'a str, flip: bool) -> (&'a str, &'a str) {
    if flip { (body2, body) } else { (body, body2) }
}

fn is_open_shell_target(selection: &SelectionInfo) -> bool {
    if selection.targets.len() != 1 || selection.body2.is_some() {
        return false;
    }
    let target = &selection.targets[0];
    if !matches!(target.kind.as_str(), "face" | "edge" | "body" | "solid") {
        return false;
    }
    let Some(body) = target.body.as_deref() else { return false };
    let Some((min, max)) = get_body_bbox(body) else { return false };
    let faces = get_body_faces(body);
    if target.kind == "face" {
        let Some(face) = matching_face(target, &faces) else { return false };
        if face.plane_normal.is_none_or(|n| n.z() < 0.95)
            || face.centroid.is_none_or(|p| (p.z() - max[2]).abs() > 0.05) {
            return false;
        }
    } else if target.kind == "edge" {
        let edges = get_body_edges(body);
        let edge = target.index.and_then(|i| edges.iter().find(|e| e.index == i))
            .or_else(|| target.point.and_then(|p| edges.iter().min_by(|a, b| {
                let da = a.mid.map_or(f64::INFINITY, |m| p.sub(m).norm());
                let db = b.mid.map_or(f64::INFINITY, |m| p.sub(m).norm());
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            })));
        if edge.and_then(|e| e.start.zip(e.end))
            .is_none_or(|(a, b)| (a.z() - max[2]).abs() > 0.05 || (b.z() - max[2]).abs() > 0.05) {
            return false;
        }
    }
    let cx = (min[0] + max[0]) / 2.0;
    let cy = (min[1] + max[1]) / 2.0;
    !is_inside(body, Vec3::new(cx, cy, max[2] - 0.2))
        && inner_wall_at(&faces, 0, -1.0, cx, min[0]).is_some()
        && inner_wall_at(&faces, 0, 1.0, cx, max[0]).is_some()
        && inner_wall_at(&faces, 1, -1.0, cy, min[1]).is_some()
        && inner_wall_at(&faces, 1, 1.0, cy, max[1]).is_some()
}

fn run_snap_fit(params: &Value) -> Result<String, PluginError> {
    let target_info = parse_targets(params);
    if params["mode"].as_str() == Some("lid_shell") {
        return run_lid_shell(params);
    }
    if params["mode"].as_str() == Some("cover_shell")
        || (params["mode"].as_str().unwrap_or("auto") == "auto"
            && params["snaps"].is_null() && is_open_shell_target(&target_info)) {
        return run_cover_shell(params);
    }
    let body = extract_body_name(&params["body"])
        .or_else(|| target_info.body.clone())
        .ok_or_else(|| invalid("targets", "target body required: pick in viewport or pass 'body'"))?;
    let body2_opt = extract_body_name(&params["body2"])
        .or_else(|| extract_body_name(&params["pocket_body"]))
        .or_else(|| target_info.body2.clone());

    let snap_type_str = params["snap_type"].as_str().unwrap_or("cantilever_inset_60");
    let st = snap_type_preset(snap_type_str).ok_or_else(|| {
        invalid("snap_type", format!("unknown snap_type `{snap_type_str}`"))
    })?;

    let mat_str = params["material"].as_str().unwrap_or("PLA");
    let mat = material_preset(mat_str).ok_or_else(|| {
        invalid("material", format!("unknown material `{mat_str}`"))
    })?;

    let wall = params["wall"].as_f64().unwrap_or(2.0);
    let arm_w = params["arm_w"].as_f64().unwrap_or(6.0);
    let flip = params["flip"].as_bool().unwrap_or(false);

    let mut p = Params {
        arm_t: mat.arm_t,
        engage: mat.engage,
        arm_w,
        wall,
        clearance: mat.clearance,
        strain_pct: mat.strain_pct,
        e_mpa: mat.e_mpa,
        lead_deg: mat.lead_deg,
        ret_deg: st.ret_deg,
        length: None,
        through: true,
        taper_pct: 50.0,
        fillet: true,
        pins: false,
        overlay: st.overlay,
        shape: st.shape,
        kind: st.kind,
        slots: 0,
        slot_w: 1.5,
        ring_r: 0.0,
    };

    if let Some(y) = params["engage"].as_f64().or_else(|| params["y"].as_f64()).filter(|&v| v > 0.0) { p.engage = y; }
    if let Some(c) = params["clearance"].as_f64() { p.clearance = c; }
    if let Some(l) = params["length"].as_f64() { p.length = Some(l); }
    if let Some(t) = params["arm_t"].as_f64() { p.arm_t = t; }
    if let Some(a_in) = params["lead_deg"].as_f64().or_else(|| params["alpha_in"].as_f64()) { p.lead_deg = a_in; }
    if let Some(a_out) = params["ret_deg"].as_f64().or_else(|| params["alpha_out"].as_f64()) { p.ret_deg = a_out; }
    if let Some(tap) = params["taper_pct"].as_f64().or_else(|| params["taper"].as_f64()) { p.taper_pct = tap; }
    p.pins = params["guide_pins"].as_bool()
        .or_else(|| params["pins"].as_bool())
        .unwrap_or_else(|| params["pins"].is_array());

    let res = compute(&p);

    let mut placements = resolve_snap_placements(&body, params, &target_info)?;
    if placements.is_empty() {
        return Err(invalid("targets", "select at least one snap location on the target body"));
    }
    let explicit_snaps = params["snaps"].is_array();

    let mode_str = params["mode"].as_str().unwrap_or("auto");

    enum TargetMode {
        TwoBodies { arm: String, pocket: String },
        Split { tool_args: Value, body_name: String },
        ArmOnly { arm: String },
    }

    let target_mode = match mode_str {
        "two_bodies" => {
            let b2 = body2_opt.ok_or_else(|| invalid("pocket_body", "two_bodies mode requires a second mating body"))?;
            let (arm, pocket) = snap_body_roles(&body, &b2, flip);
            TargetMode::TwoBodies { arm: arm.to_string(), pocket: pocket.to_string() }
        }
        "arm_only" => TargetMode::ArmOnly { arm: body },
        "split_body" => {
            let tool_args = auto_split_tool(&body, params, &target_info)?;
            TargetMode::Split { tool_args, body_name: body }
        }
        _ /* "auto" */ => {
            if let Some(b2) = body2_opt {
                let (arm, pocket) = snap_body_roles(&body, &b2, flip);
                TargetMode::TwoBodies { arm: arm.to_string(), pocket: pocket.to_string() }
            } else {
                let tool_args = auto_split_tool(&body, params, &target_info)?;
                TargetMode::Split { tool_args, body_name: body }
            }
        }
    };

    let (arm_body, pocket_body_opt) = match target_mode {
        TargetMode::TwoBodies { arm, pocket } => {
            if !explicit_snaps {
                for snap in &mut placements {
                    let positive_inside = is_inside(&arm, snap.anchor.add(snap.dir.scale(0.1)));
                    let negative_inside = is_inside(&arm, snap.anchor.add(snap.dir.scale(-0.1)));
                    snap.dir = snap.dir.scale(direction_sign_for_body(positive_inside, negative_inside));
                }
            }
            (arm, Some(pocket))
        }
        TargetMode::ArmOnly { arm } => (arm, None),
        TargetMode::Split { tool_args, body_name } => {
            if !explicit_snaps && tool_args["plane"]["normal"] == json!([0.0, 0.0, 1.0]) {
                if let Some(z) = tool_args["plane"]["origin"][2].as_f64() {
                    align_placements_to_horizontal_split(&mut placements, &target_info, z);
                }
            }
            let split_res_str = commands::run("solid.split_body", &tool_args.to_string())
                .map_err(|e| invalid("solid.split_body", format!("split body failed: {e}. Ensure the cut plane/face completely divides `{body_name}`, or select two bodies instead.")))?;
            let split_res: Value = serde_json::from_str(&split_res_str).map_err(|e| invalid("split_body", e))?;
            let bodies = split_res["bodies"]
                .as_array()
                .ok_or_else(|| invalid("split_body", "failed to split body"))?;
            if bodies.len() < 2 {
                return Err(invalid("split_body", "split did not produce at least 2 bodies"));
            }

            let first_snap = &placements[0];
            let p_arm = first_snap.anchor.add(first_snap.dir.scale(0.1));
            let p_pocket = first_snap.anchor.add(first_snap.dir.scale(-0.1));

            let mut b_arm = None;
            let mut b_pocket = None;

            for b in bodies {
                if let Some(b_name) = b.as_str() {
                    if b_arm.is_none() && is_inside(b_name, p_arm) {
                        b_arm = Some(b_name.to_string());
                    }
                    if b_pocket.is_none() && is_inside(b_name, p_pocket) {
                        b_pocket = Some(b_name.to_string());
                    }
                }
            }

            let arm_half = b_arm.unwrap_or_else(|| bodies[0].as_str().unwrap().to_string());
            let pocket_half = b_pocket.unwrap_or_else(|| bodies[1].as_str().unwrap().to_string());

            (arm_half, Some(pocket_half))
        }
    };

    for (k, snap) in placements.iter().enumerate() {
        // Arm parts
        let a_parts = arm_parts(&p, &res);
        if !a_parts.is_empty() {
            let first_tool = make_tool(
                snap.anchor,
                snap.dir,
                snap.norm,
                &a_parts[0].poly,
                a_parts[0].width,
                a_parts[0].offset_t,
                &format!("snap_arm_{k}_0"),
            )?;
            for (j, part) in a_parts.iter().enumerate().skip(1) {
                let sub_tool = make_tool(
                    snap.anchor,
                    snap.dir,
                    snap.norm,
                    &part.poly,
                    part.width,
                    part.offset_t,
                    &format!("snap_arm_{k}_{j}"),
                )?;
                combine(&first_tool, &sub_tool, "join")?;
            }
            combine(&arm_body, &first_tool, "join")?;
        }

        // Pocket parts (cut into pocket_body if present)
        if let Some(pocket_body) = &pocket_body_opt {
            let p_parts = pocket_parts(&p, &res);
            for (j, part) in p_parts.iter().enumerate() {
                let pock_tool = make_tool(
                    snap.anchor,
                    snap.dir,
                    snap.norm,
                    &part.poly,
                    part.width,
                    part.offset_t,
                    &format!("snap_pock_{k}_{j}"),
                )?;
                combine(pocket_body, &pock_tool, "cut")?;
            }
        }
    }

    let mut guide_pins_count = 0;
    let mut guide_pins_skipped = 0;
    if p.pins && res.pins_ok {
        if let Some(pocket_body) = &pocket_body_opt {
            let sites: Vec<(Vec3, usize)> = if let Some(pins_arr) = params["pins"].as_array() {
                pins_arr.iter().filter_map(|pin_val| {
                    let point = parse_vec3_opt(Some(pin_val))?;
                    let nearest = placements.iter().enumerate().min_by(|(_, a), (_, b)| {
                        point.sub(a.anchor).norm().partial_cmp(&point.sub(b.anchor).norm())
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })?.0;
                    Some((point, nearest))
                }).collect()
            } else {
                placements.iter().enumerate().flat_map(|(index, snap)| {
                    guide_pin_anchors(snap, &p, &res).into_iter().map(move |point| (point, index))
                }).collect()
            };
            let pin_poly = pin_polygon(&p);
            let pock_poly = pin_pocket_polygon(&p);
            for (point, snap_index) in sites {
                let snap = &placements[snap_index];
                let root_depth = p.wall - pin_t(&p) / 2.0;
                let root = point.add(snap.dir.scale(0.5)).sub(snap.norm.scale(root_depth));
                let pocket = point.sub(snap.dir.scale(0.5)).sub(snap.norm.scale(root_depth));
                if !is_inside(&arm_body, root) || !is_inside(pocket_body, pocket) {
                    guide_pins_skipped += 1;
                    continue;
                }
                let pin_tool = make_tool(point, snap.dir, snap.norm, &pin_poly, PIN_W, 0.0,
                    &format!("pin_{guide_pins_count}"))?;
                combine(&arm_body, &pin_tool, "join")?;
                let pock_tool = make_tool(point, snap.dir, snap.norm, &pock_poly,
                    PIN_W + 2.0 * p.clearance, 0.0, &format!("pin_pock_{guide_pins_count}"))?;
                combine(pocket_body, &pock_tool, "cut")?;
                guide_pins_count += 1;
            }
        }
    }

    Ok(json!({
        "status": "success",
        "snaps_count": placements.len(),
        "guide_pins_count": guide_pins_count,
        "guide_pins_skipped": guide_pins_skipped,
        "arm_body": arm_body,
        "pocket_body": pocket_body_opt,
        "calculation": {
            "length": res.length,
            "arm_t": p.arm_t,
            "engage": p.engage,
            "deflection_force_n": res.deflection_force,
            "insertion_force_n": res.insertion_force,
            "removal_force_n": res.removal_force,
            "strain_pct": res.strain_pct,
            "warnings": res.warnings,
        }
    }).to_string())
}

// ---------------------------------------------------------------------------
// Entry: rectangular lid seated inside an open shell
// ---------------------------------------------------------------------------

fn lid_number(params: &Value, key: &str, default: f64, min: f64) -> Result<f64, PluginError> {
    let value = params[key].as_f64().unwrap_or(default);
    if !value.is_finite() || value < min {
        return Err(invalid(key, format!("must be at least {min} mm")));
    }
    Ok(value)
}

fn inner_wall_at(faces: &[FaceData], axis: usize, side: f64, centre: f64, outer: f64) -> Option<f64> {
    faces.iter().filter_map(|face| {
        let p = face.centroid?;
        let n = face.plane_normal?;
        let coordinate = p.0[axis];
        if n.0[axis] * side > -0.95
            || (coordinate - centre) * side <= 0.0
            || (outer - coordinate) * side < 0.3
            || n.z().abs() > 0.05 {
            return None;
        }
        Some((face.area.unwrap_or(0.0), coordinate))
    }).max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
      .map(|(_, coordinate)| coordinate)
}

fn xy_prism(x0: f64, x1: f64, y0: f64, y1: f64, z0: f64, z1: f64, name: &str) -> Result<String, PluginError> {
    let half_x = (x1 - x0) / 2.0;
    let half_y = (y1 - y0) / 2.0;
    let centre = Vec3::new((x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0);
    let rect = [[-half_x, -half_y], [half_x, -half_y], [half_x, half_y], [-half_x, half_y]];
    make_tool(centre, Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0), &rect, z1 - z0, 0.0, name)
}

fn lid_snap_profiles(fit_clearance: f64, engagement: f64, embed: f64, pocket_clearance: f64)
    -> (Vec<[f64; 2]>, Vec<[f64; 2]>) {
    let nub_half_height = fit_clearance + engagement;
    let pocket_base = fit_clearance - 0.1; // extend past the inner shell face for a reliable cut
    let pocket_tip = fit_clearance + engagement + pocket_clearance;
    let pocket_half_height = pocket_tip - pocket_base;
    let nub = vec![
        [-nub_half_height, -embed], [-nub_half_height, 0.0],
        [0.0, nub_half_height], [nub_half_height, 0.0],
        [nub_half_height, -embed],
    ];
    let pocket = vec![
        [-pocket_half_height, pocket_base], [0.0, pocket_tip],
        [pocket_half_height, pocket_base],
    ];
    (nub, pocket)
}

fn lid_guide_root_profile(tab_thickness: f64, clearance: f64, embed: f64, height: f64) -> Vec<[f64; 2]> {
    let reach = clearance + embed;
    let inner_rise = clearance + tab_thickness;
    vec![
        [0.0, -tab_thickness], [0.0, 0.0],
        [reach, reach], [height, reach], [height, clearance],
        [inner_rise, clearance],
    ]
}

fn run_cover_shell(params: &Value) -> Result<String, PluginError> {
    let selected = parse_targets(params);
    if !is_open_shell_target(&selected) {
        return Err(invalid("targets", "select the open shell body or an edge of its upper opening"));
    }
    let shell = selected.targets[0].body.as_deref().unwrap();
    let (outer_min, outer_max) = get_body_bbox(shell)
        .ok_or_else(|| invalid("targets", "cannot measure shell body"))?;
    let faces = get_body_faces(shell);
    let (cx, cy) = ((outer_min[0] + outer_max[0]) / 2.0, (outer_min[1] + outer_max[1]) / 2.0);
    let ix0 = inner_wall_at(&faces, 0, -1.0, cx, outer_min[0]).unwrap();
    let ix1 = inner_wall_at(&faces, 0, 1.0, cx, outer_max[0]).unwrap();
    let iy0 = inner_wall_at(&faces, 1, -1.0, cy, outer_min[1]).unwrap();
    let iy1 = inner_wall_at(&faces, 1, 1.0, cy, outer_max[1]).unwrap();
    let wall_sizes = [ix0 - outer_min[0], outer_max[0] - ix1,
        iy0 - outer_min[1], outer_max[1] - iy1];
    let min_wall = wall_sizes.into_iter().fold(f64::INFINITY, f64::min);
    let shell_height = outer_max[2] - outer_min[2];
    let lid_height_pct = lid_number(params, "lid_height_pct", 20.0, 5.0)?;
    if lid_height_pct > 80.0 {
        return Err(invalid("lid_height_pct", "must be at most 80 percent"));
    }
    let lid_height = shell_height * lid_height_pct / 100.0;
    let tab_depth_pct = lid_number(params, "tab_depth_pct", 35.0, 5.0)?;
    if tab_depth_pct > 80.0 {
        return Err(invalid("tab_depth_pct", "must be at most 80 percent"));
    }
    let tab_depth = shell_height * tab_depth_pct / 100.0;
    let plate_thickness = lid_number(params, "lid_thickness", 2.4, 0.8)?;
    let guide_clearance = lid_number(params, "clearance", 0.25, 0.05)?;
    let snap_width = lid_number(params, "snap_width", 6.0, 1.0)?;
    let material_name = params["material"].as_str().unwrap_or("PLA");
    let mat = material_preset(material_name)
        .ok_or_else(|| invalid("material", format!("unknown material `{material_name}`")))?;
    let inset_type = params["lid_inset_type"].as_str().unwrap_or("cantilever_inset_60");
    let inset = snap_type_preset(inset_type)
        .filter(|s| !s.overlay && s.kind == SnapKind::Beam)
        .ok_or_else(|| invalid("lid_inset_type", "choose cantilever_inset_60 or cantilever_inset_90"))?;
    let engage = lid_number(params, "snap_engagement", mat.engage, 0.2)?;
    let snap_clearance = lid_number(params, "snap_clearance", 0.2, 0.05)?;
    if tab_depth < MIN_LENGTH {
        return Err(invalid("tab_depth_pct", "inset beam must be at least 6 mm long"));
    }
    if tab_depth > shell_height - min_wall - 0.5 {
        return Err(invalid("tab_depth_pct", "tabs would touch the shell floor"));
    }
    if min_wall < mat.arm_t + MIN_SKIN {
        return Err(invalid("targets", "shell wall is too thin for a standard inset beam"));
    }
    let guide_width = lid_number(params, "guide_width", 2.0, 1.0)?;
    let guide_offset = snap_width / 2.0 + guide_width;
    let guides = params["lid_guides"].as_bool().unwrap_or(true);
    if guides && 2.0 * (guide_offset + guide_width / 2.0 + 1.0) >= (ix1 - ix0).min(iy1 - iy0) {
        return Err(invalid("guide_width", "guides do not fit beside the snap tabs"));
    }

    let top = outer_max[2];
    let lid = xy_prism(outer_min[0], outer_max[0], outer_min[1], outer_max[1],
        top + lid_height, top + lid_height + plate_thickness, "Lid")?;
    let cap_walls = [
        (outer_min[0], ix0, outer_min[1], outer_max[1]),
        (ix1, outer_max[0], outer_min[1], outer_max[1]),
        (ix0, ix1, outer_min[1], iy0),
        (ix0, ix1, iy1, outer_max[1]),
    ];
    for (i, (x0, x1, y0, y1)) in cap_walls.into_iter().enumerate() {
        let wall = xy_prism(x0, x1, y0, y1, top, top + lid_height + 0.2,
            &format!("lid_wall_{i}"))?;
        combine(&lid, &wall, "join")?;
    }

    let tab_thickness = min_wall.min(1.6).max(0.8);
    let embed = (min_wall * 0.25).min(0.5);
    if guides && lid_height * 0.5 <= (guide_clearance + tab_thickness).max(guide_clearance + embed) + 0.1 {
        return Err(invalid("lid_height_pct", "lid wall is too short for the 45-degree guide chamfer"));
    }
    let sides = [
        (Vec3::new(ix0 + guide_clearance, cy, top), Vec3::new(-1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)),
        (Vec3::new(ix1 - guide_clearance, cy, top), Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)),
        (Vec3::new(cx, iy0 + guide_clearance, top), Vec3::new(0.0, -1.0, 0.0), Vec3::new(1.0, 0.0, 0.0)),
        (Vec3::new(cx, iy1 - guide_clearance, top), Vec3::new(0.0, 1.0, 0.0), Vec3::new(1.0, 0.0, 0.0)),
    ];
    let bridge = lid_guide_root_profile(tab_thickness, guide_clearance, embed, lid_height * 0.5);
    let mut guide_pins_count = 0;
    for (i, (anchor, normal, tangent)) in sides.into_iter().enumerate() {
        let mut p = Params {
            arm_t: mat.arm_t, engage, arm_w: snap_width, wall: wall_sizes[i],
            clearance: snap_clearance, strain_pct: mat.strain_pct, e_mpa: mat.e_mpa,
            lead_deg: mat.lead_deg, ret_deg: inset.ret_deg, length: Some(tab_depth),
            through: true, taper_pct: 50.0, fillet: true, pins: false,
            overlay: false, shape: BeamShape::Straight, kind: SnapKind::Beam,
            slots: 0, slot_w: 1.5, ring_r: 0.0,
        };
        if let Some(thickness) = params["arm_t"].as_f64() {
            p.arm_t = thickness;
        }
        if p.arm_t < 0.8 || p.arm_t + MIN_SKIN > p.wall {
            return Err(invalid("arm_t", "inset arm needs at least 0.8 mm of shell wall outside it"));
        }
        let r = compute(&p);
        if r.strain_pct > mat.strain_pct * 1.05 {
            return Err(invalid("tab_depth_pct", "inset beam is too short for this material and engagement"));
        }
        let outer_anchor = anchor.add(normal.scale(wall_sizes[i] + guide_clearance));
        let hook = make_tool(outer_anchor, Vec3::new(0.0, 0.0, 1.0), normal,
            &inset_arm_polygon(&p, &r), snap_width, 0.0, &format!("lid_inset_arm_{i}"))?;
        combine(&lid, &hook, "join")?;
        let slot = make_tool(outer_anchor, Vec3::new(0.0, 0.0, 1.0), normal,
            &inset_pocket_polygon(&p, &r), snap_width + 2.0 * snap_clearance,
            0.0, &format!("shell_inset_channel_{i}"))?;
        combine(shell, &slot, "cut")?;
        if guides {
            let guide_depth = tab_depth.min(lid_height).max(2.0);
            let guide_bar = [[-guide_depth, -tab_thickness], [-guide_depth, 0.0],
                [0.2, 0.0], [0.2, -tab_thickness]];
            for sign in [-1.0, 1.0] {
                let guide_anchor = anchor.add(tangent.scale(sign * guide_offset));
                let guide = make_tool(guide_anchor, Vec3::new(0.0, 0.0, 1.0), normal,
                    &guide_bar, guide_width, 0.0, &format!("lid_guide_{i}_{sign}"))?;
                let guide_root = make_tool(guide_anchor, Vec3::new(0.0, 0.0, 1.0), normal,
                    &bridge, guide_width, 0.0, &format!("lid_guide_root_{i}_{sign}"))?;
                combine(&lid, &guide_root, "join")?;
                combine(&lid, &guide, "join")?;
                guide_pins_count += 1;
            }
        }
    }
    Ok(json!({
        "status": "success", "lid_body": lid, "shell_body": shell,
        "snaps_count": 4, "guide_pins_count": guide_pins_count,
        "snap_style": inset_type,
        "lid_height_pct": lid_height_pct, "lid_height": lid_height,
        "tab_depth_pct": tab_depth_pct, "tab_depth": tab_depth,
        "wall_thicknesses": wall_sizes
    }).to_string())
}

fn run_lid_shell(params: &Value) -> Result<String, PluginError> {
    let selected = parse_targets(params);
    if !is_open_shell_target(&selected) {
        return Err(invalid("targets", "select the open shell body, its upper rim edge, or the top rim face"));
    }
    let rim_target = &selected.targets[0];
    let shell = extract_body_name(&params["body"])
        .or_else(|| rim_target.body.clone())
        .ok_or_else(|| invalid("targets", "selected rim face has no shell body"))?;
    let (outer_min, outer_max) = get_body_bbox(&shell)
        .ok_or_else(|| invalid("targets", "cannot measure shell body"))?;
    let (cx, cy) = ((outer_min[0] + outer_max[0]) / 2.0, (outer_min[1] + outer_max[1]) / 2.0);
    let top = outer_max[2];
    let faces = get_body_faces(&shell);
    let ix0 = inner_wall_at(&faces, 0, -1.0, cx, outer_min[0])
        .ok_or_else(|| invalid("targets", "shell needs four flat inner vertical walls"))?;
    let ix1 = inner_wall_at(&faces, 0, 1.0, cx, outer_max[0])
        .ok_or_else(|| invalid("targets", "shell needs four flat inner vertical walls"))?;
    let iy0 = inner_wall_at(&faces, 1, -1.0, cy, outer_min[1])
        .ok_or_else(|| invalid("targets", "shell needs four flat inner vertical walls"))?;
    let iy1 = inner_wall_at(&faces, 1, 1.0, cy, outer_max[1])
        .ok_or_else(|| invalid("targets", "shell needs four flat inner vertical walls"))?;
    if ix1 - ix0 < 8.0 || iy1 - iy0 < 8.0 || is_inside(&shell, Vec3::new(cx, cy, top - 0.2)) {
        return Err(invalid("targets", "body must be an open rectangular shell with a clear top"));
    }

    let depth = lid_number(params, "insert_depth", 8.0, 2.0)?;
    let lid_t = lid_number(params, "lid_thickness", 2.4, 0.8)?;
    let clearance = lid_number(params, "clearance", 0.25, 0.05)?;
    let skirt_wall = lid_number(params, "skirt_wall", 1.6, 0.8)?;
    let snap_width = lid_number(params, "snap_width", 6.0, 1.0)?;
    let engage = lid_number(params, "snap_engagement", 0.8, 0.2)?;
    let snap_clearance = lid_number(params, "snap_clearance", 0.2, 0.05)?;
    let snap_position_pct = lid_number(params, "snap_position_pct", 55.0, 1.0)?;
    if snap_position_pct >= 100.0 {
        return Err(invalid("snap_position_pct", "must be less than 100 percent"));
    }
    let snap_from_top = lid_number(params, "snap_from_top", depth * snap_position_pct / 100.0, 0.0)?;
    let hollow = params["hollow_skirt"].as_bool().unwrap_or(true);
    let sx0 = ix0 + clearance;
    let sx1 = ix1 - clearance;
    let sy0 = iy0 + clearance;
    let sy1 = iy1 - clearance;
    let (inner_cx, inner_cy) = ((ix0 + ix1) / 2.0, (iy0 + iy1) / 2.0);
    if sx1 - sx0 <= 2.0 * skirt_wall + 2.0 || sy1 - sy0 <= 2.0 * skirt_wall + 2.0 {
        return Err(invalid("skirt_wall", "skirt leaves no hollow opening"));
    }
    if snap_width + 2.0 * snap_clearance > (sx1 - sx0).min(sy1 - sy0) - 2.0 * skirt_wall {
        return Err(invalid("snap_width", "snap is wider than a straight skirt wall"));
    }
    let profile_half_height = clearance + engage + snap_clearance;
    if snap_from_top < profile_half_height + 0.5
        || snap_from_top > depth - profile_half_height - 0.5 {
        return Err(invalid("snap_from_top", "snap must fit between rim and skirt bottom"));
    }
    let min_shell_wall = [ix0 - outer_min[0], outer_max[0] - ix1, iy0 - outer_min[1], outer_max[1] - iy1]
        .into_iter().fold(f64::INFINITY, f64::min);
    if engage + snap_clearance + 0.3 >= min_shell_wall {
        return Err(invalid("snap_engagement", "snap pocket would break through the shell wall"));
    }
    if is_inside(&shell, Vec3::new(inner_cx, inner_cy, top - depth - 0.1)) {
        return Err(invalid("insert_depth", "skirt would reach the shell floor"));
    }

    let lid = xy_prism(outer_min[0], outer_max[0],
        outer_min[1], outer_max[1],
        top, top + lid_t, "Lid")?;
    let skirt_bottom = top - depth;
    let skirt_top = top + 0.2; // overlap the lid so all parts fuse reliably
    let walls = if hollow {
        vec![
            (sx0, sx0 + skirt_wall, sy0, sy1),
            (sx1 - skirt_wall, sx1, sy0, sy1),
            (sx0 + skirt_wall, sx1 - skirt_wall, sy0, sy0 + skirt_wall),
            (sx0 + skirt_wall, sx1 - skirt_wall, sy1 - skirt_wall, sy1),
        ]
    } else {
        vec![(sx0, sx1, sy0, sy1)]
    };
    for (i, (x0, x1, y0, y1)) in walls.into_iter().enumerate() {
        let wall = xy_prism(x0, x1, y0, y1, skirt_bottom, skirt_top, &format!("lid_skirt_{i}"))?;
        combine(&lid, &wall, "join")?;
    }

    let z = top - snap_from_top;
    let embed = (skirt_wall * 0.4).min(0.6);
    let (nub, pocket) = lid_snap_profiles(clearance, engage, embed, snap_clearance);
    let sides = [
        (Vec3::new(sx0, inner_cy, z), Vec3::new(-1.0, 0.0, 0.0)),
        (Vec3::new(sx1, inner_cy, z), Vec3::new(1.0, 0.0, 0.0)),
        (Vec3::new(inner_cx, sy0, z), Vec3::new(0.0, -1.0, 0.0)),
        (Vec3::new(inner_cx, sy1, z), Vec3::new(0.0, 1.0, 0.0)),
    ];
    for (i, (anchor, normal)) in sides.into_iter().enumerate() {
        let tab = make_tool(anchor, Vec3::new(0.0, 0.0, 1.0), normal,
            &nub, snap_width, 0.0, &format!("lid_snap_{i}"))?;
        combine(&lid, &tab, "join")?;
        let slot = make_tool(anchor, Vec3::new(0.0, 0.0, 1.0), normal,
            &pocket, snap_width + 2.0 * snap_clearance, 0.0, &format!("shell_slot_{i}"))?;
        combine(&shell, &slot, "cut")?;
    }
    Ok(json!({
        "status": "success", "lid_body": lid, "shell_body": shell,
        "snaps_count": 4, "hollow_skirt": hollow,
        "inner_size": [ix1 - ix0, iy1 - iy0], "insert_depth": depth
    }).to_string())
}

// ---------------------------------------------------------------------------
// Entry: annular_snap
// ---------------------------------------------------------------------------

fn run_annular_snap(params: &Value) -> Result<String, PluginError> {
    let target_info = parse_targets(params);
    let body = extract_body_name(&params["body"])
        .or(target_info.body)
        .ok_or_else(|| invalid("targets", "target body required: pick in viewport or pass 'body'"))?;
    let body2_opt = extract_body_name(&params["body2"])
        .or_else(|| extract_body_name(&params["pocket_body"]))
        .or(target_info.body2);

    let snap_type_str = params["snap_type"].as_str().unwrap_or("annular_inset_60");
    let st = snap_type_preset(snap_type_str).ok_or_else(|| {
        invalid("snap_type", format!("unknown snap_type `{snap_type_str}`"))
    })?;

    let mat_str = params["material"].as_str().unwrap_or("PLA");
    let mat = material_preset(mat_str).ok_or_else(|| {
        invalid("material", format!("unknown material `{mat_str}`"))
    })?;

    let (center, axis, radius) = if let (Some(c), Some(a), Some(r)) = (
        params["center"].as_array(),
        params["axis"].as_array(),
        params["radius"].as_f64().filter(|&r| r > 0.0),
    ) {
        let center = Vec3::new(c[0].as_f64().unwrap_or(0.0), c[1].as_f64().unwrap_or(0.0), c[2].as_f64().unwrap_or(0.0));
        let axis = Vec3::new(a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(0.0), a[2].as_f64().unwrap_or(1.0)).normalize()?;
        (center, axis, r)
    } else {
        let faces = get_body_faces(&body);
        let mut cyl_res = None;
        for f in &faces {
            if let (Some(c_axis), Some(c_r), Some(c_pt)) = (f.cylinder_axis, f.cylinder_radius, f.cylinder_point) {
                cyl_res = Some((c_pt, c_axis, c_r));
                break;
            }
        }

        if let Some((c_pt, c_axis, c_r)) = cyl_res {
            let r = params["radius"].as_f64().filter(|&r| r > 0.0).unwrap_or(c_r);
            (c_pt, c_axis, r)
        } else if let Some(pt) = target_info.points.first().copied() {
            let mut best_axis = Vec3::new(0.0, 0.0, 1.0);
            for f in &faces {
                if let Some(fnorm) = f.plane_normal {
                    if let Some(fpt) = f.point.or(f.centroid) {
                        if pt.sub(fpt).norm() < 1.0 {
                            best_axis = fnorm;
                            break;
                        }
                    }
                }
            }
            let r = params["radius"].as_f64().filter(|&r| r > 0.0).unwrap_or(15.0);
            (pt, best_axis, r)
        } else if let Some((min, max)) = get_body_bbox(&body) {
            let cx = (min[0] + max[0]) / 2.0;
            let cy = (min[1] + max[1]) / 2.0;
            let cz = max[2];
            let r = params["radius"].as_f64().filter(|&r| r > 0.0).unwrap_or_else(|| ((max[0] - min[0]).abs() / 2.0).max(5.0));
            (Vec3::new(cx, cy, cz), Vec3::new(0.0, 0.0, 1.0), r)
        } else {
            let r = params["radius"].as_f64().filter(|&r| r > 0.0).unwrap_or(15.0);
            (Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0), r)
        }
    };
    let u = axis.perp();

    let wall = params["wall"].as_f64().unwrap_or(2.0);
    let slots = params["slots"].as_i64().unwrap_or(0) as usize;
    let slot_w = params["slot_w"].as_f64().unwrap_or(1.5);
    let flip = params["flip"].as_bool().unwrap_or(false);

    let mut p = Params {
        arm_t: mat.arm_t,
        engage: mat.engage,
        arm_w: 6.0,
        wall,
        clearance: mat.clearance,
        strain_pct: mat.strain_pct,
        e_mpa: mat.e_mpa,
        lead_deg: mat.lead_deg,
        ret_deg: st.ret_deg,
        length: None,
        through: false,
        taper_pct: 50.0,
        fillet: true,
        pins: false,
        overlay: st.overlay,
        shape: st.shape,
        kind: st.kind,
        slots,
        slot_w,
        ring_r: radius,
    };

    if let Some(y) = params["engage"].as_f64().or_else(|| params["y"].as_f64()) { p.engage = y; }
    if let Some(c) = params["clearance"].as_f64() { p.clearance = c; }

    let res = compute(&p);

    let mode_str = params["mode"].as_str().unwrap_or("auto");

    enum TargetMode {
        TwoBodies { arm: String, pocket: String },
        Split { tool_args: Value, body_name: String },
        ArmOnly { arm: String },
    }

    let target_mode = match mode_str {
        "two_bodies" => {
            let b2 = body2_opt.ok_or_else(|| invalid("pocket_body", "two_bodies mode requires a second mating body"))?;
            if flip {
                TargetMode::TwoBodies { arm: b2, pocket: body }
            } else {
                TargetMode::TwoBodies { arm: body, pocket: b2 }
            }
        }
        "arm_only" => TargetMode::ArmOnly { arm: body },
        "split_body" => {
            let tool_args = if let Some(ft) = target_info.face_tools.first() {
                json!({ "body": &body, "tool": ft, "tool_plane": true })
            } else if !params["cut_plane"].is_null() {
                json!({ "body": &body, "plane": params["cut_plane"] })
            } else {
                json!({
                    "body": &body,
                    "plane": {
                        "origin": [center.x(), center.y(), center.z()],
                        "normal": [axis.x(), axis.y(), axis.z()]
                    }
                })
            };
            TargetMode::Split { tool_args, body_name: body }
        }
        _ /* "auto" */ => {
            if let Some(b2) = body2_opt {
                if flip {
                    TargetMode::TwoBodies { arm: b2, pocket: body }
                } else {
                    TargetMode::TwoBodies { arm: body, pocket: b2 }
                }
            } else if !params["cut_plane"].is_null() {
                TargetMode::Split {
                    tool_args: json!({ "body": &body, "plane": params["cut_plane"] }),
                    body_name: body,
                }
            } else {
                TargetMode::ArmOnly { arm: body }
            }
        }
    };

    let (arm_body, pocket_body_opt) = match target_mode {
        TargetMode::TwoBodies { arm, pocket } => (arm, Some(pocket)),
        TargetMode::ArmOnly { arm } => (arm, None),
        TargetMode::Split { tool_args, body_name } => {
            let split_res_str = commands::run("solid.split_body", &tool_args.to_string())
                .map_err(|e| invalid("solid.split_body", format!("split body failed: {e}. Ensure the cut plane/face completely divides `{body_name}`, or select two bodies instead.")))?;
            let split_res: Value = serde_json::from_str(&split_res_str).map_err(|e| invalid("split_body", e))?;
            let bodies = split_res["bodies"]
                .as_array()
                .ok_or_else(|| invalid("split_body", "failed to split body"))?;
            if bodies.len() < 2 {
                return Err(invalid("split_body", "split did not produce at least 2 bodies"));
            }

            let p_arm = center.add(u.scale(radius - wall * 0.5)).add(axis.scale(0.1));
            let p_pocket = center.add(u.scale(radius - wall * 0.5)).add(axis.scale(-0.1));

            let mut b_arm = None;
            let mut b_pocket = None;

            for b in bodies {
                if let Some(b_name) = b.as_str() {
                    if b_arm.is_none() && is_inside(b_name, p_arm) {
                        b_arm = Some(b_name.to_string());
                    }
                    if b_pocket.is_none() && is_inside(b_name, p_pocket) {
                        b_pocket = Some(b_name.to_string());
                    }
                }
            }

            let arm_half = b_arm.unwrap_or_else(|| bodies[0].as_str().unwrap().to_string());
            let pocket_half = b_pocket.unwrap_or_else(|| bodies[1].as_str().unwrap().to_string());

            if flip {
                (pocket_half, Some(arm_half))
            } else {
                (arm_half, Some(pocket_half))
            }
        }
    };

    // Build collar (arm ring)
    let collar_poly_dr = arm_polygon(&p, &res);
    let collar_poly_r: Vec<[f64; 2]> = collar_poly_dr.iter().map(|&[z, dr]| [z, radius + dr]).collect();
    let collar_body = make_ring(center, axis, u, &collar_poly_r, "annular_collar")?;

    // Cut slots if requested
    if slots >= 2 {
        for j in 0..slots {
            let ang = 2.0 * PI * (j as f64) / (slots as f64);
            let uk = u.rot(axis, ang);
            let anchor_k = center.add(uk.scale(radius));
            let slot_poly = slot_polygon(&p, &res);
            let slot_tool = make_tool(anchor_k, axis, uk, &slot_poly, slot_w, 0.0, &format!("annular_slot_{j}"))?;
            combine(&collar_body, &slot_tool, "cut")?;
        }
    }

    // Combine collar with arm_body
    combine(&arm_body, &collar_body, "join")?;

    // Build and cut pocket (groove) if pocket_body is present
    if let Some(pocket_body) = &pocket_body_opt {
        let groove_poly_dr = pocket_polygon(&p, &res);
        let groove_poly_r: Vec<[f64; 2]> = groove_poly_dr.iter().map(|&[z, dr]| [z, radius + dr]).collect();
        let groove_body = make_ring(center, axis, u, &groove_poly_r, "annular_groove")?;
        combine(pocket_body, &groove_body, "cut")?;
    }

    Ok(json!({
        "status": "success",
        "arm_body": arm_body,
        "pocket_body": pocket_body_opt,
        "radius": radius,
        "slots": slots,
        "calculation": {
            "length": res.length,
            "engage": p.engage,
            "deflection_force_n": res.deflection_force,
            "insertion_force_n": res.insertion_force,
            "removal_force_n": res.removal_force,
            "strain_pct": res.strain_pct,
            "warnings": res.warnings,
        }
    }).to_string())
}

// ---------------------------------------------------------------------------
// Entry: snap_pin
// ---------------------------------------------------------------------------

fn run_snap_pin(params: &Value) -> Result<String, PluginError> {
    let target_info = parse_targets(params);
    let body = extract_body_name(&params["body"])
        .or(target_info.body)
        .ok_or_else(|| invalid("targets", "main body required: pick in viewport or pass 'body'"))?;
    let body2_opt = extract_body_name(&params["body2"]).or(target_info.body2);

    let mat_str = params["material"].as_str().unwrap_or("PLA");
    let mat = material_preset(mat_str).ok_or_else(|| {
        invalid("material", format!("unknown material `{mat_str}`"))
    })?;

    let grip = params["grip"].as_f64().unwrap_or(4.0);
    let arm_w = params["arm_w"].as_f64().unwrap_or(6.0);
    let rotate_90 = params["rotate_90"].as_bool().unwrap_or(false);

    let mut p = PinParams {
        arm_t: mat.arm_t,
        engage: mat.engage,
        arm_w,
        grip,
        clearance: mat.clearance,
        strain_pct: mat.strain_pct,
        e_mpa: mat.e_mpa,
        lead_deg: mat.lead_deg,
        ret_deg: 60.0,
        length: None,
        head_t: 2.0,
        head_over: 2.0,
    };

    if let Some(c) = params["clearance"].as_f64() { p.clearance = c; }
    if let Some(ht) = params["head_t"].as_f64() { p.head_t = ht; }
    if let Some(ho) = params["head_over"].as_f64() { p.head_over = ho; }

    let res = compute_pin(&p);

    let faces = get_body_faces(&body);
    let selected_face = target_info.targets.iter().find(|t| t.kind == "face").and_then(|tf| {
        if let Some(idx) = tf.index {
            faces.iter().find(|f| f.index == idx)
        } else if let Some(p) = tf.point {
            faces.iter().min_by(|a, b| {
                let da = a.point.or(a.centroid).map(|pt| p.sub(pt).norm()).unwrap_or(f64::INFINITY);
                let db = b.point.or(b.centroid).map(|pt| p.sub(pt).norm()).unwrap_or(f64::INFINITY);
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            })
        } else {
            faces.first()
        }
    });

    let explicit_points: Vec<Vec3> = target_info
        .targets
        .iter()
        .filter(|t| t.kind == "point" || t.kind == "sketch_point" || t.kind == "external_sketch_point" || t.kind == "vertex" || t.kind == "construction_point")
        .filter_map(|t| t.point)
        .collect();

    let edge_points: Vec<Vec3> = target_info
        .targets
        .iter()
        .filter(|t| t.kind == "edge")
        .filter_map(|t| t.point)
        .collect();

    let pts: Vec<Vec3> = if let Some(pts_arr) = params["points"].as_array() {
        let mut p_vec = Vec::new();
        for (k, pt_val) in pts_arr.iter().enumerate() {
            let p_coords = pt_val.as_array().ok_or_else(|| invalid(&format!("points[{k}]"), "must be [x,y,z]"))?;
            p_vec.push(Vec3::new(p_coords[0].as_f64().unwrap_or(0.0), p_coords[1].as_f64().unwrap_or(0.0), p_coords[2].as_f64().unwrap_or(0.0)));
        }
        p_vec
    } else if !explicit_points.is_empty() {
        explicit_points
    } else if !edge_points.is_empty() {
        edge_points
    } else if !target_info.points.is_empty() {
        target_info.points
    } else if let Some(f) = selected_face {
        vec![f.point.or(f.centroid).unwrap_or(Vec3::new(0.0, 0.0, 0.0))]
    } else {
        vec![Vec3::new(0.0, 0.0, 0.0)]
    };

    let normals_arr = params["normals"].as_array();

    let slot_w = p.arm_w + 2.0 * p.clearance;
    let fork_poly = pin_to_local(&pin_arms_polygon(&p, &res));
    let head_poly = pin_to_local(&pin_head_polygon(&p, &res));
    let slot_poly = pin_to_local(&pin_slot_polygon(&p, &res));

    let mut created_pins = Vec::new();

    for (k, &raw_pt) in pts.iter().enumerate() {
        let (q, norm) = if let Some(norms) = normals_arr {
            let n = if let Some(n_val) = norms.get(k).and_then(|v| v.as_array()) {
                Vec3::new(n_val[0].as_f64().unwrap_or(0.0), n_val[1].as_f64().unwrap_or(0.0), n_val[2].as_f64().unwrap_or(1.0)).normalize()?
            } else {
                Vec3::new(0.0, 0.0, 1.0)
            };
            (raw_pt, n)
        } else if let Some(f) = selected_face {
            let fnorm = f.plane_normal.unwrap_or(Vec3::new(0.0, 0.0, 1.0));
            let fpt = f.point.or(f.centroid).unwrap_or(raw_pt);
            let proj_pt = raw_pt.sub(fnorm.scale(raw_pt.sub(fpt).dot(fnorm)));
            (proj_pt, fnorm)
        } else {
            let mut face_norm = Vec3::new(0.0, 0.0, 1.0);
            let mut face_pt = raw_pt;
            let mut min_d = f64::INFINITY;
            for f in &faces {
                if let Some(fnorm) = f.plane_normal {
                    if let Some(fpt) = f.point.or(f.centroid) {
                        let d = raw_pt.sub(fpt).dot(fnorm).abs();
                        if d < min_d {
                            min_d = d;
                            face_norm = fnorm;
                            face_pt = fpt;
                        }
                    }
                }
            }
            let proj_pt = raw_pt.sub(face_norm.scale(raw_pt.sub(face_pt).dot(face_norm)));
            (proj_pt, face_norm)
        };

        let mut d = norm.perp();
        if rotate_90 {
            d = norm.cross(d).normalize()?;
        }

        let pin_name = format!("Snap pin {}", k + 1);
        let fork = make_tool(q, d, norm, &fork_poly, p.arm_w, 0.0, &format!("fork_{k}"))?;
        let head = make_tool(q, d, norm, &head_poly, p.arm_w + 2.0 * p.head_over, 0.0, &format!("head_{k}"))?;
        combine(&fork, &head, "join")?;
        rename_body(&fork, &pin_name)?;
        created_pins.push(pin_name.clone());

        // Cut slots in bodies
        let slot_tool = make_tool(q, d, norm, &slot_poly, slot_w, 0.0, &format!("pin_slot_{k}"))?;
        combine(&body, &slot_tool, "cut")?;

        if let Some(b2) = &body2_opt {
            let slot_tool_2 = make_tool(q, d, norm, &slot_poly, slot_w, 0.0, &format!("pin_slot2_{k}"))?;
            combine(b2, &slot_tool_2, "cut")?;
        }
    }

    Ok(json!({
        "status": "success",
        "pins": created_pins,
        "calculation": {
            "length": res.length,
            "grip": p.grip,
            "engage": p.engage,
            "insertion_force_n": res.insertion_force,
            "removal_force_n": res.removal_force,
            "strain_pct": res.strain_pct,
            "warnings": res.warnings,
            "notes": res.notes,
        }
    }).to_string())
}

// ---------------------------------------------------------------------------
// Entry: pcb_post
// ---------------------------------------------------------------------------

fn run_pcb_post(params: &Value) -> Result<String, PluginError> {
    let target_info = parse_targets(params);
    let body = extract_body_name(&params["body"])
        .or(target_info.body)
        .ok_or_else(|| invalid("targets", "main body required: pick in viewport or pass 'body'"))?;

    let post_type = params["post_type"].as_str().unwrap_or("snap_pin");
    if !matches!(post_type, "snap_pin" | "screw_standoff") {
        return Err(invalid("post_type", "choose snap_pin or screw_standoff"));
    }
    let screw_hole_d = lid_number(params, "screw_hole_d", 2.0, 0.8)?;
    let screw_outer_d = lid_number(params, "screw_outer_d", 3.6, 2.0)?;
    let screw_height = lid_number(params, "screw_height", 10.0, 2.5)?;
    if post_type == "screw_standoff" && screw_outer_d - screw_hole_d < 1.6 - 1e-8 {
        return Err(invalid("screw_outer_d", "leave at least 0.8 mm wall around the screw hole"));
    }

    let mat_str = params["material"].as_str().unwrap_or("PLA");
    let mat = material_preset(mat_str).ok_or_else(|| {
        invalid("material", format!("unknown material `{mat_str}`"))
    })?;

    let hole_d = params["hole_d"].as_f64().unwrap_or(3.2);
    let standoff_h = params["standoff_h"].as_f64().unwrap_or(5.0);
    let pcb_t = params["pcb_t"].as_f64().unwrap_or(1.6);
    let separate = params["separate"].as_bool().unwrap_or(false);
    let rotate_90 = params["rotate_90"].as_bool().unwrap_or(false);

    let mut p = PcbParams {
        hole_d,
        pcb_t,
        stand_h: standoff_h,
        collar_d: 0.0,
        collar_h: 1.2,
        hook: mat.pcb_hook,
        slot_g: 0.0,
        clearance: mat.clearance,
        strain_pct: mat.strain_pct,
        e_mpa: mat.e_mpa,
        lead_deg: mat.lead_deg,
        ret_deg: 60.0,
        separate,
        peg_d: 3.0,
        peg_l: 4.0,
        wall: 5.0,
    };

    if let Some(c) = params["clearance"].as_f64() { p.clearance = c; }
    if let Some(hk) = params["hook"].as_f64() { p.hook = hk; }

    let res = compute_pcb(&p);

    let faces = get_body_faces(&body);
    let selected_face = target_info.targets.iter().find(|t| t.kind == "face").and_then(|tf| {
        if let Some(idx) = tf.index {
            faces.iter().find(|f| f.index == idx)
        } else if let Some(p) = tf.point {
            faces.iter().min_by(|a, b| {
                let da = a.point.or(a.centroid).map(|pt| p.sub(pt).norm()).unwrap_or(f64::INFINITY);
                let db = b.point.or(b.centroid).map(|pt| p.sub(pt).norm()).unwrap_or(f64::INFINITY);
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            })
        } else {
            faces.first()
        }
    });

    let explicit_points: Vec<Vec3> = target_info
        .targets
        .iter()
        .filter(|t| t.kind == "point" || t.kind == "sketch_point" || t.kind == "external_sketch_point" || t.kind == "vertex" || t.kind == "construction_point")
        .filter_map(|t| t.point)
        .collect();

    let edge_points: Vec<Vec3> = target_info
        .targets
        .iter()
        .filter(|t| t.kind == "edge")
        .filter_map(|t| t.point)
        .collect();

    let pts: Vec<Vec3> = if let Some(pts_arr) = params["points"].as_array() {
        let mut p_vec = Vec::new();
        for (k, pt_val) in pts_arr.iter().enumerate() {
            let p_coords = pt_val.as_array().ok_or_else(|| invalid(&format!("points[{k}]"), "must be [x,y,z]"))?;
            p_vec.push(Vec3::new(p_coords[0].as_f64().unwrap_or(0.0), p_coords[1].as_f64().unwrap_or(0.0), p_coords[2].as_f64().unwrap_or(0.0)));
        }
        p_vec
    } else if !explicit_points.is_empty() {
        explicit_points
    } else if !edge_points.is_empty() {
        edge_points
    } else if !target_info.points.is_empty() {
        target_info.points
    } else if let Some(f) = selected_face {
        vec![f.point.or(f.centroid).unwrap_or(Vec3::new(0.0, 0.0, 0.0))]
    } else {
        vec![Vec3::new(0.0, 0.0, 0.0)]
    };

    let normals_arr = params["normals"].as_array();

    let post_poly = pcb_post_polygon(&p, &res);
    let slit_poly = pcb_slot_polygon(&p, &res);
    let slit_w = pcb_slot_width(&p, &res);
    let hole_poly = pcb_hole_polygon(&p, &res);
    let screw_peg_d = (screw_outer_d - 1.0).min(2.4);
    let screw_peg_l = screw_height.min(4.0);
    let screw_bore_bottom = 1.0;
    let screw_profile = if separate {
        vec![
            [-screw_peg_l, 0.0], [-screw_peg_l, screw_peg_d / 2.0],
            [0.0, screw_peg_d / 2.0], [0.0, screw_outer_d / 2.0],
            [screw_height, screw_outer_d / 2.0],
            [screw_height, screw_hole_d / 2.0],
            [screw_bore_bottom, screw_hole_d / 2.0], [screw_bore_bottom, 0.0],
        ]
    } else {
        vec![
            [-PCB_EMBED, 0.0], [-PCB_EMBED, screw_outer_d / 2.0],
            [screw_height, screw_outer_d / 2.0],
            [screw_height, screw_hole_d / 2.0],
            [screw_bore_bottom, screw_hole_d / 2.0], [screw_bore_bottom, 0.0],
        ]
    };

    let mut created_posts = Vec::new();

    for (k, &raw_pt) in pts.iter().enumerate() {
        let (q, norm) = if let Some(norms) = normals_arr {
            let n = if let Some(n_val) = norms.get(k).and_then(|v| v.as_array()) {
                Vec3::new(n_val[0].as_f64().unwrap_or(0.0), n_val[1].as_f64().unwrap_or(0.0), n_val[2].as_f64().unwrap_or(1.0)).normalize()?
            } else {
                Vec3::new(0.0, 0.0, 1.0)
            };
            (raw_pt, n)
        } else if let Some(f) = selected_face {
            let fnorm = f.plane_normal.unwrap_or(Vec3::new(0.0, 0.0, 1.0));
            let fpt = f.point.or(f.centroid).unwrap_or(raw_pt);
            let proj_pt = raw_pt.sub(fnorm.scale(raw_pt.sub(fpt).dot(fnorm)));
            (proj_pt, fnorm)
        } else {
            let mut face_norm = Vec3::new(0.0, 0.0, 1.0);
            let mut face_pt = raw_pt;
            let mut min_d = f64::INFINITY;
            for f in &faces {
                if let Some(fnorm) = f.plane_normal {
                    if let Some(fpt) = f.point.or(f.centroid) {
                        let d = raw_pt.sub(fpt).dot(fnorm).abs();
                        if d < min_d {
                            min_d = d;
                            face_norm = fnorm;
                            face_pt = fpt;
                        }
                    }
                }
            }
            let proj_pt = raw_pt.sub(face_norm.scale(raw_pt.sub(face_pt).dot(face_norm)));
            (proj_pt, face_norm)
        };

        let mut u = norm.perp();
        if rotate_90 {
            u = norm.cross(u).normalize()?;
        }

        let post_name = format!("PCB post {}", k + 1);
        if post_type == "screw_standoff" {
            let post = make_ring(q, norm, u, &screw_profile, &format!("pcb_screw_post_{k}"))?;
            if separate {
                let peg_hole_r = screw_peg_d / 2.0 + 0.15;
                let peg_hole = [[-screw_peg_l - 0.2, 0.0],
                    [-screw_peg_l - 0.2, peg_hole_r],
                    [0.2, peg_hole_r], [0.2, 0.0]];
                let hole = make_ring(q, norm, u, &peg_hole, &format!("pcb_screw_mount_{k}"))?;
                combine(&body, &hole, "cut")?;
                rename_body(&post, &post_name)?;
                created_posts.push(post_name);
            } else {
                combine(&body, &post, "join")?;
            }
            continue;
        }
        let post = make_ring(q, norm, u, &post_poly, &format!("pcb_post_{k}"))?;
        let slit = make_tool(q, u, norm, &slit_poly, slit_w, 0.0, &format!("pcb_slit_{k}"))?;
        combine(&post, &slit, "cut")?;

        if separate {
            let hole = make_ring(q, norm, u, &hole_poly, &format!("pcb_hole_{k}"))?;
            combine(&body, &hole, "cut")?;
            rename_body(&post, &post_name)?;
            created_posts.push(post_name);
        } else {
            combine(&body, &post, "join")?;
        }
    }

    if post_type == "screw_standoff" {
        return Ok(json!({
            "status": "success", "posts_count": pts.len(), "post_type": post_type,
            "hole_d": screw_hole_d, "outer_d": screw_outer_d, "height": screw_height,
            "bore_depth": screw_height - screw_bore_bottom,
            "separate": separate, "created_posts": created_posts,
        }).to_string());
    }
    Ok(json!({
        "status": "success",
        "posts_count": pts.len(),
        "separate": separate,
        "created_posts": created_posts,
        "calculation": {
            "hole_d": p.hole_d,
            "standoff_h": p.stand_h,
            "hook": p.hook,
            "insertion_force_n": res.insertion_force,
            "removal_force_n": res.removal_force,
            "strain_pct": res.strain_pct,
            "warnings": res.warnings,
            "notes": res.notes,
        }
    }).to_string())
}

// ---------------------------------------------------------------------------
// Error Helper
// ---------------------------------------------------------------------------

fn invalid(field: &str, reason: impl ToString) -> PluginError {
    PluginError::InvalidInput(FieldFailure {
        field: field.into(),
        reason: reason.to_string(),
    })
}

export!(Plugin);

#[cfg(test)]
mod snap_fit_selection_tests {
    use super::*;

    #[test]
    fn auto_mode_uses_selected_face_as_split_tool() {
        let mut selection = SelectionInfo::default();
        selection.face_tools.push(json!({"body": "Cutter", "point": [0, 0, 15]}));
        let tool = auto_split_tool_with_bbox("Box", &json!({}), &selection, ([0.0, 0.0, 0.0], [60.0, 40.0, 30.0])).unwrap();
        assert_eq!(tool, json!({
            "body": "Box",
            "tool": {"body": "Cutter", "point": [0, 0, 15]},
            "tool_plane": true
        }));
    }

    #[test]
    fn auto_mode_rejects_cut_height_on_body_boundary() {
        assert!(auto_split_tool_with_bbox("Box", &json!({"split_height_pct": 0.0}), &SelectionInfo::default(), ([0.0, 0.0, 0.0], [60.0, 40.0, 30.0])).is_err());
    }

    #[test]
    fn own_side_face_uses_mid_height_cut_instead_of_its_boundary_plane() {
        let selection = parse_targets(&json!({"targets": [
            {"type": "body", "name": "Box"},
            {"type": "face", "body": "Box", "point": [0, 20, 8]}
        ]}));
        let tool = auto_split_tool_with_bbox("Box", &json!({}), &selection, ([0.0, 0.0, 0.0], [60.0, 40.0, 30.0])).unwrap();
        assert_eq!(tool, json!({"body": "Box", "plane": {
            "origin": [30.0, 20.0, 15.0], "normal": [0.0, 0.0, 1.0]
        }}));
    }

    #[test]
    fn auto_cut_height_is_configurable() {
        let tool = auto_split_tool_with_bbox("Box", &json!({"split_height_pct": 25.0}), &SelectionInfo::default(), ([0.0, 0.0, 10.0], [60.0, 40.0, 30.0])).unwrap();
        assert_eq!(tool["plane"]["origin"], json!([30.0, 20.0, 15.0]));
    }

    #[test]
    fn a_face_on_another_body_is_not_a_second_mating_body() {
        let selection = parse_targets(&json!({"targets": [
            {"type": "body", "name": "Box"},
            {"type": "face", "body": "Cutter", "point": [0, 0, 15]}
        ]}));
        assert_eq!(selection.body2, None);
    }

    #[test]
    fn side_face_click_stays_on_wall_at_new_cut_height() {
        let selection = parse_targets(&json!({"targets": [
            {"type": "body", "name": "Box"},
            {"type": "face", "body": "Box", "point": [0, 20, 8]}
        ]}));
        let mut placements = vec![SnapPlacement {
            anchor: Vec3::new(0.0, 20.0, 8.0),
            dir: Vec3::new(0.0, 0.0, 1.0),
            norm: Vec3::new(-1.0, 0.0, 0.0),
        }];
        align_placements_to_horizontal_split(&mut placements, &selection, 15.0);
        assert_eq!(placements[0].anchor.to_array(), [0.0, 20.0, 15.0]);
    }

    #[test]
    fn four_side_faces_ignore_selected_horizontal_face() {
        let selection = parse_targets(&json!({"targets": [
            {"type": "body", "name": "Box"},
            {"type": "face", "body": "Box", "index": 1, "point": [0, 20, 10]},
            {"type": "face", "body": "Box", "index": 0, "point": [30, 20, 30]},
            {"type": "face", "body": "Box", "index": 2, "point": [60, 20, 10]},
            {"type": "face", "body": "Box", "index": 3, "point": [30, 0, 10]},
            {"type": "face", "body": "Box", "index": 4, "point": [30, 40, 10]}
        ]}));
        let faces = vec![
            FaceData { index: 0, plane_normal: Some(Vec3::new(0.0, 0.0, 1.0)), ..Default::default() },
            FaceData { index: 1, plane_normal: Some(Vec3::new(-1.0, 0.0, 0.0)), ..Default::default() },
            FaceData { index: 2, plane_normal: Some(Vec3::new(1.0, 0.0, 0.0)), ..Default::default() },
            FaceData { index: 3, plane_normal: Some(Vec3::new(0.0, -1.0, 0.0)), ..Default::default() },
            FaceData { index: 4, plane_normal: Some(Vec3::new(0.0, 1.0, 0.0)), ..Default::default() },
        ];
        let selected = select_snap_targets("Box", &selection.targets, &faces);
        assert_eq!(selected.iter().map(|t| t.index).collect::<Vec<_>>(), vec![Some(1), Some(2), Some(3), Some(4)]);
    }

    #[test]
    fn split_alignment_keeps_each_snap_on_its_selected_wall() {
        let selection = parse_targets(&json!({"targets": [
            {"type": "face", "body": "Box", "point": [0, 20, 10]},
            {"type": "face", "body": "Box", "point": [30, 20, 30]},
            {"type": "face", "body": "Box", "point": [60, 20, 10]}
        ]}));
        let mut placements = vec![
            SnapPlacement { anchor: Vec3::new(0.0, 20.0, 10.0), dir: Vec3::new(0.0, 0.0, 1.0), norm: Vec3::new(-1.0, 0.0, 0.0) },
            SnapPlacement { anchor: Vec3::new(60.0, 20.0, 10.0), dir: Vec3::new(0.0, 0.0, 1.0), norm: Vec3::new(1.0, 0.0, 0.0) },
        ];
        align_placements_to_horizontal_split(&mut placements, &selection, 15.0);
        assert_eq!(placements[1].anchor.to_array(), [60.0, 20.0, 15.0]);
    }

    #[test]
    fn guide_pins_are_symmetric_beside_each_snap() {
        let p = Params { arm_w: 6.0, ..Params::default() };
        let res = compute(&p);
        let snap = SnapPlacement { anchor: Vec3::new(30.0, 0.0, 15.0), dir: Vec3::new(0.0, 0.0, 1.0), norm: Vec3::new(0.0, -1.0, 0.0) };
        let anchors = guide_pin_anchors(&snap, &p, &res);
        let offset = pin_offset(&p, &res);
        assert_eq!(anchors.len(), 2);
        assert_eq!(anchors[0].to_array(), [30.0 + offset, 0.0, 15.0]);
        assert_eq!(anchors[1].to_array(), [30.0 - offset, 0.0, 15.0]);
    }

    #[test]
    fn side_face_near_vertical_corner_keeps_snap_vertical() {
        let edges = vec![
            EdgeData { start: Some(Vec3::new(29.0, 0.0, 31.0)), end: Some(Vec3::new(29.0, 0.0, 41.0)), ..Default::default() },
            EdgeData { start: Some(Vec3::new(29.0, 0.0, 31.0)), end: Some(Vec3::new(29.0, 36.5, 31.0)), ..Default::default() },
            EdgeData { start: Some(Vec3::new(29.0, 0.0, 41.0)), end: Some(Vec3::new(29.0, 36.5, 41.0)), ..Default::default() },
        ];
        let snap = face_snap_placement(
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(29.0, 2.0, 35.0),
            &edges,
            Vec3::new(14.5, 18.25, 36.0),
        );
        assert_eq!(snap.anchor.to_array(), [29.0, 2.0, 31.0]);
        assert_eq!(snap.dir.to_array(), [0.0, 0.0, 1.0]);
        assert_eq!(snap.norm.to_array(), [1.0, 0.0, 0.0]);
    }

    #[test]
    fn vertical_edge_on_side_wall_keeps_snap_vertical() {
        let snap = edge_snap_placement(
            Vec3::new(29.0, 0.0, 35.0),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(14.5, 18.25, 36.0),
        );
        assert_eq!(snap.dir.to_array(), [0.0, 0.0, 1.0]);
        assert_eq!(snap.norm.to_array(), [1.0, 0.0, 0.0]);
    }

    #[test]
    fn flip_reverses_an_explicit_snap_direction() {
        let selection = SelectionInfo::default();
        let snaps = json!({
            "flip": true,
            "snaps": [{"anchor": [0, 0, 15], "dir": [0, 0, 1], "normal": [0, -1, 0]}]
        });
        let placements = resolve_snap_placements("Box", &snaps, &selection).unwrap();
        assert_eq!(placements[0].dir.to_array(), [0.0, 0.0, -1.0]);
    }

    #[test]
    fn explicit_snap_uses_requested_arm_and_pocket_bodies() {
        assert_eq!(snap_body_roles("Lid", "Base", false), ("Lid", "Base"));
        assert_eq!(snap_body_roles("Lid", "Base", true), ("Base", "Lid"));
    }

    #[test]
    fn inferred_direction_points_into_selected_arm_body() {
        assert_eq!(direction_sign_for_body(false, true), -1.0);
        assert_eq!(direction_sign_for_body(true, false), 1.0);
    }

    #[test]
    fn lid_snap_has_two_45_degree_slopes_and_matching_clearanced_pocket() {
        let (nub, pocket) = lid_snap_profiles(0.25, 0.8, 0.5, 0.2);
        assert_eq!(nub, vec![[-1.05, -0.5], [-1.05, 0.0], [0.0, 1.05], [1.05, 0.0], [1.05, -0.5]]);
        assert_eq!(pocket, vec![[-1.1, 0.15], [0.0, 1.25], [1.1, 0.15]]);
    }

    #[test]
    fn lid_guides_chamfer_into_wall_at_45_degrees() {
        assert_eq!(lid_guide_root_profile(1.6, 0.25, 0.5, 2.5), vec![
            [0.0, -1.6], [0.0, 0.0], [0.75, 0.75], [2.5, 0.75],
            [2.5, 0.25], [1.85, 0.25],
        ]);
    }
}
