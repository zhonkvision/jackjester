use std::collections::HashMap;
use crate::math::{Aabb, Vec3};
use crate::mesh::Mesh;

const PLANE_EPS: f64 = 1e-6;

#[derive(Debug, Clone, Copy)]
struct Plane {
    normal: Vec3,
    w: f64,
}

impl Plane {
    fn from_points(a: Vec3, b: Vec3, c: Vec3) -> Option<Self> {
        let n = (b - a).cross(c - a).try_normalize()?;
        Some(Self {
            normal: n,
            w: n.dot(a),
        })
    }

    fn flip(&mut self) {
        self.normal = -self.normal;
        self.w = -self.w;
    }

    #[inline]
    fn dist(&self, p: Vec3) -> f64 {
        self.normal.dot(p) - self.w
    }
}

#[derive(Debug, Clone)]
struct Poly {
    verts: Vec<Vec3>,
    plane: Plane,
}

impl Poly {
    fn flip(&mut self) {
        self.verts.reverse();
        self.plane.flip();
    }

    fn from_tri(a: Vec3, b: Vec3, c: Vec3) -> Option<Self> {
        let plane = Plane::from_points(a, b, c)?;
        Some(Self {
            verts: vec![a, b, c],
            plane,
        })
    }

    fn aabb(&self) -> Aabb {
        let mut b = Aabb::EMPTY;
        for &v in &self.verts {
            b.expand_point(v);
        }
        b
    }
}

const COPLANAR: u8 = 0;
const FRONT: u8 = 1;
const BACK: u8 = 2;
const SPANNING: u8 = 3;

#[inline]
fn classify_poly(plane: &Plane, poly: &Poly) -> u8 {
    let mut pt = 0u8;
    for &v in &poly.verts {
        let t = plane.dist(v);
        let c = if t < -PLANE_EPS {
            BACK
        } else if t > PLANE_EPS {
            FRONT
        } else {
            COPLANAR
        };
        pt |= c;
    }
    pt
}

fn split_polygon(
    plane: &Plane,
    poly: Poly,
    coplanar_out: Option<&mut Vec<Poly>>,
    keep_coplanar_front: bool,
    front: &mut Vec<Poly>,
    back: &mut Vec<Poly>,
) {
    let mut types = Vec::with_capacity(poly.verts.len());
    let mut poly_type = 0u8;
    for &v in &poly.verts {
        let d = plane.dist(v);
        let t = if d < -PLANE_EPS {
            BACK
        } else if d > PLANE_EPS {
            FRONT
        } else {
            COPLANAR
        };
        poly_type |= t;
        types.push(t);
    }

    match poly_type {
        COPLANAR => {
            if let Some(c) = coplanar_out {
                c.push(poly);
            } else if plane.normal.dot(poly.plane.normal) > 0.0 {
                if keep_coplanar_front {
                    front.push(poly);
                } else {
                    back.push(poly);
                }
            } else {
                back.push(poly);
            }
        }
        FRONT => front.push(poly),
        BACK => back.push(poly),
        _ => {
            let mut f = Vec::new();
            let mut b = Vec::new();
            let n = poly.verts.len();
            for i in 0..n {
                let j = (i + 1) % n;
                let ti = types[i];
                let tj = types[j];
                let vi = poly.verts[i];
                let vj = poly.verts[j];
                if ti != BACK {
                    f.push(vi);
                }
                if ti != FRONT {
                    b.push(vi);
                }
                if (ti | tj) == SPANNING {
                    let denom = plane.normal.dot(vj - vi);
                    if denom.abs() > 1e-15 {
                        let t = ((plane.w - plane.normal.dot(vi)) / denom).clamp(0.0, 1.0);
                        let v = vi.lerp(vj, t);
                        f.push(v);
                        b.push(v);
                    }
                }
            }
            if f.len() >= 3 {
                front.push(Poly {
                    verts: f,
                    plane: poly.plane,
                });
            }
            if b.len() >= 3 {
                back.push(Poly {
                    verts: b,
                    plane: poly.plane,
                });
            }
        }
    }
}

struct Node {
    plane: Option<Plane>,
    front: Option<Box<Node>>,
    back: Option<Box<Node>>,
    polygons: Vec<Poly>,
}

impl Node {
    fn new(polygons: Vec<Poly>) -> Self {
        let mut node = Self {
            plane: None,
            front: None,
            back: None,
            polygons: Vec::new(),
        };
        if !polygons.is_empty() {
            node.build(polygons);
        }
        node
    }

    fn invert(&mut self) {
        for p in &mut self.polygons {
            p.flip();
        }
        if let Some(ref mut pl) = self.plane {
            pl.flip();
        }
        if let Some(ref mut f) = self.front {
            f.invert();
        }
        if let Some(ref mut b) = self.back {
            b.invert();
        }
        std::mem::swap(&mut self.front, &mut self.back);
    }

    fn clip_polygons(&self, polygons: Vec<Poly>, keep_coplanar_front: bool) -> Vec<Poly> {
        let Some(plane) = self.plane else {
            return polygons;
        };
        let mut front = Vec::new();
        let mut back = Vec::new();
        for p in polygons {
            split_polygon(&plane, p, None, keep_coplanar_front, &mut front, &mut back);
        }
        if let Some(ref f) = self.front {
            front = f.clip_polygons(front, keep_coplanar_front);
        }
        if let Some(ref b) = self.back {
            back = b.clip_polygons(back, keep_coplanar_front);
        } else {
            back.clear();
        }
        front.extend(back);
        front
    }

    fn build(&mut self, polygons: Vec<Poly>) {
        if polygons.is_empty() {
            return;
        }
        if self.plane.is_none() {
            // Pick a well-balanced splitting plane from up to 16 sampled candidates
            let n = polygons.len();
            let best_idx = if n <= 4 {
                0
            } else {
                let sample_count = n.min(16);
                let step = (n / sample_count).max(1);
                let mut best = 0usize;
                let mut best_score = usize::MAX;
                let mut idx = 0;
                while idx < n {
                    let cand = &polygons[idx].plane;
                    let mut nf = 0usize;
                    let mut nb = 0usize;
                    let mut ns = 0usize;
                    // Evaluate on up to 64 sampled polygons
                    let eval_step = (n / 64).max(1);
                    let mut j = 0;
                    while j < n {
                        match classify_poly(cand, &polygons[j]) {
                            FRONT => nf += 1,
                            BACK => nb += 1,
                            SPANNING => ns += 1,
                            _ => {}
                        }
                        j += eval_step;
                    }
                    let score = nf.abs_diff(nb) + 3 * ns;
                    if score < best_score {
                        best_score = score;
                        best = idx;
                        if score == 0 {
                            break;
                        }
                    }
                    idx += step;
                }
                best
            };
            self.plane = Some(polygons[best_idx].plane);
        }

        let plane = self.plane.unwrap();
        let mut front = Vec::new();
        let mut back = Vec::new();
        for p in polygons {
            split_polygon(
                &plane,
                p,
                Some(&mut self.polygons),
                true,
                &mut front,
                &mut back,
            );
        }
        if !front.is_empty() {
            if let Some(ref mut f) = self.front {
                f.build(front);
            } else {
                self.front = Some(Box::new(Node::new(front)));
            }
        }
        if !back.is_empty() {
            if let Some(ref mut b) = self.back {
                b.build(back);
            } else {
                self.back = Some(Box::new(Node::new(back)));
            }
        }
    }
}

fn mesh_to_polys(mesh: &Mesh) -> Vec<Poly> {
    let mut polys = Vec::with_capacity(mesh.tris.len());
    for &[ia, ib, ic] in &mesh.tris {
        let a = mesh.verts[ia as usize];
        let b = mesh.verts[ib as usize];
        let c = mesh.verts[ic as usize];
        if let Some(p) = Poly::from_tri(a, b, c) {
            polys.push(p);
        }
    }
    polys
}

fn polys_to_mesh(polys: Vec<Poly>) -> Mesh {
    let mut verts = Vec::new();
    let mut tris = Vec::new();
    for p in polys {
        if p.verts.len() < 3 {
            continue;
        }
        // Remove consecutive near-duplicate vertices in polygon
        let mut clean: Vec<Vec3> = Vec::with_capacity(p.verts.len());
        for &v in &p.verts {
            if let Some(&last) = clean.last() {
                if (v - last).len_sq() < 1e-12 {
                    continue;
                }
            }
            clean.push(v);
        }
        if clean.len() >= 2 && (clean[0] - *clean.last().unwrap()).len_sq() < 1e-12 {
            clean.pop();
        }
        if clean.len() < 3 {
            continue;
        }
        let base = verts.len() as u32;
        verts.extend_from_slice(&clean);
        for i in 1..(clean.len() - 1) {
            tris.push([base, base + i as u32, base + (i + 1) as u32]);
        }
    }
    let mut m = Mesh {
        verts,
        tris,
        is_sheet: false,
    };
    m.weld(5e-7);
    drop_needle_tris(&mut m, 2e-7);
    remove_duplicate_and_canceling_tris(&mut m);
    resolve_t_junctions(&mut m);
    drop_needle_tris(&mut m, 2e-7);
    m.weld(5e-7);
    remove_duplicate_and_canceling_tris(&mut m);
    m
}

/// Remove flat collinear needle triangles (altitude < `min_height`).
/// Their opposite vertex lies on their longest edge, so dropping them lets `resolve_t_junctions`
/// cleanly stitch the adjacent non-degenerate triangles without folds or non-manifold edges.
fn drop_needle_tris(mesh: &mut Mesh, min_height: f64) {
    mesh.tris.retain(|&[ia, ib, ic]| {
        let a = mesh.verts[ia as usize];
        let b = mesh.verts[ib as usize];
        let c = mesh.verts[ic as usize];
        let max_e2 = (b - a).len_sq().max((c - b).len_sq()).max((a - c).len_sq());
        if max_e2 < 1e-16 {
            return false;
        }
        let area2_sq = (b - a).cross(c - a).len_sq();
        // altitude^2 = area2_sq / max_e2
        area2_sq > min_height * min_height * max_e2
    });
}

/// Remove duplicate triangles and oppositely-wound zero-volume canceling pairs.
fn remove_duplicate_and_canceling_tris(mesh: &mut Mesh) {
    // Keep first-seen order. The next BSP build samples triangles by index,
    // so emitting them in hash table order changes subsequent cuts.
    let mut counts = HashMap::with_capacity(mesh.tris.len());
    for &tri in &mesh.tris {
        let mut key = tri;
        key.sort_unstable();
        let (first, count) = counts.entry(key).or_insert((tri, 0isize));
        let [a, b, c] = *first;
        if tri == *first || tri == [b, c, a] || tri == [c, a, b] {
            *count += 1;
        } else {
            *count -= 1;
        }
    }
    mesh.tris.retain_mut(|tri| {
        let mut key = *tri;
        key.sort_unstable();
        match counts.remove(&key) {
            Some((_, count)) if count != 0 => {
                if count < 0 {
                    tri.swap(1, 2);
                }
                true
            }
            _ => false,
        }
    });
}

/// Split triangles that have T-junctions (mesh vertices lying along an unmatched boundary edge).
/// Splits all collinear vertices along each boundary edge in sorted order so CSG stays watertight.
fn resolve_t_junctions(mesh: &mut Mesh) {
    for _pass in 0..12 {
        let mut dir_edges: HashMap<(u32, u32), usize> = HashMap::new();
        for &[a, b, c] in &mesh.tris {
            *dir_edges.entry((a, b)).or_insert(0) += 1;
            *dir_edges.entry((b, c)).or_insert(0) += 1;
            *dir_edges.entry((c, a)).or_insert(0) += 1;
        }

        let mut has_unmatched = false;
        let mut candidate_verts = Vec::new();
        let mut is_cand = vec![false; mesh.verts.len()];
        for (&(u, v), &cnt) in &dir_edges {
            if dir_edges.get(&(v, u)).copied().unwrap_or(0) != cnt {
                has_unmatched = true;
                for idx in [u, v] {
                    if !is_cand[idx as usize] {
                        is_cand[idx as usize] = true;
                        candidate_verts.push(idx);
                    }
                }
            }
        }
        if !has_unmatched {
            return;
        }

        let mut changed = false;
        let mut next_tris = Vec::with_capacity(mesh.tris.len());
        // Match the BSP classification tolerance. A wider search can pull a
        // nearby vertex off a different edge into a cut and create a fold.
        let eps_sq = PLANE_EPS * PLANE_EPS;

        for &tri in &mesh.tris {
            let mut split_done = false;
            for edge_idx in 0..3 {
                let u = tri[edge_idx];
                let v = tri[(edge_idx + 1) % 3];
                let opp = tri[(edge_idx + 2) % 3];
                if dir_edges.get(&(u, v)).copied().unwrap_or(0)
                    <= dir_edges.get(&(v, u)).copied().unwrap_or(0)
                {
                    continue;
                }
                let pu = mesh.verts[u as usize];
                let pv = mesh.verts[v as usize];
                let popp = mesh.verts[opp as usize];
                let ab = pv - pu;
                let ab_len_sq = ab.len_sq();
                if ab_len_sq < 1e-16 {
                    continue;
                }
                // Collect ALL candidate vertices lying strictly on segment (u, v)
                let mut splits: Vec<(f64, u32)> = Vec::new();
                for &w in &candidate_verts {
                    if w == u || w == v || w == opp {
                        continue;
                    }
                    let pw = mesh.verts[w as usize];
                    let t = (pw - pu).dot(ab) / ab_len_sq;
                    if t <= 0.0 || t >= 1.0 {
                        continue;
                    }
                    if (pw - pu).len_sq() <= 1e-13 || (pw - pv).len_sq() <= 1e-13 {
                        continue;
                    }
                    let proj = pu + ab * t;
                    if (pw - proj).len_sq() < eps_sq && (pw - popp).len_sq() > eps_sq {
                        splits.push((t, w));
                    }
                }
                if !splits.is_empty() {
                    splits.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
                    let mut prev = u;
                    for &(_, w) in &splits {
                        next_tris.push([prev, w, opp]);
                        prev = w;
                    }
                    next_tris.push([prev, v, opp]);
                    split_done = true;
                    changed = true;
                    break;
                }
            }
            if !split_done {
                next_tris.push(tri);
            }
        }
        mesh.tris = next_tris;
        remove_duplicate_and_canceling_tris(mesh);
        if !changed {
            break;
        }
    }
}

fn partition_by_aabb(polys: Vec<Poly>, box_b: &Aabb) -> (Vec<Poly>, Vec<Poly>) {
    let mut near = Vec::new();
    let mut far = Vec::new();
    let padded = Aabb::new(box_b.min - Vec3::splat(1e-4), box_b.max + Vec3::splat(1e-4));
    for p in polys {
        if p.aabb().intersects(&padded) {
            near.push(p);
        } else {
            far.push(p);
        }
    }
    (near, far)
}

pub fn csg_union(a: &Mesh, b: &Mesh) -> Mesh {
    if a.is_empty() {
        return b.clone();
    }
    if b.is_empty() {
        return a.clone();
    }
    let ba = a.aabb();
    let bb = b.aabb();
    if !ba.intersects(&bb) {
        let mut out = a.clone();
        out.append(b);
        return out;
    }

    let polys_a = mesh_to_polys(a);
    let polys_b = mesh_to_polys(b);
    let na = Node::new(polys_a.clone());
    let nb = Node::new(polys_b.clone());

    let (a_near, a_far) = partition_by_aabb(polys_a, &bb);
    let (b_near, b_far) = partition_by_aabb(polys_b, &ba);

    let mut res = a_far;
    res.extend(nb.clip_polygons(a_near, true));
    res.extend(b_far);
    res.extend(na.clip_polygons(b_near, false));
    polys_to_mesh(res)
}

pub fn csg_subtract(a: &Mesh, b: &Mesh) -> Mesh {
    if a.is_empty() || b.is_empty() {
        return a.clone();
    }
    let ba = a.aabb();
    let bb = b.aabb();
    if !ba.intersects(&bb) {
        return a.clone();
    }

    let polys_a = mesh_to_polys(a);
    let polys_b = mesh_to_polys(b);
    let mut na_inv = Node::new(polys_a.clone());
    na_inv.invert();
    let nb = Node::new(polys_b.clone());

    let (mut a_near, a_far) = partition_by_aabb(polys_a, &bb);
    let (b_near, _) = partition_by_aabb(polys_b, &ba);

    // Keep faces of A outside B (dropping coplanar same-normal faces)
    for p in &mut a_near {
        p.flip();
    }
    let mut a_kept = nb.clip_polygons(a_near, true);
    for p in &mut a_kept {
        p.flip();
    }

    // Keep faces of B strictly inside A, flipped inward to form the cut cavity
    let mut b_kept = na_inv.clip_polygons(b_near, false);
    for p in &mut b_kept {
        p.flip();
    }

    let mut res = a_far;
    res.extend(a_kept);
    res.extend(b_kept);
    polys_to_mesh(res)
}

pub fn csg_intersect(a: &Mesh, b: &Mesh) -> Mesh {
    if a.is_empty() || b.is_empty() {
        return Mesh::empty();
    }
    let ba = a.aabb();
    let bb = b.aabb();
    if !ba.intersects(&bb) {
        return Mesh::empty();
    }

    let polys_a = mesh_to_polys(a);
    let polys_b = mesh_to_polys(b);
    let mut na_inv = Node::new(polys_a.clone());
    na_inv.invert();
    let mut nb_inv = Node::new(polys_b.clone());
    nb_inv.invert();

    let (a_near, _) = partition_by_aabb(polys_a, &bb);
    let (b_near, _) = partition_by_aabb(polys_b, &ba);

    let mut res = nb_inv.clip_polygons(a_near, true);
    res.extend(na_inv.clip_polygons(b_near, false));
    polys_to_mesh(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_faces_keep_first_seen_order_and_net_winding() {
        let mut mesh = Mesh::empty();
        mesh.tris = vec![
            [3, 4, 5], [0, 1, 2], [6, 7, 8], [9, 10, 11],
            [4, 5, 3], [2, 1, 0], [8, 7, 6], [7, 6, 8],
        ];
        remove_duplicate_and_canceling_tris(&mut mesh);
        assert_eq!(mesh.tris, vec![[3, 4, 5], [6, 8, 7], [9, 10, 11]]);
    }
}
