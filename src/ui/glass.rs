//! Bóng đổ mềm cho hình bo tròn, dựng bằng lưới tam giác của egui (mép khử răng cưa).

use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Vec2, pos2, vec2};

const SEGS: usize = 10;

/// Các điểm trên viền hình chữ nhật bo góc (thu vào `inset`, âm = nới ra) + pháp tuyến hướng ra ngoài.
/// Mọi vòng có cùng số điểm và thứ tự => nối 2 vòng thành dải rất dễ.
fn ring(rect: Rect, radius: f32, inset: f32) -> Vec<(Pos2, Vec2)> {
    let r = rect.shrink(inset);
    let rad = (radius - inset).max(0.0).min(r.width().min(r.height()) / 2.0);
    let corners = [
        (pos2(r.left() + rad, r.top() + rad), 180.0f32),
        (pos2(r.right() - rad, r.top() + rad), 270.0),
        (pos2(r.right() - rad, r.bottom() - rad), 0.0),
        (pos2(r.left() + rad, r.bottom() - rad), 90.0),
    ];
    let mut out = Vec::with_capacity(4 * (SEGS + 1));
    for (c, start) in corners {
        for i in 0..=SEGS {
            let a = (start + 90.0 * i as f32 / SEGS as f32).to_radians();
            let n = vec2(a.cos(), a.sin());
            out.push((c + n * rad, n));
        }
    }
    out
}

fn band(mesh: &mut Mesh, rect: Rect, radius: f32, d0: f32, d1: f32, c0: impl Fn(Vec2) -> Color32, c1: impl Fn(Vec2) -> Color32) {
    let outer = ring(rect, radius, d0);
    let inner = ring(rect, radius, d1);
    let base = mesh.vertices.len() as u32;
    let n = outer.len() as u32;
    for &(p, nrm) in &outer {
        mesh.colored_vertex(p, c0(nrm));
    }
    for &(p, nrm) in &inner {
        mesh.colored_vertex(p, c1(nrm));
    }
    for k in 0..n {
        let k2 = (k + 1) % n;
        mesh.add_triangle(base + k, base + k2, base + n + k2);
        mesh.add_triangle(base + k, base + n + k2, base + n + k);
    }
}

fn fan(mesh: &mut Mesh, rect: Rect, radius: f32, color: impl Fn(Pos2) -> Color32) {
    let pts = ring(rect, radius, 0.0);
    let base = mesh.vertices.len() as u32;
    mesh.colored_vertex(rect.center(), color(rect.center()));
    for &(p, _) in &pts {
        mesh.colored_vertex(p, color(p));
    }
    let n = pts.len() as u32;
    for k in 0..n {
        mesh.add_triangle(base, base + 1 + k, base + 1 + (k + 1) % n);
    }
}

fn black(a: f32) -> Color32 {
    Color32::from_black_alpha((a.clamp(0.0, 1.0) * 255.0) as u8)
}

fn liquid_tint(y: f32, top: f32, height: f32, alpha_top: f32, alpha_bottom: f32) -> Color32 {
    let t = ((y - top) / height.max(1.0)).clamp(0.0, 1.0);
    let alpha = alpha_top + (alpha_bottom - alpha_top) * t;
    Color32::from_rgba_unmultiplied(118, 157, 209, alpha as u8)
}

/// Translucent surface with a cool vertical tint, soft top reflection, and a luminous rim.
pub fn liquid_surface(p: &Painter, rect: Rect, radius: f32) {
    let mut mesh = Mesh::default();
    fan(&mut mesh, rect, radius, |pos| liquid_tint(pos.y, rect.top(), rect.height(), 42.0, 78.0));

    let inset = rect.shrink(1.5);
    let gloss = Rect::from_min_max(inset.min, pos2(inset.max.x, rect.top() + rect.height() * 0.48));
    if gloss.is_positive() {
        fan(&mut mesh, gloss, (radius - 1.5).max(0.0), |pos| {
            liquid_tint(pos.y, gloss.top(), gloss.height(), 48.0, 0.0)
        });
    }
    p.add(Shape::mesh(mesh));

    let gleam = Rect::from_min_size(
        pos2(rect.left() + radius * 0.55, rect.top() + 1.5),
        vec2((rect.width() * 0.38).max(18.0), 1.0),
    );
    p.rect_filled(gleam, 1.0, Color32::from_white_alpha(72));

    let mut rim = Mesh::default();
    band(
        &mut rim,
        rect.shrink(0.5),
        (radius - 0.5).max(0.0),
        0.0,
        0.8,
        |normal| {
            if normal.y < -0.3 {
                Color32::from_white_alpha(82)
            } else {
                Color32::from_white_alpha(24)
            }
        },
        |_| Color32::from_white_alpha(8),
    );
    p.add(Shape::mesh(rim));
}

/// Bóng đổ mềm, lệch xuống dưới một chút.
pub fn shadow(p: &Painter, rect: Rect, radius: f32, spread: f32, strength: f32) {
    let r = rect.translate(vec2(0.0, spread * 0.25));
    let mut mesh = Mesh::default();
    fan(&mut mesh, r, radius, |_| black(strength));
    const STEPS: [(f32, f32); 5] = [(0.0, 1.0), (0.2, 0.55), (0.45, 0.25), (0.7, 0.08), (1.0, 0.0)];
    for w in STEPS.windows(2) {
        let (di, ai) = w[0];
        let (dout, aout) = w[1];
        band(&mut mesh, r, radius, -dout * spread, -di * spread, |_| black(strength * aout), |_| black(strength * ai));
    }
    p.add(Shape::mesh(mesh));
}
