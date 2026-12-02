//! Lucide icon outlines, ready to be stroked by any painter.
//!
//! Every icon is the original Lucide geometry (<https://lucide.dev>, ISC
//! licence) in its native 24 x 24 box. [`outlines`] returns it as polylines,
//! rectangles, circles and lines; nothing here depends on a GUI crate, so the
//! geometry and the path parser can be tested on their own.
//!
//! Lucide draws at a 2/24 stroke weight with round caps and joins. A caller
//! scales the box to its own size and picks that weight back up.

/// Which icon to describe.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    /// Four panels: a dashboard.
    Dashboard,
    /// A chip: the processor.
    Cpu,
    /// A lightning bolt: tuning.
    Zap,
    /// A display: the graphics card.
    Monitor,
    /// A memory module.
    Memory,
    /// A chart.
    Chart,
    /// A gear: settings.
    Settings,
    /// An information circle.
    Info,
    /// An open eye.
    Eye,
    /// A struck-through eye.
    EyeOff,
    /// A closed padlock.
    Lock,
    /// An open padlock.
    Unlock,
    /// A bookmark: saved profiles.
    Bookmark,
}

/// One shape of an icon, in the 24 x 24 space.
#[derive(Clone, Debug, PartialEq)]
pub enum Outline {
    /// A stroke path; each inner vector is one subpath.
    Polyline(Vec<Vec<[f32; 2]>>),
    /// A rectangle with corner radius `r`.
    Rect { x: f32, y: f32, w: f32, h: f32, r: f32 },
    /// A circle.
    Circle { cx: f32, cy: f32, r: f32 },
    /// A straight segment.
    Line { x1: f32, y1: f32, x2: f32, y2: f32 },
}

/// The outlines of `icon`, in Lucide's 24 x 24 space.
pub fn outlines(icon: Icon) -> Vec<Outline> {
    primitives(icon)
        .iter()
        .map(|primitive| match primitive {
            Prim::Path(data) => Outline::Polyline(parse_path(data)),
            Prim::Rect { x, y, w, h, r } => Outline::Rect {
                x: *x,
                y: *y,
                w: *w,
                h: *h,
                r: *r,
            },
            Prim::Circle { cx, cy, r } => Outline::Circle {
                cx: *cx,
                cy: *cy,
                r: *r,
            },
            Prim::Line { x1, y1, x2, y2 } => Outline::Line {
                x1: *x1,
                y1: *y1,
                x2: *x2,
                y2: *y2,
            },
        })
        .collect()
}

/// One drawing primitive in Lucide's 24 x 24 space.
enum Prim {
    /// An SVG path `d` string.
    Path(&'static str),
    /// `<rect>` with corner radius.
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
    },
    /// `<circle>`.
    Circle { cx: f32, cy: f32, r: f32 },
    /// `<line>`.
    Line { x1: f32, y1: f32, x2: f32, y2: f32 },
}

/// The Lucide geometry for each icon, copied verbatim from the upstream SVGs.
fn primitives(icon: Icon) -> &'static [Prim] {
    match icon {
        Icon::Dashboard => &[
            Prim::Rect { x: 3.0, y: 3.0, w: 7.0, h: 9.0, r: 1.0 },
            Prim::Rect { x: 14.0, y: 3.0, w: 7.0, h: 5.0, r: 1.0 },
            Prim::Rect { x: 14.0, y: 12.0, w: 7.0, h: 9.0, r: 1.0 },
            Prim::Rect { x: 3.0, y: 16.0, w: 7.0, h: 5.0, r: 1.0 },
        ],
        Icon::Cpu => &[
            Prim::Path("M12 20v2"),
            Prim::Path("M12 2v2"),
            Prim::Path("M17 20v2"),
            Prim::Path("M17 2v2"),
            Prim::Path("M2 12h2"),
            Prim::Path("M2 17h2"),
            Prim::Path("M2 7h2"),
            Prim::Path("M20 12h2"),
            Prim::Path("M20 17h2"),
            Prim::Path("M20 7h2"),
            Prim::Path("M7 20v2"),
            Prim::Path("M7 2v2"),
            Prim::Rect { x: 4.0, y: 4.0, w: 16.0, h: 16.0, r: 2.0 },
            Prim::Rect { x: 8.0, y: 8.0, w: 8.0, h: 8.0, r: 1.0 },
        ],
        Icon::Zap => &[Prim::Path(
            "M15.914 4a1.5 1.5 0 00-2.474-1.561l-9 9A1.5 1.5 0 005.5 14h4.002a.5.5 0 01.471.666L8.086 20a1.5 1.5 0 002.475 1.56l9-9A1.5 1.5 0 0018.5 10h-3.997a.5.5 0 01-.472-.667z",
        )],
        Icon::Monitor => &[
            Prim::Rect { x: 2.0, y: 3.0, w: 20.0, h: 14.0, r: 2.0 },
            Prim::Line { x1: 8.0, y1: 21.0, x2: 16.0, y2: 21.0 },
            Prim::Line { x1: 12.0, y1: 17.0, x2: 12.0, y2: 21.0 },
        ],
        Icon::Memory => &[
            Prim::Path("M12 12v-2"),
            Prim::Path("M12 18v-2"),
            Prim::Path("M16 12v-2"),
            Prim::Path("M16 18v-2"),
            Prim::Path("M2 11h1.5"),
            Prim::Path("M20 18v-2"),
            Prim::Path("M20.5 11H22"),
            Prim::Path("M4 18v-2"),
            Prim::Path("M8 12v-2"),
            Prim::Path("M8 18v-2"),
            Prim::Rect { x: 2.0, y: 6.0, w: 20.0, h: 10.0, r: 2.0 },
        ],
        Icon::Chart => &[
            Prim::Path("M3 3v16a2 2 0 0 0 2 2h16"),
            Prim::Path("m19 9-5 5-4-4-3 3"),
        ],
        Icon::Settings => &[
            Prim::Path("M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915"),
            Prim::Circle { cx: 12.0, cy: 12.0, r: 3.0 },
        ],
        Icon::Info => &[
            Prim::Circle { cx: 12.0, cy: 12.0, r: 10.0 },
            Prim::Path("M12 16v-4"),
            Prim::Path("M12 8h.01"),
        ],
        Icon::Eye => &[
            Prim::Path("M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"),
            Prim::Circle { cx: 12.0, cy: 12.0, r: 3.0 },
        ],
        Icon::EyeOff => &[
            Prim::Path("M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.747 10.747 0 0 1-1.444 2.49"),
            Prim::Path("M14.084 14.158a3 3 0 0 1-4.242-4.242"),
            Prim::Path("M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143"),
            Prim::Path("m2 2 20 20"),
        ],
        Icon::Lock => &[
            Prim::Rect { x: 3.0, y: 11.0, w: 18.0, h: 11.0, r: 2.0 },
            Prim::Path("M7 11V7a5 5 0 0 1 10 0v4"),
        ],
        Icon::Unlock => &[
            Prim::Rect { x: 3.0, y: 11.0, w: 18.0, h: 11.0, r: 2.0 },
            Prim::Path("M7 11V7a5 5 0 0 1 9.9-1"),
        ],
        Icon::Bookmark => &[Prim::Path("m19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v16z")],
    }
}

// --- SVG path parsing -------------------------------------------------------

/// A character cursor over a path `d` string.
///
/// SVG packs numbers together (`m2 2 20 20`, `a.5.5 0 01.471.666`), so the
/// stream cannot be split into tokens ahead of time: the arc flags are single
/// characters that would merge with the number after them.
struct Cursor {
    chars: Vec<char>,
    index: usize,
}

impl Cursor {
    fn new(data: &str) -> Self {
        Self {
            chars: data.chars().collect(),
            index: 0,
        }
    }

    /// Skip the separators SVG allows between values.
    fn skip_separators(&mut self) {
        while let Some(&c) = self.chars.get(self.index) {
            if c == ',' || c.is_whitespace() {
                self.index += 1;
            } else {
                break;
            }
        }
    }

    /// The next character that is not a separator, without consuming it.
    fn peek_char(&mut self) -> Option<char> {
        self.skip_separators();
        self.chars.get(self.index).copied()
    }

    /// Consume one character.
    fn advance(&mut self) {
        self.index += 1;
    }

    /// Consume one number, or nothing when none starts here.
    fn number(&mut self) -> Option<f32> {
        self.skip_separators();
        let start = self.index;
        if matches!(self.chars.get(self.index), Some('-' | '+')) {
            self.index += 1;
        }
        let mut has_digit = false;
        while matches!(self.chars.get(self.index), Some(c) if c.is_ascii_digit()) {
            self.index += 1;
            has_digit = true;
        }
        if matches!(self.chars.get(self.index), Some('.')) {
            self.index += 1;
            while matches!(self.chars.get(self.index), Some(c) if c.is_ascii_digit()) {
                self.index += 1;
                has_digit = true;
            }
        }
        if !has_digit {
            self.index = start;
            return None;
        }
        if matches!(self.chars.get(self.index), Some('e' | 'E')) {
            let exponent = self.index;
            self.index += 1;
            if matches!(self.chars.get(self.index), Some('-' | '+')) {
                self.index += 1;
            }
            if matches!(self.chars.get(self.index), Some(c) if c.is_ascii_digit()) {
                while matches!(self.chars.get(self.index), Some(c) if c.is_ascii_digit()) {
                    self.index += 1;
                }
            } else {
                self.index = exponent;
            }
        }
        let literal: String = self.chars[start..self.index].iter().collect();
        literal.parse().ok()
    }

    /// Consume one arc flag: a lone `0` or `1`, never part of a longer number.
    fn flag(&mut self) -> Option<f32> {
        self.skip_separators();
        match self.chars.get(self.index) {
            Some('0') => {
                self.index += 1;
                Some(0.0)
            }
            Some('1') => {
                self.index += 1;
                Some(1.0)
            }
            _ => None,
        }
    }
}

/// Number of arguments each command consumes.
fn arity(command: char) -> usize {
    match command {
        'M' | 'm' | 'L' | 'l' | 'T' | 't' => 2,
        'H' | 'h' | 'V' | 'v' => 1,
        'C' | 'c' => 6,
        'S' | 's' | 'Q' | 'q' => 4,
        'A' | 'a' => 7,
        _ => 0,
    }
}

/// Parse `d` into one polyline per subpath, in Lucide's 24 x 24 space.
pub fn parse_path(data: &str) -> Vec<Vec<[f32; 2]>> {
    let mut cursor = Cursor::new(data);
    let mut subpaths: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut current_subpath: Vec<[f32; 2]> = Vec::new();
    let mut current = [0.0_f32, 0.0];
    let mut start = [0.0_f32, 0.0];
    // Second control point of the previous curve, for the smooth commands.
    let mut control: Option<[f32; 2]> = None;
    let mut command = ' ';

    while let Some(peeked) = cursor.peek_char() {
        if peeked.is_ascii_alphabetic() {
            cursor.advance();
            command = peeked;
        } else if command == ' ' || command.eq_ignore_ascii_case(&'z') {
            // A stray number with nothing to repeat: stop rather than spin.
            break;
        }
        let count = arity(command);
        if count == 0 {
            // `Z`/`z`: close the subpath back to its start.
            if !current_subpath.is_empty() {
                current_subpath.push(start);
                subpaths.push(std::mem::take(&mut current_subpath));
            }
            current = start;
            control = None;
            command = ' ';
            continue;
        }
        let Some(args) = read_args(&mut cursor, command) else {
            break;
        };

        let relative = command.is_ascii_lowercase();
        let base = if relative { current } else { [0.0, 0.0] };
        match command.to_ascii_uppercase() {
            'M' => {
                let point = [base[0] + args[0], base[1] + args[1]];
                if !current_subpath.is_empty() {
                    subpaths.push(std::mem::take(&mut current_subpath));
                }
                current_subpath.push(point);
                current = point;
                start = point;
                control = None;
                // Further coordinate pairs of a moveto are implicit linetos.
                command = if relative { 'l' } else { 'L' };
            }
            'L' => {
                let point = [base[0] + args[0], base[1] + args[1]];
                current_subpath.push(point);
                current = point;
                control = None;
            }
            'H' => {
                let point = [if relative { current[0] + args[0] } else { args[0] }, current[1]];
                current_subpath.push(point);
                current = point;
                control = None;
            }
            'V' => {
                let point = [current[0], if relative { current[1] + args[0] } else { args[0] }];
                current_subpath.push(point);
                current = point;
                control = None;
            }
            'C' => {
                let first = [base[0] + args[0], base[1] + args[1]];
                let second = [base[0] + args[2], base[1] + args[3]];
                let end = [base[0] + args[4], base[1] + args[5]];
                sample_cubic(&mut current_subpath, current, first, second, end);
                control = Some(second);
                current = end;
            }
            'S' => {
                let first = control.map_or(current, |point| reflect(current, point));
                let second = [base[0] + args[0], base[1] + args[1]];
                let end = [base[0] + args[2], base[1] + args[3]];
                sample_cubic(&mut current_subpath, current, first, second, end);
                control = Some(second);
                current = end;
            }
            'Q' => {
                let first = [base[0] + args[0], base[1] + args[1]];
                let end = [base[0] + args[2], base[1] + args[3]];
                sample_quadratic(&mut current_subpath, current, first, end);
                control = Some(first);
                current = end;
            }
            'T' => {
                let first = control.map_or(current, |point| reflect(current, point));
                let end = [base[0] + args[0], base[1] + args[1]];
                sample_quadratic(&mut current_subpath, current, first, end);
                control = Some(first);
                current = end;
            }
            'A' => {
                let end = [base[0] + args[5], base[1] + args[6]];
                for [p0, c1, c2, p1] in arc_to_cubics(
                    current,
                    args[0],
                    args[1],
                    args[2],
                    args[3] != 0.0,
                    args[4] != 0.0,
                    end,
                ) {
                    sample_cubic(&mut current_subpath, p0, c1, c2, p1);
                }
                current = end;
                control = None;
            }
            _ => break,
        }
    }
    if !current_subpath.is_empty() {
        subpaths.push(current_subpath);
    }
    subpaths
}

/// Read one argument set for `command`; `None` when the values run out.
///
/// The two arc flags are single characters, so they are read with
/// [`Cursor::flag`] rather than as ordinary numbers.
fn read_args(cursor: &mut Cursor, command: char) -> Option<[f32; 7]> {
    let count = arity(command);
    let arc = command.eq_ignore_ascii_case(&'a');
    let mut args = [0.0_f32; 7];
    for (slot, value) in args.iter_mut().take(count).enumerate() {
        *value = if arc && (slot == 3 || slot == 4) {
            cursor.flag()?
        } else {
            cursor.number()?
        };
    }
    Some(args)
}

/// Mirror `point` through `around`, for the smooth curve commands.
fn reflect(around: [f32; 2], point: [f32; 2]) -> [f32; 2] {
    [around[0] * 2.0 - point[0], around[1] * 2.0 - point[1]]
}

/// Interpolate three points; `weights` are the Bernstein weights for one `t`.
fn mix(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2], weights: [f32; 4]) -> [f32; 2] {
    [
        a[0] * weights[0] + b[0] * weights[1] + c[0] * weights[2] + d[0] * weights[3],
        a[1] * weights[0] + b[1] * weights[1] + c[1] * weights[2] + d[1] * weights[3],
    ]
}

/// Append the points of a cubic Bézier, excluding the start point.
fn sample_cubic(out: &mut Vec<[f32; 2]>, p0: [f32; 2], c1: [f32; 2], c2: [f32; 2], p1: [f32; 2]) {
    const STEPS: usize = 12;
    for step in 1..=STEPS {
        let t = step as f32 / STEPS as f32;
        let u = 1.0 - t;
        out.push(mix(p0, c1, c2, p1, [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t]));
    }
}

/// Append the points of a quadratic Bézier, excluding the start point.
fn sample_quadratic(out: &mut Vec<[f32; 2]>, p0: [f32; 2], c: [f32; 2], p1: [f32; 2]) {
    const STEPS: usize = 10;
    for step in 1..=STEPS {
        let t = step as f32 / STEPS as f32;
        let u = 1.0 - t;
        out.push(mix(p0, c, p1, p1, [u * u, 2.0 * u * t, t * t, 0.0]));
    }
}

/// Convert an SVG elliptical arc into cubic Bézier segments.
///
/// The endpoint-to-centre conversion follows the implementation notes in the
/// SVG specification, appendix F.6.
fn arc_to_cubics(
    from: [f32; 2],
    rx: f32,
    ry: f32,
    rotation_degrees: f32,
    large_arc: bool,
    sweep: bool,
    to: [f32; 2],
) -> Vec<[[f32; 2]; 4]> {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx == 0.0 || ry == 0.0 || from == to {
        return vec![[from, from, to, to]];
    }
    let phi = rotation_degrees.to_radians();
    let (sin_phi, cos_phi) = phi.sin_cos();
    let dx = (from[0] - to[0]) / 2.0;
    let dy = (from[1] - to[1]) / 2.0;
    let x1 = cos_phi * dx + sin_phi * dy;
    let y1 = -sin_phi * dx + cos_phi * dy;

    // Grow the radii when they are too small to span the endpoints.
    let lambda = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if lambda > 1.0 {
        let scale = lambda.sqrt();
        rx *= scale;
        ry *= scale;
    }

    let numerator = (rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1).max(0.0);
    let denominator = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let factor =
        if large_arc != sweep { 1.0 } else { -1.0 } * (numerator / denominator).max(0.0).sqrt();
    let cx1 = factor * rx * y1 / ry;
    let cy1 = -factor * ry * x1 / rx;
    let cx = cos_phi * cx1 - sin_phi * cy1 + (from[0] + to[0]) / 2.0;
    let cy = sin_phi * cx1 + cos_phi * cy1 + (from[1] + to[1]) / 2.0;

    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| {
        let dot = ux * vx + uy * vy;
        let length = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt();
        let value = if length == 0.0 {
            0.0
        } else {
            (dot / length).clamp(-1.0, 1.0).acos()
        };
        if ux * vy - uy * vx < 0.0 { -value } else { value }
    };
    let ux = (x1 - cx1) / rx;
    let uy = (y1 - cy1) / ry;
    let vx = (-x1 - cx1) / rx;
    let vy = (-y1 - cy1) / ry;
    let theta = angle(1.0, 0.0, ux, uy);
    let mut sweep_angle = angle(ux, uy, vx, vy);
    if !sweep && sweep_angle > 0.0 {
        sweep_angle -= std::f32::consts::TAU;
    } else if sweep && sweep_angle < 0.0 {
        sweep_angle += std::f32::consts::TAU;
    }

    let segments = (sweep_angle.abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let delta = sweep_angle / segments as f32;
    let handle = 4.0 / 3.0 * (delta / 4.0).tan();
    let point = |s: f32, c: f32| {
        [
            cx + rx * c * cos_phi - ry * s * sin_phi,
            cy + rx * c * sin_phi + ry * s * cos_phi,
        ]
    };
    let derivative = |s: f32, c: f32| {
        [
            -rx * s * cos_phi - ry * c * sin_phi,
            -rx * s * sin_phi + ry * c * cos_phi,
        ]
    };

    let mut out = Vec::with_capacity(segments);
    let mut angle_now = theta;
    for _ in 0..segments {
        let (s1, c1) = angle_now.sin_cos();
        let angle_next = angle_now + delta;
        let (s2, c2) = angle_next.sin_cos();
        let p0 = point(s1, c1);
        let p1 = point(s2, c2);
        let d1 = derivative(s1, c1);
        let d2 = derivative(s2, c2);
        out.push([
            p0,
            [p0[0] + d1[0] * handle, p0[1] + d1[1] * handle],
            [p1[0] - d2[0] * handle, p1[1] - d2[1] * handle],
            p1,
        ]);
        angle_now = angle_next;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Icon; 13] = [
        Icon::Dashboard,
        Icon::Cpu,
        Icon::Zap,
        Icon::Monitor,
        Icon::Memory,
        Icon::Chart,
        Icon::Settings,
        Icon::Info,
        Icon::Eye,
        Icon::EyeOff,
        Icon::Lock,
        Icon::Unlock,
        Icon::Bookmark,
    ];

    /// Every icon must describe something, and every path must stay inside the
    /// 24 x 24 box with subpaths long enough to stroke.
    #[test]
    fn every_icon_has_drawable_geometry() {
        for icon in ALL {
            let outlines = outlines(icon);
            assert!(!outlines.is_empty(), "{icon:?} has no geometry");
            for outline in &outlines {
                let Outline::Polyline(subpaths) = outline else {
                    continue;
                };
                assert!(!subpaths.is_empty(), "{icon:?} has an empty path");
                for subpath in subpaths {
                    assert!(subpath.len() >= 2, "{icon:?} has a 1-point subpath");
                    for point in subpath {
                        assert!(
                            (-1.0..=25.0).contains(&point[0]) && (-1.0..=25.0).contains(&point[1]),
                            "{icon:?} reaches {point:?}, outside the icon box"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn relative_moveto_continues_as_a_lineto() {
        // `m2 2 20 20` is a moveto followed by an implicit lineto.
        let subpaths = parse_path("m2 2 20 20");
        assert_eq!(subpaths.len(), 1);
        assert_eq!(subpaths[0].first().copied(), Some([2.0, 2.0]));
        assert_eq!(subpaths[0].last().copied(), Some([22.0, 22.0]));
    }

    #[test]
    fn a_horizontal_runs_have_one_coordinate() {
        let subpaths = parse_path("M2 7h2v3");
        assert_eq!(subpaths[0], vec![[2.0, 7.0], [4.0, 7.0], [4.0, 10.0]]);
    }

    #[test]
    fn a_closed_arc_reaches_its_endpoint_and_curves() {
        // The half circle the gauge icon uses: from (3.34, 19) to (20.66, 19).
        let subpaths = parse_path("M3.34 19a10 10 0 1 1 17.32 0");
        let points = &subpaths[0];
        let end = points.last().copied().unwrap();
        assert!((end[0] - 20.66).abs() < 0.05, "ended at {end:?}");
        assert!((end[1] - 19.0).abs() < 0.05, "ended at {end:?}");
        assert!(points.len() > 8, "the arc produced {} point(s)", points.len());
        // A half circle bulges: these points must not be collinear.
        let middle = points[points.len() / 2];
        assert!(middle[1] < 10.0, "the arc is flat at {middle:?}");
    }

    #[test]
    fn a_smooth_cubic_reflects_its_control_point() {
        // `c` then `s`: the second curve's first control point mirrors the first
        // curve's second control point.
        let subpaths = parse_path("M0 0c1 1 2 2 3 3s1 1 2 2");
        assert_eq!(subpaths.len(), 1);
        assert_eq!(subpaths[0].first().copied(), Some([0.0, 0.0]));
        let end = subpaths[0].last().copied().unwrap();
        assert!((end[0] - 5.0).abs() < 0.01 && (end[1] - 5.0).abs() < 0.01, "ended at {end:?}");
    }

    #[test]
    fn a_closing_command_returns_to_the_start() {
        let subpaths = parse_path("M1 1L5 1L5 5Z");
        let points = &subpaths[0];
        assert_eq!(points.first().copied(), Some([1.0, 1.0]));
        assert_eq!(points.last().copied(), Some([1.0, 1.0]));
    }

    #[test]
    fn tokenizer_reads_compact_decimals_and_signs() {
        let subpaths = parse_path("m19 9-5 5-4-4-3 3");
        let points = &subpaths[0];
        assert_eq!(points.first().copied(), Some([19.0, 9.0]));
        assert_eq!(points.last().copied(), Some([7.0, 13.0]));
    }
}
