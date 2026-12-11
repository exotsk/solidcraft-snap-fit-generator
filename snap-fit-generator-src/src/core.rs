#![allow(dead_code)]

use std::f64::consts::SQRT_2;

pub const FRICTION: f64 = 0.3;
pub const MIN_LENGTH: f64 = 6.0;
pub const LIP_FLAT: f64 = 1.0;
pub const ROOT_OVERLAP: f64 = 1.0;
pub const MIN_SKIN: f64 = 0.8;
pub const PIN_W: f64 = 2.0;
pub const PIN_L: f64 = 3.0;
pub const PIN_GAP: f64 = 1.5;
pub const OVERLAY_ROOT_W: f64 = 2.0;
pub const U_GAP: f64 = 1.0;
pub const U_TIP_GAP: f64 = 2.0;
pub const NU: f64 = 0.4;
pub const SQ_K: f64 = 0.678;
pub const SQ_J: f64 = 0.1406;
pub const POST_W: f64 = 2.0;
pub const TORS_MIN_LH: f64 = 3.0;
pub const RING_MIN_FINGER: f64 = 3.0;
pub const RING_MAX_FINGER: f64 = 25.0;

pub const PIN_BRIDGE: f64 = 1.2;
pub const PIN_PLAY: f64 = 0.1;
pub const PIN_FLAT: f64 = 0.8;
pub const PIN_GAP_EXTRA: f64 = 0.3;
pub const PIN_MIN_GRIP: f64 = 1.2;
pub const PIN_MIN_L: f64 = 4.0;
pub const PIN_MAX_HEAD: f64 = 6.0;

pub const PCB_PLAY: f64 = 0.15;
pub const PCB_FLAT: f64 = 0.6;
pub const PCB_FOOT_H: f64 = 0.8;
pub const PCB_EMBED: f64 = 0.6;
pub const PCB_MIN_WALL: f64 = 0.8;
pub const PCB_MIN_PEG_SKIN: f64 = 0.8;

pub type Poly = Vec<[f64; 2]>;

#[derive(Debug, Clone, Copy)]
pub struct MaterialPreset {
    pub id: &'static str,
    pub arm_t: f64,
    pub engage: f64,
    pub clearance: f64,
    pub strain_pct: f64,
    pub e_mpa: f64,
    pub lead_deg: f64,
    pub pcb_hook: f64,
}

pub const MATERIALS: &[MaterialPreset] = &[
    MaterialPreset { id: "PLA",  arm_t: 1.2, engage: 0.6, clearance: 0.20, strain_pct: 1.0, e_mpa: 3000.0, lead_deg: 30.0, pcb_hook: 0.30 },
    MaterialPreset { id: "PETG", arm_t: 1.6, engage: 0.8, clearance: 0.25, strain_pct: 2.5, e_mpa: 2000.0, lead_deg: 30.0, pcb_hook: 0.40 },
    MaterialPreset { id: "ABS",  arm_t: 1.6, engage: 0.8, clearance: 0.30, strain_pct: 1.5, e_mpa: 2100.0, lead_deg: 30.0, pcb_hook: 0.35 },
    MaterialPreset { id: "ASA",  arm_t: 1.6, engage: 0.8, clearance: 0.30, strain_pct: 1.5, e_mpa: 2000.0, lead_deg: 30.0, pcb_hook: 0.35 },
    MaterialPreset { id: "PA",   arm_t: 1.6, engage: 1.0, clearance: 0.30, strain_pct: 4.0, e_mpa: 1500.0, lead_deg: 30.0, pcb_hook: 0.50 },
];

pub fn material_preset(id: &str) -> Option<&'static MaterialPreset> {
    MATERIALS.iter().find(|m| m.id.eq_ignore_ascii_case(id))
}

pub fn metric_hole_d(name: &str) -> Option<f64> {
    match name.to_ascii_uppercase().as_str() {
        "M2" => Some(2.2),
        "M2.5" => Some(2.7),
        "M3" => Some(3.2),
        "M4" => Some(4.3),
        "M5" => Some(5.3),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapKind {
    Beam,
    Torsion,
    Annular,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeamShape {
    Straight,
    U,
}

#[derive(Debug, Clone, Copy)]
pub struct SnapTypePreset {
    pub id: &'static str,
    pub ret_deg: f64,
    pub overlay: bool,
    pub shape: BeamShape,
    pub kind: SnapKind,
}

pub const SNAP_TYPES: &[SnapTypePreset] = &[
    SnapTypePreset { id: "cantilever_inset_60",  ret_deg: 60.0, overlay: false, shape: BeamShape::Straight, kind: SnapKind::Beam },
    SnapTypePreset { id: "cantilever_inset_90",  ret_deg: 90.0, overlay: false, shape: BeamShape::Straight, kind: SnapKind::Beam },
    SnapTypePreset { id: "overlay_straight_60",  ret_deg: 60.0, overlay: true,  shape: BeamShape::Straight, kind: SnapKind::Beam },
    SnapTypePreset { id: "overlay_straight_90",  ret_deg: 90.0, overlay: true,  shape: BeamShape::Straight, kind: SnapKind::Beam },
    SnapTypePreset { id: "overlay_u_60",         ret_deg: 60.0, overlay: true,  shape: BeamShape::U,        kind: SnapKind::Beam },
    SnapTypePreset { id: "torsion_60",           ret_deg: 60.0, overlay: true,  shape: BeamShape::Straight, kind: SnapKind::Torsion },
    SnapTypePreset { id: "torsion_90",           ret_deg: 90.0, overlay: true,  shape: BeamShape::Straight, kind: SnapKind::Torsion },
    SnapTypePreset { id: "annular_inset_60",     ret_deg: 60.0, overlay: false, shape: BeamShape::Straight, kind: SnapKind::Annular },
    SnapTypePreset { id: "annular_inset_90",     ret_deg: 90.0, overlay: false, shape: BeamShape::Straight, kind: SnapKind::Annular },
    SnapTypePreset { id: "annular_overlay_60",   ret_deg: 60.0, overlay: true,  shape: BeamShape::Straight, kind: SnapKind::Annular },
];

pub fn snap_type_preset(id: &str) -> Option<&'static SnapTypePreset> {
    SNAP_TYPES.iter().find(|t| t.id.eq_ignore_ascii_case(id))
}

#[derive(Debug, Clone)]
pub struct Params {
    pub arm_t: f64,
    pub engage: f64,
    pub arm_w: f64,
    pub wall: f64,
    pub clearance: f64,
    pub strain_pct: f64,
    pub e_mpa: f64,
    pub lead_deg: f64,
    pub ret_deg: f64,
    pub length: Option<f64>,
    pub through: bool,
    pub taper_pct: f64,
    pub fillet: bool,
    pub pins: bool,
    pub overlay: bool,
    pub shape: BeamShape,
    pub kind: SnapKind,
    pub slots: usize,
    pub slot_w: f64,
    pub ring_r: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            arm_t: 1.6,
            engage: 0.8,
            arm_w: 5.0,
            wall: 2.4,
            clearance: 0.25,
            strain_pct: 2.5,
            e_mpa: 2000.0,
            lead_deg: 30.0,
            ret_deg: 60.0,
            length: None,
            through: true,
            taper_pct: 50.0,
            fillet: true,
            pins: true,
            overlay: false,
            shape: BeamShape::Straight,
            kind: SnapKind::Beam,
            slots: 8,
            slot_w: 1.5,
            ring_r: 30.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CalcResult {
    pub length: f64,
    pub strain_pct: f64,
    pub lead_len: f64,
    pub ret_len: f64,
    pub deflection_force: f64,
    pub insertion_force: f64,
    pub removal_force: Option<f64>,
    pub warnings: Vec<String>,
    pub root_r: f64,
    pub pins_ok: bool,
    pub span: f64,
    pub bar_half: f64,
    pub notes: Vec<String>,
}

pub fn taper_k1(taper_pct: f64) -> f64 {
    let a = 1.0 - taper_pct.clamp(10.0, 100.0) / 100.0;
    let n = 200;
    let h = 1.0 / (n as f64);
    let mut s = 0.0;
    for i in 0..=n {
        let u = (i as f64) * h;
        let f = (1.0 - u).powi(2) / (1.0 - a * u).powi(3);
        let w = if i == 0 || i == n { 1.0 } else if i % 2 == 1 { 4.0 } else { 2.0 };
        s += w * f;
    }
    s * h / 3.0
}

pub fn beam_length(t: f64, y: f64, strain: f64, taper_pct: f64) -> f64 {
    (t * y / (2.0 * taper_k1(taper_pct) * strain)).sqrt()
}

pub fn ramp_force(p: f64, angle_deg: f64) -> f64 {
    let a = angle_deg.to_radians();
    let den = 1.0 - FRICTION * a.tan();
    if den <= 0.05 {
        f64::INFINITY
    } else {
        p * (FRICTION + a.tan()) / den
    }
}

fn compute_beam(p: &Params) -> CalcResult {
    let mut warns = Vec::new();
    let is_u = p.overlay && p.shape == BeamShape::U;
    let taper = if is_u { 100.0 } else { p.taper_pct };
    let k1 = taper_k1(taper);
    let eps = p.strain_pct.max(0.01) / 100.0;

    let lead_len = p.engage / p.lead_deg.to_radians().tan();
    let ret_len = if p.ret_deg >= 89.5 {
        0.0
    } else {
        p.engage / p.ret_deg.to_radians().tan()
    };
    let hook_len = lead_len + LIP_FLAT + ret_len;

    let (auto_len, min_len, leg_k) = if is_u {
        let al = beam_length(p.arm_t, p.engage, eps, 100.0) / SQRT_2;
        let ml = MIN_LENGTH.max(p.arm_t + U_TIP_GAP + hook_len + 1.5);
        (al.max(ml), ml, SQRT_2)
    } else {
        (beam_length(p.arm_t, p.engage, eps, taper), MIN_LENGTH, 1.0)
    };

    let l = match p.length {
        None => min_len.max((auto_len * 2.0).ceil() / 2.0),
        Some(len) => {
            if len < auto_len - 1e-6 {
                warns.push(format!(
                    "Beam length ({len:.1} mm) is below recommended {auto_len:.1} mm: strain exceeds limit."
                ));
            }
            if is_u && len < min_len - 1e-6 {
                warns.push(format!(
                    "U-beam length must be at least {min_len:.1} mm (otherwise hook hits the bend)."
                ));
            }
            len
        }
    };

    let l_eq = l * leg_k;
    let strain = p.arm_t * p.engage / (2.0 * k1 * l_eq * l_eq) * 100.0;

    let mut force = p.e_mpa * p.arm_w * p.arm_t.powi(3) * p.engage / (12.0 * k1 * l_eq.powi(3));
    if is_u {
        force *= SQRT_2;
    }
    let ins = ramp_force(force, p.lead_deg);
    let rem = if p.ret_deg >= 89.5 {
        None
    } else {
        Some(ramp_force(force, p.ret_deg))
    };

    let skin = p.wall - p.arm_t;
    let mut pins_ok = true;
    if p.overlay {
        if !p.through {
            let left = p.wall - (p.engage + p.clearance);
            if left < MIN_SKIN - 1e-6 {
                warns.push(format!(
                    "Blind pocket needs wall >= {:.1} mm (now {:.1} mm). Enable through-pocket.",
                    p.engage + p.clearance + MIN_SKIN,
                    p.wall
                ));
            }
        }
        if p.wall < 0.8 {
            warns.push("Wall thinner than 0.8 mm: pocket will weaken it too much.".into());
        }
        if p.pins && p.wall - 0.4 < 0.8 {
            pins_ok = false;
            warns.push("Guide pins disabled: require wall >= 1.2 mm.".into());
        }
    } else {
        if p.through {
            if skin < MIN_SKIN - 1e-6 {
                warns.push(format!(
                    "Wall {:.1} mm with arm {:.1} mm: pocket ledge thinner than {:.1} mm. Use overlay type for thin walls.",
                    p.wall, p.arm_t, MIN_SKIN
                ));
            }
        } else {
            let left = skin - (p.engage + p.clearance);
            if left < MIN_SKIN - 1e-6 {
                warns.push(format!(
                    "Blind pocket needs wall >= {:.1} mm (now {:.1} mm). Enable through-pocket or thicken wall.",
                    p.arm_t + p.engage + p.clearance + MIN_SKIN,
                    p.wall
                ));
            }
        }
        if p.pins && skin < MIN_SKIN - 1e-6 {
            warns.push(format!(
                "Guide pins: remaining wall over pin is less than {MIN_SKIN:.1} mm."
            ));
        }
    }

    let lip_total = hook_len + 2.0 * p.clearance;
    if !is_u && lip_total > l - 2.0 {
        warns.push("Hook is too long for the beam: increase length or reduce engagement.".into());
    }
    if p.arm_w < 3.0 * 0.4 {
        warns.push("Beam width is narrower than 3 nozzle lines (1.2 mm).".into());
    }
    if !is_u && p.arm_t * taper / 100.0 < 0.8 {
        warns.push("Beam tip thickness is below 0.8 mm (2 nozzle lines): increase thickness or taper.".into());
    }

    let mut root_r = 0.0;
    if p.fillet && !is_u {
        let avail = if p.overlay {
            p.clearance + 0.4
        } else {
            skin - MIN_SKIN - p.clearance
        };
        let rf = (0.5 * p.arm_t).min(avail).min(l - lip_total - 1.0);
        if rf >= 0.3 {
            root_r = (rf * 10.0).round() / 10.0;
        } else {
            warns.push("Root fillet disabled: insufficient wall or beam length.".into());
        }
    }

    CalcResult {
        length: l,
        strain_pct: strain,
        lead_len,
        ret_len,
        deflection_force: force,
        insertion_force: ins,
        removal_force: rem,
        warnings: warns,
        root_r,
        pins_ok,
        span: 0.0,
        bar_half: 0.0,
        notes: Vec::new(),
    }
}

pub fn ring_mean_r(p: &Params) -> f64 {
    let n_mid = if p.overlay {
        -p.wall - p.clearance - p.arm_t / 2.0
    } else {
        -p.wall + p.arm_t / 2.0
    };
    p.ring_r + n_mid
}

fn compute_annular(p: &Params) -> CalcResult {
    let r_raw = ring_mean_r(p);
    let r_m = r_raw.max(0.5);
    let mut base = p.clone();
    base.kind = SnapKind::Beam;
    base.through = false;
    base.pins = false;

    let mut extra = Vec::new();
    if r_raw < 2.0 * p.arm_t {
        extra.push(format!(
            "Ring radius {:.1} mm is too small for this wall and collar.",
            p.ring_r
        ));
    }

    let mut res = if p.slots >= 2 {
        let w_f = (2.0 * std::f64::consts::PI * r_m - (p.slots as f64) * p.slot_w) / (p.slots as f64);
        base.arm_w = w_f.max(0.1);
        let mut r = compute_beam(&base);
        r.notes.push(format!(
            "Ring R{:.1} mm: {} fingers of width {:.1} mm, slots {:.1} mm",
            p.ring_r, p.slots, w_f, p.slot_w
        ));
        if w_f < RING_MIN_FINGER {
            extra.push(format!(
                "Fingers narrower than {RING_MIN_FINGER:.0} mm: reduce slot count."
            ));
        } else if w_f > RING_MAX_FINGER {
            extra.push(format!(
                "Fingers wider than {RING_MAX_FINGER:.0} mm: add slots for uniform flexing."
            ));
        }
        r
    } else {
        base.arm_w = 10.0;
        let mut r = compute_beam(&base);
        r.warnings.retain(|w| !w.starts_with("Beam length ("));
        let eps = p.engage / r_m;
        r.strain_pct = eps * 100.0;
        let w_c = r.lead_len.max(0.5);
        let f_r = 2.0 * std::f64::consts::PI * p.e_mpa * p.engage * p.arm_t * w_c / r_m;
        r.deflection_force = f_r;
        r.insertion_force = ramp_force(f_r, p.lead_deg);
        r.removal_force = if p.ret_deg >= 89.5 {
            None
        } else {
            Some(ramp_force(f_r, p.ret_deg))
        };
        r.notes.push(format!(
            "Solid ring R{:.1} mm, hoop strain {:.2}%",
            p.ring_r, r.strain_pct
        ));
        if r.strain_pct > p.strain_pct + 1e-9 {
            extra.push(format!(
                "Solid ring: strain {:.1}% exceeds limit {:.1}%. Add slots or increase radius.",
                r.strain_pct, p.strain_pct
            ));
        }
        if r.insertion_force.is_infinite() || r.insertion_force > 200.0 {
            let f_str = if r.insertion_force.is_infinite() {
                "inf".to_string()
            } else {
                format!("{:.0}", r.insertion_force)
            };
            extra.push(format!(
                "Solid ring is too stiff for hand assembly (force ~{f_str} N)."
            ));
        }
        r
    };

    res.warnings.extend(extra);
    res.pins_ok = false;
    res
}

fn compute_torsion(p: &Params) -> CalcResult {
    let mut warns = Vec::new();
    let a = p.arm_t;
    let cl = p.clearance;
    let eps = p.strain_pct.max(0.01) / 100.0;
    let lead_len = p.engage / p.lead_deg.to_radians().tan();
    let ret_len = if p.ret_deg >= 89.5 {
        0.0
    } else {
        p.engage / p.ret_deg.to_radians().tan()
    };
    let hook_len = lead_len + LIP_FLAT + ret_len;

    let min_len = 5.0_f64.max(hook_len + 2.0 * cl + 2.0);
    let l = match p.length {
        None => min_len.max((min_len * 2.0).ceil() / 2.0),
        Some(len) => {
            if len < min_len - 1e-6 {
                warns.push(format!(
                    "Lever shorter than {min_len:.1} mm: hook does not fit."
                ));
            }
            len
        }
    };
    let la = (a / 2.0 + l - hook_len / 2.0).max(1.0);
    let theta = p.engage / la;

    let gamma_allow = (1.0 + NU) * eps;
    let lh_req = SQ_K * a * theta / gamma_allow;
    let lh = TORS_MIN_LH.max((lh_req * 2.0).ceil() / 2.0);
    let gamma = SQ_K * a * theta / lh;
    let strain_pct = gamma / (1.0 + NU) * 100.0;

    let g_mod = p.e_mpa / (2.0 * (1.0 + NU));
    let torque = 2.0 * g_mod * SQ_J * a.powi(4) * theta / lh;
    let force = torque / la;
    let ins = ramp_force(force, p.lead_deg);
    let rem = if p.ret_deg >= 89.5 {
        None
    } else {
        Some(ramp_force(force, p.ret_deg))
    };

    let delta = 4.0 * force * l.powi(3) / (p.e_mpa * p.arm_w.max(0.1) * a.powi(3));
    if delta > 0.25 * p.engage {
        warns.push(format!(
            "Lever bends ({delta:.2} mm vs {:.2} mm engagement): increase arm thickness or width.",
            p.engage
        ));
    }

    let mut pins_ok = true;
    if !p.through {
        let left = p.wall - (p.engage + cl);
        if left < MIN_SKIN - 1e-6 {
            warns.push(format!(
                "Blind pocket needs wall >= {:.1} mm (now {:.1} mm). Enable through-pocket.",
                p.engage + cl + MIN_SKIN,
                p.wall
            ));
        }
    }
    if p.wall < 0.8 {
        warns.push("Wall thinner than 0.8 mm: pocket will weaken it too much.".into());
    }
    if p.pins && p.wall - 0.4 < 0.8 {
        pins_ok = false;
        warns.push("Guide pins disabled: require wall >= 1.2 mm.".into());
    }
    if p.arm_w < 3.0 {
        warns.push("Lever narrower than 3.0 mm.".into());
    }
    if a < 1.2 {
        warns.push("Torsion bar side < 1.2 mm: too fragile when printed.".into());
    }

    let span = p.arm_w / 2.0 + lh + POST_W;
    let notes = vec![
        format!(
            "Torsion bar {a:.1}x{a:.1} mm, half-length {lh:.1} mm, twist {:.1} deg",
            theta.to_degrees()
        ),
        format!("Total mechanism width along wall: {:.1} mm", 2.0 * span),
    ];
    CalcResult {
        length: l,
        strain_pct,
        lead_len,
        ret_len,
        deflection_force: force,
        insertion_force: ins,
        removal_force: rem,
        warnings: warns,
        root_r: 0.0,
        pins_ok,
        span,
        bar_half: lh,
        notes,
    }
}

pub fn compute(p: &Params) -> CalcResult {
    match p.kind {
        SnapKind::Torsion => compute_torsion(p),
        SnapKind::Annular => compute_annular(p),
        SnapKind::Beam => compute_beam(p),
    }
}

fn tip_k(p: &Params) -> f64 {
    p.taper_pct.clamp(10.0, 100.0) / 100.0
}

pub fn inset_arm_polygon(p: &Params, r: &CalcResult) -> Poly {
    let n_in = -p.wall;
    let n_a = -p.wall + p.arm_t;
    let n_tip_in = n_a - p.arm_t * tip_k(p);
    let y = p.engage;
    let l = r.length;
    let d0 = -l;
    let mut pts = vec![
        [ROOT_OVERLAP, n_in],
        [0.0, n_in],
        [d0, n_tip_in],
        [d0, n_a],
        [d0 + r.lead_len, n_a + y],
        [d0 + r.lead_len + LIP_FLAT, n_a + y],
        [d0 + r.lead_len + LIP_FLAT + r.ret_len, n_a],
    ];
    let rf = r.root_r;
    if rf > 0.0 {
        let (cd, cn) = (-rf, n_a + rf);
        for k in 0..6 {
            let th = (-90.0 + (k as f64) * 18.0).to_radians();
            pts.push([cd + rf * th.cos(), cn + rf * th.sin()]);
        }
        pts.push([ROOT_OVERLAP, n_a + rf]);
    } else {
        pts.push([ROOT_OVERLAP, n_a]);
    }
    pts
}

pub fn inset_pocket_polygon(p: &Params, r: &CalcResult) -> Poly {
    let n_in = -p.wall;
    let n_a = -p.wall + p.arm_t;
    let cl = p.clearance;
    let l = r.length;
    let d_ledge = -l + r.lead_len + LIP_FLAT + r.ret_len + cl;
    let top = if p.through { 1.0 } else { n_a + p.engage + cl };
    let mut pts = vec![
        [0.5, n_in - 0.5],
        [-l - cl, n_in - 0.5],
        [-l - cl, top],
        [d_ledge, top],
        [d_ledge, n_a + cl],
    ];
    let rf = r.root_r;
    if rf > 0.0 {
        pts.push([-rf - cl, n_a + cl]);
        pts.push([-rf - cl, n_a + rf + cl]);
        pts.push([0.5, n_a + rf + cl]);
    } else {
        pts.push([0.5, n_a + cl]);
    }
    pts
}

pub fn overlay_arm_polygon(p: &Params, r: &CalcResult) -> Poly {
    let cl = p.clearance;
    let n_top = -p.wall - cl;
    let n_bot = n_top - p.arm_t;
    let n_tip_bot = n_top - p.arm_t * tip_k(p);
    let n_root = -p.wall + 0.5;
    let h = cl + p.engage;
    let d0 = -r.length;
    let mut pts = vec![
        [OVERLAY_ROOT_W, n_root],
        [OVERLAY_ROOT_W, n_bot],
        [0.0, n_bot],
        [d0, n_tip_bot],
        [d0, n_top],
        [d0 + r.lead_len, n_top + h],
        [d0 + r.lead_len + LIP_FLAT, n_top + h],
        [d0 + r.lead_len + LIP_FLAT + r.ret_len, n_top],
    ];
    let rf = r.root_r;
    if rf > 0.0 {
        let (cd, cn) = (-rf, n_top + rf);
        for k in 0..6 {
            let th = (-90.0 + (k as f64) * 18.0).to_radians();
            pts.push([cd + rf * th.cos(), cn + rf * th.sin()]);
        }
    } else {
        pts.push([0.0, n_top]);
    }
    pts.push([0.0, n_root]);
    pts
}

pub fn u_arm_polygon(p: &Params, r: &CalcResult) -> Poly {
    let cl = p.clearance;
    let t = p.arm_t;
    let n_top = -p.wall - cl;
    let n_o_bot = n_top - t;
    let n_i_top = n_o_bot - U_GAP;
    let n_bot = n_i_top - t;
    let n_root = -p.wall + 0.5;
    let h = cl + p.engage;
    let d_turn = -r.length;
    let d_tip = -U_TIP_GAP;
    let d_h0 = d_tip - (r.lead_len + LIP_FLAT + r.ret_len);
    vec![
        [OVERLAY_ROOT_W, n_root],
        [OVERLAY_ROOT_W, n_bot],
        [d_turn, n_bot],
        [d_turn, n_top],
        [d_h0, n_top],
        [d_h0 + r.lead_len, n_top + h],
        [d_h0 + r.lead_len + LIP_FLAT, n_top + h],
        [d_tip, n_top],
        [d_tip, n_o_bot],
        [d_turn + t, n_o_bot],
        [d_turn + t, n_i_top],
        [0.0, n_i_top],
        [0.0, n_root],
    ]
}

pub fn overlay_pocket_polygon(p: &Params, r: &CalcResult) -> Poly {
    let cl = p.clearance;
    let n_lo = -p.wall - 0.2;
    let top = if p.through { 1.0 } else { -p.wall + p.engage + cl };
    let (d_a, d_ledge) = if p.shape == BeamShape::U {
        (
            -U_TIP_GAP - (r.lead_len + LIP_FLAT + r.ret_len) - cl,
            -U_TIP_GAP + cl,
        )
    } else {
        (
            -r.length - cl,
            -r.length + r.lead_len + LIP_FLAT + r.ret_len + cl,
        )
    };
    vec![
        [d_ledge, n_lo],
        [d_a, n_lo],
        [d_a, top],
        [d_ledge, top],
    ]
}

pub fn arm_polygon(p: &Params, r: &CalcResult) -> Poly {
    if p.overlay {
        if p.shape == BeamShape::U {
            u_arm_polygon(p, r)
        } else {
            overlay_arm_polygon(p, r)
        }
    } else {
        inset_arm_polygon(p, r)
    }
}

pub fn pocket_polygon(p: &Params, r: &CalcResult) -> Poly {
    if p.overlay {
        overlay_pocket_polygon(p, r)
    } else {
        inset_pocket_polygon(p, r)
    }
}

pub fn torsion_lever_polygon(p: &Params, r: &CalcResult) -> Poly {
    let a = p.arm_t;
    let n_top = -p.wall - p.clearance;
    let n_bot = n_top - a;
    let h = p.clearance + p.engage;
    let d0 = -r.length;
    vec![
        [a, n_bot],
        [d0, n_bot],
        [d0, n_top],
        [d0 + r.lead_len, n_top + h],
        [d0 + r.lead_len + LIP_FLAT, n_top + h],
        [d0 + r.lead_len + LIP_FLAT + r.ret_len, n_top],
        [a, n_top],
    ]
}

pub fn torsion_bar_polygon(p: &Params) -> Poly {
    let a = p.arm_t;
    let n_top = -p.wall - p.clearance;
    vec![[0.0, n_top - a], [a, n_top - a], [a, n_top], [0.0, n_top]]
}

pub fn torsion_post_polygon(p: &Params) -> Poly {
    let a = p.arm_t;
    let n_top = -p.wall - p.clearance;
    vec![
        [0.0, n_top - a],
        [a, n_top - a],
        [a, -p.wall + 0.5],
        [0.0, -p.wall + 0.5],
    ]
}

pub struct ExtrudePart {
    pub poly: Poly,
    pub width: f64,
    pub offset_t: f64,
}

pub fn arm_parts(p: &Params, r: &CalcResult) -> Vec<ExtrudePart> {
    if p.kind == SnapKind::Torsion {
        let off = p.arm_w / 2.0 + r.bar_half + POST_W / 2.0;
        let total = p.arm_w + 2.0 * r.bar_half + 2.0 * POST_W;
        let post = torsion_post_polygon(p);
        vec![
            ExtrudePart { poly: torsion_lever_polygon(p, r), width: p.arm_w, offset_t: 0.0 },
            ExtrudePart { poly: torsion_bar_polygon(p), width: total, offset_t: 0.0 },
            ExtrudePart { poly: post.clone(), width: POST_W, offset_t: off },
            ExtrudePart { poly: post, width: POST_W, offset_t: -off },
        ]
    } else {
        vec![ExtrudePart { poly: arm_polygon(p, r), width: p.arm_w, offset_t: 0.0 }]
    }
}

pub fn pocket_parts(p: &Params, r: &CalcResult) -> Vec<ExtrudePart> {
    vec![ExtrudePart {
        poly: pocket_polygon(p, r),
        width: p.arm_w + 2.0 * p.clearance,
        offset_t: 0.0,
    }]
}

pub fn slot_polygon(p: &Params, r: &CalcResult) -> Poly {
    let (n_lo, n_hi) = if p.overlay {
        (-p.wall - p.clearance - p.arm_t - 0.3, -p.wall + p.engage + 0.3)
    } else {
        (-p.wall - 0.3, -p.wall + p.arm_t + p.engage + 0.3)
    };
    let d_tip = -r.length - 0.6;
    vec![[d_tip, n_lo], [0.0, n_lo], [0.0, n_hi], [d_tip, n_hi]]
}

pub fn pin_t(p: &Params) -> f64 {
    if p.overlay {
        p.arm_t.min(p.wall - 0.4)
    } else {
        p.arm_t
    }
}

pub fn pin_offset(p: &Params, r: &CalcResult) -> f64 {
    let half = if r.span > 0.0 { r.span } else { p.arm_w / 2.0 };
    half + p.clearance + PIN_GAP + PIN_W / 2.0
}

pub fn pin_polygon(p: &Params) -> Poly {
    let n0 = -p.wall;
    let n1 = n0 + pin_t(p);
    let ch = 0.6_f64.min(pin_t(p) / 2.0);
    vec![
        [ROOT_OVERLAP, n0],
        [-PIN_L, n0],
        [-PIN_L, n1 - ch],
        [-PIN_L + ch, n1],
        [ROOT_OVERLAP, n1],
    ]
}

pub fn pin_pocket_polygon(p: &Params) -> Poly {
    let n0 = -p.wall;
    let n1 = n0 + pin_t(p);
    let cl = p.clearance;
    vec![
        [0.5, n0 - 0.5],
        [-PIN_L - cl, n0 - 0.5],
        [-PIN_L - cl, n1 + cl],
        [0.5, n1 + cl],
    ]
}

// =============================================================================
// Insert fork snap ("pin")
// =============================================================================

#[derive(Debug, Clone)]
pub struct PinParams {
    pub arm_t: f64,
    pub engage: f64,
    pub arm_w: f64,
    pub grip: f64,
    pub clearance: f64,
    pub strain_pct: f64,
    pub e_mpa: f64,
    pub lead_deg: f64,
    pub ret_deg: f64,
    pub length: Option<f64>,
    pub head_t: f64,
    pub head_over: f64,
}

impl Default for PinParams {
    fn default() -> Self {
        Self {
            arm_t: 1.6,
            engage: 0.8,
            arm_w: 6.0,
            grip: 3.0,
            clearance: 0.25,
            strain_pct: 2.5,
            e_mpa: 2000.0,
            lead_deg: 30.0,
            ret_deg: 60.0,
            length: None,
            head_t: 2.0,
            head_over: 2.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PinResult {
    pub length: f64,
    pub strain_pct: f64,
    pub hook_h: f64,
    pub gap: f64,
    pub so: f64,
    pub hs: f64,
    pub hf: f64,
    pub zs: f64,
    pub zb: f64,
    pub z_apex: f64,
    pub z_end: f64,
    pub lead_len: f64,
    pub ret_len: f64,
    pub head_t: f64,
    pub insertion_force: f64,
    pub removal_force: Option<f64>,
    pub warnings: Vec<String>,
    pub notes: Vec<String>,
}

pub fn compute_pin(p: &PinParams) -> PinResult {
    let mut warns = Vec::new();
    let mut notes = Vec::new();
    let h = p.engage + p.clearance;
    let eps = p.strain_pct.max(0.01) / 100.0;
    let l_min = beam_length(p.arm_t, h, eps, 100.0);
    let lead_len = h / p.lead_deg.to_radians().tan();
    let ret_len = if p.ret_deg >= 89.5 {
        0.0
    } else {
        h / p.ret_deg.to_radians().tan()
    };
    let c = p.clearance;
    let zb = p.grip + PIN_PLAY - ret_len * c / h;
    let z_apex = zb + ret_len;
    let z_end = z_apex + PIN_FLAT + lead_len;
    let floor = PIN_MIN_L.max(ret_len + 1.0);
    let l = match p.length {
        None => floor.max((l_min * 2.0).ceil() / 2.0),
        Some(len) => {
            let clamped = len.max(floor);
            if clamped < l_min - 1e-6 {
                warns.push(format!(
                    "Arm length ({clamped:.1} mm) is below recommended {l_min:.1} mm: strain exceeds limit."
                ));
            }
            clamped
        }
    };
    let zs = z_apex - l;
    let ht = p.head_t.max(PIN_BRIDGE - zs);
    let gap = 2.0 * h + PIN_GAP_EXTRA;
    let so = gap / 2.0 + p.arm_t;
    let hs = so + c;
    let hf = hs + p.head_over;

    let strain = 1.5 * p.arm_t * h / (l * l) * 100.0;
    let force = p.e_mpa * p.arm_w * p.arm_t.powi(3) * h / (4.0 * l.powi(3));
    let ins = 2.0 * ramp_force(force, p.lead_deg);
    let rem = if p.ret_deg >= 89.5 {
        None
    } else {
        Some(2.0 * ramp_force(force, p.ret_deg))
    };

    if p.grip < PIN_MIN_GRIP {
        warns.push(format!(
            "Grip thickness < {PIN_MIN_GRIP:.1} mm: hook ledge may be too fragile."
        ));
    }
    if ht > PIN_MAX_HEAD {
        warns.push(format!(
            "Head protrudes {ht:.1} mm above surface due to long arms."
        ));
    }
    if p.arm_w < 3.0 * 0.4 {
        warns.push("Pin width is narrower than 3 nozzle lines.".into());
    }
    if p.arm_t < 0.8 {
        warns.push("Arm thickness is below 0.8 mm (2 nozzle lines).".into());
    }
    notes.push(format!(
        "Slot in bodies: {:.1} x {:.1} mm",
        2.0 * hs,
        p.arm_w + 2.0 * c
    ));
    notes.push(format!(
        "Clearance needed behind grip: >= {:.1} mm",
        z_end - p.grip + 0.5
    ));

    PinResult {
        length: l,
        strain_pct: strain,
        hook_h: h,
        gap,
        so,
        hs,
        hf,
        zs,
        zb,
        z_apex,
        z_end,
        lead_len,
        ret_len,
        head_t: ht,
        insertion_force: ins,
        removal_force: rem,
        warnings: warns,
        notes,
    }
}

fn dedupe(pts: Poly) -> Poly {
    let mut out: Poly = Vec::with_capacity(pts.len());
    for q in pts {
        if out
            .last()
            .is_none_or(|p| (q[0] - p[0]).abs() > 1e-9 || (q[1] - p[1]).abs() > 1e-9)
        {
            out.push(q);
        }
    }
    if out.len() > 1 {
        let f = out[0];
        let l = out[out.len() - 1];
        if (f[0] - l[0]).abs() < 1e-9 && (f[1] - l[1]).abs() < 1e-9 {
            out.pop();
        }
    }
    out
}

pub fn pin_arms_polygon(_p: &PinParams, r: &PinResult) -> Poly {
    let (so, h, g2) = (r.so, r.hook_h, r.gap / 2.0);
    dedupe(vec![
        [-so, -r.head_t],
        [so, -r.head_t],
        [so, r.zb],
        [so + h, r.z_apex],
        [so + h, r.z_apex + PIN_FLAT],
        [so, r.z_end],
        [g2, r.z_end],
        [g2, r.zs],
        [-g2, r.zs],
        [-g2, r.z_end],
        [-so, r.z_end],
        [-so - h, r.z_apex + PIN_FLAT],
        [-so - h, r.z_apex],
        [-so, r.zb],
    ])
}

pub fn pin_head_polygon(_p: &PinParams, r: &PinResult) -> Poly {
    vec![
        [-r.hf, -r.head_t],
        [r.hf, -r.head_t],
        [r.hf, 0.0],
        [-r.hf, 0.0],
    ]
}

pub fn pin_slot_polygon(p: &PinParams, r: &PinResult) -> Poly {
    vec![
        [-r.hs, -0.6],
        [r.hs, -0.6],
        [r.hs, p.grip + 0.6],
        [-r.hs, p.grip + 0.6],
    ]
}

pub fn pin_to_local(poly: &Poly) -> Poly {
    poly.iter().map(|&[s, z]| [s, -z]).collect()
}

// =============================================================================
// PCB standoff ("pcb")
// =============================================================================

#[derive(Debug, Clone)]
pub struct PcbParams {
    pub hole_d: f64,
    pub pcb_t: f64,
    pub stand_h: f64,
    pub collar_d: f64,
    pub collar_h: f64,
    pub hook: f64,
    pub slot_g: f64,
    pub clearance: f64,
    pub strain_pct: f64,
    pub e_mpa: f64,
    pub lead_deg: f64,
    pub ret_deg: f64,
    pub separate: bool,
    pub peg_d: f64,
    pub peg_l: f64,
    pub wall: f64,
}

impl Default for PcbParams {
    fn default() -> Self {
        Self {
            hole_d: 3.2,
            pcb_t: 1.6,
            stand_h: 4.0,
            collar_d: 0.0,
            collar_h: 1.2,
            hook: 0.4,
            slot_g: 0.0,
            clearance: 0.25,
            strain_pct: 2.5,
            e_mpa: 2000.0,
            lead_deg: 30.0,
            ret_deg: 60.0,
            separate: false,
            peg_d: 3.0,
            peg_l: 4.0,
            wall: 5.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PcbResult {
    pub shaft_r: f64,
    pub hook_r: f64,
    pub collar_r: f64,
    pub slot_g: f64,
    pub neck: bool,
    pub slot_z0: f64,
    pub zb: f64,
    pub z_apex: f64,
    pub z_end: f64,
    pub r_tip: f64,
    pub lead_len: f64,
    pub ret_len: f64,
    pub flex_len: f64,
    pub l_min: f64,
    pub strain_pct: f64,
    pub insertion_force: f64,
    pub removal_force: Option<f64>,
    pub peg_l: f64,
    pub hole_d_body: f64,
    pub warnings: Vec<String>,
    pub notes: Vec<String>,
}

pub fn half_disc_props(r: f64, g: f64) -> (f64, f64, f64, f64) {
    let x0 = g / 2.0;
    let x1 = r;
    if x1 - x0 < 1e-6 {
        return (0.0, x0, 0.0, 0.0);
    }
    let n = 400;
    let h = (x1 - x0) / (n as f64);
    let w = |x: f64| 2.0 * (r * r - x * x).max(0.0).sqrt();
    let simpson = |f: &dyn Fn(f64) -> f64| -> f64 {
        let mut s = f(x0) + f(x1);
        for i in 1..n {
            let coef = if i % 2 == 1 { 4.0 } else { 2.0 };
            s += coef * f(x0 + (i as f64) * h);
        }
        s * h / 3.0
    };
    let a = simpson(&w);
    let xc = simpson(&|x| x * w(x)) / a;
    let i_c = simpson(&|x| (x - xc).powi(2) * w(x));
    let c = (x1 - xc).max(xc - x0);
    (a, xc, i_c, c)
}

pub fn compute_pcb(p: &PcbParams) -> PcbResult {
    let mut warns = Vec::new();
    let mut notes = Vec::new();
    let r_h = p.hole_d / 2.0;
    let r_s = (p.hole_d - p.clearance) / 2.0;
    let r_hk = r_h + p.hook;
    let y = p.hook;
    let eps = p.strain_pct.max(0.01) / 100.0;

    let g_min = 2.0 * y + 0.3;
    let g = if p.slot_g > 0.0 {
        p.slot_g.max(g_min)
    } else {
        0.8_f64.max(g_min)
    };
    if p.slot_g > 0.0 && p.slot_g < g_min - 1e-6 {
        warns.push(format!(
            "Slot {:.2} mm is narrower than minimum {g_min:.2} mm; clamped to minimum.",
            p.slot_g
        ));
    }
    if r_s - g / 2.0 < PCB_MIN_WALL {
        warns.push(format!(
            "Post halves thinner than {PCB_MIN_WALL:.1} mm ({:.2} mm): may be fragile.",
            r_s - g / 2.0
        ));
    }

    let mut collar_r = if p.collar_d > 0.0 {
        p.collar_d / 2.0
    } else {
        r_h + 1.5
    };
    if collar_r < r_s + 0.6 {
        collar_r = r_s + 0.6;
        warns.push(format!(
            "Collar diameter increased to {:.1} mm to support PCB.",
            2.0 * collar_r
        ));
    }
    let collar_h = p.collar_h.clamp(0.4, p.stand_h);
    let zc0 = p.stand_h - collar_h;
    let neck = zc0 > PCB_FOOT_H + 0.2;

    let r_tip = 0.4_f64.max(0.45 * r_s);
    let lead_len = (r_hk - r_tip) / p.lead_deg.to_radians().tan();
    let h_hook = r_hk - r_s;
    let ret_len = if p.ret_deg >= 89.5 {
        0.0
    } else {
        h_hook / p.ret_deg.to_radians().tan()
    };
    let z_contact = p.stand_h + p.pcb_t + PCB_PLAY;
    let zb = z_contact - ret_len * (r_h - r_s) / h_hook;
    let z_apex = zb + ret_len;
    let z_end = z_apex + PCB_FLAT + lead_len;
    let slot_z0 = if neck {
        PCB_FOOT_H
    } else {
        PCB_FOOT_H.max(p.stand_h - 1.0)
    };

    let l1 = if neck { zc0 - PCB_FOOT_H } else { 0.0 };
    let l2 = z_apex - p.stand_h;
    let flex = l1 + l2;
    let (_a, _xc, i_c, c) = half_disc_props(r_s, g);
    let l_min = if c > 0.0 {
        (3.0 * y * c / eps).sqrt()
    } else {
        0.0
    };
    let strain = if flex > 0.0 {
        3.0 * y * c / (flex * flex) * 100.0
    } else {
        f64::INFINITY
    };
    let force = if flex > 0.0 {
        3.0 * p.e_mpa * i_c * y / flex.powi(3)
    } else {
        0.0
    };
    let ins = 2.0 * ramp_force(force, p.lead_deg);
    let rem = if p.ret_deg >= 89.5 {
        None
    } else {
        Some(2.0 * ramp_force(force, p.ret_deg))
    };

    if strain > p.strain_pct + 1e-6 {
        let tip = if !neck {
            "leave a neck (reduce collar height below standoff height)"
        } else {
            "increase standoff height or reduce hook overlap"
        };
        warns.push(format!(
            "Strain {strain:.1}% exceeds limit {:.1}%: flex length {flex:.1} mm < {l_min:.1} mm ({tip}).",
            p.strain_pct
        ));
    }
    if p.stand_h < 1.0 {
        warns.push("Standoff height < 1.0 mm.".into());
    }

    let mut peg_l = p.peg_l;
    let hole_body = p.peg_d + p.clearance;
    if p.separate {
        if p.peg_d > 2.0 * collar_r - 1.2 {
            warns.push(format!(
                "Glue peg is too thick for base diameter ({:.1} mm).",
                2.0 * collar_r
            ));
        }
        if p.peg_d < 1.5 {
            warns.push("Glue peg thinner than 1.5 mm may shear off.".into());
        }
        let room = p.wall - PCB_MIN_PEG_SKIN;
        if peg_l > room {
            if room < 1.5 {
                warns.push(format!(
                    "Wall {:.1} mm is too thin for blind glue peg hole.",
                    p.wall
                ));
                peg_l = room.max(0.0);
            } else {
                notes.push(format!(
                    "Glue peg length clamped by wall: {room:.1} mm instead of {peg_l:.1} mm."
                ));
                peg_l = room;
            }
        }
    }

    notes.push(format!(
        "Shaft {:.2} mm, hook {:.2} mm, slot {:.2} mm",
        2.0 * r_s,
        2.0 * r_hk,
        g
    ));
    notes.push(format!(
        "Protrusion above PCB: ~{:.1} mm",
        z_end - p.stand_h - p.pcb_t
    ));

    PcbResult {
        shaft_r: r_s,
        hook_r: r_hk,
        collar_r,
        slot_g: g,
        neck,
        slot_z0,
        zb,
        z_apex,
        z_end,
        r_tip,
        lead_len,
        ret_len,
        flex_len: flex,
        l_min,
        strain_pct: strain,
        insertion_force: ins,
        removal_force: rem,
        peg_l,
        hole_d_body: hole_body,
        warnings: warns,
        notes,
    }
}

pub fn pcb_post_polygon(p: &PcbParams, r: &PcbResult) -> Poly {
    let (r_s, r_so) = (r.shaft_r, r.collar_r);
    let mut pts = Vec::new();
    if p.separate {
        let rp = p.peg_d / 2.0;
        let ch = 0.4_f64.min(r.peg_l / 3.0);
        pts.push([-r.peg_l, 0.0]);
        pts.push([-r.peg_l, (rp - ch).max(0.1)]);
        pts.push([-r.peg_l + ch, rp]);
        pts.push([0.0, rp]);
        pts.push([0.0, r_so]);
    } else {
        pts.push([-PCB_EMBED, 0.0]);
        pts.push([-PCB_EMBED, r_so]);
    }
    pts.push([PCB_FOOT_H, r_so]);
    let zc0 = p.stand_h - p.collar_h.clamp(0.4, p.stand_h);
    if r.neck {
        pts.push([PCB_FOOT_H, r_s]);
        pts.push([zc0, r_s]);
        pts.push([zc0, r_so]);
    }
    pts.push([p.stand_h, r_so]);
    pts.push([p.stand_h, r_s]);
    pts.push([r.zb, r_s]);
    pts.push([r.z_apex, r.hook_r]);
    pts.push([r.z_apex + PCB_FLAT, r.hook_r]);
    pts.push([r.z_end, r.r_tip]);
    pts.push([r.z_end, 0.0]);
    dedupe(pts)
}

pub fn pcb_slot_polygon(_p: &PcbParams, r: &PcbResult) -> Poly {
    let g2 = r.slot_g / 2.0;
    vec![
        [-g2, r.slot_z0],
        [g2, r.slot_z0],
        [g2, r.z_end + 0.5],
        [-g2, r.z_end + 0.5],
    ]
}

pub fn pcb_slot_width(_p: &PcbParams, r: &PcbResult) -> f64 {
    2.0 * r.collar_r + 2.0
}

pub fn pcb_hole_polygon(_p: &PcbParams, r: &PcbResult) -> Poly {
    let rh = r.hole_d_body / 2.0;
    let depth = r.peg_l + 0.5;
    vec![
        [-depth, 0.0],
        [-depth, rh],
        [0.5, rh],
        [0.5, 0.0],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cantilever_petg_default_matches_expected() {
        let mut p = Params::default();
        p.wall = 4.0;
        let r = compute(&p);
        assert!(r.length >= 6.0);
        assert!(r.strain_pct <= p.strain_pct + 1e-6);
        assert!(r.removal_force.is_some());
        assert!(r.warnings.is_empty(), "warnings: {:?}", r.warnings);
    }

    #[test]
    fn torsion_and_annular_compute() {
        let mut p = Params { kind: SnapKind::Torsion, overlay: true, ..Default::default() };
        let rt = compute(&p);
        assert!(rt.bar_half >= TORS_MIN_LH);
        assert!(rt.span > p.arm_w / 2.0);

        p.kind = SnapKind::Annular;
        p.overlay = false;
        p.wall = 5.0;
        p.ring_r = 25.0;
        p.slots = 8;
        let ra = compute(&p);
        assert!(ra.warnings.is_empty(), "annular warnings: {:?}", ra.warnings);
    }

    #[test]
    fn pin_and_pcb_compute() {
        let mut pp = PinParams::default();
        pp.grip = 8.0;
        let pr = compute_pin(&pp);
        assert!(pr.length >= PIN_MIN_L);
        assert!(pr.warnings.is_empty(), "pin warnings: {:?}", pr.warnings);

        let pc = PcbParams { stand_h: 10.0, ..Default::default() };
        let pcr = compute_pcb(&pc);
        assert!(pcr.strain_pct > 0.0);
        assert!(pcr.warnings.is_empty(), "pcb warnings: {:?}", pcr.warnings);
    }
}
