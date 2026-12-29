use std::collections::HashMap;
use crate::json::Json;
use crate::math::{Aabb, Vec3};
use crate::mesh::Mesh;
use crate::scene::{Part, Scene};

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    pub fn as_str(&self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: &'static str,
    pub parts: Vec<String>,
    pub message: String,
    pub suggestion: String,
}

#[derive(Debug, Clone)]
pub struct PartReport {
    pub name: String,
    pub vertices: usize,
    pub triangles: usize,
    pub is_sheet: bool,
    pub is_watertight: bool,
    pub boundary_edges: usize,
    pub non_manifold_edges: usize,
    pub degenerate_triangles: usize,
    pub signed_volume: f64,
    pub surface_area: f64,
    pub aabb: Aabb,
}

#[derive(Debug, Clone)]
pub struct CheckReport {
    pub ok: bool,
    pub parts: Vec<PartReport>,
    pub diagnostics: Vec<Diagnostic>,
    pub total_triangles: usize,
    pub scene_aabb: Aabb,
}

pub fn check_scene(scene: &Scene) -> CheckReport {
    let mut part_reports = Vec::with_capacity(scene.parts.len());
    let mut diagnostics = Vec::new();
    let mut total_triangles = 0usize;
    let mut scene_aabb = Aabb::EMPTY;

    if scene.parts.is_empty() {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "empty_scene",
            parts: vec![],
            message: "Scene has no geometry parts.".into(),
            suggestion: "Add at least one `part name = box(...)` or primitive expression.".into(),
        });
    }

    // 1. Per-part topological checks
    for part in &scene.parts {
        let rep = inspect_part(part, &mut diagnostics);
        total_triangles += rep.triangles;
        if !rep.aabb.is_empty() {
            scene_aabb.expand_aabb(&rep.aabb);
        }
        part_reports.push(rep);
    }

    // 2. Inter-part spatial checks: almost touching (near-miss) & overlapping
    let near_touch_max = 0.008; // 8 mm hairline gap threshold
    let near_touch_min = 1e-4;  // 0.1 mm (closer than this is touching)

    for i in 0..scene.parts.len() {
        let pi = &scene.parts[i];
        let bi = &part_reports[i].aabb;
        if pi.mesh.is_empty() || pi.mesh.is_sheet {
            continue;
        }
        for j in (i + 1)..scene.parts.len() {
            let pj = &scene.parts[j];
            let bj = &part_reports[j].aabb;
            if pj.mesh.is_empty() || pj.mesh.is_sheet {
                continue;
            }
            let aabb_dist = bi.distance_to(bj);
            if aabb_dist > near_touch_max {
                continue;
            }

            if bi.intersects(bj) {
                // Check actual triangle-triangle intersection vs close clearance
                let (intersects, min_dist) = mesh_pair_relation(&pi.mesh, &pj.mesh, near_touch_max);
                if intersects {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Warning,
                        code: "parts_overlap",
                        parts: vec![pi.name.clone(), pj.name.clone()],
                        message: format!(
                            "Parts '{}' and '{}' intersect/overlap in space.",
                            pi.name, pj.name
                        ),
                        suggestion: format!(
                            "If they are meant to be one solid, combine with `union`; if one should cut the other, use `| cut(...)`; otherwise move them apart."
                        ),
                    });
                } else if min_dist > near_touch_min && min_dist <= near_touch_max {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Warning,
                        code: "parts_near_touch",
                        parts: vec![pi.name.clone(), pj.name.clone()],
                        message: format!(
                            "Parts '{}' and '{}' almost touch (gap: {:.4} m / {:.2} mm).",
                            pi.name,
                            pj.name,
                            min_dist,
                            min_dist * 1000.0
                        ),
                        suggestion: format!(
                            "Move '{}' or '{}' by {:.4} m to make exact contact, or overlap slightly and use `| union(...)`.",
                            pi.name, pj.name, min_dist
                        ),
                    });
                }
            } else {
                // AABBs are within near_touch_max but don't overlap
                let (_, min_dist) = mesh_pair_relation(&pi.mesh, &pj.mesh, near_touch_max);
                if min_dist > near_touch_min && min_dist <= near_touch_max {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Warning,
                        code: "parts_near_touch",
                        parts: vec![pi.name.clone(), pj.name.clone()],
                        message: format!(
                            "Parts '{}' and '{}' almost touch (gap: {:.4} m / {:.2} mm).",
                            pi.name,
                            pj.name,
                            min_dist,
                            min_dist * 1000.0
                        ),
                        suggestion: format!(
                            "Close the {:.2} mm gap by adjusting `move(...)` / `ground()`, or overlap slightly and `union`.",
                            min_dist * 1000.0
                        ),
                    });
                }
            }
        }
    }

    // 3. Floating-above-ground check
    // Detect if there's a ground plane/sheet at some z (typically z = 0)
    let ground_z = scene
        .parts
        .iter()
        .filter(|p| p.mesh.is_sheet && !p.mesh.is_empty())
        .map(|p| p.mesh.aabb().max.z)
        .next()
        .unwrap_or(0.0);

    for (i, part) in scene.parts.iter().enumerate() {
        if part.mesh.is_sheet || part.mesh.is_empty() {
            continue;
        }
        let bi = &part_reports[i].aabb;
        let dz = bi.min.z - ground_z;
        if dz > 0.0005 && dz < 0.025 {
            // Check if supported by another part directly beneath its XY footprint
            let supported = scene.parts.iter().enumerate().any(|(j, other)| {
                if i == j || other.mesh.is_empty() || other.mesh.is_sheet {
                    return false;
                }
                let bj = &part_reports[j].aabb;
                let xy_overlap = bi.min.x <= bj.max.x
                    && bi.max.x >= bj.min.x
                    && bi.min.y <= bj.max.y
                    && bi.max.y >= bj.min.y;
                xy_overlap && (bi.min.z - bj.max.z).abs() < 0.002
            });
            if !supported {
                diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    code: "part_floating",
                    parts: vec![part.name.clone()],
                    message: format!(
                        "Part '{}' hovers {:.4} m ({:.2} mm) above z={:.3} with no support underneath.",
                        part.name,
                        dz,
                        dz * 1000.0,
                        ground_z
                    ),
                    suggestion: format!(
                        "Add `| ground()` (or `| align_z({:.3})`) to rest '{}' flush on the surface.",
                        ground_z, part.name
                    ),
                });
            }
        }
    }

    // 4. Lighting & Camera checks
    let has_emissive = scene
        .parts
        .iter()
        .any(|p| p.material.emission.max_component() > 1e-3);
    if scene.lights.is_empty() && scene.env.is_dark() && !has_emissive {
        diagnostics.push(Diagnostic {
            severity: Severity::Warning,
            code: "no_lighting",
            parts: vec![],
            message: "Scene has no lights, no emissive materials, and a dark environment; render will be black.".into(),
            suggestion: "Add `env studio()`, `env sky()`, or a `light area(...)` / `light point(...)`.".into(),
        });
    }

    let cam = scene.active_camera(None);
    for (i, part) in scene.parts.iter().enumerate() {
        if part.mesh.is_sheet || !part_reports[i].is_watertight || part.mesh.is_empty() {
            continue;
        }
        let b = &part_reports[i].aabb;
        if cam.pos.x >= b.min.x
            && cam.pos.x <= b.max.x
            && cam.pos.y >= b.min.y
            && cam.pos.y <= b.max.y
            && cam.pos.z >= b.min.z
            && cam.pos.z <= b.max.z
            && point_inside_mesh(cam.pos, &part.mesh)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "camera_inside_solid",
                parts: vec![part.name.clone()],
                message: format!(
                    "Camera '{}' at [{:.3}, {:.3}, {:.3}] is inside solid part '{}'.",
                    cam.name, cam.pos.x, cam.pos.y, cam.pos.z, part.name
                ),
                suggestion: "Move the camera outside the geometry.".into(),
            });
        }
    }

    // Check if any solid is in front of camera
    if !scene.parts.is_empty() {
        let (_, _, fwd) = cam.basis();
        let any_in_front = part_reports.iter().any(|r| {
            !r.aabb.is_empty() && (r.aabb.center() - cam.pos).dot(fwd) > 0.0
        });
        if !any_in_front {
            diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                code: "camera_facing_away",
                parts: vec![],
                message: format!("Camera '{}' appears to be facing away from all scene parts.", cam.name),
                suggestion: "Point `camera(pos=..., target=...)` toward the scene center.".into(),
            });
        }
    }

    let has_errors = diagnostics.iter().any(|d| d.severity == Severity::Error);
    CheckReport {
        ok: !has_errors,
        parts: part_reports,
        diagnostics,
        total_triangles,
        scene_aabb,
    }
}

fn inspect_part(part: &Part, diagnostics: &mut Vec<Diagnostic>) -> PartReport {
    let mesh = &part.mesh;
    let aabb = mesh.aabb();

    if mesh.tris.is_empty() {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "empty_part",
            parts: vec![part.name.clone()],
            message: format!("Part '{}' has 0 triangles (possibly erased by a boolean cut).", part.name),
            suggestion: "Check boolean `cut`/`intersect` operands and positioning.".into(),
        });
        return PartReport {
            name: part.name.clone(),
            vertices: mesh.verts.len(),
            triangles: 0,
            is_sheet: mesh.is_sheet,
            is_watertight: false,
            boundary_edges: 0,
            non_manifold_edges: 0,
            degenerate_triangles: 0,
            signed_volume: 0.0,
            surface_area: 0.0,
            aabb,
        };
    }

    // Count directed edges and undirected edges
    let mut undirected: HashMap<(u32, u32), usize> = HashMap::new();
    let mut directed: HashMap<(u32, u32), usize> = HashMap::new();
    let mut degenerate_triangles = 0usize;

    for &[a, b, c] in &mesh.tris {
        let va = mesh.verts[a as usize];
        let vb = mesh.verts[b as usize];
        let vc = mesh.verts[c as usize];
        // Use the same normal test as CSG planes and welding. A small cut
        // can leave valid faces with much less area than the surrounding ones.
        if (vb - va).cross(vc - va).try_normalize().is_none() {
            degenerate_triangles += 1;
        }
        for (u, v) in [(a, b), (b, c), (c, a)] {
            *directed.entry((u, v)).or_insert(0) += 1;
            let key = if u < v { (u, v) } else { (v, u) };
            *undirected.entry(key).or_insert(0) += 1;
        }
    }

    let mut boundary_edges = 0usize;
    let mut non_manifold_edges = 0usize;
    let mut sample_boundary_pos = None;
    let mut inconsistent_winding = 0usize;

    for (&(u, v), &cnt) in &undirected {
        if cnt == 1 {
            boundary_edges += 1;
            if sample_boundary_pos.is_none() {
                sample_boundary_pos = Some((mesh.verts[u as usize] + mesh.verts[v as usize]) * 0.5);
            }
        } else if cnt > 2 {
            non_manifold_edges += 1;
        } else {
            // cnt == 2: check opposite winding
            let fwd = directed.get(&(u, v)).copied().unwrap_or(0);
            let rev = directed.get(&(v, u)).copied().unwrap_or(0);
            if fwd != 1 || rev != 1 {
                inconsistent_winding += 1;
            }
        }
    }

    let is_watertight = !mesh.is_sheet && boundary_edges == 0 && non_manifold_edges == 0 && inconsistent_winding == 0;
    let signed_volume = mesh.signed_volume();
    let surface_area = mesh.surface_area();

    if !mesh.is_sheet {
        if boundary_edges > 0 {
            let loc = sample_boundary_pos
                .map(|p| format!(" (e.g. near [{:.3}, {:.3}, {:.3}])", p.x, p.y, p.z))
                .unwrap_or_default();
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "not_watertight",
                parts: vec![part.name.clone()],
                message: format!(
                    "Part '{}' is not closed/watertight: {} open boundary edge(s){}.",
                    part.name, boundary_edges, loc
                ),
                suggestion: "Close all faces (e.g. cap open ends or use solid primitives) before 3D printing or CSG.".into(),
            });
        }
        if non_manifold_edges > 0 {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "non_manifold",
                parts: vec![part.name.clone()],
                message: format!(
                    "Part '{}' has {} non-manifold edge(s) shared by >2 triangles.",
                    part.name, non_manifold_edges
                ),
                suggestion: "Avoid coplanar touching faces in CSG; oversize cutters slightly (e.g. +0.002 m).".into(),
            });
        }
        if inconsistent_winding > 0 {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "inconsistent_winding",
                parts: vec![part.name.clone()],
                message: format!(
                    "Part '{}' has {} edge(s) with mismatched triangle winding.",
                    part.name, inconsistent_winding
                ),
                suggestion: "Ensure all face indices are wound counter-clockwise when viewed from outside.".into(),
            });
        }
        if is_watertight && signed_volume < -1e-9 {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "inverted_normals",
                parts: vec![part.name.clone()],
                message: format!(
                    "Part '{}' has inverted (inside-out) normals (signed volume: {:.6} m^3).",
                    part.name, signed_volume
                ),
                suggestion: format!("Add `| flip()` to '{}' to invert normals outward.", part.name),
            });
        }
    }

    if degenerate_triangles > 0 {
        diagnostics.push(Diagnostic {
            severity: Severity::Warning,
            code: "degenerate_triangles",
            parts: vec![part.name.clone()],
            message: format!(
                "Part '{}' contains {} zero-area degenerate triangle(s).",
                part.name, degenerate_triangles
            ),
            suggestion: "Check for duplicate vertices or zero-thickness dimensions.".into(),
        });
    }

    PartReport {
        name: part.name.clone(),
        vertices: mesh.verts.len(),
        triangles: mesh.tris.len(),
        is_sheet: mesh.is_sheet,
        is_watertight,
        boundary_edges,
        non_manifold_edges,
        degenerate_triangles,
        signed_volume,
        surface_area,
        aabb,
    }
}

/// Returns (intersects, approx_min_distance) between two meshes when their AABBs are close.
fn mesh_pair_relation(a: &Mesh, b: &Mesh, max_dist: f64) -> (bool, f64) {
    let ba = a.aabb();
    let bb = b.aabb();
    let pad = Vec3::splat(max_dist);
    let zone = Aabb::new(ba.min.max(bb.min) - pad, ba.max.min(bb.max) + pad);

    let tris_a: Vec<[Vec3; 3]> = a
        .tris
        .iter()
        .map(|&[i, j, k]| [a.verts[i as usize], a.verts[j as usize], a.verts[k as usize]])
        .filter(|t| tri_aabb(t).intersects(&zone))
        .collect();
    let tris_b: Vec<[Vec3; 3]> = b
        .tris
        .iter()
        .map(|&[i, j, k]| [b.verts[i as usize], b.verts[j as usize], b.verts[k as usize]])
        .filter(|t| tri_aabb(t).intersects(&zone))
        .collect();

    if tris_a.is_empty() || tris_b.is_empty() {
        return (false, f64::INFINITY);
    }

    // Cap O(N*M) worst case by striding only on huge meshes (>1500 zone tris)
    let step_a = (tris_a.len() / 600).max(1);
    let step_b = (tris_b.len() / 600).max(1);

    let mut min_dist_sq = f64::INFINITY;
    let max_d_sq = max_dist * max_dist;

    for ia in (0..tris_a.len()).step_by(step_a) {
        let ta = tris_a[ia];
        let aba = tri_aabb(&ta);
        for ib in (0..tris_b.len()).step_by(step_b) {
            let tb = tris_b[ib];
            let abb = tri_aabb(&tb);
            let bd = aba.distance_to(&abb);
            if bd * bd >= min_dist_sq.min(max_d_sq * 1.1) {
                continue;
            }
            if aba.intersects(&abb) && tri_tri_intersect(ta, tb) {
                return (true, 0.0);
            }
            // Vertex-to-triangle distance in both directions
            for &p in &ta {
                let d2 = point_tri_dist_sq(p, tb[0], tb[1], tb[2]);
                if d2 < min_dist_sq {
                    min_dist_sq = d2;
                }
            }
            for &p in &tb {
                let d2 = point_tri_dist_sq(p, ta[0], ta[1], ta[2]);
                if d2 < min_dist_sq {
                    min_dist_sq = d2;
                }
            }
        }
    }

    // Also detect complete containment (one solid strictly inside the other with no crossing edges)
    if ba.intersects(&bb) {
        if let Some(&v) = a.verts.first() {
            if point_inside_mesh(v, b) {
                return (true, 0.0);
            }
        }
        if let Some(&v) = b.verts.first() {
            if point_inside_mesh(v, a) {
                return (true, 0.0);
            }
        }
    }

    (false, min_dist_sq.sqrt())
}

fn tri_aabb(t: &[Vec3; 3]) -> Aabb {
    Aabb::new(t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]))
}

/// Strict triangle-triangle intersection test (ignores grazing boundary contact < 1e-4).
fn tri_tri_intersect(a: [Vec3; 3], b: [Vec3; 3]) -> bool {
    let seg_hits_tri = |p0: Vec3, p1: Vec3, t: [Vec3; 3]| -> bool {
        let d = p1 - p0;
        let e1 = t[1] - t[0];
        let e2 = t[2] - t[0];
        let h = d.cross(e2);
        let det = e1.dot(h);
        if det.abs() < 1e-12 {
            return false;
        }
        let inv = 1.0 / det;
        let s = p0 - t[0];
        let u = inv * s.dot(h);
        if u <= 1e-4 || u >= 1.0 - 1e-4 {
            return false;
        }
        let q = s.cross(e1);
        let v = inv * d.dot(q);
        if v <= 1e-4 || u + v >= 1.0 - 1e-4 {
            return false;
        }
        let hit_t = inv * e2.dot(q);
        hit_t > 1e-4 && hit_t < 1.0 - 1e-4
    };

    for i in 0..3 {
        if seg_hits_tri(a[i], a[(i + 1) % 3], b) || seg_hits_tri(b[i], b[(i + 1) % 3], a) {
            return true;
        }
    }
    false
}

/// Closest squared distance from point `p` to triangle `(a, b, c)` (Ericson).
fn point_tri_dist_sq(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> f64 {
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return (p - a).len_sq();
    }
    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return (p - b).len_sq();
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return (p - (a + ab * v)).len_sq();
    }
    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return (p - c).len_sq();
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return (p - (a + ac * w)).len_sq();
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return (p - (b + (c - b) * w)).len_sq();
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    let closest = a + ab * v + ac * w;
    (p - closest).len_sq()
}

/// Ray-parity inside test for a closed mesh.
fn point_inside_mesh(p: Vec3, mesh: &Mesh) -> bool {
    // Irrational-ish direction to avoid hitting vertices/edges
    let dir = Vec3::new(0.73123, 0.51917, 0.44239).normalize();
    let mut hits = 0usize;
    for &[ia, ib, ic] in &mesh.tris {
        let a = mesh.verts[ia as usize];
        let b = mesh.verts[ib as usize];
        let c = mesh.verts[ic as usize];
        let e1 = b - a;
        let e2 = c - a;
        let h = dir.cross(e2);
        let det = e1.dot(h);
        if det.abs() < 1e-12 {
            continue;
        }
        let inv = 1.0 / det;
        let s = p - a;
        let u = inv * s.dot(h);
        if !(0.0..=1.0).contains(&u) {
            continue;
        }
        let q = s.cross(e1);
        let v = inv * dir.dot(q);
        if v < 0.0 || u + v > 1.0 {
            continue;
        }
        let t = inv * e2.dot(q);
        if t > 1e-6 {
            hits += 1;
        }
    }
    hits % 2 == 1
}

impl CheckReport {
    pub fn to_json(&self) -> Json {
        let mut root = Json::obj();
        root.insert("ok", self.ok.into());
        root.insert("part_count", self.parts.len().into());
        root.insert("total_triangles", self.total_triangles.into());
        if !self.scene_aabb.is_empty() {
            let mut bb = Json::obj();
            bb.insert("min", vec3_json(self.scene_aabb.min));
            bb.insert("max", vec3_json(self.scene_aabb.max));
            bb.insert("size", vec3_json(self.scene_aabb.size()));
            root.insert("scene_bounds", bb);
        }

        let parts_arr: Vec<Json> = self
            .parts
            .iter()
            .map(|p| {
                let mut o = Json::obj();
                o.insert("name", p.name.clone().into());
                o.insert("vertices", p.vertices.into());
                o.insert("triangles", p.triangles.into());
                o.insert("is_sheet", p.is_sheet.into());
                o.insert("is_watertight", p.is_watertight.into());
                o.insert("boundary_edges", p.boundary_edges.into());
                o.insert("non_manifold_edges", p.non_manifold_edges.into());
                o.insert("degenerate_triangles", p.degenerate_triangles.into());
                o.insert("volume_m3", p.signed_volume.into());
                o.insert("surface_area_m2", p.surface_area.into());
                if !p.aabb.is_empty() {
                    let mut b = Json::obj();
                    b.insert("min", vec3_json(p.aabb.min));
                    b.insert("max", vec3_json(p.aabb.max));
                    b.insert("size", vec3_json(p.aabb.size()));
                    b.insert("center", vec3_json(p.aabb.center()));
                    o.insert("bounds", b);
                }
                o
            })
            .collect();
        root.insert("parts", Json::arr(parts_arr));

        let diags_arr: Vec<Json> = self
            .diagnostics
            .iter()
            .map(|d| {
                let mut o = Json::obj();
                o.insert("severity", d.severity.as_str().into());
                o.insert("code", d.code.into());
                o.insert(
                    "parts",
                    Json::arr(d.parts.iter().map(|s| s.clone().into()).collect()),
                );
                o.insert("message", d.message.clone().into());
                o.insert("suggestion", d.suggestion.clone().into());
                o
            })
            .collect();
        root.insert("diagnostics", Json::arr(diags_arr));
        root
    }

    pub fn format_human(&self) -> String {
        let mut s = String::new();
        let status = if self.ok { "PASS" } else { "FAIL" };
        s.push_str(&format!(
            "Check: {} ({} parts, {} triangles)\n",
            status,
            self.parts.len(),
            self.total_triangles
        ));
        for p in &self.parts {
            let wt = if p.is_sheet {
                "sheet"
            } else if p.is_watertight {
                "watertight"
            } else {
                "OPEN/INVALID"
            };
            let sz = p.aabb.size();
            s.push_str(&format!(
                "  - {:<18} {:>6} tris | {:<12} | size [{:.3}, {:.3}, {:.3}] m | vol {:.6} m^3\n",
                p.name, p.triangles, wt, sz.x, sz.y, sz.z, p.signed_volume
            ));
        }
        if self.diagnostics.is_empty() {
            s.push_str("No issues found.\n");
        } else {
            s.push_str(&format!("\nDiagnostics ({}):\n", self.diagnostics.len()));
            for d in &self.diagnostics {
                s.push_str(&format!(
                    "  [{}] {}: {}\n    -> {}\n",
                    d.severity.as_str().to_uppercase(),
                    d.code,
                    d.message,
                    d.suggestion
                ));
            }
        }
        s
    }
}

fn vec3_json(v: Vec3) -> Json {
    Json::arr(vec![v.x.into(), v.y.into(), v.z.into()])
}
