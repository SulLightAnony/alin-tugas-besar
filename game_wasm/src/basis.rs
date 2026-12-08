use crate::linalg::Vec2;

/// [SPRINT 2 - BAB 4 - KATALOG]: Canonical Vector Talismans matching Starter 2 (`vector_items.rs`).
/// A=(1,2) & B=(2,4) are linearly dependent (det=0); C=(1,1) & D=(1,-1) form a valid basis (det=-2).
pub const VECTOR_TALISMANS: [(&str, f32, f32); 4] = [
    ("A", 1.0, 2.0),
    ("B", 2.0, 4.0),
    ("C", 1.0, 1.0),
    ("D", 1.0, -1.0),
];

/// [SPRINT 2 - BAB 4 - TARGET]: Target vector t = (4, 2) and acceptance tolerance <= 1e-4 for Exit Bridge seal.
pub const BRIDGE_TARGET: Vec2 = Vec2 { x: 4.0, y: 2.0 };
#[allow(dead_code)]
pub const BRIDGE_TOLERANCE: f32 = 1e-4;

/// [SPRINT 2 - BAB 4 - TUGAS 1]: Matriks 2×2 dengan vektor a dan b sebagai kolom B = [a b].
/// Menghitung determinan det(B) = a_x * b_y - a_y * b_x.
pub fn determinant(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

/// [SPRINT 2 - BAB 4 - TUGAS 2]: Dua kolom membentang R² (bebas linear & basis) jika |det(B)| > 1e-6.
pub fn spans_plane(a: Vec2, b: Vec2) -> bool {
    determinant(a, b).abs() > 1e-6
}

/// [SPRINT 2 - BAB 4 - TUGAS 3]: Koordinat target t dalam basis terurut (a, b) via Aturan Cramer.
/// Mengembalikan None jika kolom dependen (|det(B)| <= 1e-6), atau Some(c) sehingga c_1*a + c_2*b = target.
pub fn coordinates_in_basis(a: Vec2, b: Vec2, target: Vec2) -> Option<Vec2> {
    let det = determinant(a, b);
    if det.abs() <= 1e-6 {
        return None;
    }
    let c1 = determinant(target, b) / det;
    let c2 = determinant(a, target) / det;
    Some(Vec2::new(c1, c2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dependent_vectors_do_not_span_the_plane() {
        let a = Vec2::new(2.0, -1.0);
        let b = Vec2::new(6.0, -3.0);
        assert_eq!(determinant(a, b), 0.0);
        assert!(!spans_plane(a, b));
        assert_eq!(coordinates_in_basis(a, b, Vec2::new(5.0, 1.0)), None);
        assert!(!spans_plane(Vec2::new(1.0, 0.0), Vec2::new(1.0, 5e-7)));
    }

    #[test]
    fn coordinates_follow_the_column_order() {
        let a = Vec2::new(2.0, 1.0);
        let b = Vec2::new(3.0, 2.0);
        let target = Vec2::new(5.0, 1.0);
        assert_eq!(determinant(a, b), 1.0);
        assert!(spans_plane(a, b));
        assert_eq!(
            coordinates_in_basis(a, b, target),
            Some(Vec2::new(7.0, -3.0))
        );
        assert_eq!(
            coordinates_in_basis(b, a, target),
            Some(Vec2::new(-3.0, 7.0))
        );
        assert_eq!(
            coordinates_in_basis(
                Vec2::new(2.0, 0.0),
                Vec2::new(0.0, 4.0),
                Vec2::new(1.0, -3.0)
            ),
            Some(Vec2::new(0.5, -0.75)),
        );
    }
}
