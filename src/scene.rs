use crate::data::{Portfolio, Quote};
use crate::phase::{Phases, Point, Settings};
use crate::ui::{Dimension, Mode, View};
use bevy::{
    asset::{RenderAssetUsages, load_internal_asset, uuid_handle},
    core_pipeline::tonemapping::Tonemapping,
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
use chrono::NaiveDate;

pub const WIDTH: f32 = 26.;
// The area beyond the measured window tapers over a tenth of its time span.
pub const FADE_WIDTH: f32 = WIDTH * 0.10;
pub const HEIGHT: f32 = 6.8;
pub const DEPTH: f32 = 8.5;
const CHUNK_DAYS: i64 = 90;
const SHADER: Handle<Shader> = uuid_handle!("e9a2add8-94c9-4993-b56c-946bd8bf5e98");

#[derive(Clone, Copy)]
pub struct WindowQuotes {
    pub base: Quote,
    pub last: Quote,
}

impl WindowQuotes {
    pub fn change(self, close: f64) -> f64 {
        (close / self.base.close - 1.) * 100.
    }
}

#[derive(Resource)]
pub struct Chart {
    pub low: f64,
    pub tick: f64,
    pub lanes: Vec<f32>,
    pub windows: Vec<Option<WindowQuotes>>,
    dates: Option<(NaiveDate, NaiveDate)>,
    scaled_assets: Vec<usize>,
}

impl Chart {
    pub fn new(data: &Portfolio) -> Self {
        let mut peaks: Vec<_> = data
            .assets
            .iter()
            .enumerate()
            .map(|(i, a)| {
                (
                    i,
                    a.quotes
                        .iter()
                        .map(|q| a.change(q.close))
                        .fold(0., f64::max),
                )
            })
            .collect();
        peaks.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut lanes = vec![0.; peaks.len()];
        if peaks.len() > 1 {
            for (rank, &(i, _)) in peaks.iter().enumerate() {
                lanes[i] = DEPTH * (0.5 - rank as f32 / (peaks.len() - 1) as f32);
            }
        }
        Self {
            low: 0.,
            tick: 1.,
            lanes,
            windows: vec![None; peaks.len()],
            dates: None,
            scaled_assets: vec![],
        }
    }

    pub fn update(&mut self, data: &Portfolio, dates: (NaiveDate, NaiveDate), scaled: &[usize]) {
        if self.dates == Some(dates) && self.scaled_assets == scaled {
            return;
        }
        self.dates = Some(dates);
        self.scaled_assets.clear();
        self.scaled_assets.extend_from_slice(scaled);
        let (start, end) = dates;
        let (mut low, mut high) = (0_f64, 0_f64);
        for (i, (asset, stats)) in data.assets.iter().zip(&mut self.windows).enumerate() {
            let quotes = &asset.quotes;
            if quotes[0].date > end || quotes.last().unwrap().date < start {
                *stats = None;
                continue;
            }
            let first = quotes
                .partition_point(|q| q.date <= start)
                .saturating_sub(1);
            let stop = quotes.partition_point(|q| q.date <= end);
            let window = WindowQuotes {
                base: quotes[first],
                last: quotes[stop - 1],
            };
            *stats = Some(window);
            if !scaled.is_empty() && !scaled.contains(&i) {
                continue;
            }
            let mut include = |price| {
                let value = window.change(price);
                low = low.min(value);
                high = high.max(value);
            };
            for q in &quotes[first..stop] {
                include(q.close);
            }
            // A fractional scroll can expose part of the adjacent segment.
            // Only its value at the edge belongs in the visible scale.
            if first > 0 && quotes[first].date == start {
                include(interpolate(quotes[first - 1], quotes[first], start, -1.));
            }
            if let Some(&next) = quotes.get(stop) {
                include(interpolate(window.last, next, end, 1.));
            }
        }
        // Four fixed grid divisions. Round outwards so every visible ridge fits.
        let rough = ((high - low) / 4.).max(0.125);
        let unit = 10_f64.powf(rough.log10().floor());
        // An equity cannot lose more than its entire opening price. Large
        // decade-long gains otherwise reserve thousands of percent below zero.
        let lower_bound = |step: f64| ((low / step).floor() * step).max(-100.);
        let tick = [1., 1.5, 2., 2.5, 3., 4., 5., 7.5, 10., 15., 20.]
            .into_iter()
            .map(|x| x * unit)
            .find(|&s| lower_bound(s) + 4. * s >= high)
            .unwrap();
        self.low = lower_bound(tick);
        self.tick = tick;
    }

    pub fn y(&self, change: f64) -> f32 {
        HEIGHT * ((change - self.low) / (4. * self.tick)) as f32
    }
}

fn interpolate(a: Quote, b: Quote, day: NaiveDate, offset: f64) -> f64 {
    let elapsed = (day - a.date).num_days() as f64 + offset;
    let duration = (b.date - a.date).num_days() as f64;
    a.close + (b.close - a.close) * (elapsed / duration).clamp(0., 1.)
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct RibbonMaterial {
    #[uniform(0)]
    scale: Vec4,
    #[uniform(1)]
    selected: f32,
    #[uniform(1)]
    fade_edges: Vec2,
    sort_bias: f32,
}

impl Material for RibbonMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.clone().into()
    }
    fn fragment_shader() -> ShaderRef {
        SHADER.clone().into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn depth_bias(&self) -> f32 {
        self.sort_bias
    }
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

pub struct RibbonPlugin;
impl Plugin for RibbonPlugin {
    fn build(&self, app: &mut App) {
        load_internal_asset!(app, SHADER, "ribbon.wgsl", Shader::from_wgsl);
        app.add_plugins(MaterialPlugin::<RibbonMaterial>::default());
    }
}

#[derive(Component)]
pub struct Chunk {
    pub asset: usize,
    mode: Mode,
    span: ChunkSpan,
}

#[derive(Clone, Copy)]
enum ChunkSpan {
    Observations { first: f64, last: f64 },
    BeforeFirst(f64),
    AfterLast(f64),
}

impl ChunkSpan {
    fn placement(self, fade_days: f64, units_per_day: f32) -> (f64, f64, f32) {
        match self {
            Self::Observations { first, last } => (first, last, units_per_day),
            Self::BeforeFirst(day) => (day - fade_days, day, FADE_WIDTH),
            Self::AfterLast(day) => (day, day + fade_days, FADE_WIDTH),
        }
    }
}
#[derive(Resource)]
pub struct LayerMaterials(Vec<Handle<RibbonMaterial>>);

fn linear(rgb: [u8; 3], alpha: f32) -> [f32; 4] {
    let c = Color::srgb_u8(rgb[0], rgb[1], rgb[2]).to_linear();
    [c.red, c.green, c.blue, alpha]
}

fn ribbon(quotes: &[Quote], rgb: [u8; 3]) -> Mesh {
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let mut values = Vec::new();
    let mut indices = Vec::new();
    let mut column = |day, close| {
        let base = positions.len() as u32;
        // The dummy ridge height reserves the full plot height for frustum culling.
        // The shader positions it at the actual close within the visible return scale.
        for (height, offset, alpha) in [
            (-0.07, 0., 0.025),
            (HEIGHT, -0.035, 0.32),
            (HEIGHT, -0.035, 1.),
            (HEIGHT, 0.028, 1.),
        ] {
            positions.push([day, height, 0.]);
            values.push([close, offset]);
            colors.push(linear(rgb, alpha));
        }
        if base > 0 {
            for offset in [0, 2] {
                let b = base + offset;
                indices.extend([b - 4, b, b + 1, b - 4, b + 1, b - 3]);
            }
        }
    };
    for q in quotes {
        column((q.date - quotes[0].date).num_days() as f32, q.close as f32);
    }
    if quotes.len() == 1 {
        // Unit-width endpoint mesh. Its draw transform sets the fade length.
        column(1., quotes[0].close as f32);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, values)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}

#[derive(Component)]
pub struct ChartGrid;

fn grid(chart: &Chart) -> Mesh {
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let mut line = |a, b, rgb| {
        positions.extend([a, b]);
        colors.extend([linear(rgb, 1.); 2]);
    };
    let w = WIDTH / 2.;
    let d = DEPTH / 2.;
    for &z in &chart.lanes {
        line([-w, -0.07, z], [w, -0.07, z], [42, 54, 66]);
    }
    for step in 0..=4 {
        let x = -w + WIDTH * step as f32 / 4.;
        let y = HEIGHT * step as f32 / 4.;
        line([x, -0.07, -d], [x, -0.07, d], [42, 54, 66]);
        line([x, 0., -d - 0.04], [x, HEIGHT, -d - 0.04], [32, 43, 52]);
        line([-w, y, -d - 0.04], [w, y, -d - 0.04], [42, 54, 66]);
    }
    Mesh::new(PrimitiveTopology::LineList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

pub fn load_layers(
    mut commands: Commands,
    data: Res<Portfolio>,
    chart: Res<Chart>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut ribbons: ResMut<Assets<RibbonMaterial>>,
) {
    let mut handles = Vec::new();
    for (i, asset) in data.assets.iter().enumerate() {
        // All ribbons are parallel, and the camera stays on their +Z side. Sort
        // every chunk in a lane together so alpha blending is continuous at seams.
        let lane_order = (chart.lanes[i] / DEPTH + 0.5) * (data.assets.len() - 1) as f32;
        let material = ribbons.add(RibbonMaterial {
            selected: 0.,
            fade_edges: Vec2::new(-WIDTH / 2., WIDTH / 2.),
            sort_bias: lane_order * WIDTH * (data.days() + 2) as f32,
            scale: Vec4::new(1., 0., 1., FADE_WIDTH),
        });
        let quotes = &asset.quotes;
        let mut first = 0;
        while first + 1 < quotes.len() {
            // Neighboring chunks share their endpoint so holidays and boundaries have no seams.
            let count = quotes[first..]
                .partition_point(|q| (q.date - quotes[first].date).num_days() < CHUNK_DAYS);
            let last = (first + count).min(quotes.len() - 1);
            commands.spawn((
                Chunk {
                    asset: i,
                    mode: Mode::Price,
                    span: ChunkSpan::Observations {
                        first: data.day_center(quotes[first].date),
                        last: data.day_center(quotes[last].date),
                    },
                },
                Mesh3d(meshes.add(ribbon(&quotes[first..=last], asset.rgb))),
                MeshMaterial3d(material.clone()),
                Transform::default(),
                Visibility::Hidden,
            ));
            first = last;
        }
        let first_quote = &quotes[0];
        let last_quote = quotes.last().unwrap();
        for (quote, span) in [
            (
                first_quote,
                ChunkSpan::BeforeFirst(data.day_center(first_quote.date)),
            ),
            (
                last_quote,
                ChunkSpan::AfterLast(data.day_center(last_quote.date)),
            ),
        ] {
            commands.spawn((
                Chunk {
                    asset: i,
                    span,
                    mode: Mode::Price,
                },
                Mesh3d(meshes.add(ribbon(std::slice::from_ref(quote), asset.rgb))),
                MeshMaterial3d(material.clone()),
                Transform::default(),
                Visibility::Hidden,
            ));
        }
        handles.push(material);
    }
    commands.insert_resource(LayerMaterials(handles));
    commands.spawn((
        ChartGrid,
        Mesh3d(meshes.add(grid(&chart))),
        MeshMaterial3d(materials.add(StandardMaterial {
            unlit: true,
            ..default()
        })),
    ));
}

pub fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Tonemapping::None,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: bevy::camera::ScalingMode::FixedVertical {
                viewport_height: 1.,
            },
            ..OrthographicProjection::default_3d()
        }),
        Transform::from_xyz(10., 14., 24.).looking_at(Vec3::new(0., HEIGHT / 2., 0.), Vec3::Y),
    ));
}

pub fn phase_y(degrees: f32) -> f32 {
    HEIGHT * (degrees + 180.) / 360.
}

// A wrapped angle crosses the top and bottom edges at the same instant.
pub(crate) fn wrap_crossing(a: f32, b: f32) -> Option<(f32, f32)> {
    if (b - a).abs() <= 180. {
        return None;
    }
    let edge = if a > b { 180. } else { -180. };
    let delta = b + 2. * edge - a;
    let t = if delta == 0. { 0.5 } else { (edge - a) / delta };
    Some((t, edge))
}

fn phase_mesh(points: &[Point], rgb: [u8; 3]) -> Option<Mesh> {
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let mut uv = Vec::new();
    let mut indices = Vec::new();
    let color = linear(rgb, 1.);
    let day = |p: &Point| (p.date - points[0].date).num_days() as f32;
    let mut strip = |a: (f32, f32, f32), b: (f32, f32, f32)| {
        let base = positions.len() as u32;
        for (x, degrees, strength) in [a, b] {
            let y = phase_y(degrees);
            for (height, offset, alpha) in [
                (HEIGHT / 2., 0., 0.04),
                (y, 0., 0.17),
                (y, -0.045, 1.),
                (y, 0.045, 1.),
            ] {
                positions.push([x, height, 0.]);
                uv.push([-1., offset]);
                colors.push([color[0], color[1], color[2], alpha * strength.sqrt()]);
            }
        }
        for j in [base, base + 2] {
            indices.extend([j, j + 4, j + 5, j, j + 5, j + 1]);
        }
    };
    for (i, p) in points.iter().enumerate() {
        let Some(r) = p.reading else {
            continue;
        };
        let a = (day(p), r.degrees, r.strength);
        let Some((next, s)) = points.get(i + 1).and_then(|q| Some((q, q.reading?))) else {
            if i == 0 || points[i - 1].reading.is_none() {
                strip((a.0 - 0.12, a.1, a.2), (a.0 + 0.12, a.1, a.2));
            }
            continue;
        };
        let b = (day(next), s.degrees, s.strength);
        if let Some((t, edge)) = wrap_crossing(a.1, b.1) {
            let x = a.0 + t * (b.0 - a.0);
            let strength = a.2 + t * (b.2 - a.2);
            strip(a, (x, edge, strength));
            strip((x, -edge, strength), b);
        } else {
            strip(a, b);
        }
    }
    if indices.is_empty() {
        return None;
    }
    Some(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices)),
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "Bevy injects scene system parameters"
)]
pub fn phase_layers(
    mut commands: Commands,
    phases: Res<Phases>,
    data: Res<Portfolio>,
    handles: Res<LayerMaterials>,
    old: Query<(Entity, &Chunk)>,
    view: Res<View>,
    mut built: Local<Option<Settings>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    if view.dimension != Dimension::Layers || view.mode != Mode::Phase || *built == phases.settings
    {
        return;
    }
    *built = phases.settings;
    for (entity, chunk) in &old {
        if chunk.mode == Mode::Phase {
            commands.entity(entity).despawn();
        }
    }
    for (asset, points) in phases.series.iter().enumerate() {
        let mut first = 0;
        while first < points.len() {
            let count = points[first..]
                .partition_point(|p| (p.date - points[first].date).num_days() < CHUNK_DAYS);
            let last = (first + count).min(points.len() - 1);
            if let Some(mesh) = phase_mesh(&points[first..=last], data.assets[asset].rgb) {
                let span = ChunkSpan::Observations {
                    first: data.day_center(points[first].date),
                    last: data.day_center(points[last].date),
                };
                commands.spawn((
                    Chunk {
                        asset,
                        mode: Mode::Phase,
                        span,
                    },
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(handles.0[asset].clone()),
                    Transform::default(),
                    Visibility::Hidden,
                ));
            }
            if last + 1 == points.len() {
                break;
            }
            first = last;
        }
    }
}

#[derive(PartialEq)]
pub struct LayerState {
    viewport: (f64, f64),
    value_scale: (f64, f64),
    selected: usize,
    visible: Vec<usize>,
    dimension: Dimension,
    mode: Mode,
    settings: Settings,
}

#[expect(
    clippy::too_many_arguments,
    reason = "Bevy injects scene system parameters"
)]
pub fn scroll_layers(
    view: Res<View>,
    data: Res<Portfolio>,
    chart: Res<Chart>,
    handles: Res<LayerMaterials>,
    mut materials: ResMut<Assets<RibbonMaterial>>,
    mut chunks: Query<(&Chunk, &mut Transform, &mut Visibility)>,
    mut previous: Local<Option<LayerState>>,
    mut grid: Single<&mut Visibility, (With<ChartGrid>, Without<Chunk>)>,
) {
    let time = &view.timeline;
    let visible: Vec<_> = (0..data.assets.len())
        .filter(|&i| view.visible(i))
        .collect();
    let state = LayerState {
        viewport: (time.left, time.span),
        value_scale: (chart.low, chart.tick),
        selected: view.selected,
        visible,
        dimension: view.dimension,
        mode: view.mode,
        settings: view.phase,
    };
    if previous.as_ref() == Some(&state) {
        return;
    }
    *previous = Some(state);
    grid.set_if_neq(if view.dimension == Dimension::Flat {
        Visibility::Hidden
    } else {
        Visibility::Visible
    });
    if view.dimension == Dimension::Flat {
        for (_, _, mut vis) in &mut chunks {
            vis.set_if_neq(Visibility::Hidden);
        }
        return;
    }
    for (i, (stats, handle)) in chart.windows.iter().zip(&handles.0).enumerate() {
        let (scale, fade_edges) = if view.mode == Mode::Phase {
            (
                Vec4::new(1., 0., 1., FADE_WIDTH),
                Vec2::new(-WIDTH / 2., WIDTH / 2.),
            )
        } else if let Some(stats) = stats {
            let scale = Vec4::new(
                stats.base.close as f32,
                chart.low as f32,
                HEIGHT / (4. * chart.tick) as f32,
                FADE_WIDTH,
            );
            let quotes = &data.assets[i].quotes;
            let x_at = |q: &Quote| WIDTH * (time.fraction(data.day_center(q.date)) - 0.5);
            (
                scale,
                Vec2::new(
                    x_at(&quotes[0]).max(-WIDTH / 2.),
                    x_at(quotes.last().unwrap()).min(WIDTH / 2.),
                ),
            )
        } else {
            continue;
        };
        let selected = f32::from(i == view.selected);
        if materials.get(handle).is_some_and(|m| {
            m.scale != scale || m.selected != selected || m.fade_edges != fade_edges
        }) {
            let material = materials.get_mut(handle).unwrap();
            material.scale = scale;
            material.selected = selected;
            material.fade_edges = fade_edges;
        }
    }
    let scale = WIDTH / time.span as f32;
    let fade_days = time.span * f64::from(FADE_WIDTH / WIDTH);
    for (chunk, mut pose, mut visibility) in &mut chunks {
        let (first, last, x_scale) = chunk.span.placement(fade_days, scale);
        let visible = chunk.mode == view.mode
            && view.visible(chunk.asset)
            && (view.mode == Mode::Phase || chart.windows[chunk.asset].is_some())
            && first <= time.right() + fade_days
            && last >= time.left - fade_days;
        visibility.set_if_neq(if visible {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
        if visible {
            pose.set_if_neq(
                Transform::from_xyz(
                    WIDTH * (time.fraction(first) - 0.5),
                    0.,
                    chart.lanes[chunk.asset],
                )
                .with_scale(Vec3::new(x_scale, 1., 1.)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_wraps_at_the_boundary_in_both_directions() {
        assert_eq!(wrap_crossing(175., -165.), Some((0.25, 180.)));
        assert_eq!(wrap_crossing(-165., 175.), Some((0.75, -180.)));
        assert_eq!(wrap_crossing(-180., 180.), Some((0.5, -180.)));
        assert_eq!(wrap_crossing(80., -20.), None);
        assert_eq!((phase_y(-180.), phase_y(180.)), (0., HEIGHT));
    }
}
