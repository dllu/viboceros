#ifndef VIBOCEROS_SMLIB_BREP_DATA_H
#define VIBOCEROS_SMLIB_BREP_DATA_H
#include <stddef.h>
#ifdef __cplusplus
extern "C" {
#endif
typedef struct VbBrep VbBrep;
typedef struct VbSurfaceData VbSurfaceData;
typedef struct {
    size_t degree[2], count[2], knot_count[2];
    const double *knots[2];
    const double *points_xyzw;
} VbNurbsData;
typedef struct {
    double point[3], tolerance;
} VbVertexData;
typedef struct {
    size_t vertices[2];
    double interval[2], tolerance;
    VbNurbsData curve;
} VbEdgeData;
typedef struct {
    size_t vertices[2], edge;
    int reversed, uv_snapped;
    VbNurbsData curve;
} VbTrimData;
typedef struct {
    size_t first_trim, trim_count;
    int inner;
} VbLoopData;
typedef struct {
    VbNurbsData surface;
    size_t first_loop, loop_count;
    int reversed, edge_blend_patch;
} VbFaceData;
typedef struct {
    size_t vertex_count, edge_count, trim_count, loop_count, face_count;
    const VbVertexData *vertices;
    const VbEdgeData *edges;
    const VbTrimData *trims;
    const VbLoopData *loops;
    const VbFaceData *faces;
} VbBrepView;
int vb_brep_view(const VbBrep *brep, VbBrepView *view);
void vb_brep_free(VbBrep *brep);
int vb_surface_data_view(const VbSurfaceData *surface, VbNurbsData *view);
void vb_surface_data_free(VbSurfaceData *surface);
#ifdef __cplusplus
}
class SmBrep;
class SmEdge;
class SmFace;
class SmBSplineSurface;
class SmBSplineCurve;
class SmSurface;
#include <unordered_set>
#include <vector>
VbBrep *vb_export_brep(const SmBrep &solid, double approximation = 0,
                       const std::unordered_set<const SmFace *> *edge_blend_faces = nullptr);
VbSurfaceData *vb_export_surface(const SmBSplineSurface &surface);
VbSurfaceData *vb_export_single_surface(const SmBrep &shape, double approximation);
VbSurfaceData *vb_export_curve(const SmBSplineCurve &curve);
VbSurfaceData *vb_copy_nurbs_payload(const VbNurbsData &data);
// Clamped query geometry, owned by the caller; use under the shared kernel lock.
SmSurface *vb_import_query_surface(const VbNurbsData &data);
SmBrep *vb_copy_brep(const SmBrep &source);
size_t vb_divide_face_creases(SmBrep &brep, bool kinks, bool tangents, double tolerance);
size_t vb_merge_coplanar_faces(SmBrep &brep, double tolerance, double angle_tolerance,
                               const std::vector<SmFace*> *selected = nullptr, bool region = false);
void vb_validate_boundary_intersections(SmBrep &solid, double tolerance, bool allow_sheets = false,
                                        double shared_point_roundoff = 0.0, double *bounds_out = nullptr);
SmBrep *vb_import_brep(const VbBrepView &view, double tolerance, const size_t *components,
                       size_t component_count, const int *inward,
                       std::vector<size_t> *parents = nullptr,
                       std::vector<SmEdge *> *source_edges = nullptr, bool sheet = false,
                       std::vector<SmFace *> *source_faces = nullptr);
#endif
#endif
