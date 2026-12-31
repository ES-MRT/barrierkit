use std::borrow::Cow;
use std::rc::Rc;

use ctdesign::{CHART, Rgba};
use freya_core::data::LayoutData;
use freya_core::element::{ElementExt, RenderContext};
use freya_core::prelude::*;
use freya_core::tree::DiffModifies;
use freya_engine::prelude::{BlendMode, Paint, PaintStyle, Point};
use skia_safe::Vertices;
use skia_safe::vertices::VertexMode;
use torin::prelude::{Alignment, Direction, Position, Size};

use crate::charts::plot::{mix, normalized, paint, shade};
use crate::charts::space::{
    Camera, Pose, View, back_to_front, fit, from_unit, project, surface_triangles, to_unit,
};
use crate::charts::{Marks, described, ink, range_text, series_color};
use crate::controls::{Button, ControlSize, SegmentedControl};
use crate::i18n::text;
use crate::interaction::{track_modifiers, use_held_modifiers};
use crate::level::LevelSlider;
use crate::styles::{ChartStyle, ControlState, Paints, Theme, resolve};

#[derive(Clone, Debug, PartialEq)]
enum Plot3D {
    Mesh {
        vertices: Vec<[f64; 3]>,
        triangles: Vec<[u32; 3]>,
        closed: bool,
    },
    Points(Vec<[f64; 3]>),
}

#[derive(PartialEq)]
struct Space {
    plot: Rc<Plot3D>,
    camera: Camera,
    low: Rgba,
    high: Rgba,
    frame: Rgba,
    marks: Marks,
    layout: LayoutData,
}

const BOX_EDGES: [(usize, usize); 12] = [
    (0, 1),
    (1, 3),
    (3, 2),
    (2, 0),
    (4, 5),
    (5, 7),
    (7, 6),
    (6, 4),
    (0, 4),
    (1, 5),
    (2, 6),
    (3, 7),
];

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn length(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

impl Space {
    fn mesh(&self, canvas: &skia_safe::Canvas, screen: impl Fn([f64; 3]) -> Point) {
        let Plot3D::Mesh {
            vertices,
            triangles,
            closed,
        } = &*self.plot
        else {
            return;
        };
        let projected: Vec<[f64; 3]> = vertices
            .iter()
            .map(|v| project(*v, self.camera.pose))
            .collect();
        let mut normals = vec![[0.0; 3]; vertices.len()];
        let mut faces = Vec::with_capacity(triangles.len());
        for tri in triangles {
            let [a, b, c] = tri.map(|i| vertices[i as usize]);
            let normal = cross(sub(b, a), sub(c, a));
            for corner in tri {
                let n = &mut normals[*corner as usize];
                *n = [n[0] + normal[0], n[1] + normal[1], n[2] + normal[2]];
            }
            let facing = project(normal, self.camera.pose)[2];
            if *closed && facing <= 0.0 {
                continue;
            }
            let depth = tri.iter().map(|i| projected[*i as usize][2]).sum::<f64>() / 3.0;
            faces.push((tri, depth));
        }
        let lit: Vec<skia_safe::Color> = vertices
            .iter()
            .zip(&normals)
            .map(|(vertex, normal)| {
                let toward = project(*normal, self.camera.pose);
                let facing = (toward[2] / length(toward).max(f64::EPSILON)).abs() as f32;
                let height = ((vertex[1] + 1.0) / 2.0) as f32;
                let Rgba { r, g, b, a } = shade(
                    mix(self.low, self.high, height),
                    CHART.ambient_light + (1.0 - CHART.ambient_light) * facing,
                );
                let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                skia_safe::Color::from_argb(byte(a), byte(r), byte(g), byte(b))
            })
            .collect();
        let depths: Vec<f64> = faces.iter().map(|f| f.1).collect();
        let order = back_to_front(&depths);
        let mut positions = Vec::with_capacity(order.len() * 3);
        let mut colors = Vec::with_capacity(order.len() * 3);
        for i in order {
            for corner in faces[i].0 {
                positions.push(screen(projected[*corner as usize]));
                colors.push(lit[*corner as usize]);
            }
        }
        if positions.is_empty() {
            return;
        }
        // One indexed-free triangle list: Skia hands the whole mesh to the GPU in a single draw.
        let mesh = Vertices::new_copy(VertexMode::Triangles, &positions, &positions, &colors, None);
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        canvas.draw_vertices(&mesh, BlendMode::Dst, &paint);
    }
}

impl ElementExt for Space {
    fn changed(&self, other: &std::rc::Rc<dyn ElementExt>) -> bool {
        !crate::style_diff(self, other).is_empty()
    }

    fn diff(&self, other: &std::rc::Rc<dyn ElementExt>) -> DiffModifies {
        crate::style_diff(self, other)
    }

    fn layout(&'_ self) -> Cow<'_, LayoutData> {
        Cow::Borrowed(&self.layout)
    }

    fn render(&self, context: RenderContext) {
        let area = context.layout_node.visible_area();
        let scale = context.scale_factor as f32;
        let canvas = context.canvas;
        let (cx, cy) = (
            area.center().x + self.camera.pan.0 as f32 * scale,
            area.center().y + self.camera.pan.1 as f32 * scale,
        );
        let unit = f64::from(area.width().min(area.height()) * CHART.box_scale) * self.camera.zoom;
        let screen =
            |[x, y, _]: [f64; 3]| Point::new(cx + (x * unit) as f32, cy - (y * unit) as f32);

        canvas.save();
        canvas.clip_rect(
            freya_engine::prelude::Rect::new(
                area.min_x(),
                area.min_y(),
                area.max_x(),
                area.max_y(),
            ),
            None,
            Some(true),
        );
        let frame = paint(
            self.frame,
            PaintStyle::Stroke,
            self.marks.grid_width * scale,
        );
        let corners: Vec<Point> = (0..8)
            .map(|i| {
                let corner = [
                    if i & 1 == 0 { -1.0 } else { 1.0 },
                    if i & 4 == 0 { -1.0 } else { 1.0 },
                    if i & 2 == 0 { -1.0 } else { 1.0 },
                ];
                screen(project(corner, self.camera.pose))
            })
            .collect();
        for (a, b) in BOX_EDGES {
            canvas.draw_line(corners[a], corners[b], &frame);
        }

        match &*self.plot {
            Plot3D::Mesh { .. } => self.mesh(canvas, screen),
            Plot3D::Points(points) => {
                let (min, span) = normalized(points.iter().map(|p| p[1]));
                let projected: Vec<([f64; 3], f32)> = points
                    .iter()
                    .map(|p| (project(*p, self.camera.pose), ((p[1] - min) / span) as f32))
                    .collect();
                let depths: Vec<f64> = projected.iter().map(|p| p.0[2]).collect();
                for i in back_to_front(&depths) {
                    let (point, t) = projected[i];
                    let radius = self.marks.point_size * scale / 2.0
                        * (1.0 + CHART.depth_scale * point[2] as f32);
                    canvas.draw_circle(
                        screen(point),
                        radius,
                        &paint(mix(self.low, self.high, t), PaintStyle::Fill, 0.0),
                    );
                }
            }
        }
        canvas.restore();
    }
}

#[derive(PartialEq)]
pub struct Chart3D {
    label: Cow<'static, str>,
    plot: Rc<Plot3D>,
    data: Option<String>,
    height: f32,
    style: Theme,
}

impl Chart3D {
    pub fn surface(label: impl Into<Cow<'static, str>>, grid: Vec<Vec<f64>>) -> Self {
        let (vertices, triangles) = surface_triangles(&grid);
        let plot = Plot3D::Mesh {
            vertices,
            triangles,
            closed: false,
        };
        Self {
            data: range_text(grid.iter().flatten().copied(), ""),
            ..Self::new(label, plot)
        }
    }

    pub fn mesh(
        label: impl Into<Cow<'static, str>>,
        vertices: &[[f64; 3]],
        triangles: Vec<[u32; 3]>,
    ) -> Self {
        let vertices = fit(vertices);
        Self::new(
            label,
            Plot3D::Mesh {
                triangles: triangles
                    .into_iter()
                    .filter(|corners| corners.iter().all(|i| (*i as usize) < vertices.len()))
                    .collect(),
                vertices,
                closed: true,
            },
        )
    }

    pub fn points(label: impl Into<Cow<'static, str>>, points: Vec<[f64; 3]>) -> Self {
        Self::new(label, Plot3D::Points(points))
    }

    fn new(label: impl Into<Cow<'static, str>>, plot: Plot3D) -> Self {
        Self {
            label: label.into(),
            plot: Rc::new(plot),
            data: None,
            height: CHART.height_3d,
            style: Theme::tengen(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(ChartStyle) -> ChartStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }
}

fn view_title(view: View) -> &'static str {
    match view {
        View::Free => text!("view-free"),
        View::Custom => text!("view-custom"),
        View::Front => text!("view-front"),
        View::Top => text!("view-top"),
        View::Side => text!("view-side"),
        View::Isometric => text!("view-isometric"),
    }
}

const AZIMUTH: (f64, f64) = (-180.0, 180.0);
const INCLINATION: (f64, f64) = (-90.0, 90.0);

fn zoom_range() -> (f64, f64) {
    (f64::from(CHART.zoom_min), f64::from(CHART.zoom_max))
}

fn coordinate(
    (style, paints): (&ChartStyle, &Paints),
    label: &'static str,
    value: State<f32>,
) -> Element {
    rect()
        .width(Size::fill())
        .direction(Direction::Horizontal)
        .cross_align(Alignment::Center)
        .spacing(style.group_spacing)
        .child(
            rect()
                .width(Size::px(style.axis_width * 2.0))
                .child(crate::style::text(
                    label,
                    style.title_font,
                    ink(paints, &style.axis_label),
                )),
        )
        .child(
            rect()
                .width(Size::flex(1.0))
                .child(LevelSlider::new(label, value)),
        )
        .into_element()
}

fn view_index(view: View) -> usize {
    View::ALL.iter().position(|v| *v == view).unwrap_or(0)
}

fn keep_custom(mut custom: State<Camera>, mut units: [State<f32>; 3], next: Camera) {
    custom.set(next);
    units[0].set(to_unit(next.pose.azimuth, AZIMUTH));
    units[1].set(to_unit(next.pose.inclination, INCLINATION));
    units[2].set(to_unit(next.zoom, zoom_range()));
}

impl Component for Chart3D {
    fn render(&self) -> impl IntoElement {
        let style: ChartStyle = resolve(&self.style);
        let paints = Paints::current(ControlState::default());
        let start = Camera::at(Pose {
            azimuth: f64::from(CHART.azimuth),
            inclination: f64::from(CHART.inclination),
        });
        let mut free = use_state(|| start);
        let custom = use_state(|| start);
        let units = [
            use_state(|| to_unit(start.pose.azimuth, AZIMUTH)),
            use_state(|| to_unit(start.pose.inclination, INCLINATION)),
            use_state(|| to_unit(start.zoom, zoom_range())),
        ];
        let mut selection = use_state(|| view_index(View::Free));
        let mut drag = use_state(|| None::<(f64, f64, Camera, bool)>);
        let held = use_held_modifiers();
        let current = View::ALL[*selection.read()];
        let camera = match current {
            View::Free => *free.read(),
            View::Custom => Camera {
                pose: Pose {
                    azimuth: from_unit(*units[0].read(), AZIMUTH),
                    inclination: from_unit(*units[1].read(), INCLINATION),
                },
                zoom: from_unit(*units[2].read(), zoom_range()),
                ..*custom.read()
            },
            fixed => Camera::at(fixed.pose().unwrap_or(start.pose)),
        };
        let views = View::ALL.into_iter().fold(
            SegmentedControl::new(text!("view"), selection),
            |control, v| control.segment(view_title(v)),
        );
        let readout = text!(
            "camera-readout",
            azimuth = format!("{:.0}", camera.pose.azimuth),
            inclination = format!("{:.0}", camera.pose.inclination),
            zoom = format!("{:.1}", camera.zoom)
        );
        let degrees = f64::from(CHART.drag_degrees);
        let coordinates = (current == View::Custom).then(|| {
            rect()
                .width(Size::fill())
                .direction(Direction::Vertical)
                .spacing(style.group_spacing)
                .child(coordinate(
                    (&style, &paints),
                    text!("camera-azimuth"),
                    units[0],
                ))
                .child(coordinate(
                    (&style, &paints),
                    text!("camera-inclination"),
                    units[1],
                ))
                .child(coordinate(
                    (&style, &paints),
                    text!("camera-zoom"),
                    units[2],
                ))
        });
        let chart = rect()
            .width(Size::fill())
            .direction(Direction::Vertical)
            .spacing(style.group_spacing)
            .a11y_role(AccessibilityRole::Figure)
            .a11y_alt(&*self.label)
            .child(views)
            .maybe_child(coordinates)
            .child(
                rect()
                    .width(Size::fill())
                    .height(Size::px(self.height))
                    .cursor(drag.read().is_some().then_some(CursorIcon::Grabbing))
                    .on_mouse_down(move |event: Event<MouseEventData>| {
                        let pan = held.peek().contains(Modifiers::SHIFT)
                            || event.button == Some(MouseButton::Right);
                        let at = event.global_location;
                        if current != View::Custom {
                            free.set(camera);
                            selection.set_if_modified(view_index(View::Free));
                        }
                        drag.set(Some((at.x, at.y, camera, pan)));
                    })
                    .on_global_pointer_move(move |event: Event<PointerEventData>| {
                        let Some((x, y, from, pan)) = *drag.peek() else {
                            return;
                        };
                        let at = event.global_location();
                        let (dx, dy) = (at.x - x, at.y - y);
                        let next = if pan {
                            from.pan_by(dx, dy)
                        } else {
                            from.orbit(dx, dy, degrees)
                        };
                        if View::ALL[*selection.peek()] == View::Custom {
                            keep_custom(custom, units, next);
                        } else {
                            free.set(next);
                        }
                    })
                    .on_global_pointer_up(move |_| {
                        if drag.peek().is_some() {
                            drag.set(None);
                        }
                    })
                    .on_wheel(move |event: Event<WheelEventData>| {
                        let next = camera.zoom_by(
                            event.delta_y,
                            f64::from(CHART.wheel_zoom),
                            zoom_range(),
                        );
                        if current == View::Custom {
                            keep_custom(custom, units, next);
                        } else {
                            free.set(next);
                            selection.set_if_modified(view_index(View::Free));
                        }
                    })
                    .child(described(
                        Space {
                            plot: self.plot.clone(),
                            camera,
                            low: series_color(&style, &paints, 0),
                            high: series_color(&style, &paints, 2),
                            frame: ink(&paints, &style.grid),
                            marks: Marks::of(&style),
                            layout: crate::glass::layout(
                                Size::fill(),
                                Size::fill(),
                                Position::default(),
                            ),
                        },
                        self.data.clone(),
                    )),
            )
            .child(
                rect()
                    .width(Size::fill())
                    .direction(Direction::Horizontal)
                    .cross_align(Alignment::Center)
                    .spacing(style.group_spacing)
                    .child(
                        rect()
                            .a11y_role(AccessibilityRole::Label)
                            .a11y_alt(readout.clone())
                            .child(crate::style::text(
                                readout,
                                style.title_font,
                                ink(&paints, &style.axis_label),
                            )),
                    )
                    .maybe(current != View::Custom, |el| {
                        el.child(
                            Button::new(text!("camera-keep"))
                                .size(ControlSize::Small)
                                .on_press(move |_| {
                                    keep_custom(custom, units, camera);
                                    selection.set(view_index(View::Custom));
                                }),
                        )
                    }),
            );
        track_modifiers(chart, held)
    }
}
