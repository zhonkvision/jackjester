use std::collections::HashMap;
use crate::json::Json;
use crate::math::{Aabb, Mat4, Vec3, PI, TAU};

/// Sculptural 3D extrusion & geometric carving configuration.
#[derive(Debug, Clone)]
pub struct ExtrudeSculptConfig {
    pub depth: f64,
    pub profile: String,       // "straight"|"taper"|"flare"|"stepped"|"concave"|"convex"|"crown"
    pub layers: usize,         // 1..=6
    pub inset: f64,            // -0.25..=0.40 (+inset / -outset)
    pub bevel: f64,
    pub bevel_segs: usize,     // 1..=8
    pub bevel_style: String,   // "round"|"chamfer"|"ogee"
    pub hollow: bool,
    pub wall_thickness: f64,   // 0.08..=0.55 fraction
    pub carve_pattern: String, // "none"|"concentric_grooves"|"radial_flutes"|"geometric_recess"|"stepped_pockets"|"engraved_rings"
    pub carve_depth: f64,      // 0.0..=0.45 fraction of depth
    pub subdivisions: usize,   // 1..=6
}

impl Default for ExtrudeSculptConfig {
    fn default() -> Self {
        Self {
            depth: 0.030,
            profile: "stepped".into(),
            layers: 3,
            inset: 0.12,
            bevel: 0.004,
            bevel_segs: 3,
            bevel_style: "round".into(),
            hollow: false,
            wall_thickness: 0.24,
            carve_pattern: "concentric_grooves".into(),
            carve_depth: 0.12,
            subdivisions: 3,
        }
    }
}

impl ExtrudeSculptConfig {
    pub fn from_json(j: &Json) -> Self {
        let mut c = Self::default();
        if let Some(v) = j.get("depth").and_then(|v| v.as_f64()) { c.depth = v.clamp(0.004, 0.8); }
        if let Some(s) = j.get("profile").and_then(|v| v.as_str()) { c.profile = s.to_lowercase(); }
        if let Some(v) = j.get("layers").and_then(|v| v.as_u64()) { c.layers = (v as usize).clamp(1, 6); }
        if let Some(v) = j.get("inset").and_then(|v| v.as_f64()) { c.inset = v.clamp(-0.25, 0.40); }
        if let Some(v) = j.get("bevel").and_then(|v| v.as_f64()) { c.bevel = v.clamp(0.0, 0.12); }
        if let Some(v) = j.get("bevel_segs").and_then(|v| v.as_u64()) { c.bevel_segs = (v as usize).clamp(1, 8); }
        if let Some(s) = j.get("bevel_style").and_then(|v| v.as_str()) { c.bevel_style = s.to_lowercase(); }
        if let Some(b) = j.get("hollow").and_then(|v| v.as_bool()) { c.hollow = b; }
        if let Some(v) = j.get("wall_thickness").or_else(|| j.get("wall")).and_then(|v| v.as_f64()) {
            c.wall_thickness = v.clamp(0.08, 0.55);
        }
        if let Some(s) = j.get("carve_pattern").or_else(|| j.get("carve")).and_then(|v| v.as_str()) {
            c.carve_pattern = s.to_lowercase();
        }
        if let Some(v) = j.get("carve_depth").and_then(|v| v.as_f64()) { c.carve_depth = v.clamp(0.0, 0.45); }
        if let Some(v) = j.get("subdivisions").or_else(|| j.get("subdiv")).and_then(|v| v.as_u64()) {
            c.subdivisions = (v as usize).clamp(1, 6);
        }
        c
    }

    pub fn to_json(&self) -> Json {
        let mut o = Json::obj();
        o.insert("depth", self.depth.into());
        o.insert("profile", self.profile.clone().into());
        o.insert("layers", self.layers.into());
        o.insert("inset", self.inset.into());
        o.insert("bevel", self.bevel.into());
        o.insert("bevel_segs", self.bevel_segs.into());
        o.insert("bevel_style", self.bevel_style.clone().into());
        o.insert("hollow", self.hollow.into());
        o.insert("wall_thickness", self.wall_thickness.into());
        o.insert("carve_pattern", self.carve_pattern.clone().into());
        o.insert("carve_depth", self.carve_depth.into());
        o.insert("subdivisions", self.subdivisions.into());
        o
    }
}

#[derive(Debug, Clone)]
pub struct Mesh {
    pub verts: Vec<Vec3>,
    pub tris: Vec<[u32; 3]>,
    /// True for intentionally open thin sheets (like `plane()` or `disc()`).
    pub is_sheet: bool,
}

impl Mesh {
    pub fn empty() -> Self {
        Self {
            verts: Vec::new(),
            tris: Vec::new(),
            is_sheet: false,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }

    pub fn aabb(&self) -> Aabb {
        let mut b = Aabb::EMPTY;
        for &v in &self.verts {
            b.expand_point(v);
        }
        b
    }

    pub fn transform(&mut self, mat: Mat4) {
        let flip = mat.det3() < 0.0;
        for v in &mut self.verts {
            *v = mat.transform_point(*v);
        }
        if flip {
            for t in &mut self.tris {
                t.swap(1, 2);
            }
        }
    }

    pub fn transformed(&self, mat: Mat4) -> Self {
        let mut m = self.clone();
        m.transform(mat);
        m
    }

    pub fn translate(&mut self, x: f64, y: f64, z: f64) {
        let d = Vec3::new(x, y, z);
        for v in &mut self.verts {
            *v += d;
        }
    }

    pub fn flip_normals(&mut self) {
        for t in &mut self.tris {
            t.swap(1, 2);
        }
    }

    /// Progressive Echo modifier (After Effects Echo): generates `count` copies with cumulative
    /// translation, rotation (degrees), exponential scale, and optional periodic wave offset.
    pub fn make_echo(
        &self,
        count: usize,
        delta_pos: Vec3,
        delta_rot: Vec3,
        scale_factor: f64,
        wave_amp: f64,
        wave_phase: f64,
    ) -> Self {
        let count = count.clamp(1, 128);
        let mut copies = Vec::with_capacity(count);
        for i in 0..count {
            let fi = i as f64;
            let sc = scale_factor.powf(fi).max(0.01);
            let mut m = self.clone();
            if (sc - 1.0).abs() > 1e-6 {
                m.transform(Mat4::scale(sc, sc, sc));
            }
            if delta_rot.len_sq() > 1e-12 {
                m.transform(Mat4::rot_xyz(
                    delta_rot.x * fi,
                    delta_rot.y * fi,
                    delta_rot.z * fi,
                ));
            }
            let w_off = if wave_amp.abs() > 1e-9 {
                wave_amp * ((wave_phase + fi * 0.15) * TAU).sin()
            } else {
                0.0
            };
            m.translate(
                delta_pos.x * fi,
                delta_pos.y * fi,
                delta_pos.z * fi + w_off,
            );
            copies.push(m);
        }
        Self::merge_all(&copies)
    }

    /// Procedural Cloner / Repeater modifier supporting linear, radial, grid, spiral, and ring layouts.
    pub fn make_cloner(
        &self,
        mode: &str,
        cx: usize,
        cy: usize,
        cz: usize,
        spacing: Vec3,
        radius: f64,
        rot_step: Vec3,
        scale_step: f64,
        twist_deg: f64,
        align: bool,
    ) -> Self {
        let mut copies = Vec::new();
        let max_total = 256usize;

        match mode.to_lowercase().as_str() {
            "radial" | "ring" => {
                let n = cx.clamp(1, max_total);
                for i in 0..n {
                    let fi = i as f64;
                    let ang = 360.0 * fi / (n as f64);
                    let mut m = self.clone();
                    let sc = scale_step.powf(fi).max(0.01);
                    if (sc - 1.0).abs() > 1e-6 {
                        m.transform(Mat4::scale(sc, sc, sc));
                    }
                    if rot_step.len_sq() > 1e-12 {
                        m.transform(Mat4::rot_xyz(rot_step.x * fi, rot_step.y * fi, rot_step.z * fi));
                    }
                    if align {
                        m.translate(radius, 0.0, spacing.z * fi);
                        m.transform(Mat4::rot_z(ang + twist_deg * fi));
                    } else {
                        let rad = ang.to_radians();
                        m.translate(radius * rad.cos(), radius * rad.sin(), spacing.z * fi);
                    }
                    copies.push(m);
                }
            }
            "spiral" | "helix" => {
                let n = cx.clamp(1, max_total);
                for i in 0..n {
                    let fi = i as f64;
                    let ang = (360.0 * fi / (n.max(1) as f64)) + twist_deg * fi;
                    let r = radius + spacing.x * fi;
                    let mut m = self.clone();
                    let sc = scale_step.powf(fi).max(0.01);
                    if (sc - 1.0).abs() > 1e-6 {
                        m.transform(Mat4::scale(sc, sc, sc));
                    }
                    if rot_step.len_sq() > 1e-12 {
                        m.transform(Mat4::rot_xyz(rot_step.x * fi, rot_step.y * fi, rot_step.z * fi));
                    }
                    if align {
                        m.translate(r, 0.0, spacing.z * fi);
                        m.transform(Mat4::rot_z(ang));
                    } else {
                        let rad = ang.to_radians();
                        m.translate(r * rad.cos(), r * rad.sin(), spacing.z * fi);
                    }
                    copies.push(m);
                }
            }
            "grid" => {
                let nx = cx.clamp(1, 32);
                let ny = cy.clamp(1, 32);
                let nz = cz.clamp(1, 16);
                let ox = -0.5 * (nx - 1) as f64 * spacing.x;
                let oy = -0.5 * (ny - 1) as f64 * spacing.y;
                let oz = -0.5 * (nz - 1) as f64 * spacing.z;
                let mut idx = 0usize;
                for ix in 0..nx {
                    for iy in 0..ny {
                        for iz in 0..nz {
                            if idx >= max_total {
                                break;
                            }
                            let fi = idx as f64;
                            let mut m = self.clone();
                            let sc = scale_step.powf(fi).max(0.01);
                            if (sc - 1.0).abs() > 1e-6 {
                                m.transform(Mat4::scale(sc, sc, sc));
                            }
                            if rot_step.len_sq() > 1e-12 {
                                m.transform(Mat4::rot_xyz(
                                    rot_step.x * ix as f64,
                                    rot_step.y * iy as f64,
                                    rot_step.z * iz as f64,
                                ));
                            }
                            m.translate(
                                ox + ix as f64 * spacing.x,
                                oy + iy as f64 * spacing.y,
                                oz + iz as f64 * spacing.z,
                            );
                            copies.push(m);
                            idx += 1;
                        }
                    }
                }
            }
            _ => {
                // "linear"
                let n = cx.clamp(1, max_total);
                for i in 0..n {
                    let fi = i as f64;
                    let mut m = self.clone();
                    let sc = scale_step.powf(fi).max(0.01);
                    if (sc - 1.0).abs() > 1e-6 {
                        m.transform(Mat4::scale(sc, sc, sc));
                    }
                    if rot_step.len_sq() > 1e-12 {
                        m.transform(Mat4::rot_xyz(rot_step.x * fi, rot_step.y * fi, rot_step.z * fi));
                    }
                    m.translate(spacing.x * fi, spacing.y * fi, spacing.z * fi);
                    copies.push(m);
                }
            }
        }
        Self::merge_all(&copies)
    }

    /// Smooth periodic vertex wave deformer (strictly periodic in `phase` modulo 1.0).
    pub fn apply_wave(&mut self, axis: &str, driver: &str, amp: f64, freq: f64, phase: f64) {
        let ph = phase * TAU;
        for v in &mut self.verts {
            let coord = match driver {
                "x" | "X" => v.x,
                "y" | "Y" => v.y,
                "z" | "Z" => v.z,
                "ang" | "angle" => v.y.atan2(v.x) / TAU,
                _ => v.x.hypot(v.y), // "r" radial ripple
            };
            let disp = amp * (coord * freq * TAU - ph).sin();
            match axis {
                "x" | "X" => v.x += disp,
                "y" | "Y" => v.y += disp,
                "r" | "radial" => {
                    let r = v.x.hypot(v.y);
                    if r > 1e-9 {
                        v.x += (v.x / r) * disp;
                        v.y += (v.y / r) * disp;
                    }
                }
                _ => v.z += disp,
            }
        }
    }

    /// Twist deformer along Z (rotates XY proportional to height Z).
    pub fn apply_twist(&mut self, angle_deg: f64) {
        let b = self.aabb();
        let h = b.size().z.max(1e-6);
        let cz = b.center().z;
        for v in &mut self.verts {
            let u = (v.z - cz) / h;
            let (s, c) = (u * angle_deg).to_radians().sin_cos();
            let nx = v.x * c - v.y * s;
            let ny = v.x * s + v.y * c;
            v.x = nx;
            v.y = ny;
        }
    }

    /// Morph vertices smoothly toward `target` mesh by `factor` in [0, 1].
    /// If vertex counts match, performs exact 1:1 interpolation; otherwise projects along
    /// normalized direction from center onto target's bounding/vertex field for smooth morphing!
    pub fn morph_toward(&mut self, target: &Mesh, factor: f64) {
        let f = factor.clamp(0.0, 1.0);
        if f <= 1e-6 || target.verts.is_empty() {
            return;
        }
        if self.verts.len() == target.verts.len() {
            for (v, &tv) in self.verts.iter_mut().zip(target.verts.iter()) {
                *v = v.lerp(tv, f);
            }
            return;
        }
        // Cross-topology morph: map each vertex to the best directionally-aligned target vertex
        let c_self = self.aabb().center();
        let c_tgt = target.aabb().center();
        let tgt_dirs: Vec<(Vec3, Vec3)> = target
            .verts
            .iter()
            .map(|&tv| ((tv - c_tgt).normalize(), tv))
            .collect();
        for v in &mut self.verts {
            let d = (*v - c_self).normalize();
            let mut best_dot = f64::NEG_INFINITY;
            let mut best_p = c_tgt;
            for &(td, tp) in &tgt_dirs {
                let dp = d.dot(td);
                if dp > best_dot {
                    best_dot = dp;
                    best_p = tp;
                }
            }
            *v = v.lerp(best_p, f);
        }
    }

    /// Midpoint 1-to-4 triangle subdivision (increases mesh resolution for smooth waves/morphs).
    pub fn subdivide(&mut self, levels: usize) {
        let levels = levels.clamp(0, 3);
        for _ in 0..levels {
            let mut edge_mid: HashMap<(u32, u32), u32> = HashMap::new();
            let mut new_tris = Vec::with_capacity(self.tris.len() * 4);
            let mut get_mid = |u: u32, v: u32, verts: &mut Vec<Vec3>| -> u32 {
                let key = if u < v { (u, v) } else { (v, u) };
                if let Some(&idx) = edge_mid.get(&key) {
                    idx
                } else {
                    let mid = (verts[u as usize] + verts[v as usize]) * 0.5;
                    let idx = verts.len() as u32;
                    verts.push(mid);
                    edge_mid.insert(key, idx);
                    idx
                }
            };
            let old_tris = std::mem::take(&mut self.tris);
            for [a, b, c] in old_tris {
                let ab = get_mid(a, b, &mut self.verts);
                let bc = get_mid(b, c, &mut self.verts);
                let ca = get_mid(c, a, &mut self.verts);
                new_tris.push([a, ab, ca]);
                new_tris.push([ab, b, bc]);
                new_tris.push([ca, bc, c]);
                new_tris.push([ab, bc, ca]);
            }
            self.tris = new_tris;
        }
    }

    pub fn append(&mut self, other: &Mesh) {
        let base = self.verts.len() as u32;
        self.verts.extend_from_slice(&other.verts);
        for &[a, b, c] in &other.tris {
            self.tris.push([a + base, b + base, c + base]);
        }
        self.is_sheet = self.is_sheet && other.is_sheet;
    }

    pub fn merge_all(meshes: &[Mesh]) -> Mesh {
        let mut out = Mesh::empty();
        let mut all_sheets = !meshes.is_empty();
        for m in meshes {
            let base = out.verts.len() as u32;
            out.verts.extend_from_slice(&m.verts);
            for &[a, b, c] in &m.tris {
                out.tris.push([a + base, b + base, c + base]);
            }
            all_sheets = all_sheets && m.is_sheet;
        }
        out.is_sheet = all_sheets;
        out
    }

    /// Signed volume of a closed triangle mesh (positive if outward CCW).
    pub fn signed_volume(&self) -> f64 {
        let mut vol6 = 0.0;
        for &[ia, ib, ic] in &self.tris {
            let a = self.verts[ia as usize];
            let b = self.verts[ib as usize];
            let c = self.verts[ic as usize];
            vol6 += a.dot(b.cross(c));
        }
        vol6 / 6.0
    }

    pub fn surface_area(&self) -> f64 {
        let mut area = 0.0;
        for &[ia, ib, ic] in &self.tris {
            let a = self.verts[ia as usize];
            let b = self.verts[ib as usize];
            let c = self.verts[ic as usize];
            area += 0.5 * (b - a).cross(c - a).len();
        }
        area
    }

    /// Weld vertices within `eps` and remove degenerate triangles.
    pub fn weld(&mut self, eps: f64) {
        if self.verts.is_empty() {
            return;
        }
        let inv = 1.0 / eps.max(1e-12);
        let mut grid: HashMap<(i64, i64, i64), Vec<u32>> = HashMap::new();
        let mut new_verts: Vec<Vec3> = Vec::with_capacity(self.verts.len());
        let mut remap: Vec<u32> = Vec::with_capacity(self.verts.len());
        let eps_sq = eps * eps;

        for &v in &self.verts {
            let cx = (v.x * inv).floor() as i64;
            let cy = (v.y * inv).floor() as i64;
            let cz = (v.z * inv).floor() as i64;
            let mut found = None;
            'search: for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(bucket) = grid.get(&(cx + dx, cy + dy, cz + dz)) {
                            for &idx in bucket {
                                if (new_verts[idx as usize] - v).len_sq() <= eps_sq {
                                    found = Some(idx);
                                    break 'search;
                                }
                            }
                        }
                    }
                }
            }
            if let Some(idx) = found {
                remap.push(idx);
            } else {
                let idx = new_verts.len() as u32;
                new_verts.push(v);
                grid.entry((cx, cy, cz)).or_default().push(idx);
                remap.push(idx);
            }
        }

        let mut new_tris = Vec::with_capacity(self.tris.len());
        for &[a, b, c] in &self.tris {
            let ra = remap[a as usize];
            let rb = remap[b as usize];
            let rc = remap[c as usize];
            if ra == rb || rb == rc || rc == ra {
                continue;
            }
            let va = new_verts[ra as usize];
            let vb = new_verts[rb as usize];
            let vc = new_verts[rc as usize];
            // Keep every face that can still define a CSG plane after welding.
            if (vb - va).cross(vc - va).try_normalize().is_some() {
                new_tris.push([ra, rb, rc]);
            }
        }

        // Compact unused vertices
        let mut used = vec![u32::MAX; new_verts.len()];
        let mut final_verts = Vec::with_capacity(new_verts.len());
        for t in &mut new_tris {
            for idx in t.iter_mut() {
                let u = used[*idx as usize];
                if u == u32::MAX {
                    let ni = final_verts.len() as u32;
                    used[*idx as usize] = ni;
                    final_verts.push(new_verts[*idx as usize]);
                    *idx = ni;
                } else {
                    *idx = u;
                }
            }
        }

        self.verts = final_verts;
        self.tris = new_tris;
    }

    /// Compute per-triangle corner smooth normals using an auto-smooth crease angle (degrees).
    /// Faces meeting at <= `crease_deg` share averaged normals; sharper edges stay crisp!
    pub fn compute_smooth_normals(&self, crease_deg: f64) -> Vec<[Vec3; 3]> {
        let cos_thresh = crease_deg.to_radians().cos();
        let n_tris = self.tris.len();
        let mut face_normals = Vec::with_capacity(n_tris);
        let mut face_areas = Vec::with_capacity(n_tris);
        let mut vert_faces: Vec<Vec<usize>> = vec![Vec::new(); self.verts.len()];

        for (ti, &[ia, ib, ic]) in self.tris.iter().enumerate() {
            let a = self.verts[ia as usize];
            let b = self.verts[ib as usize];
            let c = self.verts[ic as usize];
            let cr = (b - a).cross(c - a);
            let len = cr.len();
            let n = if len > 1e-15 { cr / len } else { Vec3::Z };
            face_normals.push(n);
            face_areas.push(len.max(1e-12));
            vert_faces[ia as usize].push(ti);
            vert_faces[ib as usize].push(ti);
            vert_faces[ic as usize].push(ti);
        }

        let mut out = Vec::with_capacity(n_tris);
        for (ti, &tri) in self.tris.iter().enumerate() {
            let fn0 = face_normals[ti];
            let mut corner_normals = [fn0; 3];
            for k in 0..3 {
                let vi = tri[k] as usize;
                let mut acc = Vec3::ZERO;
                for &other_ti in &vert_faces[vi] {
                    let fn1 = face_normals[other_ti];
                    if fn0.dot(fn1) >= cos_thresh {
                        acc += fn1 * face_areas[other_ti];
                    }
                }
                corner_normals[k] = acc.try_normalize().unwrap_or(fn0);
            }
            out.push(corner_normals);
        }
        out
    }

    // ==================== PRIMITIVES ====================

    /// Axis-aligned box centered at origin with dimensions (w, d, h).
    pub fn make_box(w: f64, d: f64, h: f64) -> Self {
        let hx = w.abs() * 0.5;
        let hy = d.abs() * 0.5;
        let hz = h.abs() * 0.5;
        let verts = vec![
            Vec3::new(-hx, -hy, -hz), // 0
            Vec3::new(hx, -hy, -hz),  // 1
            Vec3::new(hx, hy, -hz),   // 2
            Vec3::new(-hx, hy, -hz),  // 3
            Vec3::new(-hx, -hy, hz),  // 4
            Vec3::new(hx, -hy, hz),   // 5
            Vec3::new(hx, hy, hz),    // 6
            Vec3::new(-hx, hy, hz),   // 7
        ];
        let tris = vec![
            // -Z bottom
            [0, 3, 2], [0, 2, 1],
            // +Z top
            [4, 5, 6], [4, 6, 7],
            // -Y front
            [0, 1, 5], [0, 5, 4],
            // +Y back
            [2, 3, 7], [2, 7, 6],
            // -X left
            [0, 4, 7], [0, 7, 3],
            // +X right
            [1, 2, 6], [1, 6, 5],
        ];
        Self { verts, tris, is_sheet: false }
    }

    /// Rounded/beveled box centered at origin. Guaranteed watertight!
    pub fn make_bevel_box(w: f64, d: f64, h: f64, bevel: f64, segs: usize) -> Self {
        let r = bevel.abs().min(w.abs() * 0.49).min(d.abs() * 0.49).min(h.abs() * 0.49);
        if r <= 1e-7 {
            return Self::make_box(w, d, h);
        }
        let s = segs.clamp(1, 12);
        // Subdivide each cube face into (2*s + 1) grid per axis so corners/edges get `s` bevel steps
        let n = 2 * s + 1;
        let ix = w.abs() * 0.5 - r;
        let iy = d.abs() * 0.5 - r;
        let iz = h.abs() * 0.5 - r;

        // Parameter along [-1, 1] with `s` steps on each end and 1 flat middle segment
        let mut coords = Vec::with_capacity(n + 1);
        for i in 0..=s {
            let angle = (i as f64 / s as f64) * (PI * 0.5);
            // maps [0..s] to [-1 .. 0] smoothly in rounded corner direction
            coords.push(-(angle.cos()));
        }
        for i in 0..=s {
            let angle = (i as f64 / s as f64) * (PI * 0.5);
            coords.push(angle.sin());
        }
        // Build 6 faces of a unit cube grid, then push to inner-box + r * normal
        let project = |p: Vec3| -> Vec3 {
            // p has components in [-1, 1]; inner point uses sign*inner, direction uses p
            let inner = Vec3::new(
                if p.x > 0.0 { ix } else if p.x < 0.0 { -ix } else { 0.0 },
                if p.y > 0.0 { iy } else if p.y < 0.0 { -iy } else { 0.0 },
                if p.z > 0.0 { iz } else if p.z < 0.0 { -iz } else { 0.0 },
            );
            // Map coords cleanly: coordinates at index <= s belong to negative half, >= s+1 to positive half
            let dir = p.normalize();
            inner + dir * r
        };
        let _ = project;

        // Even cleaner: generate cube surface with parameter u,v in 0..=n where
        // idx 0..=s -> inner=-half_inner, sphere_comp = -cos(idx/s * pi/2)
        // idx s+1..=2s+1 -> inner=+half_inner, sphere_comp = sin((idx-s-1)/s * pi/2)
        let eval_axis = |idx: usize, inner_half: f64| -> (f64, f64) {
            if idx <= s {
                let a = (idx as f64 / s as f64) * (PI * 0.5);
                (-inner_half, -a.cos())
            } else {
                let a = ((idx - s - 1) as f64 / s as f64) * (PI * 0.5);
                (inner_half, a.sin())
            }
        };

        let mut verts = Vec::new();
        let mut tris = Vec::new();

        // 6 faces: (face_axis, sign, u_axis, v_axis, flip)
        // Build each face as (n+1)x(n+1) grid
        let make_pt = |face: usize, ui: usize, vi: usize| -> Vec3 {
            let (in_u, sp_u) = eval_axis(ui, match face { 0 | 1 => iy, 2 | 3 => ix, _ => ix });
            let (in_v, sp_v) = eval_axis(vi, match face { 0 | 1 => iz, 2 | 3 => iz, _ => iy });
            let (inner, sp) = match face {
                0 => (Vec3::new(ix, in_u, in_v), Vec3::new(1.0, sp_u, sp_v)),   // +X
                1 => (Vec3::new(-ix, in_u, in_v), Vec3::new(-1.0, sp_u, sp_v)), // -X
                2 => (Vec3::new(in_u, iy, in_v), Vec3::new(sp_u, 1.0, sp_v)),   // +Y
                3 => (Vec3::new(in_u, -iy, in_v), Vec3::new(sp_u, -1.0, sp_v)), // -Y
                4 => (Vec3::new(in_u, in_v, iz), Vec3::new(sp_u, sp_v, 1.0)),   // +Z
                _ => (Vec3::new(in_u, in_v, -iz), Vec3::new(sp_u, sp_v, -1.0)), // -Z
            };
            inner + sp.normalize() * r
        };

        // Ensure outward winding for each face
        let flip_face = [false, true, true, false, false, true];
        for face in 0..6 {
            let base = verts.len() as u32;
            for vi in 0..=n {
                for ui in 0..=n {
                    verts.push(make_pt(face, ui, vi));
                }
            }
            let stride = (n + 1) as u32;
            for vi in 0..n as u32 {
                for ui in 0..n as u32 {
                    let a = base + vi * stride + ui;
                    let b = a + 1;
                    let c = a + stride + 1;
                    let d = a + stride;
                    if flip_face[face] {
                        tris.push([a, c, b]);
                        tris.push([a, d, c]);
                    } else {
                        tris.push([a, b, c]);
                        tris.push([a, c, d]);
                    }
                }
            }
        }
        let mut m = Self { verts, tris, is_sheet: false };
        m.weld(1e-7);
        if m.signed_volume() < 0.0 {
            m.flip_normals();
        }
        m
    }

    /// Watertight UV sphere centered at origin.
    pub fn make_sphere(r: f64, segs: usize) -> Self {
        let r = r.abs().max(1e-6);
        let u_segs = segs.max(6);
        let v_segs = (segs / 2).max(4);
        let mut verts = Vec::with_capacity(2 + (v_segs - 1) * u_segs);
        let mut tris = Vec::with_capacity(2 * u_segs * (v_segs - 1));

        // Top pole = 0, Bottom pole = 1
        verts.push(Vec3::new(0.0, 0.0, r));
        verts.push(Vec3::new(0.0, 0.0, -r));

        for iv in 1..v_segs {
            let phi = PI * (iv as f64) / (v_segs as f64); // 0..PI (top to bottom)
            let z = r * phi.cos();
            let ring_r = r * phi.sin();
            for iu in 0..u_segs {
                let theta = TAU * (iu as f64) / (u_segs as f64);
                verts.push(Vec3::new(ring_r * theta.cos(), ring_r * theta.sin(), z));
            }
        }

        let ring_start = |iv: usize| -> u32 { (2 + (iv - 1) * u_segs) as u32 };

        // Top cap
        let r1 = ring_start(1);
        for iu in 0..u_segs {
            let a = r1 + iu as u32;
            let b = r1 + ((iu + 1) % u_segs) as u32;
            tris.push([0, a, b]);
        }

        // Middle quads
        for iv in 1..v_segs - 1 {
            let ra = ring_start(iv);
            let rb = ring_start(iv + 1);
            for iu in 0..u_segs {
                let next = ((iu + 1) % u_segs) as u32;
                let a = ra + iu as u32;
                let b = ra + next;
                let c = rb + next;
                let d = rb + iu as u32;
                tris.push([a, d, c]);
                tris.push([a, c, b]);
            }
        }

        // Bottom cap
        let rlast = ring_start(v_segs - 1);
        for iu in 0..u_segs {
            let a = rlast + iu as u32;
            let b = rlast + ((iu + 1) % u_segs) as u32;
            tris.push([1, b, a]);
        }

        Self { verts, tris, is_sheet: false }
    }

    /// Watertight cylinder or frustum centered at origin along Z axis, from -h/2 to +h/2.
    pub fn make_cylinder(r_bottom: f64, r_top: f64, h: f64, segs: usize) -> Self {
        let segs = segs.max(3);
        let rb = r_bottom.abs();
        let rt = r_top.abs();
        let hz = h.abs().max(1e-6) * 0.5;

        if rb < 1e-7 && rt < 1e-7 {
            return Self::empty();
        }
        if rt < 1e-7 {
            return Self::make_cone(rb, h, segs);
        }
        if rb < 1e-7 {
            let mut m = Self::make_cone(rt, h, segs);
            m.transform(Mat4::rot_x(180.0));
            return m;
        }

        let mut verts = Vec::with_capacity(2 + 2 * segs);
        let mut tris = Vec::with_capacity(4 * segs);

        let bot_center = 0u32;
        let top_center = 1u32;
        verts.push(Vec3::new(0.0, 0.0, -hz));
        verts.push(Vec3::new(0.0, 0.0, hz));

        for i in 0..segs {
            let a = TAU * (i as f64) / (segs as f64);
            let (s, c) = a.sin_cos();
            verts.push(Vec3::new(rb * c, rb * s, -hz));
        }
        for i in 0..segs {
            let a = TAU * (i as f64) / (segs as f64);
            let (s, c) = a.sin_cos();
            verts.push(Vec3::new(rt * c, rt * s, hz));
        }

        let bot_ring = 2u32;
        let top_ring = (2 + segs) as u32;

        for i in 0..segs {
            let j = ((i + 1) % segs) as u32;
            let i = i as u32;
            let b0 = bot_ring + i;
            let b1 = bot_ring + j;
            let t0 = top_ring + i;
            let t1 = top_ring + j;
            // Side
            tris.push([b0, b1, t1]);
            tris.push([b0, t1, t0]);
            // Bottom cap (-Z)
            tris.push([bot_center, b1, b0]);
            // Top cap (+Z)
            tris.push([top_center, t0, t1]);
        }

        Self { verts, tris, is_sheet: false }
    }

    /// Watertight cone centered at origin along Z axis, base at -h/2, apex at +h/2.
    pub fn make_cone(r: f64, h: f64, segs: usize) -> Self {
        let segs = segs.max(3);
        let r = r.abs().max(1e-6);
        let hz = h.abs().max(1e-6) * 0.5;
        let mut verts = Vec::with_capacity(2 + segs);
        let mut tris = Vec::with_capacity(2 * segs);

        let bot_center = 0u32;
        let apex = 1u32;
        verts.push(Vec3::new(0.0, 0.0, -hz));
        verts.push(Vec3::new(0.0, 0.0, hz));

        for i in 0..segs {
            let a = TAU * (i as f64) / (segs as f64);
            verts.push(Vec3::new(r * a.cos(), r * a.sin(), -hz));
        }

        let ring = 2u32;
        for i in 0..segs {
            let j = ((i + 1) % segs) as u32;
            let i = i as u32;
            let b0 = ring + i;
            let b1 = ring + j;
            tris.push([b0, b1, apex]);
            tris.push([bot_center, b1, b0]);
        }

        Self { verts, tris, is_sheet: false }
    }

    /// Watertight torus in XY plane centered at origin.
    pub fn make_torus(major_r: f64, minor_r: f64, major_segs: usize, minor_segs: usize) -> Self {
        let u_segs = major_segs.max(6);
        let v_segs = minor_segs.max(4);
        let mr = major_r.abs().max(1e-5);
        let tr = minor_r.abs().max(1e-6).min(mr * 0.99);

        let mut verts = Vec::with_capacity(u_segs * v_segs);
        let mut tris = Vec::with_capacity(2 * u_segs * v_segs);

        for iu in 0..u_segs {
            let u = TAU * (iu as f64) / (u_segs as f64);
            let (su, cu) = u.sin_cos();
            for iv in 0..v_segs {
                let v = TAU * (iv as f64) / (v_segs as f64);
                let (sv, cv) = v.sin_cos();
                let rad = mr + tr * cv;
                verts.push(Vec3::new(rad * cu, rad * su, tr * sv));
            }
        }

        for iu in 0..u_segs {
            let nu = (iu + 1) % u_segs;
            for iv in 0..v_segs {
                let nv = (iv + 1) % v_segs;
                let a = (iu * v_segs + iv) as u32;
                let b = (nu * v_segs + iv) as u32;
                let c = (nu * v_segs + nv) as u32;
                let d = (iu * v_segs + nv) as u32;
                tris.push([a, b, c]);
                tris.push([a, c, d]);
            }
        }

        Self { verts, tris, is_sheet: false }
    }

    /// Watertight capsule along Z axis, total height = `h` (including hemispheres), radius = `r`.
    pub fn make_capsule(r: f64, h: f64, segs: usize) -> Self {
        let r = r.abs().max(1e-6);
        let cyl_h = (h.abs() - 2.0 * r).max(0.0);
        if cyl_h <= 1e-7 {
            return Self::make_sphere(r, segs);
        }
        let half_c = cyl_h * 0.5;
        let u_segs = segs.max(6);
        let hemi_rings = (segs / 4).max(3);

        // Build profile points from bottom pole to top pole and lathe!
        let mut profile = Vec::with_capacity(2 * hemi_rings + 2);
        for i in 0..=hemi_rings {
            let a = -PI * 0.5 + (i as f64 / hemi_rings as f64) * (PI * 0.5);
            profile.push((r * a.cos(), -half_c + r * a.sin()));
        }
        for i in 0..=hemi_rings {
            let a = (i as f64 / hemi_rings as f64) * (PI * 0.5);
            profile.push((r * a.cos(), half_c + r * a.sin()));
        }
        Self::make_lathe(&profile, u_segs)
    }

    /// Surface of revolution around the Z axis from `profile = [(r, z), ...]`.
    /// Automatically caps open ends at r > 0 and ensures outward winding.
    pub fn make_lathe(profile: &[(f64, f64)], segs: usize) -> Self {
        if profile.len() < 2 {
            return Self::empty();
        }
        let segs = segs.max(4);
        // Clean consecutive duplicate points
        let mut pts: Vec<(f64, f64)> = Vec::new();
        for &(r, z) in profile {
            let r = r.max(0.0);
            if let Some(&(pr, pz)) = pts.last() {
                if (r - pr).hypot(z - pz) < 1e-7 {
                    continue;
                }
            }
            pts.push((r, z));
        }
        if pts.len() < 2 {
            return Self::empty();
        }

        // Ensure first and last points touch the axis (r = 0) so the mesh is watertight
        let closed_loop = (pts[0].0 - pts[pts.len() - 1].0).hypot(pts[0].1 - pts[pts.len() - 1].1) < 1e-6;
        if !closed_loop {
            if pts[0].0 > 1e-6 {
                pts.insert(0, (0.0, pts[0].1));
            }
            if pts[pts.len() - 1].0 > 1e-6 {
                let lz = pts[pts.len() - 1].1;
                pts.push((0.0, lz));
            }
        }

        let mut verts: Vec<Vec3> = Vec::new();
        let mut tris: Vec<[u32; 3]> = Vec::new();
        enum Ring {
            Pole(u32),
            Circle(u32), // starting index of `segs` vertices
        }
        let mut rings: Vec<Ring> = Vec::with_capacity(pts.len());
        let count = if closed_loop { pts.len() - 1 } else { pts.len() };

        for i in 0..count {
            let (r, z) = pts[i];
            if r <= 1e-6 {
                let idx = verts.len() as u32;
                verts.push(Vec3::new(0.0, 0.0, z));
                rings.push(Ring::Pole(idx));
            } else {
                let start = verts.len() as u32;
                for s in 0..segs {
                    let a = TAU * (s as f64) / (segs as f64);
                    verts.push(Vec3::new(r * a.cos(), r * a.sin(), z));
                }
                rings.push(Ring::Circle(start));
            }
        }

        let num_pairs = if closed_loop { rings.len() } else { rings.len() - 1 };
        for i in 0..num_pairs {
            let r0 = &rings[i];
            let r1 = &rings[(i + 1) % rings.len()];
            match (r0, r1) {
                (Ring::Pole(_), Ring::Pole(_)) => {}
                (Ring::Pole(p), Ring::Circle(c)) => {
                    for s in 0..segs {
                        let next = ((s + 1) % segs) as u32;
                        tris.push([*p, c + next, c + s as u32]);
                    }
                }
                (Ring::Circle(c), Ring::Pole(p)) => {
                    for s in 0..segs {
                        let next = ((s + 1) % segs) as u32;
                        tris.push([c + s as u32, c + next, *p]);
                    }
                }
                (Ring::Circle(c0), Ring::Circle(c1)) => {
                    for s in 0..segs {
                        let next = ((s + 1) % segs) as u32;
                        let s = s as u32;
                        let a = c0 + s;
                        let b = c0 + next;
                        let c = c1 + next;
                        let d = c1 + s;
                        tris.push([a, b, c]);
                        tris.push([a, c, d]);
                    }
                }
            }
        }

        let mut m = Self { verts, tris, is_sheet: false };
        if m.signed_volume() < 0.0 {
            m.flip_normals();
        }
        m
    }

    /// Extrude a 2D simple polygon (convex or concave) centered from -h/2 to +h/2 along Z,
    /// with optional rounded/chamfered top & bottom edge bevels. Guaranteed watertight!
    pub fn make_extrude(points: &[(f64, f64)], h: f64) -> Self {
        Self::make_extrude_bevel(points, h, 0.0, 2)
    }

    pub fn make_extrude_bevel(points: &[(f64, f64)], h: f64, bevel: f64, bevel_segs: usize) -> Self {
        let mut pts: Vec<(f64, f64)> = points.to_vec();
        if pts.len() >= 2 {
            let f = pts[0];
            let l = pts[pts.len() - 1];
            if (f.0 - l.0).hypot(f.1 - l.1) < 1e-7 {
                pts.pop();
            }
        }
        if pts.len() < 3 {
            return Self::empty();
        }
        // Ensure CCW order in XY
        let mut area2 = 0.0;
        for i in 0..pts.len() {
            let (x0, y0) = pts[i];
            let (x1, y1) = pts[(i + 1) % pts.len()];
            area2 += x0 * y1 - x1 * y0;
        }
        if area2.abs() < 1e-12 {
            return Self::empty();
        }
        if area2 < 0.0 {
            pts.reverse();
        }

        let n = pts.len();
        let h_abs = h.abs().max(1e-6);
        let hz = h_abs * 0.5;
        let b = bevel.abs().min(hz * 0.45);

        if b <= 1e-7 {
            let cap_tris = ear_clip_2d(&pts);
            let mut verts = Vec::with_capacity(2 * n);
            for &(x, y) in &pts {
                verts.push(Vec3::new(x, y, -hz));
            }
            for &(x, y) in &pts {
                verts.push(Vec3::new(x, y, hz));
            }
            let mut tris = Vec::with_capacity(cap_tris.len() * 2 + n * 2);
            for &[a, bb, c] in &cap_tris {
                tris.push([a as u32, c as u32, bb as u32]);
            }
            let top = n as u32;
            for &[a, bb, c] in &cap_tris {
                tris.push([top + a as u32, top + bb as u32, top + c as u32]);
            }
            for i in 0..n {
                let j = ((i + 1) % n) as u32;
                let i = i as u32;
                tris.push([i, j, top + j]);
                tris.push([i, top + j, top + i]);
            }
            return Self { verts, tris, is_sheet: false };
        }

        // Compute inward miter normals for each CCW 2D vertex (clamped so sharp tips never self-cross)
        let mut inward: Vec<(f64, f64)> = Vec::with_capacity(n);
        for i in 0..n {
            let prev = pts[(i + n - 1) % n];
            let curr = pts[i];
            let next = pts[(i + 1) % n];
            let e0 = (curr.0 - prev.0, curr.1 - prev.1);
            let e1 = (next.0 - curr.0, next.1 - curr.1);
            let l0 = e0.0.hypot(e0.1).max(1e-12);
            let l1 = e1.0.hypot(e1.1).max(1e-12);
            // Left (inward for CCW) unit edge normals
            let n0 = (-e0.1 / l0, e0.0 / l0);
            let n1 = (-e1.1 / l1, e1.0 / l1);
            let bx = n0.0 + n1.0;
            let by = n0.1 + n1.1;
            let bl = bx.hypot(by);
            if bl < 1e-8 {
                inward.push(n0);
            } else {
                let ux = bx / bl;
                let uy = by / bl;
                let dot = (ux * n0.0 + uy * n0.1).max(0.45); // clamp miter length
                let scale = (1.0 / dot).min(2.0);
                inward.push((ux * scale, uy * scale));
            }
        }

        // Build vertical profile rings from bottom cap -> bottom bevel -> side wall -> top bevel -> top cap
        let segs = bevel_segs.clamp(1, 8);
        let mut ring_specs: Vec<(f64, f64)> = Vec::new(); // (inset_amount, z_height)
        for s in 0..=segs {
            let ang = (s as f64 / segs as f64) * (PI * 0.5);
            let inset = b * (1.0 - ang.sin());
            let z = -hz + b * (1.0 - ang.cos());
            ring_specs.push((inset, z));
        }
        for s in 0..=segs {
            let ang = (s as f64 / segs as f64) * (PI * 0.5);
            let inset = b * (1.0 - ang.cos());
            let z = hz - b * (1.0 - ang.sin());
            ring_specs.push((inset, z));
        }

        let num_rings = ring_specs.len();
        let mut verts = Vec::with_capacity(num_rings * n);
        let mut cap_2d = Vec::with_capacity(n);
        for (ri, &(inset, z)) in ring_specs.iter().enumerate() {
            for i in 0..n {
                let x = pts[i].0 + inward[i].0 * inset;
                let y = pts[i].1 + inward[i].1 * inset;
                verts.push(Vec3::new(x, y, z));
                if ri == 0 {
                    cap_2d.push((x, y));
                }
            }
        }

        let cap_tris = ear_clip_2d(&cap_2d);
        let mut tris = Vec::with_capacity(cap_tris.len() * 2 + (num_rings - 1) * n * 2);

        // Bottom cap (-Z, reversed winding)
        for &[a, bb, c] in &cap_tris {
            tris.push([a as u32, c as u32, bb as u32]);
        }
        // Top cap (+Z, CCW winding)
        let top_base = ((num_rings - 1) * n) as u32;
        for &[a, bb, c] in &cap_tris {
            tris.push([top_base + a as u32, top_base + bb as u32, top_base + c as u32]);
        }
        // Side + bevel strips between consecutive rings
        for r in 0..(num_rings - 1) {
            let r0 = (r * n) as u32;
            let r1 = ((r + 1) * n) as u32;
            for i in 0..n {
                let j = ((i + 1) % n) as u32;
                let i = i as u32;
                tris.push([r0 + i, r0 + j, r1 + j]);
                tris.push([r0 + i, r1 + j, r1 + i]);
            }
        }

        Self { verts, tris, is_sheet: false }
    }

    /// Watertight 3D contour ribbon/channel swept along a closed 2D loop `points` with `width` and height `h`.
    /// Ideal for glowing inner contour pathways and beveled inlay trim that follow exact 2D silhouettes!
    pub fn make_contour_ribbon(points: &[(f64, f64)], width: f64, h: f64) -> Self {
        let mut pts: Vec<(f64, f64)> = points.to_vec();
        if pts.len() >= 2 {
            let f = pts[0];
            let l = pts[pts.len() - 1];
            if (f.0 - l.0).hypot(f.1 - l.1) < 1e-7 {
                pts.pop();
            }
        }
        let n = pts.len();
        if n < 3 {
            return Self::empty();
        }
        let mut area2 = 0.0;
        for i in 0..n {
            let (x0, y0) = pts[i];
            let (x1, y1) = pts[(i + 1) % n];
            area2 += x0 * y1 - x1 * y0;
        }
        if area2 < 0.0 {
            pts.reverse();
        }

        let hw = width.abs().max(1e-5) * 0.5;
        let hz = h.abs().max(1e-5) * 0.5;
        let mut inner = Vec::with_capacity(n);
        let mut outer = Vec::with_capacity(n);

        for i in 0..n {
            let prev = pts[(i + n - 1) % n];
            let curr = pts[i];
            let next = pts[(i + 1) % n];
            let e0 = (curr.0 - prev.0, curr.1 - prev.1);
            let e1 = (next.0 - curr.0, next.1 - curr.1);
            let l0 = e0.0.hypot(e0.1).max(1e-12);
            let l1 = e1.0.hypot(e1.1).max(1e-12);
            let n0 = (-e0.1 / l0, e0.0 / l0); // inward
            let n1 = (-e1.1 / l1, e1.0 / l1);
            let bx = n0.0 + n1.0;
            let by = n0.1 + n1.1;
            let bl = bx.hypot(by);
            let (ox, oy) = if bl < 1e-8 {
                (n0.0 * hw, n0.1 * hw)
            } else {
                let ux = bx / bl;
                let uy = by / bl;
                let dot = (ux * n0.0 + uy * n0.1).max(0.45);
                let sc = (hw / dot).min(hw * 2.0);
                (ux * sc, uy * sc)
            };
            inner.push((curr.0 + ox, curr.1 + oy));
            outer.push((curr.0 - ox, curr.1 - oy));
        }

        // 4 rings of n vertices: 0=outer_bot, 1=outer_top, 2=inner_top, 3=inner_bot
        let mut verts = Vec::with_capacity(4 * n);
        for &(x, y) in &outer { verts.push(Vec3::new(x, y, -hz)); }
        for &(x, y) in &outer { verts.push(Vec3::new(x, y,  hz)); }
        for &(x, y) in &inner { verts.push(Vec3::new(x, y,  hz)); }
        for &(x, y) in &inner { verts.push(Vec3::new(x, y, -hz)); }

        let mut tris = Vec::with_capacity(8 * n);
        let n32 = n as u32;
        for i in 0..n {
            let i0 = i as u32;
            let i1 = ((i + 1) % n) as u32;
            for r in 0..4u32 {
                let rn = (r + 1) % 4;
                let a = r * n32 + i0;
                let b = r * n32 + i1;
                let c = rn * n32 + i1;
                let d = rn * n32 + i0;
                tris.push([a, b, c]);
                tris.push([a, c, d]);
            }
        }
        Self { verts, tris, is_sheet: false }
    }

    /// Flat rectangular sheet (ground plane) in XY at z = 0.
    pub fn make_plane(w: f64, d: f64) -> Self {
        let hx = w.abs() * 0.5;
        let hy = d.abs() * 0.5;
        let verts = vec![
            Vec3::new(-hx, -hy, 0.0),
            Vec3::new(hx, -hy, 0.0),
            Vec3::new(hx, hy, 0.0),
            Vec3::new(-hx, hy, 0.0),
        ];
        let tris = vec![[0, 1, 2], [0, 2, 3]];
        Self { verts, tris, is_sheet: true }
    }

    /// Advanced sculptural 3D extrusion supporting variable vertical profiles, multi-layer stepping,
    /// inset/outset, round/chamfer/ogee bevels, hollow wall cavities, and carved top/bottom reliefs.
    /// Always watertight and preserves the original 2D silhouette.
    pub fn make_sculpted_extrude(points: &[(f64, f64)], cfg: &ExtrudeSculptConfig) -> Self {
        let mut pts: Vec<(f64, f64)> = points.to_vec();
        if pts.len() >= 2 {
            let f = pts[0];
            let l = pts[pts.len() - 1];
            if (f.0 - l.0).hypot(f.1 - l.1) < 1e-7 {
                pts.pop();
            }
        }
        if pts.len() < 3 {
            return Self::empty();
        }
        let mut area2 = 0.0;
        for i in 0..pts.len() {
            let (x0, y0) = pts[i];
            let (x1, y1) = pts[(i + 1) % pts.len()];
            area2 += x0 * y1 - x1 * y0;
        }
        if area2.abs() < 1e-12 {
            return Self::empty();
        }
        if area2 < 0.0 {
            pts.reverse();
        }
        let n = pts.len();
        let mut cx = 0.0;
        let mut cy = 0.0;
        for &(x, y) in &pts {
            cx += x;
            cy += y;
        }
        cx /= n as f64;
        cy /= n as f64;
        let avg_r = pts
            .iter()
            .map(|&(x, y)| (x - cx).hypot(y - cy))
            .sum::<f64>()
            / n as f64;
        let avg_r = avg_r.max(1e-4);

        let depth = cfg.depth.abs().max(0.004);
        let hz = depth * 0.5;
        let subdiv = cfg.subdivisions.clamp(1, 6);
        let layers = cfg.layers.clamp(1, 6);
        let inset_f = cfg.inset.clamp(-0.25, 0.40);
        let b = cfg.bevel.abs().min(hz * 0.42).min(avg_r * 0.35);
        let b_segs = cfg.bevel_segs.clamp(1, 8);
        let carve_name = cfg.carve_pattern.trim().to_lowercase();
        let carve_on = carve_name != "none" && !carve_name.is_empty() && cfg.carve_depth.abs() > 1e-4;
        let carve_amp = cfg.carve_depth.clamp(0.0, 0.45) * depth;

        // Build vertical rings: Vec<(scale_xy, z)>
        let profile_scale = |u: f64| -> f64 {
            // u in [0, 1] bottom -> top
            let base = match cfg.profile.trim().to_lowercase().as_str() {
                "taper" => 1.0 - inset_f.abs().max(0.18) * u,
                "flare" => 1.0 - inset_f.abs().max(0.18) * (1.0 - u),
                "stepped" => {
                    let step_f = ((u * layers as f64).floor() / layers as f64).clamp(0.0, 1.0);
                    1.0 - (inset_f.abs().max(0.10)) * step_f * 1.4
                }
                "concave" => 1.0 - 0.16 * (PI * u).sin(),
                "convex" => 1.0 + 0.14 * (PI * u).sin(),
                "crown" => {
                    let t = (u - 0.5).abs() * 2.0;
                    1.08 - 0.18 * t * t
                }
                _ => 1.0 - inset_f * u,
            };
            base.clamp(0.28, 1.45)
        };

        let mut rings: Vec<(f64, f64)> = Vec::new();
        let b_scale = b / avg_r;
        let push_bevel = |out: &mut Vec<(f64, f64)>, is_top: bool| {
            let z_edge = if is_top { hz - b } else { -hz + b };
            let s_edge = profile_scale(if is_top { 1.0 - b / depth } else { b / depth });
            for s in 0..=b_segs {
                let t = s as f64 / b_segs as f64;
                let (dz, ds) = match cfg.bevel_style.trim().to_lowercase().as_str() {
                    "chamfer" => (t * b, t * b_scale),
                    "ogee" => {
                        let ogee = t - 0.18 * (TAU * t).sin() / TAU;
                        let smooth = t * t * (3.0 - 2.0 * t);
                        (smooth * b, ogee * b_scale)
                    }
                    _ => {
                        let a = t * PI * 0.5;
                        (a.sin() * b, (1.0 - a.cos()) * b_scale)
                    }
                };
                if is_top {
                    out.push(((s_edge - ds).max(0.2), z_edge + dz));
                } else {
                    let rt = 1.0 - t;
                    let (dz0, ds0) = match cfg.bevel_style.trim().to_lowercase().as_str() {
                        "chamfer" => (rt * b, rt * b_scale),
                        "ogee" => {
                            let ogee = rt - 0.18 * (TAU * rt).sin() / TAU;
                            let smooth = rt * rt * (3.0 - 2.0 * rt);
                            (smooth * b, ogee * b_scale)
                        }
                        _ => {
                            let a = rt * PI * 0.5;
                            (a.sin() * b, (1.0 - a.cos()) * b_scale)
                        }
                    };
                    out.push(((s_edge - ds0).max(0.2), z_edge - dz0));
                }
            }
        };

        if b > 1e-6 {
            push_bevel(&mut rings, false);
        } else {
            rings.push((profile_scale(0.0), -hz));
        }

        let mid_steps = if cfg.profile.eq_ignore_ascii_case("stepped") {
            (layers * 2).max(2)
        } else {
            subdiv.max(2)
        };
        if cfg.profile.eq_ignore_ascii_case("stepped") && layers >= 2 {
            let z0 = -hz + b;
            let z1 = hz - b;
            for l in 0..layers {
                let u0 = l as f64 / layers as f64;
                let u1 = (l + 1) as f64 / layers as f64;
                let s_cur = (1.0 - inset_f.abs().max(0.10) * (l as f64) / (layers as f64).max(1.0) * 1.4).clamp(0.32, 1.35);
                let z_a = z0 + (z1 - z0) * u0;
                let z_b = z0 + (z1 - z0) * u1;
                if l > 0 {
                    rings.push((s_cur, z_a));
                }
                rings.push((s_cur, z_b));
            }
        } else {
            for k in 1..mid_steps {
                let u = k as f64 / mid_steps as f64;
                let z = (-hz + b) + u * (depth - 2.0 * b).max(1e-5);
                rings.push((profile_scale(u), z));
            }
        }

        if b > 1e-6 {
            push_bevel(&mut rings, true);
        } else {
            rings.push((profile_scale(1.0), hz));
        }

        // Remove duplicate adjacent rings
        rings.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6);
        if rings.len() < 2 {
            rings.push((1.0, hz));
        }

        let eval_carve = |rf: f64, ang: f64| -> f64 {
            if !carve_on {
                return 0.0;
            }
            let edge_fade = (1.0 - ((rf - 0.92) / 0.08).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            let h = match carve_name.as_str() {
                "concentric_grooves" => (rf * TAU * 4.0).sin() * 0.5 + 0.5,
                "radial_flutes" => ((ang * 12.0).cos() * 0.5 + 0.5) * (rf * 1.2).clamp(0.0, 1.0),
                "geometric_recess" => {
                    let ring = if rf > 0.25 && rf < 0.78 { 1.0 } else { 0.0 };
                    let spoke = if (ang * 6.0).sin().abs() < 0.35 { 0.25 } else { 1.0 };
                    ring * spoke
                }
                "stepped_pockets" => {
                    let t = (rf * 3.0).floor() / 3.0;
                    t * 0.85
                }
                "engraved_rings" => {
                    let g1 = ((rf - 0.38).abs() < 0.045) as i32 as f64;
                    let g2 = ((rf - 0.68).abs() < 0.045) as i32 as f64;
                    (g1 + g2).min(1.0)
                }
                _ => 0.0,
            };
            h * carve_amp * edge_fade
        };

        let mut verts: Vec<Vec3> = Vec::new();
        let mut tris: Vec<[u32; 3]> = Vec::new();
        let nr = rings.len();

        // Outer wall rings
        for &(s, z) in &rings {
            for &(x, y) in &pts {
                verts.push(Vec3::new(cx + (x - cx) * s, cy + (y - cy) * s, z));
            }
        }
        for r in 0..(nr - 1) {
            let r0 = (r * n) as u32;
            let r1 = ((r + 1) * n) as u32;
            for i in 0..n {
                let j = ((i + 1) % n) as u32;
                let ii = i as u32;
                tris.push([r0 + ii, r0 + j, r1 + j]);
                tris.push([r0 + ii, r1 + j, r1 + ii]);
            }
        }

        let top_outer = ((nr - 1) * n) as u32;
        let bot_outer = 0u32;
        let (s_bot, z_bot) = rings[0];
        let (s_top, z_top) = rings[nr - 1];

        if cfg.hollow {
            let wall_frac = cfg.wall_thickness.clamp(0.08, 0.55);
            let inner_mul = (1.0 - wall_frac).max(0.25);
            let inner_base = verts.len() as u32;
            // Inner wall rings (bottom -> top)
            for &(s, z) in &rings {
                let si = s * inner_mul;
                for &(x, y) in &pts {
                    verts.push(Vec3::new(cx + (x - cx) * si, cy + (y - cy) * si, z));
                }
            }
            // Inner wall triangles (reversed winding to face cavity inward)
            for r in 0..(nr - 1) {
                let r0 = inner_base + (r * n) as u32;
                let r1 = inner_base + ((r + 1) * n) as u32;
                for i in 0..n {
                    let j = ((i + 1) % n) as u32;
                    let ii = i as u32;
                    tris.push([r0 + ii, r1 + j, r0 + j]);
                    tris.push([r0 + ii, r1 + ii, r1 + j]);
                }
            }
            // Annular carved top & bottom bridge strips
            let ann_steps = if carve_on { 5 } else { 1 };
            let build_annulus = |verts: &mut Vec<Vec3>, tris: &mut Vec<[u32; 3]>, is_top: bool| {
                let s_base = if is_top { s_top } else { s_bot };
                let z_base = if is_top { z_top } else { z_bot };
                let outer_id = if is_top { top_outer } else { bot_outer };
                let inner_id = inner_base + if is_top { ((nr - 1) * n) as u32 } else { 0 };
                let mut prev_ring = inner_id;
                for k in 1..=ann_steps {
                    let cur_ring = if k == ann_steps {
                        outer_id
                    } else {
                        let u = k as f64 / ann_steps as f64;
                        let sk = s_base * (inner_mul + (1.0 - inner_mul) * u);
                        let rid = verts.len() as u32;
                        for &(x, y) in &pts {
                            let ang = (y - cy).atan2(x - cx);
                            let dz = eval_carve(inner_mul + (1.0 - inner_mul) * u, ang);
                            let z = if is_top { z_base - dz } else { z_base + dz };
                            verts.push(Vec3::new(cx + (x - cx) * sk, cy + (y - cy) * sk, z));
                        }
                        rid
                    };
                    for i in 0..n {
                        let j = ((i + 1) % n) as u32;
                        let ii = i as u32;
                        if is_top {
                            tris.push([prev_ring + ii, cur_ring + ii, cur_ring + j]);
                            tris.push([prev_ring + ii, cur_ring + j, prev_ring + j]);
                        } else {
                            tris.push([prev_ring + ii, cur_ring + j, cur_ring + ii]);
                            tris.push([prev_ring + ii, prev_ring + j, cur_ring + j]);
                        }
                    }
                    prev_ring = cur_ring;
                }
            };
            build_annulus(&mut verts, &mut tris, true);
            build_annulus(&mut verts, &mut tris, false);
        } else if carve_on {
            // Polar-star watertight carved top & bottom relief caps
            let cap_rings = (subdiv + 5).clamp(5, 10);
            let build_cap = |verts: &mut Vec<Vec3>, tris: &mut Vec<[u32; 3]>, is_top: bool| {
                let s_edge = if is_top { s_top } else { s_bot };
                let z_edge = if is_top { z_top } else { z_bot };
                let outer_ring = if is_top { top_outer } else { bot_outer };
                let c_dz = eval_carve(0.0, 0.0);
                let center_idx = verts.len() as u32;
                verts.push(Vec3::new(cx, cy, if is_top { z_edge - c_dz } else { z_edge + c_dz }));

                let mut prev_ring = u32::MAX;
                for k in 1..=cap_rings {
                    let rf = k as f64 / cap_rings as f64;
                    let cur_ring = if k == cap_rings {
                        outer_ring
                    } else {
                        let rid = verts.len() as u32;
                        for &(x, y) in &pts {
                            let ang = (y - cy).atan2(x - cx);
                            let dz = eval_carve(rf, ang);
                            let z = if is_top { z_edge - dz } else { z_edge + dz };
                            verts.push(Vec3::new(
                                cx + (x - cx) * s_edge * rf,
                                cy + (y - cy) * s_edge * rf,
                                z,
                            ));
                        }
                        rid
                    };
                    if k == 1 {
                        for i in 0..n {
                            let j = ((i + 1) % n) as u32;
                            let ii = i as u32;
                            if is_top {
                                tris.push([center_idx, cur_ring + ii, cur_ring + j]);
                            } else {
                                tris.push([center_idx, cur_ring + j, cur_ring + ii]);
                            }
                        }
                    } else {
                        for i in 0..n {
                            let j = ((i + 1) % n) as u32;
                            let ii = i as u32;
                            if is_top {
                                tris.push([prev_ring + ii, cur_ring + ii, cur_ring + j]);
                                tris.push([prev_ring + ii, cur_ring + j, prev_ring + j]);
                            } else {
                                tris.push([prev_ring + ii, cur_ring + j, cur_ring + ii]);
                                tris.push([prev_ring + ii, prev_ring + j, cur_ring + j]);
                            }
                        }
                    }
                    prev_ring = cur_ring;
                }
            };
            build_cap(&mut verts, &mut tris, true);
            build_cap(&mut verts, &mut tris, false);
        } else {
            let bot_2d: Vec<(f64, f64)> = pts.iter().map(|&(x, y)| (cx + (x - cx) * s_bot, cy + (y - cy) * s_bot)).collect();
            let top_2d: Vec<(f64, f64)> = pts.iter().map(|&(x, y)| (cx + (x - cx) * s_top, cy + (y - cy) * s_top)).collect();
            for &[a, bb, c] in &ear_clip_2d(&bot_2d) {
                tris.push([bot_outer + a as u32, bot_outer + c as u32, bot_outer + bb as u32]);
            }
            for &[a, bb, c] in &ear_clip_2d(&top_2d) {
                tris.push([top_outer + a as u32, top_outer + bb as u32, top_outer + c as u32]);
            }
        }

        Self { verts, tris, is_sheet: false }
    }

    /// Flat circular sheet in XY at z = 0.
    pub fn make_disc(r: f64, segs: usize) -> Self {
        let segs = segs.max(3);
        let r = r.abs().max(1e-6);
        let mut verts = Vec::with_capacity(1 + segs);
        let mut tris = Vec::with_capacity(segs);
        verts.push(Vec3::ZERO);
        for i in 0..segs {
            let a = TAU * (i as f64) / (segs as f64);
            verts.push(Vec3::new(r * a.cos(), r * a.sin(), 0.0));
        }
        for i in 0..segs {
            let j = ((i + 1) % segs) as u32;
            tris.push([0, 1 + i as u32, 1 + j]);
        }
        Self { verts, tris, is_sheet: true }
    }
}

/// Ear-clipping triangulation for a CCW simple 2D polygon (safe with duplicate bridge vertices).
fn ear_clip_2d(pts: &[(f64, f64)]) -> Vec<[usize; 3]> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    let mut idx: Vec<usize> = (0..n).collect();
    let mut tris = Vec::with_capacity(n - 2);

    let cross2 = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| -> f64 {
        (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
    };
    let same_pt = |p: (f64, f64), q: (f64, f64)| -> bool {
        (p.0 - q.0).abs() < 1e-11 && (p.1 - q.1).abs() < 1e-11
    };
    let in_tri = |p: (f64, f64), a: (f64, f64), b: (f64, f64), c: (f64, f64)| -> bool {
        if same_pt(p, a) || same_pt(p, b) || same_pt(p, c) {
            return false;
        }
        let c1 = cross2(a, b, p);
        let c2 = cross2(b, c, p);
        let c3 = cross2(c, a, p);
        c1 >= -1e-12 && c2 >= -1e-12 && c3 >= -1e-12
    };

    let mut guard = 0usize;
    while idx.len() > 3 && guard < n * n + 64 {
        guard += 1;
        let m = idx.len();
        let mut clipped = false;
        for i in 0..m {
            let prev = idx[(i + m - 1) % m];
            let curr = idx[i];
            let next = idx[(i + 1) % m];
            let a = pts[prev];
            let b = pts[curr];
            let c = pts[next];
            if cross2(a, b, c) <= 1e-12 {
                continue;
            }
            let mut has_inside = false;
            for &other in &idx {
                if other == prev || other == curr || other == next {
                    continue;
                }
                if in_tri(pts[other], a, b, c) {
                    has_inside = true;
                    break;
                }
            }
            if !has_inside {
                tris.push([prev, curr, next]);
                idx.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            // Relaxed pass: drop zero-area duplicate spikes first
            let mut dropped = false;
            for i in 0..m {
                let prev = idx[(i + m - 1) % m];
                let curr = idx[i];
                let next = idx[(i + 1) % m];
                if cross2(pts[prev], pts[curr], pts[next]).abs() <= 1e-10 {
                    idx.remove(i);
                    dropped = true;
                    break;
                }
            }
            if !dropped {
                for i in 1..idx.len() - 1 {
                    tris.push([idx[0], idx[i], idx[i + 1]]);
                }
                return tris;
            }
        }
    }
    if idx.len() == 3 {
        tris.push([idx[0], idx[1], idx[2]]);
    }
    tris
}

pub fn signed_area_2d(pts: &[(f64, f64)]) -> f64 {
    if pts.len() < 3 {
        return 0.0;
    }
    let mut a = 0.0;
    for i in 0..pts.len() {
        let (x0, y0) = pts[i];
        let (x1, y1) = pts[(i + 1) % pts.len()];
        a += x0 * y1 - x1 * y0;
    }
    a * 0.5
}

fn clean_loop_2d(raw: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut pts: Vec<(f64, f64)> = Vec::with_capacity(raw.len());
    for &(x, y) in raw {
        if !x.is_finite() || !y.is_finite() {
            continue;
        }
        if let Some(&(px, py)) = pts.last() {
            if (x - px).hypot(y - py) < 1e-6 {
                continue;
            }
        }
        pts.push((x, y));
    }
    while pts.len() >= 2 {
        let f = pts[0];
        let l = *pts.last().unwrap();
        if (f.0 - l.0).hypot(f.1 - l.1) < 1e-6 {
            pts.pop();
        } else {
            break;
        }
    }
    pts
}

fn compute_loop_inward_miters(pts: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let n = pts.len();
    let mut miters = Vec::with_capacity(n);
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let curr = pts[i];
        let next = pts[(i + 1) % n];
        let e0 = (curr.0 - prev.0, curr.1 - prev.1);
        let e1 = (next.0 - curr.0, next.1 - curr.1);
        let l0 = e0.0.hypot(e0.1).max(1e-12);
        let l1 = e1.0.hypot(e1.1).max(1e-12);
        // Left normal for CCW loop points inward; for CW hole loop it points outward into solid!
        let n0 = (-e0.1 / l0, e0.0 / l0);
        let n1 = (-e1.1 / l1, e1.0 / l1);
        let bx = n0.0 + n1.0;
        let by = n0.1 + n1.1;
        let bl = bx.hypot(by);
        if bl < 1e-8 {
            miters.push(n0);
        } else {
            let ux = bx / bl;
            let uy = by / bl;
            let dot = (ux * n0.0 + uy * n0.1).max(0.5);
            let scale = (1.0 / dot).min(1.65);
            miters.push((ux * scale, uy * scale));
        }
    }
    miters
}

/// Eberly bridge-cut ear-clipping triangulation supporting arbitrary nested holes.
/// Returns `(combined_verts, triangles)` where `outer` occupies `0..outer.len()` and holes follow.
pub fn ear_clip_with_holes(
    outer_raw: &[(f64, f64)],
    holes_raw: &[Vec<(f64, f64)>],
) -> (Vec<(f64, f64)>, Vec<[usize; 3]>) {
    let mut outer = clean_loop_2d(outer_raw);
    if outer.len() < 3 || signed_area_2d(&outer).abs() < 1e-12 {
        return (Vec::new(), Vec::new());
    }
    if signed_area_2d(&outer) < 0.0 {
        outer.reverse();
    }

    let mut holes: Vec<Vec<(f64, f64)>> = Vec::new();
    for hr in holes_raw {
        let mut h = clean_loop_2d(hr);
        if h.len() < 3 || signed_area_2d(&h).abs() < 1e-12 {
            continue;
        }
        if signed_area_2d(&h) > 0.0 {
            h.reverse(); // Holes must be CW
        }
        holes.push(h);
    }

    if holes.is_empty() {
        let tris = ear_clip_2d(&outer);
        return (outer, tris);
    }

    // Build unified vertex list and per-hole max-X sorting
    let mut all_verts: Vec<(f64, f64)> = outer.clone();
    let mut ring: Vec<usize> = (0..outer.len()).collect();

    let mut hole_meta: Vec<(usize, usize, usize, f64)> = Vec::with_capacity(holes.len()); // (start_idx, len, max_x_local, max_x)
    for h in &holes {
        let start = all_verts.len();
        let mut best_l = 0usize;
        let mut best_x = f64::NEG_INFINITY;
        for (li, &p) in h.iter().enumerate() {
            if p.0 > best_x {
                best_x = p.0;
                best_l = li;
            }
            all_verts.push(p);
        }
        hole_meta.push((start, h.len(), best_l, best_x));
    }
    hole_meta.sort_by(|a, b| b.3.partial_cmp(&a.3).unwrap_or(std::cmp::Ordering::Equal));

    let cross2 = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| -> f64 {
        (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
    };
    let in_tri = |p: (f64, f64), a: (f64, f64), b: (f64, f64), c: (f64, f64)| -> bool {
        let c1 = cross2(a, b, p);
        let c2 = cross2(b, c, p);
        let c3 = cross2(c, a, p);
        (c1 >= -1e-12 && c2 >= -1e-12 && c3 >= -1e-12) || (c1 <= 1e-12 && c2 <= 1e-12 && c3 <= 1e-12)
    };

    for (h_start, h_len, m_local, _) in hole_meta {
        let m_idx = h_start + m_local;
        let m_pt = all_verts[m_idx];
        let rn = ring.len();

        // Cast +X ray from M to find closest intersection I on current outer ring
        let mut best_x_hit = f64::INFINITY;
        let mut hit_edge_pos = 0usize;
        let mut hit_p_pos = 0usize;
        let mut found_ray = false;

        for pos in 0..rn {
            let p0 = all_verts[ring[pos]];
            let p1 = all_verts[ring[(pos + 1) % rn]];
            // Check upward or horizontal crossing spanning m_pt.1
            if (p0.1 <= m_pt.1 && p1.1 > m_pt.1) || (p1.1 <= m_pt.1 && p0.1 > m_pt.1) {
                let t = (m_pt.1 - p0.1) / (p1.1 - p0.1);
                let ix = p0.0 + t * (p1.0 - p0.0);
                if ix >= m_pt.0 - 1e-9 && ix < best_x_hit {
                    best_x_hit = ix;
                    hit_edge_pos = pos;
                    hit_p_pos = if p0.0 >= p1.0 { pos } else { (pos + 1) % rn };
                    found_ray = true;
                }
            }
        }

        let bridge_pos = if found_ray {
            let i_pt = (best_x_hit, m_pt.1);
            let mut p_pos = hit_p_pos;
            let p_pt = all_verts[ring[p_pos]];
            // Check if any reflex vertex lies inside triangle (M, I, P)
            let mut min_slope = f64::INFINITY;
            let mut reflex_pick: Option<usize> = None;
            for pos in 0..rn {
                let v_idx = ring[pos];
                if v_idx == ring[p_pos] {
                    continue;
                }
                let v = all_verts[v_idx];
                if v.0 < m_pt.0 - 1e-9 {
                    continue;
                }
                let prev_v = all_verts[ring[(pos + rn - 1) % rn]];
                let next_v = all_verts[ring[(pos + 1) % rn]];
                if cross2(prev_v, v, next_v) < 0.0 && in_tri(v, m_pt, i_pt, p_pt) {
                    let dx = (v.0 - m_pt.0).abs().max(1e-12);
                    let ang = (v.1 - m_pt.1).abs() / dx;
                    if ang < min_slope {
                        min_slope = ang;
                        reflex_pick = Some(pos);
                    }
                }
            }
            let _ = hit_edge_pos;
            if let Some(rp) = reflex_pick {
                p_pos = rp;
            }
            p_pos
        } else {
            // Fallback: nearest ring vertex to M
            let mut best = 0usize;
            let mut bd = f64::INFINITY;
            for (pos, &vi) in ring.iter().enumerate() {
                let v = all_verts[vi];
                let d = (v.0 - m_pt.0).hypot(v.1 - m_pt.1);
                if d < bd {
                    bd = d;
                    best = pos;
                }
            }
            best
        };

        // Splice hole loop starting at bridge_pos: ... -> P -> M -> h... -> M -> P -> ...
        let mut new_ring = Vec::with_capacity(rn + h_len + 2);
        for k in 0..=bridge_pos {
            new_ring.push(ring[k]);
        }
        for k in 0..=h_len {
            new_ring.push(h_start + (m_local + k) % h_len);
        }
        new_ring.push(ring[bridge_pos]);
        for k in (bridge_pos + 1)..rn {
            new_ring.push(ring[k]);
        }
        ring = new_ring;
    }

    let ring_pts: Vec<(f64, f64)> = ring.iter().map(|&i| all_verts[i]).collect();
    let local_tris = ear_clip_2d(&ring_pts);
    let mut tris = Vec::with_capacity(local_tris.len());
    for [a, b, c] in local_tris {
        let ia = ring[a];
        let ib = ring[b];
        let ic = ring[c];
        if ia == ib || ib == ic || ic == ia {
            continue;
        }
        if cross2(all_verts[ia], all_verts[ib], all_verts[ic]).abs() > 1e-12 {
            tris.push([ia, ib, ic]);
        }
    }
    (all_verts, tris)
}

impl Mesh {
    /// Watertight sculpted 3D extrusion supporting arbitrary outer contour + internal holes,
    /// vertical profiles, round/chamfer/ogee bevels, hollow wall synthesis, and stepped carving.
    pub fn make_extrude_with_holes(
        outer_raw: &[(f64, f64)],
        holes_raw: &[Vec<(f64, f64)>],
        cfg: &ExtrudeSculptConfig,
    ) -> Self {
        let mut outer = clean_loop_2d(outer_raw);
        if outer.len() < 3 || signed_area_2d(&outer).abs() < 1e-12 {
            return Self::empty();
        }
        if signed_area_2d(&outer) < 0.0 {
            outer.reverse();
        }

        let mut holes: Vec<Vec<(f64, f64)>> = Vec::new();
        for hr in holes_raw {
            let mut h = clean_loop_2d(hr);
            if h.len() < 3 || signed_area_2d(&h).abs() < 1e-12 {
                continue;
            }
            if signed_area_2d(&h) > 0.0 {
                h.reverse();
            }
            holes.push(h);
        }

        // Synthesize hollow inner cavity if requested on a solid silhouette without holes
        if cfg.hollow && holes.is_empty() {
            let n = outer.len();
            let (mut cx, mut cy) = (0.0, 0.0);
            for &(x, y) in &outer {
                cx += x;
                cy += y;
            }
            cx /= n as f64;
            cy /= n as f64;
            let keep = (1.0 - cfg.wall_thickness.clamp(0.08, 0.55)).max(0.25);
            let mut inner: Vec<(f64, f64)> = outer
                .iter()
                .map(|&(x, y)| (cx + (x - cx) * keep, cy + (y - cy) * keep))
                .collect();
            inner.reverse(); // CW hole
            holes.push(inner);
        }

        // Estimate safe maximum bevel inset based on outer bbox
        let (mut mnx, mut mxx, mut mny, mut mxy) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        for &(x, y) in &outer {
            mnx = mnx.min(x);
            mxx = mxx.max(x);
            mny = mny.min(y);
            mxy = mxy.max(y);
        }
        let max_dim = (mxx - mnx).max(mxy - mny).max(1e-4);
        let depth = cfg.depth.abs().max(0.004);
        let hz = depth * 0.5;
        let b = cfg.bevel.abs().min(hz * 0.36).min(max_dim * 0.012);
        let b_segs = cfg.bevel_segs.clamp(1, 5);
        let carve_on = cfg.carve_pattern != "none" && !cfg.carve_pattern.is_empty() && cfg.carve_depth.abs() > 1e-4;
        let carve_dz = if carve_on { cfg.carve_depth.clamp(0.0, 0.42) * depth * 0.32 } else { 0.0 };

        // Build vertical ring specs: (inset_m, z_m) from bottom to top
        let mut specs: Vec<(f64, f64)> = Vec::new();
        let push_b = |out: &mut Vec<(f64, f64)>, is_top: bool| {
            let z0 = if is_top { hz - b } else { -hz + b };
            for s in 0..=b_segs {
                let t = s as f64 / b_segs as f64;
                let tt = if is_top { t } else { 1.0 - t };
                let (dz, di) = match cfg.bevel_style.trim().to_lowercase().as_str() {
                    "chamfer" => (tt * b, tt * b),
                    "ogee" => {
                        let ogee = tt - 0.18 * (TAU * tt).sin() / TAU;
                        let sm = tt * tt * (3.0 - 2.0 * tt);
                        (sm * b, ogee * b)
                    }
                    _ => {
                        let a = tt * PI * 0.5;
                        (a.sin() * b, (1.0 - a.cos()) * b)
                    }
                };
                out.push((di, if is_top { z0 + dz } else { z0 - dz }));
            }
        };

        let inset_m = (cfg.inset.clamp(-0.08, 0.15) * max_dim * 0.12).clamp(-max_dim * 0.015, max_dim * 0.018);
        if b > 1e-6 {
            push_b(&mut specs, false);
        } else {
            specs.push((0.0, -hz));
        }

        // Subtle middle profile shaping
        let mid_n = cfg.subdivisions.clamp(1, 4).max(if cfg.profile == "stepped" { cfg.layers.clamp(2, 4) } else { 1 });
        for k in 1..mid_n {
            let u = k as f64 / mid_n as f64;
            let z = (-hz + b) + u * (depth - 2.0 * b).max(1e-5);
            let prof_in = match cfg.profile.trim().to_lowercase().as_str() {
                "taper" => inset_m.max(max_dim * 0.008) * u,
                "flare" => inset_m.max(max_dim * 0.008) * (1.0 - u),
                "concave" => max_dim * 0.008 * (PI * u).sin(),
                "convex" => -max_dim * 0.007 * (PI * u).sin(),
                "crown" => -max_dim * 0.006 * (PI * u).sin(),
                "stepped" => {
                    let st = ((u * mid_n as f64).floor() / mid_n as f64).clamp(0.0, 1.0);
                    inset_m.max(max_dim * 0.006) * st
                }
                _ => inset_m * u,
            };
            specs.push((prof_in, z));
        }

        if b > 1e-6 {
            push_b(&mut specs, true);
        } else {
            specs.push((0.0, hz));
        }
        if carve_on && carve_dz > 1e-4 {
            // Watertight recessed geometric top terrace step (zero open boundary edges!)
            let (top_ins, top_z) = *specs.last().unwrap();
            let lip_ins = top_ins + max_dim * 0.008;
            specs.push((lip_ins, top_z));
            specs.push((lip_ins, top_z - carve_dz));
        }
        specs.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6);
        if specs.len() < 2 {
            specs.push((0.0, hz));
        }

        // Compute loop miters (left normal: inward for CCW outer, outward into solid for CW holes!)
        let outer_miters = compute_loop_inward_miters(&outer);
        let hole_miters: Vec<Vec<(f64, f64)>> = holes.iter().map(|h| compute_loop_inward_miters(h)).collect();

        // Check max safe inset on outer + holes so small logos/holes never invert
        let cap_inset = |d: f64| d.clamp(-max_dim * 0.015, max_dim * 0.016);

        let mut verts: Vec<Vec3> = Vec::new();
        let mut tris: Vec<[u32; 3]> = Vec::new();
        let nr = specs.len();

        // Outer wall rings (bottom -> top)
        let outer_base = 0u32;
        let on = outer.len();
        for &(ins, z) in &specs {
            let d = cap_inset(ins);
            for i in 0..on {
                verts.push(Vec3::new(outer[i].0 + outer_miters[i].0 * d, outer[i].1 + outer_miters[i].1 * d, z));
            }
        }
        for r in 0..(nr - 1) {
            let r0 = outer_base + (r * on) as u32;
            let r1 = outer_base + ((r + 1) * on) as u32;
            for i in 0..on {
                let j = ((i + 1) % on) as u32;
                let ii = i as u32;
                tris.push([r0 + ii, r0 + j, r1 + j]);
                tris.push([r0 + ii, r1 + j, r1 + ii]);
            }
        }

        // Hole wall rings (bottom -> top; CW hole order naturally yields inward-facing cavity walls!)
        let mut hole_bases: Vec<u32> = Vec::with_capacity(holes.len());
        for (hi, h) in holes.iter().enumerate() {
            let h_base = verts.len() as u32;
            hole_bases.push(h_base);
            let hn = h.len();
            let hm = &hole_miters[hi];
            for &(ins, z) in &specs {
                let d = cap_inset(ins);
                for i in 0..hn {
                    verts.push(Vec3::new(h[i].0 + hm[i].0 * d, h[i].1 + hm[i].1 * d, z));
                }
            }
            for r in 0..(nr - 1) {
                let r0 = h_base + (r * hn) as u32;
                let r1 = h_base + ((r + 1) * hn) as u32;
                for i in 0..hn {
                    let j = ((i + 1) % hn) as u32;
                    let ii = i as u32;
                    tris.push([r0 + ii, r0 + j, r1 + j]);
                    tris.push([r0 + ii, r1 + j, r1 + ii]);
                }
            }
        }

        // Top & bottom cap rings mapped 1:1 to exact top/bottom wall vertex indices!
        let top_d = cap_inset(specs[nr - 1].0);
        let bot_d = cap_inset(specs[0].0);
        let top_outer_2d: Vec<(f64, f64)> = (0..on)
            .map(|i| (outer[i].0 + outer_miters[i].0 * top_d, outer[i].1 + outer_miters[i].1 * top_d))
            .collect();
        let top_holes_2d: Vec<Vec<(f64, f64)>> = holes
            .iter()
            .enumerate()
            .map(|(hi, h)| {
                (0..h.len())
                    .map(|i| (h[i].0 + hole_miters[hi][i].0 * top_d, h[i].1 + hole_miters[hi][i].1 * top_d))
                    .collect()
            })
            .collect();
        let bot_outer_2d: Vec<(f64, f64)> = (0..on)
            .map(|i| (outer[i].0 + outer_miters[i].0 * bot_d, outer[i].1 + outer_miters[i].1 * bot_d))
            .collect();
        let bot_holes_2d: Vec<Vec<(f64, f64)>> = holes
            .iter()
            .enumerate()
            .map(|(hi, h)| {
                (0..h.len())
                    .map(|i| (h[i].0 + hole_miters[hi][i].0 * bot_d, h[i].1 + hole_miters[hi][i].1 * bot_d))
                    .collect()
            })
            .collect();

        // Build lookup from combined ear_clip_with_holes vertex index -> mesh vert index
        let build_map = |is_top: bool| -> Vec<u32> {
            let mut m = Vec::with_capacity(on + holes.iter().map(|h| h.len()).sum::<usize>());
            let ro = if is_top { ((nr - 1) * on) as u32 } else { 0 };
            for i in 0..on {
                m.push(outer_base + ro + i as u32);
            }
            for (hi, h) in holes.iter().enumerate() {
                let rh = if is_top { ((nr - 1) * h.len()) as u32 } else { 0 };
                for i in 0..h.len() {
                    m.push(hole_bases[hi] + rh + i as u32);
                }
            }
            m
        };

        let (_, top_tris) = ear_clip_with_holes(&top_outer_2d, &top_holes_2d);
        let top_map = build_map(true);
        for [a, bb, c] in top_tris {
            if a < top_map.len() && bb < top_map.len() && c < top_map.len() {
                tris.push([top_map[a], top_map[bb], top_map[c]]);
            }
        }

        let (_, bot_tris) = ear_clip_with_holes(&bot_outer_2d, &bot_holes_2d);
        let bot_map = build_map(false);
        for [a, bb, c] in bot_tris {
            if a < bot_map.len() && bb < bot_map.len() && c < bot_map.len() {
                tris.push([bot_map[a], bot_map[c], bot_map[bb]]);
            }
        }

        Self { verts, tris, is_sheet: false }
    }
}
