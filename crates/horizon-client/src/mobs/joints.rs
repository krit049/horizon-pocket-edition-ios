//! Split only the local player's rectangular limb faces. The two halves
//! share a mitered edge and the original interpolated texture coordinates.
use super::Polygon;
use glam::Vec3;

pub(super) fn bend(poly: &Polygon, pivot: f32, angle: f32, mut emit: impl FnMut(&Polygon)) {
    let (sin, cos) = angle.sin_cos();
    let tangent = sin / (1.0 + cos);
    let rotate = |y: f32, z: f32| (y*cos-z*sin, y*sin+z*cos);
    let mut lower = poly.clone();
    (lower.normal[1],lower.normal[2]) = rotate(poly.normal[1],poly.normal[2]);
    let mut upper = poly.clone();
    let mut below = 0;
    for (i, v) in poly.vertices.iter().enumerate() {
        let (y,z) = rotate(v[1]-pivot,v[2]);
        lower.vertices[i][1] = y+pivot;
        lower.vertices[i][2] = z;
        below += usize::from(v[1] > pivot);
    }
    if below == 0 { return emit(poly); }
    if below == 4 { return emit(&lower); }
    if below != 2 { return emit(poly); }
    for (i, v) in poly.vertices.iter().enumerate() {
        let Some(other) = poly.vertices.iter().find(|w| w[0] == v[0] && w[2] == v[2]
            && (w[1] > pivot) != (v[1] > pivot)) else { return emit(poly) };
        let (a,b) = if v[1] < other[1] { (v,other) } else { (other,v) };
        let t = (pivot-a[1])/(b[1]-a[1]);
        let mut seam = std::array::from_fn(|j| a[j]+(b[j]-a[j])*t);
        seam[1] = pivot - tangent*a[2];
        if v[1] > pivot { upper.vertices[i] = seam; } else { lower.vertices[i] = seam; }
    }
    emit(&upper);
    emit(&lower);
}

pub(super) fn wrist(angle: f32) -> glam::Mat4 {
    let pivot = Vec3::Y * 0.25;
    glam::Mat4::from_translation(pivot) * glam::Mat4::from_rotation_x(angle)
        * glam::Mat4::from_translation(-pivot)
}

#[cfg(test)]
#[test]
fn elbow_has_no_gap_or_uv_jump() {
    let face = Polygon { normal:[0.,0.,1.], cull_back:false,
        vertices:[[-2.,-2.,2.,0.,0.],[2.,-2.,2.,1.,0.],[2.,10.,2.,1.,1.],[-2.,10.,2.,0.,1.]] };
    for angle in [-1.8,0.,1.8] {
        let mut halves = Vec::new();
        bend(&face,4.,angle,|p| halves.push(p.clone()));
        assert_eq!(halves.len(),2);
        assert_eq!(halves[0].vertices[2],halves[1].vertices[1]);
        assert_eq!(halves[0].vertices[3],halves[1].vertices[0]);
        assert_eq!(halves[0].vertices[2][4],0.5);
    }
}
