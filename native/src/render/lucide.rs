use crate::render::lucide_data::{icon_primitives, LucideIcon, Prim};
use windows::Win32::Graphics::Direct2D::{
    Common::{
        D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED,
        D2D1_FIGURE_END_OPEN, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F,
    },
    ID2D1Factory, ID2D1Factory1, ID2D1Geometry, ID2D1StrokeStyle, D2D1_ARC_SEGMENT,
    D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_CAP_STYLE_ROUND, D2D1_ELLIPSE,
    D2D1_LINE_JOIN_ROUND, D2D1_QUADRATIC_BEZIER_SEGMENT, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES, D2D1_SWEEP_DIRECTION_CLOCKWISE,
    D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
};

pub fn create_lucide_stroke_style(factory: &ID2D1Factory1) -> Option<ID2D1StrokeStyle> {
    let props = D2D1_STROKE_STYLE_PROPERTIES {
        startCap: D2D1_CAP_STYLE_ROUND,
        endCap: D2D1_CAP_STYLE_ROUND,
        dashCap: D2D1_CAP_STYLE_ROUND,
        lineJoin: D2D1_LINE_JOIN_ROUND,
        miterLimit: 10.0,
        ..Default::default()
    };
    unsafe { ID2D1Factory::CreateStrokeStyle(factory, &props, None).ok() }
}

/// Compiles a 24x24 Lucide icon once into cached hardware Direct2D geometries.
pub fn build_icon_geometries(factory: &ID2D1Factory1, icon: LucideIcon) -> Vec<ID2D1Geometry> {
    let mut out = Vec::new();
    for prim in icon_primitives(icon) {
        match *prim {
            Prim::Path(d) => {
                if let Some(geo) = parse_svg_path(factory, d) {
                    out.push(geo);
                }
            }
            Prim::Circle(cx, cy, r) => unsafe {
                let ell = D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: cx, y: cy },
                    radiusX: r,
                    radiusY: r,
                };
                if let Ok(g) = factory.CreateEllipseGeometry(&ell) {
                    out.push(g.into());
                }
            },
            Prim::Rect(x, y, w, h, rx) => unsafe {
                let rect = D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                };
                if rx > 0.01 {
                    let rr = D2D1_ROUNDED_RECT {
                        rect,
                        radiusX: rx,
                        radiusY: rx,
                    };
                    if let Ok(g) = factory.CreateRoundedRectangleGeometry(&rr) {
                        out.push(g.into());
                    }
                } else if let Ok(g) = factory.CreateRectangleGeometry(&rect) {
                    out.push(g.into());
                }
            },
            Prim::Line(x1, y1, x2, y2) => unsafe {
                if let Ok(geo) = factory.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(D2D_POINT_2F { x: x1, y: y1 }, D2D1_FIGURE_BEGIN_HOLLOW);
                        sink.AddLine(D2D_POINT_2F { x: x2, y: y2 });
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        let _ = sink.Close();
                        out.push(geo.into());
                    }
                }
            },
            Prim::Polyline(pts) | Prim::Polygon(pts) => {
                if pts.len() >= 2 {
                    let closed = matches!(prim, Prim::Polygon(_));
                    unsafe {
                        if let Ok(geo) = factory.CreatePathGeometry() {
                            if let Ok(sink) = geo.Open() {
                                sink.BeginFigure(
                                    D2D_POINT_2F { x: pts[0].0, y: pts[0].1 },
                                    D2D1_FIGURE_BEGIN_HOLLOW,
                                );
                                for &(x, y) in &pts[1..] {
                                    sink.AddLine(D2D_POINT_2F { x, y });
                                }
                                sink.EndFigure(if closed {
                                    D2D1_FIGURE_END_CLOSED
                                } else {
                                    D2D1_FIGURE_END_OPEN
                                });
                                let _ = sink.Close();
                                out.push(geo.into());
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

struct PathCursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> PathCursor<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            bytes: s.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b' ' || b == b',' || b == b'\t' || b == b'\n' || b == b'\r' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek_cmd(&mut self) -> Option<u8> {
        self.skip_ws();
        if self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_alphabetic() {
            Some(self.bytes[self.pos])
        } else {
            None
        }
    }

    fn next_cmd(&mut self) -> Option<u8> {
        let c = self.peek_cmd()?;
        self.pos += 1;
        Some(c)
    }

    fn has_number(&mut self) -> bool {
        self.skip_ws();
        if self.pos >= self.bytes.len() {
            return false;
        }
        let b = self.bytes[self.pos];
        b.is_ascii_digit() || b == b'-' || b == b'+' || b == b'.'
    }

    fn next_flag(&mut self) -> Option<bool> {
        self.skip_ws();
        if self.pos >= self.bytes.len() {
            return None;
        }
        match self.bytes[self.pos] {
            b'0' => {
                self.pos += 1;
                Some(false)
            }
            b'1' => {
                self.pos += 1;
                Some(true)
            }
            _ => None,
        }
    }

    fn next_f32(&mut self) -> Option<f32> {
        self.skip_ws();
        if self.pos >= self.bytes.len() {
            return None;
        }
        let start = self.pos;
        if self.bytes[self.pos] == b'-' || self.bytes[self.pos] == b'+' {
            self.pos += 1;
        }
        let mut seen_dot = false;
        let mut seen_digit = false;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b.is_ascii_digit() {
                seen_digit = true;
                self.pos += 1;
            } else if b == b'.' && !seen_dot {
                seen_dot = true;
                self.pos += 1;
            } else if (b == b'e' || b == b'E') && seen_digit {
                self.pos += 1;
                if self.pos < self.bytes.len()
                    && (self.bytes[self.pos] == b'-' || self.bytes[self.pos] == b'+')
                {
                    self.pos += 1;
                }
            } else {
                break;
            }
        }
        if !seen_digit {
            self.pos = start;
            return None;
        }
        std::str::from_utf8(&self.bytes[start..self.pos])
            .ok()?
            .parse::<f32>()
            .ok()
    }
}

fn parse_svg_path(factory: &ID2D1Factory1, d: &str) -> Option<ID2D1Geometry> {
    unsafe {
        let geo = factory.CreatePathGeometry().ok()?;
        let sink = geo.Open().ok()?;

        let mut cur = PathCursor::new(d);
        let mut cx = 0.0f32;
        let mut cy = 0.0f32;
        let mut sx = 0.0f32;
        let mut sy = 0.0f32;
        let mut last_ctrl_c: Option<(f32, f32)> = None;
        let mut last_ctrl_q: Option<(f32, f32)> = None;
        let mut in_figure = false;
        let mut active_cmd: u8 = 0;

        loop {
            if let Some(cmd) = cur.next_cmd() {
                active_cmd = cmd;
            } else if active_cmd == 0 || !cur.has_number() {
                break;
            }

            match active_cmd {
                b'M' | b'm' => {
                    let rel = active_cmd == b'm';
                    let (Some(x), Some(y)) = (cur.next_f32(), cur.next_f32()) else {
                        break;
                    };
                    if in_figure {
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    }
                    cx = if rel { cx + x } else { x };
                    cy = if rel { cy + y } else { y };
                    sx = cx;
                    sy = cy;
                    sink.BeginFigure(D2D_POINT_2F { x: cx, y: cy }, D2D1_FIGURE_BEGIN_HOLLOW);
                    in_figure = true;
                    last_ctrl_c = None;
                    last_ctrl_q = None;
                    // Subsequent coordinate pairs after M/m are treated as implicit L/l
                    active_cmd = if rel { b'l' } else { b'L' };
                }
                b'L' | b'l' => {
                    let rel = active_cmd == b'l';
                    let (Some(x), Some(y)) = (cur.next_f32(), cur.next_f32()) else {
                        break;
                    };
                    cx = if rel { cx + x } else { x };
                    cy = if rel { cy + y } else { y };
                    if in_figure {
                        sink.AddLine(D2D_POINT_2F { x: cx, y: cy });
                    }
                    last_ctrl_c = None;
                    last_ctrl_q = None;
                }
                b'H' | b'h' => {
                    let rel = active_cmd == b'h';
                    let Some(x) = cur.next_f32() else { break };
                    cx = if rel { cx + x } else { x };
                    if in_figure {
                        sink.AddLine(D2D_POINT_2F { x: cx, y: cy });
                    }
                    last_ctrl_c = None;
                    last_ctrl_q = None;
                }
                b'V' | b'v' => {
                    let rel = active_cmd == b'v';
                    let Some(y) = cur.next_f32() else { break };
                    cy = if rel { cy + y } else { y };
                    if in_figure {
                        sink.AddLine(D2D_POINT_2F { x: cx, y: cy });
                    }
                    last_ctrl_c = None;
                    last_ctrl_q = None;
                }
                b'C' | b'c' => {
                    let rel = active_cmd == b'c';
                    let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x), Some(y)) = (
                        cur.next_f32(),
                        cur.next_f32(),
                        cur.next_f32(),
                        cur.next_f32(),
                        cur.next_f32(),
                        cur.next_f32(),
                    ) else {
                        break;
                    };
                    let (p1x, p1y) = if rel { (cx + x1, cy + y1) } else { (x1, y1) };
                    let (p2x, p2y) = if rel { (cx + x2, cy + y2) } else { (x2, y2) };
                    let (ex, ey) = if rel { (cx + x, cy + y) } else { (x, y) };
                    if in_figure {
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: p1x, y: p1y },
                            point2: D2D_POINT_2F { x: p2x, y: p2y },
                            point3: D2D_POINT_2F { x: ex, y: ey },
                        });
                    }
                    cx = ex;
                    cy = ey;
                    last_ctrl_c = Some((p2x, p2y));
                    last_ctrl_q = None;
                }
                b'S' | b's' => {
                    let rel = active_cmd == b's';
                    let (Some(x2), Some(y2), Some(x), Some(y)) = (
                        cur.next_f32(),
                        cur.next_f32(),
                        cur.next_f32(),
                        cur.next_f32(),
                    ) else {
                        break;
                    };
                    let (p1x, p1y) = match last_ctrl_c {
                        Some((lx, ly)) => (2.0 * cx - lx, 2.0 * cy - ly),
                        None => (cx, cy),
                    };
                    let (p2x, p2y) = if rel { (cx + x2, cy + y2) } else { (x2, y2) };
                    let (ex, ey) = if rel { (cx + x, cy + y) } else { (x, y) };
                    if in_figure {
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: p1x, y: p1y },
                            point2: D2D_POINT_2F { x: p2x, y: p2y },
                            point3: D2D_POINT_2F { x: ex, y: ey },
                        });
                    }
                    cx = ex;
                    cy = ey;
                    last_ctrl_c = Some((p2x, p2y));
                    last_ctrl_q = None;
                }
                b'Q' | b'q' => {
                    let rel = active_cmd == b'q';
                    let (Some(x1), Some(y1), Some(x), Some(y)) = (
                        cur.next_f32(),
                        cur.next_f32(),
                        cur.next_f32(),
                        cur.next_f32(),
                    ) else {
                        break;
                    };
                    let (p1x, p1y) = if rel { (cx + x1, cy + y1) } else { (x1, y1) };
                    let (ex, ey) = if rel { (cx + x, cy + y) } else { (x, y) };
                    if in_figure {
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: p1x, y: p1y },
                            point2: D2D_POINT_2F { x: ex, y: ey },
                        });
                    }
                    cx = ex;
                    cy = ey;
                    last_ctrl_q = Some((p1x, p1y));
                    last_ctrl_c = None;
                }
                b'T' | b't' => {
                    let rel = active_cmd == b't';
                    let (Some(x), Some(y)) = (cur.next_f32(), cur.next_f32()) else {
                        break;
                    };
                    let (p1x, p1y) = match last_ctrl_q {
                        Some((lx, ly)) => (2.0 * cx - lx, 2.0 * cy - ly),
                        None => (cx, cy),
                    };
                    let (ex, ey) = if rel { (cx + x, cy + y) } else { (x, y) };
                    if in_figure {
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: p1x, y: p1y },
                            point2: D2D_POINT_2F { x: ex, y: ey },
                        });
                    }
                    cx = ex;
                    cy = ey;
                    last_ctrl_q = Some((p1x, p1y));
                    last_ctrl_c = None;
                }
                b'A' | b'a' => {
                    let rel = active_cmd == b'a';
                    let (
                        Some(rx),
                        Some(ry),
                        Some(rot),
                        Some(large_arc),
                        Some(sweep),
                        Some(x),
                        Some(y),
                    ) = (
                        cur.next_f32(),
                        cur.next_f32(),
                        cur.next_f32(),
                        cur.next_flag(),
                        cur.next_flag(),
                        cur.next_f32(),
                        cur.next_f32(),
                    )
                    else {
                        break;
                    };
                    let ex = if rel { cx + x } else { x };
                    let ey = if rel { cy + y } else { y };
                    if in_figure {
                        if rx.abs() < 1e-4 || ry.abs() < 1e-4 {
                            sink.AddLine(D2D_POINT_2F { x: ex, y: ey });
                        } else {
                            sink.AddArc(&D2D1_ARC_SEGMENT {
                                point: D2D_POINT_2F { x: ex, y: ey },
                                size: D2D_SIZE_F {
                                    width: rx.abs(),
                                    height: ry.abs(),
                                },
                                rotationAngle: rot,
                                sweepDirection: if sweep {
                                    D2D1_SWEEP_DIRECTION_CLOCKWISE
                                } else {
                                    D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE
                                },
                                arcSize: if large_arc {
                                    D2D1_ARC_SIZE_LARGE
                                } else {
                                    D2D1_ARC_SIZE_SMALL
                                },
                            });
                        }
                    }
                    cx = ex;
                    cy = ey;
                    last_ctrl_c = None;
                    last_ctrl_q = None;
                }
                b'Z' | b'z' => {
                    if in_figure {
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        in_figure = false;
                    }
                    cx = sx;
                    cy = sy;
                    last_ctrl_c = None;
                    last_ctrl_q = None;
                    active_cmd = 0;
                }
                _ => break,
            }
        }

        if in_figure {
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
        }
        sink.Close().ok()?;
        Some(geo.into())
    }
}
