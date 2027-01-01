use std::collections::VecDeque;

use eframe::egui::{self, RichText};
use viboceros_command::interface::RectSelectionMode;
use viboceros_command::{
    CommandRegistry, format_interp_curve_options, parse_curve_closure, parse_curve_degree,
    parse_interp_curve_options, update_interp_curve_options,
};
use viboceros_document::{
    Document, DocumentError, Geometry, ObjectId, SelectionMode, suggested_layer_color,
};
use viboceros_geometry::{
    CircularArc3, ControlPointCurveClosure, Frame3, MeshCapFaceStyle, Point3, Tolerance,
};

use crate::sidebar::{DocumentSidebar, SidebarAction};
#[cfg(test)]
use crate::viewport::GridSettings;
use crate::viewport::{
    CircularSelectionInput, DisplayMode, DraftingInput, EndMarkerKind, EndMarkerOptions,
    FacePickMode, FenceSelectionInput, LassoSelectionInput, NamedViewSnapshot, SelectionChoice,
    SelectionClick, SelectionWindow, ViewKind, Viewport, ViewportInput, ViewportOutput,
    ZoomExtentsBorders, ZoomTargetInput, collect_end_markers,
};

const MAX_LOG_ENTRIES: usize = 100;
const DEFAULT_ZOOM_SCALE: f64 = 0.9;

#[derive(Clone, Copy, Debug)]
enum ZoomTargetState {
    PickTarget,
    PickWindow { target: Point3, viewport: usize },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum CircularSelectionState {
    PickCenter(viboceros_command::interface::RectSelectionMode),
    PickRadius {
        mode: viboceros_command::interface::RectSelectionMode,
        center: egui::Pos2,
        viewport: usize,
    },
}

#[derive(Clone, Debug)]
struct FenceSelectionState {
    viewport: Option<usize>,
    points: Vec<Point3>,
    mode: SelectionMode,
    curve_pick: bool,
}

#[derive(Clone, Debug)]
struct LassoSelectionState {
    viewport: Option<usize>,
    points: Vec<egui::Pos2>,
    mode: RectSelectionMode,
    selection_mode: SelectionMode,
}

#[derive(Clone, Debug)]
struct SelectionMenu {
    choice: SelectionChoice,
    contacts: Vec<crate::viewport::CurveContact>,
    highlighted: usize,
}

#[derive(Clone, Debug)]
struct EndAnalysisState {
    sources: Vec<ObjectId>,
    options: EndMarkerOptions,
    current: usize,
    all_active: bool,
    marker_color: egui::Color32,
    use_single_marker_color: bool,
}

impl EndAnalysisState {
    fn new(sources: Vec<ObjectId>) -> Self {
        Self {
            sources,
            options: EndMarkerOptions::default(),
            current: 0,
            all_active: false,
            marker_color: egui::Color32::from_rgb(170, 35, 150),
            use_single_marker_color: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum EndAnalysisPickMode {
    Show,
    Add,
    Remove,
}

#[derive(Clone, Debug)]
struct EndAnalysisPick {
    mode: EndAnalysisPickMode,
    before: Option<EndAnalysisState>,
    started: bool,
}

impl SelectionMenu {
    fn highlighted_click(&self) -> SelectionClick {
        SelectionClick {
            object_id: self.choice.object_ids.get(self.highlighted).copied(),
            mode: self.choice.mode,
        }
    }

    fn is_original_pick(&self, viewport: usize, pointer: egui::Pos2) -> bool {
        viewport == self.choice.viewport && self.choice.pointer.distance(pointer) <= 8.0
    }

    fn cycle(&mut self) {
        self.highlighted = (self.highlighted + 1) % self.choice.object_ids.len();
    }
}

mod chain_selection;
mod command_file;
mod command_line;
mod component_selection;
mod control_polygon;
mod copy_options;
mod crease;
mod curve_extraction_subcurve;
mod edge_pattern_selection;
mod extract_points;
mod layer_prompt;
mod length_measurement;
mod revolve;
mod use_extrusions;
#[cfg(test)]
pub(crate) use extract_points::native as extract_points_native;
mod extract_surface;
mod insert_point;
mod merge_coplanar_face;
mod nurbs_conversion;
mod shell;
mod shrink_trimmed;
mod soft_crease;
mod subd_display;
mod subd_spin_edge;
mod subdivide;
mod to_subd;
#[cfg(test)]
use command_line::command_completions;
mod align;
mod angle;
mod arc;
mod arc_deform;
mod arc_extension;
mod arc_length;
mod arc_tilted;
mod circle;
mod circle_around;
mod circle_deform;
mod tangent;
use circle::CircleSizeMode;
mod analysis_mesh;
mod apply_curves;
mod array_curve_surface;
mod array_surface;
mod bend_prompt;
mod blend_surface;
mod block_add;
mod block_edit;
mod block_manager;
mod blocks;
mod boolean_solids;
mod boolean_two;
mod catenary;
mod conic;
mod construction_plane;
mod contour;
mod curvature;
mod curvature_analysis;
mod curvature_graph;
mod curve_apex;
mod curve_array;
mod curve_boolean;
mod curve_chamfer;
mod curve_connect;
mod curve_extend;
mod curve_match;
mod curve_deviation;
mod curve_extrusion;
mod curve_fillet;
mod curve_offset;
mod curve_preview;
mod curve_prompt;
mod curve_seam;
mod surface_seam;
mod curve_selection;
mod cutting_preview;
mod direction;
mod direction_analysis;
mod distance;
mod distribute;
mod domain;
mod draft_angle_analysis;
mod draft_worker;
mod drafting_controls;
mod drafting_input;
mod edge_analysis;
mod edge_commands;
mod edge_fillet;
mod ellipse;
mod ellipsoid;
mod evaluate_point;
mod evaluate_uv;
mod extrude_surface;
mod extrude_surface_apex;
mod extrude_surface_path;
mod extrude_tapered;
mod face_create;
mod fillet_corners;
mod fillet_surface;
mod flow;
mod grid_settings;
mod group_prompt;
mod hyperbola;
mod interactive_cancel;
mod interactive_start;
mod interactive_state;
mod interface;
mod loft;
mod match_surface;
mod prompt_cancel;
mod selection_input;
mod selection_menu;
mod shortcuts;
mod sidebar;
mod sweep;
mod sweep_two_rails;
mod ui;
mod viewport_input;
use interactive_state::{
    InteractiveCommand, InteractiveCurveExtensionJoin, InteractiveCurveExtensionStyle,
    InteractiveIsocurveDirection, InteractiveScaleKind,
};
mod arc_blend;
mod blend_curve;
#[cfg(test)]
mod crease_native_tests;
mod curve_line;
mod curve_portion;
mod extrude_subd;
mod inset;
mod intersect_two_sets;
mod iplane;
mod length;
mod line_input;
mod line_normal;
mod line_reference;
mod maelstrom_prompt;
mod mesh_face_prompt;
mod mirror;
mod move_normal;
mod named_view;
mod nested_measurement;
mod object_selection;
mod offset_mesh;
mod offset_subd;
mod offset_surface;
mod orient_curve;
mod orient_edge;
mod orient_points;
mod orient_surface;
mod parabola;
mod paraboloid;
mod pipe;
mod planar_boolean;
mod plane_primitives;
mod plane_surface;
mod point_deviation;
mod point_grid;
mod point_input;
mod points;
mod polygon;
mod polyline;
mod polyline_on_mesh;
mod preferences;
mod project;
mod project_plane;
mod pyramid;
mod radius;
mod rail_revolve;
mod rectangle;
mod rectangle_primitives;
mod refinement;
mod remap_cplane;
mod reparameterize;
mod replace_block;
mod ribbon;
mod scale_by_plane;
mod scale_nu;
mod scale_positions;
mod section;
mod select_uv_rows;
mod set_point;
mod set_view;
mod short_path;
mod silhouette;
mod smooth;
mod snapping;
mod solid_axial;
mod sphere;
mod spiral;
mod srf_pt;
mod stretch_prompt;
mod subcurve_direction;
mod subcurve_preview;
mod subcurve_prompt;
mod subd_axial;
mod subd_ellipsoid;
#[cfg(test)]
#[path = "../crates/viboceros-command/tests/support/subd.rs"]
#[allow(dead_code)]
mod subd_native_tests;
mod subd_sphere;
#[cfg(test)]
#[path = "../crates/viboceros-geometry/tests/support/subdivision_native.rs"]
#[allow(dead_code)]
mod subdivision_native_tests;
mod surface_curve_offset;
mod surface_flow;
mod surface_interpolation;
mod surface_point_grid;
mod surface_rebuild;
mod taper_prompt;
mod toolbar;
mod torus;
mod transform_prompt;
mod transform_sources;
mod translation_prompt;
mod tween_surfaces;
mod twist_prompt;
mod unjoin_edge;
mod untrim_holes;
mod uv_subcurve_input;
mod viewport_layout;
mod weight;
mod zoom_target;
use point_input::{plane_radius_exceeds_tolerance, plane_rectangle_exceeds_tolerance};

const DEFAULT_VIEWPORT_POSITIONS: [[f64; 4]; 4] = [
    [0.0, 0.5, 0.0, 0.5],
    [0.5, 1.0, 0.0, 0.5],
    [0.0, 0.5, 0.5, 1.0],
    [0.5, 1.0, 0.5, 1.0],
];

const THREE_VIEWPORT_POSITIONS: [[f64; 4]; 3] = [
    [0.0, 0.5, 0.0, 1.0],
    [0.5, 1.0, 0.0, 0.5],
    [0.5, 1.0, 0.5, 1.0],
];

fn viewport_rect(available: egui::Rect, position: [f64; 4]) -> egui::Rect {
    let [left, right, top, bottom] = position;
    let width = available.width();
    let height = available.height();
    let rect = egui::Rect::from_min_max(
        egui::pos2(
            available.left() + width * left as f32,
            available.top() + height * top as f32,
        ),
        egui::pos2(
            available.left() + width * right as f32,
            available.top() + height * bottom as f32,
        ),
    );
    rect.shrink(
        1.0_f32
            .min(rect.width() * 0.25)
            .min(rect.height() * 0.25)
            .max(0.0),
    )
}

pub(crate) mod headless;

pub struct VibocerosApp {
    document: Document,
    document_path: Option<std::path::PathBuf>,
    commands: CommandRegistry,
    draft_pull_source: draft_angle_analysis::Source,
    command_input: String,
    command_file: command_file::State,
    layer_prompt: Option<layer_prompt::Prompt>,
    command_log: VecDeque<String>,
    command_capture: Option<Vec<String>>,
    command_line: command_line::CommandLineState,
    viewports: Vec<Viewport>,
    named_views: viboceros_command::named_view::NamedViews<NamedViewSnapshot>,
    named_cplanes: viboceros_command::named_view::NamedViews<viboceros_io::ThreeDmNamedCPlane>,
    active_viewport: usize,
    maximized_viewport: Option<usize>,
    viewport_positions: Vec<[f64; 4]>,
    four_view_projection: viboceros_command::interface::FourViewProjection,
    viewport_tabs_visible: bool,
    viewport_tab_alignment: viboceros_command::interface::ViewportTabAlignment,
    viewport_tab_rename: Option<viewport_layout::ViewportTabRename>,
    osnap: bool,
    snaps: snapping::SnapControls,
    circle_project_osnap: bool,
    smart_track: bool,
    grid_snap: bool,
    ortho: bool,
    ortho_snap_to_cplane_z: bool,
    planar: bool,
    ortho_angle: viboceros_command::interface::OrthoAngle,
    zoom_scale: f64,
    zoom_extents_borders: ZoomExtentsBorders,
    named_view_policy: viboceros_command::named_view::NamedViewPolicy,
    zoom_window_pending: bool,
    zoom_factor_pending: Option<usize>,
    snap_size_pending: Option<(viboceros_command::interface::ViewportTarget, usize)>,
    grid_settings_open: bool,
    grid_settings_apply_to: viboceros_command::interface::ViewportTarget,
    end_analysis: Option<EndAnalysisState>,
    end_analysis_pick: Option<EndAnalysisPick>,
    selection_window_override: Option<viboceros_command::interface::RectSelectionMode>,
    selection_menu: Option<SelectionMenu>,
    circular_selection: Option<CircularSelectionState>,
    boundary_selection: Option<RectSelectionMode>,
    fence_selection: Option<FenceSelectionState>,
    lasso_selection: Option<LassoSelectionState>,
    zoom_target: Option<ZoomTargetState>,
    command_focus_requested: bool,
    active_command: Option<InteractiveCommand>,
    block_session: Option<blocks::PendingBlock>,
    block_manager: block_manager::BlockManager,
    last_point: Option<Point3>,
    line_input: Option<viboceros_command::line::Input>,
    line_reference: Option<line_reference::Session>,
    line_normal: Option<line_normal::Session>,
    curve_line: Option<curve_line::Session>,
    arc_blend_session: Option<arc_blend::Session>,
    blend_curve_session: Option<blend_curve::Session>,
    line_accepted_point: Option<Point3>,
    drafting_plane: Option<Frame3>,
    point_filter: Option<viboceros_drafting::PointFilterSession>,
    point_constraint: Option<viboceros_drafting::PointConstraintState>,
    plane_prompt: Option<construction_plane::PlanePrompt>,
    set_view_prompt: Option<set_view::SetViewSession>,
    remember_copy_prompt: bool,
    use_extrusions_prompt: bool,
    edge_zoom_prompt: Option<edge_analysis::ZoomPrompt>,
    copy_cplane_source: Option<construction_plane::CopyCPlaneKind>,
    cplane_options: viboceros_command::construction_plane::PlaneOptions,
    object_prompt: Option<object_selection::PendingObjectCommand>,
    face_pack_preview: viboceros_command::to_nurbs::FacePackPreview,
    group_prompt: Option<group_prompt::GroupPrompt>,
    intersection_prompt: Option<intersect_two_sets::TwoSetsPrompt>,
    project_options: project::ProjectOptions,
    pull_options: project::ProjectOptions,
    subcurve_prompt: Option<subcurve_prompt::SubcurvePrompt>,
    boolean_two_prompt: Option<boolean_two::Prompt>,
    planar_boolean_prompt: Option<planar_boolean::Prompt>,
    tween_surfaces_prompt: Option<tween_surfaces::Prompt>,
    loft_prompt: Option<loft::Prompt>,
    loft_snap_to_knots: bool,
    loft_options: viboceros_command::loft::Options,
    loft_simplification: loft::SimplificationValues,
    sweep_session: Option<sweep::Session>,
    sweep_options: viboceros_command::sweep::Options,
    sweep_two_rails: Option<sweep_two_rails::Session>,
    blend_surface_prompt: Option<blend_surface::Prompt>,
    fillet_surface_prompt: Option<fillet_surface::Prompt>,
    curve_fillet_session: Option<curve_fillet::Session>,
    fillet_corners_session: Option<fillet_corners::Session>,
    curve_chamfer_session: Option<curve_chamfer::Session>,
    curve_connect_session: Option<curve_connect::Session>,
    curve_extend_session: Option<curve_extend::Session>,
    curve_extend_preferences: [curve_extend::Preferences; 2],
    curve_match_session: Option<curve_match::Session>,
    curve_seam_session: Option<curve_seam::Session>,
    curve_seam_snap_to_knots: bool,
    surface_seam_session: Option<surface_seam::Session>,
    surface_seam_mode: viboceros_geometry::SurfaceKnotDirection,
    curve_match_options: viboceros_command::match_curve::Options,
    curve_boolean_prompt: Option<curve_boolean::Prompt>,
    reparameterize_prompt: Option<reparameterize::Prompt>,
    direction_session: Option<direction::Session>,
    direction_mode: viboceros_command::direction::DirectionEdit,
    refinement_prompt: Option<refinement::Prompt>,
    select_uv_prompt: Option<select_uv_rows::Prompt>,
    edge_pattern_prompt: Option<edge_pattern_selection::Prompt>,
    chain_prompt: Option<chain_selection::Prompt>,
    length_choices: Option<length_measurement::Choices>,
    length_units_pending: bool,
    rebuild_preview: Option<surface_rebuild::Preview>,
    weight_prompt: Option<weight::Session>,
    edge_prompt: Option<edge_commands::EdgePrompt>,
    hole_prompt: Option<untrim_holes::HolePrompt>,
    unjoin_prompt: Option<Tolerance>,
    shell_prompt: Option<shell::ShellPrompt>,
    merge_face_prompt: Option<merge_coplanar_face::Prompt>,
    edge_fillet_prompt: Option<edge_fillet::Prompt>,
    edge_blend_edit: Option<edge_fillet::Edit>,
    edge_blend_adjustment: edge_fillet::Adjustment,
    edge_blend_faces: Option<edge_fillet::FaceEdgeSelection>,
    edge_selection_history: edge_fillet::EdgeSelectionHistory,
    edge_blend_preview: edge_fillet::Preview,
    crease_prompt: Option<crease::Prompt>,
    soft_crease_prompt: Option<soft_crease::Prompt>,
    component_selection: component_selection::ComponentSelection,
    curve_points: Vec<Point3>,
    points_session: Option<points::PointsSession>,
    transform_session: Option<transform_prompt::TransformSession>,
    twist_session: Option<twist_prompt::TwistSession>,
    bend_session: Option<bend_prompt::BendSession>,
    stretch_session: Option<stretch_prompt::StretchSession>,
    taper_session: Option<taper_prompt::TaperSession>,
    maelstrom_session: Option<maelstrom_prompt::MaelstromSession>,
    translation_session: Option<translation_prompt::TranslationSession>,
    set_point_sources: Option<set_point::SetPointSources>,
    orient_curve_session: Option<orient_curve::Session>,
    orient_edge_session: Option<orient_edge::Session>,
    surface_offset_session: Option<surface_curve_offset::Session>,
    short_path_session: Option<short_path::Session>,
    align_session: Option<align::Session>,
    radius_session: Option<radius::Session>,
    nested_measurement: Option<nested_measurement::Session>,
    nested_distance_units: Option<&'static str>,
    nested_length_units: Option<&'static str>,
    distance_units_prompt: bool,
    radius_mark: [bool; 2],
    radius_units: [Option<&'static str>; 2],
    curvature_session: Option<curvature::Session>,
    curvature_mark: bool,
    distribute_session: Option<distribute::Session>,
    distribute_settings: viboceros_command::DistributionSettings,
    offset_mesh_session: Option<offset_mesh::Session>,
    offset_mesh_preferences: offset_mesh::Preferences,
    offset_subd_session: Option<offset_subd::Session>,
    offset_surface_session: Option<offset_surface::Session>,
    ribbon_session: Option<ribbon::Session>,
    extrude_subd_session: Option<extrude_subd::Session>,
    inset_session: Option<inset::Session>,
    mesh_polyline_session: Option<polyline_on_mesh::Session>,
    face_create_session: Option<face_create::Session>,
    surface_interpolation_session: Option<surface_interpolation::Session>,
    surface_interpolation_defaults: viboceros_command::surface_interpolation::Options,
    surface_offset_defaults: viboceros_command::surface_curve_offset::Options,
    array_curve_surface_session: Option<array_curve_surface::Session>,
    array_surface_session: Option<array_surface::Session>,
    curve_array_session: Option<curve_array::Session>,
    flow_session: Option<flow::Session>,
    surface_flow_session: Option<surface_flow::Session>,
    catenary_session: Option<catenary::Session>,
    ellipse_session: Option<ellipse::Session>,
    circle_around_session: Option<circle_around::Session>,
    tangent_session: Option<tangent::Session>,
    arc_extension_session: Option<arc_extension::Session>,
    arc_tilted_session: Option<arc_tilted::Session>,
    arc_length_session: Option<arc_length::Session>,
    arc_deform_session: Option<viboceros_command::arc_deform_input::Settings>,
    circle_deform_session: Option<circle_deform::Session>,
    spiral_session: Option<spiral::Session>,
    hyperbola_session: Option<hyperbola::Session>,
    parabola_session: Option<parabola::Session>,
    paraboloid_session: Option<paraboloid::Session>,
    polygon_session: Option<polygon::Session>,
    section_session: Option<section::Session>,
    curve_offset_session: Option<curve_offset::Session>,
    cutting_preview: cutting_preview::Preview,
    polyline_session: Option<polyline::Session>,
    pyramid_session: Option<pyramid::Session>,
    conic_session: Option<conic::Session>,
    rectangle_session: Option<rectangle::InputSession>,
    plane_surface_session: Option<plane_surface::Session>,
    srf_pt_session: Option<srf_pt::Session>,
    surface_point_grid_session: Option<surface_point_grid::Session>,
    rectangle_primitive_session: Option<rectangle_primitives::Session>,
    mesh_box_counts: [usize; 3],
    solid_axial_session: Option<solid_axial::Session>,
    pipe_session: Option<pipe::Session>,
    subd_axial_session: Option<subd_axial::Session>,
    subd_sphere_session: Option<subd_sphere::Session>,
    torus_session: Option<torus::Session>,
    subd_ellipsoid_session: Option<subd_ellipsoid::Session>,
    ellipsoid_session: Option<ellipsoid::Session>,
    orient_points_session: Option<orient_points::Session>,
    remap_cplane_session: Option<remap_cplane::Session>,
    orient_surface_session: Option<orient_surface::Session>,
    surface_extrusion_sources: Option<extrude_surface::SurfaceExtrusionSources>,
    tapered_extrusion_session: Option<extrude_tapered::Session>,
    surface_path_prompt: Option<extrude_surface_path::SurfacePathSession>,
    evaluate_uv_session: Option<evaluate_uv::EvaluateUvSession>,
    curve_preview: curve_preview::CurvePreviewCache,
    sidebar: DocumentSidebar,
}

impl VibocerosApp {
    pub fn new(creation_context: &eframe::CreationContext<'_>) -> Self {
        creation_context
            .egui_ctx
            .set_visuals(egui::Visuals::light());
        if let Some(render_state) = &creation_context.wgpu_render_state {
            crate::viewport_gpu::install(render_state);
        }
        let (command_line, history_error) = command_line::CommandLineState::load();
        let mut app = Self::with_storage(creation_context.storage, command_line);
        app.push_log("Viboceros ready — enter Help for commands.".to_owned());
        if let Some(error) = history_error {
            app.push_log(error);
        }
        app
    }

    fn with_storage(
        storage: Option<&dyn eframe::Storage>,
        command_line: command_line::CommandLineState,
    ) -> Self {
        let commands = CommandRegistry::with_builtins();
        let component_selection = component_selection::ComponentSelection::with_shared(
            commands.component_selection().clone(),
        );
        Self {
            command_line,
            document: Document::default(),
            document_path: None,
            commands,
            draft_pull_source: Default::default(),
            command_input: String::new(),
            command_file: Default::default(),
            layer_prompt: None,
            command_log: VecDeque::new(),
            command_capture: None,
            viewports: Viewport::standard_views().into(),
            named_views: Default::default(),
            named_cplanes: Default::default(),
            active_viewport: 0,
            maximized_viewport: None,
            viewport_positions: DEFAULT_VIEWPORT_POSITIONS.to_vec(),
            four_view_projection: preferences::load_four_view_projection(storage),
            viewport_tabs_visible: preferences::load_viewport_tabs_visible(storage),
            viewport_tab_alignment: preferences::load_viewport_tab_alignment(storage),
            viewport_tab_rename: None,
            osnap: true,
            snaps: snapping::SnapControls::default(),
            circle_project_osnap: true,
            smart_track: true,
            grid_snap: true,
            ortho: false,
            ortho_snap_to_cplane_z: false,
            planar: false,
            ortho_angle: viboceros_command::interface::OrthoAngle::try_new(90.0).unwrap(),
            zoom_scale: preferences::load_zoom_scale(storage),
            zoom_extents_borders: preferences::load_zoom_extents_borders(storage),
            named_view_policy: preferences::load_named_view_policy(storage),
            zoom_window_pending: false,
            zoom_factor_pending: None,
            snap_size_pending: None,
            grid_settings_open: false,
            grid_settings_apply_to: viboceros_command::interface::ViewportTarget::Active,
            end_analysis: None,
            end_analysis_pick: None,
            selection_window_override: None,
            selection_menu: None,
            circular_selection: None,
            boundary_selection: None,
            fence_selection: None,
            lasso_selection: None,
            zoom_target: None,
            command_focus_requested: false,
            active_command: None,
            block_session: None,
            block_manager: Default::default(),
            last_point: None,
            line_input: None,
            line_reference: None,
            line_normal: None,
            curve_line: None,
            arc_blend_session: None,
            blend_curve_session: None,
            line_accepted_point: None,
            drafting_plane: None,
            point_filter: None,
            point_constraint: None,
            plane_prompt: None,
            set_view_prompt: None,
            remember_copy_prompt: false,
            use_extrusions_prompt: false,
            edge_zoom_prompt: None,
            copy_cplane_source: None,
            cplane_options: viboceros_command::construction_plane::PlaneOptions::default(),
            object_prompt: None,
            face_pack_preview: Default::default(),
            group_prompt: None,
            intersection_prompt: None,
            project_options: Default::default(),
            pull_options: Default::default(),
            subcurve_prompt: None,
            boolean_two_prompt: None,
            planar_boolean_prompt: None,
            tween_surfaces_prompt: None,
            loft_prompt: None,
            loft_snap_to_knots: true,
            loft_options: Default::default(),
            loft_simplification: Default::default(),
            sweep_session: None,
            sweep_options: Default::default(),
            sweep_two_rails: None,
            blend_surface_prompt: None,
            fillet_surface_prompt: None,
            curve_fillet_session: None,
            fillet_corners_session: None,
            curve_chamfer_session: None,
            curve_connect_session: None,
            curve_extend_session: None,
            curve_extend_preferences: Default::default(),
            curve_match_session: None,
            curve_seam_session: None,
            curve_seam_snap_to_knots: true,
            surface_seam_session: None,
            surface_seam_mode: viboceros_geometry::SurfaceKnotDirection::Both,
            curve_match_options: viboceros_command::match_curve::Options {
                continuity: viboceros_geometry::CurveBlendContinuity::Curvature,
                ..Default::default()
            },
            curve_boolean_prompt: None,
            reparameterize_prompt: None,
            direction_session: None,
            direction_mode: viboceros_command::direction::DirectionEdit::Flip,
            refinement_prompt: None,
            select_uv_prompt: None,
            edge_pattern_prompt: None,
            chain_prompt: None,
            length_choices: None,
            length_units_pending: false,
            rebuild_preview: None,
            weight_prompt: None,
            edge_prompt: None,
            hole_prompt: None,
            unjoin_prompt: None,
            shell_prompt: None,
            merge_face_prompt: None,
            edge_fillet_prompt: None,
            edge_blend_edit: None,
            edge_blend_adjustment: Default::default(),
            edge_blend_faces: None,
            edge_selection_history: edge_fillet::EdgeSelectionHistory::default(),
            edge_blend_preview: edge_fillet::Preview::default(),
            crease_prompt: None,
            soft_crease_prompt: None,
            component_selection,
            curve_points: Vec::new(),
            points_session: None,
            transform_session: None,
            twist_session: None,
            bend_session: None,
            stretch_session: None,
            taper_session: None,
            maelstrom_session: None,
            translation_session: None,
            set_point_sources: None,
            orient_curve_session: None,
            orient_edge_session: None,
            surface_offset_session: None,
            short_path_session: None,
            align_session: None,
            radius_session: None,
            nested_measurement: None,
            nested_distance_units: None,
            nested_length_units: None,
            distance_units_prompt: false,
            radius_mark: [false; 2],
            radius_units: [None; 2],
            curvature_session: None,
            curvature_mark: false,
            distribute_session: None,
            distribute_settings: Default::default(),
            offset_mesh_session: None,
            offset_mesh_preferences: Default::default(),
            offset_subd_session: None,
            offset_surface_session: None,
            ribbon_session: None,
            extrude_subd_session: None,
            inset_session: None,
            mesh_polyline_session: None,
            face_create_session: None,
            surface_interpolation_session: None,
            surface_interpolation_defaults: Default::default(),
            surface_offset_defaults: Default::default(),
            array_curve_surface_session: None,
            array_surface_session: None,
            curve_array_session: None,
            flow_session: None,
            surface_flow_session: None,
            catenary_session: None,
            ellipse_session: None,
            circle_around_session: None,
            tangent_session: None,
            arc_extension_session: None,
            arc_tilted_session: None,
            arc_length_session: None,
            arc_deform_session: None,
            circle_deform_session: None,
            spiral_session: None,
            hyperbola_session: None,
            parabola_session: None,
            paraboloid_session: None,
            polygon_session: None,
            section_session: None,
            curve_offset_session: None,
            cutting_preview: cutting_preview::Preview::default(),
            polyline_session: None,
            pyramid_session: None,
            conic_session: None,
            rectangle_session: None,
            plane_surface_session: None,
            srf_pt_session: None,
            surface_point_grid_session: None,
            rectangle_primitive_session: None,
            mesh_box_counts: [10; 3],
            solid_axial_session: None,
            pipe_session: None,
            subd_axial_session: None,
            subd_sphere_session: None,
            torus_session: None,
            subd_ellipsoid_session: None,
            ellipsoid_session: None,
            orient_points_session: None,
            remap_cplane_session: None,
            orient_surface_session: None,
            surface_extrusion_sources: None,
            tapered_extrusion_session: None,
            surface_path_prompt: None,
            evaluate_uv_session: None,
            curve_preview: curve_preview::CurvePreviewCache::default(),
            sidebar: DocumentSidebar::default(),
        }
    }

    fn run_command(&mut self) {
        if !self.command_file.is_dispatching()
            && self.command_file.is_active()
            && self
                .command_input
                .trim()
                .trim_start_matches('_')
                .eq_ignore_ascii_case("Cancel")
        {
            self.abort_command_file();
            self.command_input.clear();
            return;
        }
        self.selection_menu = None;
        self.run_command_input();
        self.discard_inactive_snap_overrides();
        self.command_file_user_step();
    }

    fn run_command_input(&mut self) {
        if self.run_file_path_action() {
            return;
        }
        let input = self.command_input.trim().to_owned();
        self.remember_command_input(&input);
        if self.command_file_input(&input) || self.continue_layer_prompt(&input) {
            return;
        }
        if self.continue_nested_measurement(&input) || self.start_nested_measurement(&input) {
            return;
        }
        if self.try_draft_pull_command(&input) {
            return;
        }
        if self.continue_curve_deviation(&input) {
            return;
        }
        if self.continue_curve_extrusion_options(&input) || self.continue_curve_apex_options(&input)
        {
            return;
        }
        if self.continue_revolve_options(&input) {
            return;
        }
        if self.try_continue_use_extrusions(&input) {
            return;
        }
        if self.try_continue_remember_copy_options(&input) {
            return;
        }
        if self.try_continue_set_view(&input) {
            return;
        }
        if self.copy_cplane_source.is_some() {
            if input.is_empty() {
                self.accept_copy_cplane_source(self.active_viewport);
                return;
            }
            self.copy_cplane_source = None;
            self.push_log("CopyCPlane source pick canceled".into());
        }
        if input.is_empty() && self.end_analysis_pick.is_some() {
            self.finish_end_analysis_pick();
            self.command_input.clear();
            return;
        }
        if input.is_empty() && self.zoom_factor_pending.is_some() {
            self.try_continue_zoom_factor(&input);
            return;
        }
        if input.is_empty() && self.snap_size_pending.is_some() {
            self.try_continue_snap_size(&input);
            return;
        }
        if input.is_empty() && self.selection_window_override.take().is_some() {
            self.push_log("Selection window canceled".into());
            self.command_input.clear();
            return;
        }
        if input.is_empty() && self.circular_selection.take().is_some() {
            self.push_log("Circular selection canceled".into());
            self.command_input.clear();
            return;
        }
        if input.is_empty() && self.boundary_selection.take().is_some() {
            self.push_log("Boundary selection canceled".into());
            self.command_input.clear();
            return;
        }
        if input.is_empty() && self.fence_selection.is_some() {
            self.finish_fence_selection();
            self.command_input.clear();
            return;
        }
        if input.is_empty() && self.lasso_selection.is_some() {
            self.finish_lasso_selection();
            self.command_input.clear();
            return;
        }
        if input.eq_ignore_ascii_case("Undo")
            && let Some(state) = self.lasso_selection.as_mut()
        {
            if state.points.pop().is_none() {
                self.push_log("No lasso points to undo".into());
            } else if state.points.is_empty() {
                state.viewport = None;
            }
            self.command_input.clear();
            return;
        }
        if input.eq_ignore_ascii_case("Curve")
            && let Some(state) = self.fence_selection.as_mut()
        {
            state.curve_pick = true;
            state.viewport = None;
            state.points.clear();
            self.push_log("Select an existing curve for the fence; Esc to cancel".into());
            self.command_input.clear();
            return;
        }
        if self.try_continue_region_selection_option(&input) {
            return;
        }
        if self.selection_window_override.is_some()
            && !input.is_empty()
            && viboceros_command::interface::parse(&input).is_none()
        {
            self.selection_window_override = None;
        }
        if self.circular_selection.is_some()
            && !input.is_empty()
            && viboceros_command::interface::parse(&input).is_none()
        {
            self.circular_selection = None;
        }
        if self.boundary_selection.is_some() && !input.is_empty() {
            self.boundary_selection = None;
        }
        if self.fence_selection.is_some() && !input.is_empty() {
            self.fence_selection = None;
        }
        if self.lasso_selection.is_some()
            && !input.is_empty()
            && viboceros_command::interface::parse(&input).is_none()
        {
            self.lasso_selection = None;
        }
        // Construction options can share names with snap modes, such as Vertex.
        if self.continue_inset(&input)
            || self.continue_ribbon(&input)
            || self.continue_extrude_subd(&input)
            || self.try_continue_align(&input)
            || self.continue_distribute(&input)
            || self.continue_offset_mesh(&input)
            || self.continue_offset_subd(&input)
            || self.continue_offset_surface(&input)
        {
            return;
        }
        if self.try_continue_circle_deform(&input)
            || self.try_continue_arc_deform(&input)
            || self.try_continue_arc_extension(&input)
            || self.try_continue_arc_tilted(&input)
            || self.try_continue_tangent(&input)
            || self.try_continue_arc(&input)
            || self.try_continue_sphere(&input)
            || self.try_continue_circle_around(&input)
            || self.continue_subd_ellipsoid(&input)
            || self.continue_ellipsoid(&input)
            || self.try_continue_ellipse(&input)
            || self.try_continue_catenary(&input)
            || self.try_continue_spiral(&input)
            || self.try_continue_hyperbola(&input)
            || self.try_continue_parabola(&input)
            || self.try_continue_paraboloid(&input)
            || self.continue_polyline(&input)
            || self.try_continue_polygon(&input)
            || self.try_continue_pyramid(&input)
            || self.continue_torus(&input)
            || self.continue_subd_sphere(&input)
            || self.continue_solid_axial(&input)
            || self.continue_subd_axial(&input)
            || self.continue_rectangle_primitive(&input)
            || self.continue_surface_point_grid(&input)
            || self.continue_srf_pt(&input)
            || self.continue_plane_surface_option(&input)
            || self.try_continue_rectangle(&input)
        {
            return;
        }
        if self.continue_sweep_point_option(&input)
            || self.continue_loft_point_option(&input)
            || self.continue_sweep_two_rail_point_option(&input)
        {
            return;
        }
        if self.curve_line.is_some() && self.try_continue_curve_line(&input) {
            return;
        }
        if self.curve_extend_owns_keyword(&input) && self.continue_curve_extend(&input) {
            return;
        }
        if self.try_one_shot_snap(&input) {
            return;
        }
        if self.continue_project_plane_name_input(&input) {
            return;
        }
        if self.plane_prompt.is_none() && self.try_continue_evaluate_point(&input) {
            return;
        }
        if self.plane_prompt.is_none() && self.try_continue_remap_cplane(&input) {
            return;
        }
        if !input.is_empty() && self.try_run_view_command(&input) {
            return;
        }
        if self.continue_direction(&input) {
            return;
        }
        if self.end_analysis_pick.is_some() && !input.is_empty() {
            self.cancel_end_analysis_pick(false);
        }
        if self.try_continue_zoom_target(&input) {
            return;
        }
        if self.try_continue_edge_zoom(&input) {
            return;
        }
        if self.try_continue_snap_size(&input) {
            return;
        }
        if self.try_continue_zoom_factor(&input) {
            return;
        }
        if self.try_continue_plane_prompt(&input) {
            return;
        }
        if self.continue_chain(&input) || self.continue_edge_pattern(&input) {
            return;
        }
        if self.continue_select_uv(&input) {
            return;
        }
        if self.continue_refinement(&input) {
            return;
        }
        if self.continue_reparameterize(&input) {
            return;
        }
        if self.continue_curve_boolean(&input) {
            return;
        }
        if self.continue_curve_connect(&input)
            || self.continue_curve_extend(&input)
            || self.continue_curve_match(&input)
            || self.continue_curve_seam(&input)
            || self.continue_surface_seam(&input)
            || self.continue_curve_chamfer(&input)
            || self.continue_curve_fillet(&input)
            || self.continue_fillet_corners(&input)
        {
            return;
        }
        if self.continue_fillet_surface(&input) {
            return;
        }
        if self.continue_loft(&input) {
            return;
        }
        if self.continue_blend_curve(&input) {
            return;
        }
        if self.continue_arc_blend(&input) {
            return;
        }
        if self.continue_blend_surface(&input) {
            return;
        }
        if self.continue_tween_surfaces(&input) {
            return;
        }
        if self.continue_planar_boolean(&input) {
            return;
        }
        if self.continue_boolean_two(&input) {
            return;
        }
        if self.continue_sweep_input(&input) || self.try_continue_object_prompt(&input) {
            return;
        }
        if self.continue_rail_revolve_input(&input) {
            return;
        }
        if self.continue_contour_input(&input) {
            return;
        }
        if self.continue_section_input(&input) {
            return;
        }
        if self.try_continue_block_input(&input) {
            return;
        }
        if self.try_continue_group_prompt(&input) {
            return;
        }
        if self.continue_subcurve_direction(&input) {
            return;
        }
        if self.try_continue_intersection_prompt(&input) {
            return;
        }
        if self.continue_subcurve_prompt(&input) {
            return;
        }
        if self.continue_merge_face_input(&input) {
            return;
        }
        if self.try_continue_shell(&input) {
            return;
        }
        if self.try_continue_component_choice(&input)
            || self.try_continue_soft_crease(&input)
            || self.try_continue_crease(&input)
            || self.try_continue_extract_faces(&input)
            || self.try_continue_edge_fillet(&input)
            || self.try_continue_unjoin_command(&input)
            || self.try_continue_hole_command(&input)
            || self.try_continue_edge_command(&input)
        {
            return;
        }
        if self.try_continue_orient_surface(&input)
            || self.try_continue_remap_cplane(&input)
            || self.try_continue_orient_points(&input)
            || self.continue_face_create(&input)
            || self.continue_mesh_polyline(&input)
            || self.continue_surface_interpolation(&input)
            || self.continue_short_path(&input)
            || self.continue_surface_offset(&input)
            || self.continue_orient_edge(&input)
            || self.try_continue_orient_curve(&input)
            || self.try_continue_array_curve_surface(&input)
            || self.continue_surface_array(&input)
            || self.continue_curve_array(&input)
            || self.try_continue_conic(&input)
            || self.try_continue_surface_flow(&input)
            || self.try_continue_flow(&input)
            || self.try_continue_translation(&input)
            || self.try_continue_transform(&input)
            || self.try_continue_twist(&input)
            || self.try_continue_bend(&input)
            || self.try_continue_stretch(&input)
            || self.try_continue_taper(&input)
            || self.try_continue_maelstrom(&input)
            || self.try_continue_line(&input)
            || self.try_continue_points(&input)
            || self.try_continue_distance(&input)
            || self.try_continue_radius(&input)
            || self.continue_curvature(&input)
            || self.try_continue_length(&input)
            || self.try_continue_angle(&input)
            || self.try_continue_circle(&input)
            || self.try_continue_pipe(&input)
            || self.try_continue_evaluate_uv(&input)
        {
            return;
        }
        if self.try_continue_point_grid_height(&input) {
            return;
        }
        if self.try_continue_surface_apex(&input)
            || self.try_continue_surface_path(&input)
            || self.try_continue_surface_extrusion(&input)
            || self.try_continue_tapered_extrusion(&input)
            || self.try_continue_set_point_option(&input)
            || self.try_finish_set_point(&input)
        {
            return;
        }
        if input
            .trim_start_matches(['_', '-'])
            .eq_ignore_ascii_case("Cancel")
        {
            self.cancel_current_prompt_or_selection();
            self.command_input.clear();
            return;
        }
        if input.is_empty() {
            if self
                .active_command
                .is_some_and(InteractiveCommand::collects_curve_points)
            {
                self.finish_interactive_curve();
            }
            return;
        }
        if self.active_command.is_some()
            && (self.try_continue_curve_option(&input)
                || self.try_continue_point_constraint(&input)
                || self.try_continue_point_filter(&input)
                || self.try_continue_point_input(&input))
        {
            return;
        }
        self.command_input.clear();
        if self.start_layer_prompt(&input)
            || self.start_merge_face_input(&input)
            || self.try_start_shell_input(&input)
            || self.try_start_tapered_extrusion_input(&input)
            || self.try_start_surface_apex_input(&input)
            || self.try_start_surface_path_input(&input)
            || self.try_start_surface_extrusion_input(&input)
            || self.start_blend_surface(&input)
            || self.start_chain(&input)
            || self.start_edge_pattern(&input)
            || self.start_select_uv(&input)
            || self.start_refinement(&input)
            || self.start_reparameterize(&input)
            || self.start_curve_boolean(&input)
            || self.start_curve_connect(&input)
            || self.start_curve_extend(&input)
            || self.start_curve_match(&input)
            || self.start_curve_seam(&input)
            || self.start_surface_seam(&input)
            || self.start_curve_chamfer(&input)
            || self.start_curve_fillet(&input)
            || self.start_fillet_surface(&input)
            || self.start_loft(&input)
            || self.start_sweep_getter(&input)
            || self.start_sweep_two_rails(&input)
            || self.start_tween_surfaces(&input)
            || self.start_planar_boolean(&input)
            || self.start_boolean_two(&input)
            || self.try_start_use_extrusions(&input)
            || self.try_start_remember_copy_options(&input)
            || self.try_start_extract_point_components(&input)
            || self.try_start_control_polygon_components(&input)
            || self.try_start_nurbs_edges(&input)
            || self.try_start_to_subd(&input)
            || self.try_start_soft_crease(&input)
            || self.try_start_crease(&input)
            || self.try_start_subdivide_faces(&input)
            || self.try_start_shrink_faces(&input)
            || self.try_start_hole_command(&input)
            || self.try_start_edge_fillet(&input)
            || self.try_start_unjoin_command(&input)
            || self.try_start_edge_command(&input)
            || self.try_start_group_prompt(&input)
            || self.try_start_intersection_prompt(&input)
            || self.start_subd_ellipsoid(&input)
            || self.start_torus(&input)
            || self.start_subd_sphere(&input)
            || self.start_solid_axial(&input)
            || self.start_subd_axial(&input)
            || self.start_curve_offset(&input)
            || self.start_ribbon(&input, false)
            || self.try_start_object_prompt(&input)
            || self.try_start_interactive_command(&input)
        {
            return;
        }
        self.execute_command(&input);
    }

    fn execute_command(&mut self, input: &str) {
        self.try_execute_command(input);
    }

    fn try_execute_command(&mut self, input: &str) -> bool {
        self.try_execute_command_with_plane(input, None)
    }
    /// A getter may have captured its construction plane before the active view changed.
    fn try_execute_command_with_plane(
        &mut self,
        input: &str,
        captured_plane: Option<Frame3>,
    ) -> bool {
        self.dismiss_curve_deviation_for_command(input);
        let input = match self.silhouette_input(input) {
            Ok(input) => input,
            Err(error) => {
                self.push_log(format!("Error: {error}"));
                return false;
            }
        };
        let input: &str = input.as_ref();
        self.selection_menu = None;
        if self.continue_nested_measurement(input) || self.start_nested_measurement(input) {
            return true;
        }
        if self.try_continue_component_choice(input)
            || self.try_continue_soft_crease(input)
            || self.try_continue_crease(input)
            || self.try_continue_edge_fillet(input)
            || self.try_continue_unjoin_command(input)
            || self.try_continue_hole_command(input)
            || self.try_continue_edge_command(input)
        {
            return true;
        }
        if self.try_continue_translation(input)
            || self.try_continue_transform(input)
            || self.try_continue_twist(input)
            || self.try_continue_bend(input)
            || self.try_continue_stretch(input)
            || self.try_continue_taper(input)
            || self.try_continue_maelstrom(input)
            || self.continue_distribute(input)
            || self.continue_offset_mesh(input)
            || self.continue_offset_surface(input)
            || self.continue_ribbon(input)
            || self.continue_surface_point_grid(input)
            || self.continue_curve_connect(input)
            || self.continue_curve_extend(input)
            || self.continue_curve_match(input)
            || self.continue_curve_seam(input)
            || self.continue_surface_seam(input)
            || self.continue_curve_chamfer(input)
            || self.continue_curve_fillet(input)
            || self.continue_fillet_corners(input)
            || self.continue_blend_curve(input)
            || self.continue_arc_blend(input)
            || self.try_continue_line(input)
            || self.try_continue_points(input)
            || self.try_continue_distance(input)
            || self.try_continue_radius(input)
            || self.continue_curvature(input)
            || self.try_continue_length(input)
            || self.try_continue_angle(input)
            || self.try_continue_circle(input)
            || self.try_continue_arc(input)
            || self.try_continue_evaluate_point(input)
            || self.try_continue_evaluate_uv(input)
            || self.try_continue_align(input)
        {
            return true;
        }
        let active_plane = self.viewports[self.active_viewport].construction_plane();
        // Scale2D and Project use the viewport at completion. Project's
        // direction must not inherit a previous drawing command's plane.
        let finishing_plane = input.split_whitespace().next().is_some_and(|name| {
            name.trim_start_matches(['_', '-'])
                .eq_ignore_ascii_case("Scale2D")
                || name
                    .trim_start_matches(['_', '-'])
                    .eq_ignore_ascii_case("Project")
        });
        let construction_plane =
            captured_plane.unwrap_or(if self.active_command.is_none() && !finishing_plane {
                self.drafting_plane.unwrap_or(active_plane)
            } else {
                active_plane
            });
        let draft_angle_command = input.split_whitespace().next().is_some_and(|name| {
            name.trim_start_matches(['_', '-'])
                .eq_ignore_ascii_case("ExtractMeshFacesByDraftAngle")
        });
        let has_view_direction = input.split_whitespace().skip(1).any(|argument| {
            argument.split_once('=').is_some_and(|(key, _)| {
                key.trim_start_matches('_')
                    .eq_ignore_ascii_case("ViewDirection")
            })
        });
        let project_view = input.split_whitespace().next().is_some_and(|name| {
            name.trim_start_matches(['_', '-'])
                .eq_ignore_ascii_case("Project")
        }) && input.split_whitespace().skip(1).any(|argument| {
            argument
                .trim_start_matches('_')
                .split_once('=')
                .is_some_and(|(key, value)| {
                    key.eq_ignore_ascii_case("Direction")
                        && value.trim_start_matches('_').eq_ignore_ascii_case("View")
                })
        });
        let sweep_options = self.direct_sweep_options(input);
        let command_input = if let Some(options) = &sweep_options {
            std::borrow::Cow::Owned(format!("Sweep1 {}", options.arguments()))
        } else if (draft_angle_command || project_view) && !has_view_direction {
            let [x, y, z] = self.viewports[self.active_viewport]
                .viewward_direction()
                .to_array();
            std::borrow::Cow::Owned(format!("{input} ViewDirection={x},{y},{z}"))
        } else {
            std::borrow::Cow::Borrowed(input)
        };
        let continuing_curve_deviation =
            command_input.split_whitespace().next().is_some_and(|name| {
                name.trim_start_matches(['_', '-'])
                    .eq_ignore_ascii_case("CrvDeviation")
            }) && self.commands.curve_deviation_view(&self.document).is_some();
        let picking_tapered_boundary = self.picking_tapered_boundary();
        if !continuing_curve_deviation {
            self.cancel_interactive_command(false);
        }
        self.push_log(format!("> {command_input}"));
        let release_components = self.replaying_control_polygon_selection(input)
            || self.replaying_extracted_point_components(input)
            || self.replaying_inset_faces(input)
            || input.split_whitespace().next().is_some_and(|name| {
                name.trim_start_matches(['_', '-'])
                    .eq_ignore_ascii_case("SelNone")
            });
        let face_loop_input = input
            .split_whitespace()
            .next()
            .and_then(viboceros_command::edge_pattern_selection::Pattern::from_command)
            == Some(viboceros_command::edge_pattern_selection::Pattern::FaceLoop);
        let previous_faces = face_loop_input.then(|| {
            if input.split_whitespace().count() > 1 {
                Default::default()
            } else {
                self.component_selection.mesh_face_picks(&self.document)
            }
        });
        let previous_unit_scale = self.document.units().meters_per_unit();
        let result = self.try_run_3dm_command(&command_input).unwrap_or_else(|| {
            let context = viboceros_command::CommandContext { construction_plane };
            if let Some(projection) = self.viewports[self.active_viewport].pick_projection() {
                self.commands.execute_with_pick_projection(
                    &mut self.document,
                    &command_input,
                    context,
                    false,
                    projection,
                )
            } else {
                self.commands
                    .execute_in_context(&mut self.document, &command_input, context)
            }
        });
        match result {
            Ok(message) => {
                if let Some(options) = &sweep_options {
                    self.remember_sweep_options(options);
                }
                if let Some(before) = previous_faces {
                    self.component_selection
                        .mark_raw_pattern_faces(&self.document, &before);
                }
                self.remember_distribute_positional(input);
                self.push_log(message);
                self.start_edge_zoom_options(input);
                if release_components {
                    self.component_selection.clear();
                }
                if self.document.units().meters_per_unit() != previous_unit_scale {
                    // Accepted points outlive a cancelled drawing command, but
                    // must not silently become relative anchors in new units.
                    // Observe the document so Undo/Redo follow the same rule.
                    self.last_point = None;
                }
                true
            }
            Err(error) => {
                self.command_file.fail_dispatch();
                self.push_log(format!("Error: {error}"));
                // The tapered picker handles rejection based on whether the
                // command committed a fallback sweep.
                !picking_tapered_boundary
                    && matches!(
                        error,
                        viboceros_command::CommandError::SurfaceExtrusionBoundaryRejected
                    )
            }
        }
    }

    fn push_log(&mut self, message: String) {
        if let Some(capture) = &mut self.command_capture {
            capture.push(message.clone());
        }
        if self.suppress_command_file_echo() {
            return;
        }
        if self.command_log.len() == MAX_LOG_ENTRIES {
            self.command_log.pop_front();
        }
        self.command_log.push_back(message);
    }
}

fn edit_document_transaction<T>(
    document: &mut Document,
    label: &'static str,
    edit: impl FnOnce(&mut Document) -> Result<T, DocumentError>,
) -> Result<T, DocumentError> {
    document.begin_transaction(label)?;
    match edit(document) {
        Ok(value) => {
            document.commit_transaction()?;
            Ok(value)
        }
        Err(error) => {
            document.rollback_transaction()?;
            Err(error)
        }
    }
}

fn format_model_point(point: Point3) -> String {
    format!("{},{},{}", point.x(), point.y(), point.z())
}

fn point_is_near_axis(
    axis_start: Point3,
    axis_end: Point3,
    point: Point3,
    tolerance: Tolerance,
) -> bool {
    axis_start
        .vector_to(axis_end)
        .and_then(|axis| axis.normalized(tolerance))
        .and_then(|axis| axis_start.vector_to(point)?.cross(axis.as_vector()))
        .and_then(|perpendicular| perpendicular.length())
        .map_or(true, |distance| distance <= tolerance.absolute())
}

#[cfg(test)]
mod tests;
