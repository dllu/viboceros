#include "bridge.h"
#include "basis_preservation.h"
#include "knot_refinement.h"
#include "network_fit.h"
#include "surface_fillet.h"
#include <SmApiBrep.h>
#include <SmApiCurves.h>
#include <SmApiGeneral.h>
#include <SmApiIntersectors.h>
#include <SmApiPrimitives.h>
#include <SmApiQueries.h>
#include <SmApiSurfaces.h>
#include <SmBSplineCurve.h>
#include <SmSolutionArray.h>
#include <SmBSplineSurface.h>
#include <NL_Nurbsdef.h>
#include <nurbs.h>
#include <SmNurbsCrv.h>
#include <SmAxis2Placement.h>
#include <SmBrep.h>
#include <SmFace.h>
#include "face_index.h"
#include <SmLoop.h>
#include <SmEdge.h>
#include <SmEdgeuse.h>
#include <SmFaceuse.h>
#include <SmRegion.h>
#include <SmShell.h>
#include <SmStitch.h>
#include <SmVertex.h>
#include <SmFilletExecutive.h>
#include <SmFilletCorner.h>
#include <SmFilletGeom.h>
#include <SmFilletSolver.h>
#include <SmCurveFilletExecutive.h>
#include <SmOffsetCurve.h>
#include <SmHCR.h>
#include <SmTopologySweep.h>
#include <SmTransSweepGeometry.h>
#include <SmPoly.h>
#include <SmPrimitiveCreation.h>
#include <SmPointSet.h>
#include "taper_corner_mode.h"
#include "taper_profile_partition.h"
#include <algorithm>
#include <cmath>
#include <cstdio>
#include <memory>
#include <limits>
#include <mutex>
#include <stdexcept>
#include <string>
#include <unordered_map>
#include <utility>
#include <vector>

struct VbSolid {
    std::unique_ptr<SmBrep> value;
    // Only fresh imports retain source indices. Mutating operations clear this
    // correspondence before topology changes; copies and Boolean results have none.
    std::vector<SmEdge *> source_edges;
    std::vector<SmFace *> source_faces;
    std::unordered_set<const SmFace *> detached_edge_faces;
};
struct VbParts {
    std::vector<std::unique_ptr<VbSolid>> values;
};
struct VbCurve {
    std::unique_ptr<SmBSplineCurve> value;
    // The evaluator rejects some tiny charts even after exact knot restoration.
    // A normalized native query chart retains the same imported controls.
    std::unique_ptr<SmBSplineCurve> evaluation;
    size_t degree;
    std::vector<double> points, knots;
};
struct VbCurveIntersections {
    std::vector<VbCurveIntersection> events;
};
struct VbCurveSurfaceIntersections {
    std::vector<VbCurveSurfaceIntersection> events;
};
struct NurbsSnapshotDelete { void operator()(VbSurfaceData *p) const { vb_surface_data_free(p); } };
struct VbCurveList {
    std::vector<std::unique_ptr<VbSurfaceData, NurbsSnapshotDelete>> curves;
};
struct SurfaceIntersectionEntry {
    int kind;
    double point[3]{};
    std::unique_ptr<VbSurfaceData,NurbsSnapshotDelete> curves[3];
};
struct VbSurfaceIntersections { std::vector<SurfaceIntersectionEntry> entries; };
struct VbMesh {
    std::vector<double> points;
    std::vector<uint32_t> triangles;
};

namespace {
std::mutex kernel_mutex;
constexpr size_t limit = 1'000'000;
void require(bool condition, const char *message) {
    if (!condition)
        throw std::runtime_error(message);
}
void check(SmApiStatus status, const char *operation) {
    if (status != SM_SUCCESS)
        throw std::runtime_error(std::string(operation) + " status " + std::to_string(status));
}
template <class Function> int guarded(char *error, size_t capacity, Function function) noexcept {
    try {
        std::lock_guard<std::mutex> lock(kernel_mutex);
        static const bool initialized = [] {
            SmApiCreateContext();
            return true;
        }();
        (void)initialized;
        function();
        return 0;
    } catch (const std::exception &exception) {
        if (error && capacity)
            std::snprintf(error, capacity, "%s", exception.what());
    } catch (...) {
        if (error && capacity)
            std::snprintf(error, capacity, "Unknown SMLib exception");
    }
    return 1;
}
bool finite3(const double *p) {
    return p && std::isfinite(p[0]) && std::isfinite(p[1]) && std::isfinite(p[2]);
}

std::unique_ptr<SmBSplineCurve> copy_curve(const VbCurve &curve) {
    SmCurve *copied = nullptr;
    const auto status = curve.value->Copy(*SmApiGetOrCreateContext(), copied);
    std::unique_ptr<SmCurve> copy_owner(copied);
    check(status, "copy modeling curve");
    require(copied && copied->IsKindOf(SmBSplineCurve_TYPE), "Missing NURBS curve copy");
    vb_preserve_curve_basis(*static_cast<SmBSplineCurve *>(copied), curve.knots);
    copy_owner.release();
    return std::unique_ptr<SmBSplineCurve>(static_cast<SmBSplineCurve *>(copied));
}

SmPoint3d curve_start(const VbCurve &curve) {
    SmPoint3d result;
    const auto *query = curve.evaluation ? curve.evaluation.get() : curve.value.get();
    check(query->EvaluatePoint(query->GetNaturalInterval().GetMin(), result), "evaluate modeling curve start");
    return result;
}

// GetCanonical groups knots at an absolute tolerance. Expand the chart by an
// exact binary factor before producers that use that query; preserve the input
// basis and controls with the existing data setter, then restore the result.
std::unique_ptr<SmBSplineCurve> canonical_working_curve(const VbCurve &curve) {
    long double gap = INFINITY;
    for (size_t i = 1; i < curve.knots.size(); ++i)
        if (curve.knots[i] > curve.knots[i - 1])
            gap = std::min(gap, static_cast<long double>(curve.knots[i]) - curve.knots[i - 1]);
    if (gap > 64 * SM_EFF_ZERO) return nullptr;
    auto copy = copy_curve(curve);
    {
        const int shift = std::ilogb(64 * SM_EFF_ZERO) - std::ilogb(gap) + 1;
        std::vector<double> knots;
        for (double k : curve.knots) {
            const double scaled = std::ldexp(k, shift);
            require(std::isfinite(scaled), "Canonical working chart exceeds finite knot range");
            knots.push_back(scaled);
        }
        vb_preserve_curve_basis(*copy, knots);
    }
    return copy;
}

std::unique_ptr<VbSolid> capped_surface(std::unique_ptr<SmBSplineSurface> surface,
                                       int ends, double tolerance) {
    auto owner = std::make_unique<VbSolid>();
    owner->value.reset(new (*SmApiGetOrCreateContext()) SmBrep());
    owner->value->SetTolerance(tolerance, FALSE);
    auto *raw = surface.release();
    const auto status = owner->value->CreateEndCapsFromSurface(raw, ends);
    if (status != SM_SUCCESS && !raw->GetOwner()) surface.reset(raw);
    check(status, "create swept solid caps");
    check(owner->value->StitchAndOrient(), "stitch swept solid");
    require(owner->value->IsManifoldSolid(), "Sweep did not produce a manifold solid");
    check(SmApiTurnToNurbs(owner->value.get()), "convert exact swept solid to NURBS");
    return owner;
}

std::unique_ptr<SmBSplineSurface> exact_translational_surface(
    const SmBSplineCurve &profile, const SmBSplineCurve &relative_path,
    const std::array<std::vector<double>, 2> &knots) {
    SmBSplineSurface *raw = nullptr;
    const auto status = SmBSplineSurface::CreateSweepSurface(*SmApiGetOrCreateContext(),
        &profile, &relative_path, nullptr, TRUE, 0, raw);
    std::unique_ptr<SmBSplineSurface> result(raw);
    check(status, "create exact translational sweep");
    require(raw, "Missing translational sweep surface");
    vb_preserve_surface_basis(*raw, knots);
    return result;
}

std::unique_ptr<SmBSplineCurve> sweep_path_at_origin(const VbCurve &path) {
    const auto start = curve_start(path);
    auto shifted = copy_curve(path);
    const SmAxis2Placement translation(SmPoint3d(-start.x, -start.y, -start.z),
                                      SmVector3d(1, 0, 0), SmVector3d(0, 1, 0));
    check(shifted->Transform(translation), "translate sweep path to its start");
    return shifted;
}

std::unique_ptr<SmBSplineSurface> translational_sweep(const VbCurve &profile, const VbCurve &path) {
    require(profile.points.size() / 4 <= limit / (path.points.size() / 4),
            "Translational sweep control-net resource limit");
    bool nonconstant = false;
    for (size_t i = 4; i < path.points.size(); i += 4)
        for (size_t axis = 0; axis < 3; ++axis)
            nonconstant = nonconstant || path.points[i + axis] != path.points[axis];
    require(nonconstant, "Constant translational sweep path");
    auto shifted = sweep_path_at_origin(path);
    return exact_translational_surface(*profile.value, *shifted, {profile.knots, path.knots});
}

std::unique_ptr<SmBSplineSurface> apex_ruled_surface(const SmBSplineCurve &curve,const SmPoint3d &point) {
    auto *context=SmApiGetOrCreateContext();
    const size_t count=curve.GetNumberControlPoints();
    require(count>0 && count<=limit/2,"Apex ruled-surface control-net resource limit");
    std::unique_ptr<SmBSplineCurve> collapsed(new (*context) SmBSplineCurve(curve));
    vb_preserve_curve_basis(*collapsed,vb_curve_full_knots(curve));
    for(ULONG i=0;i<count;++i) {
        SmPoint3d control;double weight;
        check(curve.GetControlPoint(SM_CP_EUCLIDIAN_RATIONAL,i,control,weight),"read apex profile weight");
        check(collapsed->SetControlPoint(SM_CP_EUCLIDIAN_RATIONAL,i,point,weight),"collapse apex boundary");
    }
    SmBSplineSurface *raw=nullptr;
    const auto status=SmBSplineSurface::CreateRuledSurface(*context,curve,*collapsed,SM_SP_U,raw);
    std::unique_ptr<SmBSplineSurface> result(raw);
    check(status,"create apex ruled surface");require(raw,"Missing apex ruled surface");
    return result;
}
std::unique_ptr<SmBSplineSurface> apex_surface(const VbCurve &curve, const double apex[3]) {
    require(finite3(apex), "Invalid apex coordinates");
    const SmPoint3d point(apex[0],apex[1],apex[2]);
    auto result=apex_ruled_surface(*curve.value,point);
    auto *raw=result.get();
    vb_preserve_surface_basis(*raw, {std::vector<double>{0, 0, 1, 1}, curve.knots});
    const auto start = curve_start(curve);
    const double length = start.DistanceBetween(point);
    require(std::isfinite(length) && length > 0, "Apex coincides with the profile start");
    const auto domain = raw->GetNaturalUVDomain();
    check(raw->Reparameterize(SmExtent2d(0, domain.GetMin().y, length, domain.GetMax().y)),
          "set apex surface parameter domain");
    vb_preserve_surface_basis(*raw, {std::vector<double>{0, 0, length, length}, curve.knots});
    return result;
}

// Inputs are already oriented by the shared command policy. NLib compatibility
// and Coons construction can mutate curve caches, so always use private copies.
std::unique_ptr<SmBSplineSurface> edge_surface(const VbCurve *const *curves, size_t count,
                                              double tolerance) {
    require(curves && count >= 2 && count <= 4 && std::isfinite(tolerance) && tolerance > 0,
            "Invalid edge surface inputs");
    std::vector<std::unique_ptr<SmBSplineCurve>> copies;
    for (size_t i = 0; i < count; ++i) {
        require(curves[i], "Missing edge surface boundary");
        require(curves[i]->points.size() / 4 <= 512, "Edge boundary control resource limit");
        copies.push_back(copy_curve(*curves[i]));
    }
    auto reverse = [&](size_t i) {
        const auto original = copies[i]->GetNaturalInterval();
        SmExtent1d interval;
        check(copies[i]->ReverseParameterization(original, interval),
              "reverse edge surface boundary");
        // Native reversal retains its interval. Rhino's boundary convention
        // negates the chart, including the domain chosen for opposite pairs.
        check(copies[i]->ScaleKnotVector(-original.GetMax(), -original.GetMin()),
              "set reversed edge boundary parameter domain");
    };
    auto match_domains = [&](SmBSplineCurve &a, SmBSplineCurve &b) {
        const auto x = a.GetNaturalInterval(), y = b.GetNaturalInterval();
        const auto target = x.GetMax() - x.GetMin() >= y.GetMax() - y.GetMin() ? x : y;
        check(a.ScaleKnotVector(target.GetMin(), target.GetMax()), "align edge boundary domain");
        check(b.ScaleKnotVector(target.GetMin(), target.GetMax()), "align edge boundary domain");
    };
    std::unique_ptr<SmBSplineSurface> result;
    if (count == 2) {
        match_domains(*copies[0], *copies[1]);
        result = vb_ruled_surface(*copies[0], *copies[1]);
    } else {
        SmBSplineCurve *west, *east, *south, *north;
        std::unique_ptr<SmBSplineCurve> collapsed;
        if (count == 3) {
            reverse(1);
            west = copies[2].get(); east = copies[1].get(); north = copies[0].get();
            collapsed = copy_curve(*curves[0]);
            const auto apex = curve_start(*curves[2]);
            for (size_t i = 0; i < curves[0]->points.size() / 4; ++i)
                check(collapsed->SetControlPoint(SM_CP_EUCLIDIAN_RATIONAL, i, apex,
                                                curves[0]->points[4 * i + 3]),
                      "collapse triangular edge surface boundary");
            south = collapsed.get();
        } else {
            reverse(2); reverse(3);
            west = copies[0].get(); east = copies[2].get();
            north = copies[1].get(); south = copies[3].get();
        }
        match_domains(*west, *east);
        match_domains(*north, *south);
        result = vb_coons_surface({west, east, south, north});
    }
    auto *raw = result.get();
    require(raw, "Missing native edge surface");
    if (count > 2) {
        // The shared payload stores finite Euclidean controls. Coons blending
        // can create a valid homogeneous control at infinity; native degree
        // elevation can supply an equivalent finite-control representation.
        for (int attempt = 0;; ++attempt) {
            if (!raw->IsRational()) break;
            const auto knots = vb_surface_full_knots(*raw);
            const auto nu = knots[0].size() - raw->GetDegree(SM_SP_U) - 1;
            const auto nv = knots[1].size() - raw->GetDegree(SM_SP_V) - 1;
            require(nu && nv && nu <= limit / nv, "Edge surface control-net resource limit");
            std::vector<double> controls(nu * nv * 4);
            check(raw->GetControlPointsExpert(SM_CP_HOMOGENEOUS_RATIONAL, 0, nu - 1,
                                              0, nv - 1, nv * 4, 4, controls.data()),
                  "inspect native edge surface homogeneous controls");
            bool has_infinite_control = false;
            for (size_t i = 0; i < controls.size(); i += 4) {
                require(std::isfinite(controls[i]) && std::isfinite(controls[i + 1]) &&
                            std::isfinite(controls[i + 2]) && std::isfinite(controls[i + 3]),
                        "Nonfinite edge surface homogeneous control");
                has_infinite_control = has_infinite_control || controls[i + 3] == 0;
            }
            if (!has_infinite_control) break;
            require(attempt < 4 && raw->GetDegree(SM_SP_V) < NL_MAXDEG,
                    "No finite-control native edge surface representation");
            check(raw->DegreeElevate(SM_SP_V, raw->GetDegree(SM_SP_V) + 1),
                  "elevate native edge surface projective controls");
        }
        result = vb_swapped_surface_uv(*raw);
    }
    return result;
}
} // namespace

extern "C" int vb_curves_edge_surface(const VbCurve *const *curves, size_t count, double tolerance,
                                       VbSurfaceData **out, char *error, size_t capacity) {
    if (out) *out = nullptr;
    return guarded(error, capacity, [&] {
        require(out, "Missing edge surface output");
        auto surface = edge_surface(curves, count, tolerance);
        *out = vb_export_surface(*surface);
    });
}

extern "C" int vb_nurbs_insert_knot(const VbNurbsData *source, int axis, double parameter,
                                     size_t target, VbSurfaceData **out, char *error, size_t capacity) {
    if (out) *out = nullptr;
    return guarded(error, capacity, [&] {
        require(source && out, "Missing knot refinement payload");
        *out = vb_refine_nurbs(*source, axis, parameter, target);
    });
}

extern "C" int vb_nurbs_trim_curve(const VbNurbsData *source,double start,double end,
                                   VbSurfaceData **out,char *error,size_t capacity) {
    if(out) *out=nullptr;
    return guarded(error,capacity,[&] {
        require(source && out,"Missing curve trim payload");
        *out=vb_trim_nurbs_curve(*source,start,end);
    });
}

extern "C" int vb_nurbs_trim_surface_axis(const VbNurbsData *source,int axis,double start,double end,
                                          VbSurfaceData **out,char *error,size_t capacity) {
    if(out) *out=nullptr;
    return guarded(error,capacity,[&] {
        require(source && out,"Missing surface strip payload");
        *out=vb_trim_nurbs_surface_axis(*source,axis,start,end);
    });
}

extern "C" int vb_nurbs_extend_curve(const VbNurbsData *source,double start,double end,
                                     VbSurfaceData **out,char *error,size_t capacity) {
    if(out) *out=nullptr;
    return guarded(error,capacity,[&] {
        require(source && out,"Missing curve extension payload");
        *out=vb_extend_nurbs_curve(*source,start,end);
    });
}

extern "C" int vb_nurbs_surface_isocurve(const VbNurbsData *source,int varying,double parameter,
                                         VbSurfaceData **out,char *error,size_t capacity) {
    if(out) *out=nullptr;
    return guarded(error,capacity,[&] {
        require(source && out,"Missing isocurve payload");
        *out=vb_surface_isocurve(*source,varying,parameter);
    });
}

extern "C" int vb_interpolation_solve(const VbInterpolationSystem *input,double *output,size_t output_count,char *error,size_t capacity) {
    return guarded(error,capacity,[&] {
        require(input && output,"Missing interpolation payload");
        vb_solve_interpolation(*input,output,output_count);
    });
}

extern "C" int vb_nurbs_change_degree(const VbNurbsData *source, int axis, size_t degree,
                                       int deformable, const double *knots, size_t knot_count,
                                       VbSurfaceData **out, char *error, size_t capacity) {
    if (out) *out=nullptr;
    return guarded(error,capacity,[&] {
        require(source && out && (deformable==0 || deformable==1), "Invalid degree-change payload");
        *out=vb_degree_nurbs(*source,axis,degree,deformable!=0,knots,knot_count);
    });
}

extern "C" int vb_nurbs_fit_basis(const VbNurbsData *source, int axis, const double *knots,
                                 size_t knot_count, VbSurfaceData **out, char *error, size_t capacity) {
    if(out) *out=nullptr;
    return guarded(error,capacity,[&] {
        require(source && out,"Invalid basis-fitting payload");
        *out=vb_fit_nurbs(*source,axis,knots,knot_count);
    });
}

extern "C" int vb_nurbs_bezier(const VbNurbsData *source,int direction,VbSurfaceData **out,
                                size_t count,int *control_error,char *error,size_t capacity) {
    if(control_error) *control_error=0;
    return guarded(error,capacity,[&] {
        require(source && out && control_error && count && count<=1'000'000,"Invalid Bezier output buffers");
        std::fill_n(out,count,nullptr);
        try { vb_bezier_nurbs(*source,direction,out,count); }
        catch(const VbUnrepresentableNurbsControl &) { *control_error=1;throw; }
    });
}

extern "C" int vb_shape_edge_surface(const VbCurve *const *curves, size_t count, double tolerance,
                                      VbSolid **out, char *error, size_t capacity) {
    if (out) *out = nullptr;
    return guarded(error, capacity, [&] {
        require(out, "Missing edge surface shape output");
        auto surface = edge_surface(curves, count, tolerance);
        auto owner = std::make_unique<VbSolid>();
        owner->value.reset(new (*SmApiGetOrCreateContext()) SmBrep());
        owner->value->SetTolerance(tolerance, FALSE);
        auto *raw = surface.release();
        SmFace *face = nullptr;
        const auto status = owner->value->CreateFaceFromSurface(raw, raw->GetNaturalUVDomain(), face);
        if (status != SM_SUCCESS && !raw->GetOwner()) surface.reset(raw);
        check(status, "create native edge surface face");
        require(face, "Missing native edge surface face");
        check(SmApiTurnToNurbs(owner->value.get()), "convert native edge surface topology");
        *out = owner.release();
    });
}

extern "C" int vb_solid_primitive(int kind, const double origin[3], const double size[3],
                                  VbSolid **out, char *error, size_t capacity) {
    if (out)
        *out = nullptr;
    return guarded(error, capacity, [&] {
        require(out && finite3(origin) && finite3(size), "Invalid primitive coordinates");
        require(size[0] > 0 && (kind == 1 || size[1] > 0) && (kind != 0 || size[2] > 0),
                "Invalid primitive dimensions");
        auto owner = std::make_unique<VbSolid>();
        SmBrep *result = nullptr;
        const SmVector3d point(origin[0], origin[1], origin[2]);
        SmApiStatus status;
        switch (kind) {
        case 0:
            status = SmApiCreateBox(point, size[0], size[1], size[2], result);
            break;
        case 1:
            status = SmApiCreateSphere(point, size[0], result);
            break;
        case 2:
            status = SmApiCreateCylinder(point, size[0], size[1], result);
            break;
        default:
            throw std::runtime_error("Unknown primitive");
        }
        owner->value.reset(result);
        check(status, "create primitive");
        require(result, "Missing primitive result");
        *out = owner.release();
    });
}

extern "C" int vb_solid_boolean(const VbSolid *a, const VbSolid *b, int operation, int options, VbSolid **out,
                                char *error, size_t capacity) {
    if (out)
        *out = nullptr;
    return guarded(error, capacity, [&] {
        require(a && b && out && operation >= 0 && operation <= 2 && options>=0 && options<=3,
                "Invalid Boolean operands or operation");
        auto owner = std::make_unique<VbSolid>();
        SmBrep *raw_a = nullptr;
        SmBrep *raw_b = nullptr;
        const auto copy_a = SmApiBrepCopy(a->value.get(), raw_a);
        owner->value.reset(raw_a);
        check(copy_a, "copy A");
        const auto copy_b = SmApiBrepCopy(b->value.get(), raw_b);
        std::unique_ptr<SmBrep> cutter(raw_b);
        check(copy_b, "copy B");
        SmBrep *result = nullptr;
        // Bit 0 selects topology cleanup; bit 1 selects the native
        // cookie-cutter mode used to classify original boundary coverage.
        const auto status = options!=1 ? SmApiBooleanWithOptions(raw_a, raw_b,
                            operation==0 ? SM_BO_UNION : operation==1 ? SM_BO_INTERSECTION : SM_BO_DIFFERENCE,
                            (options&2)!=0,FALSE,(options&1)!=0,FALSE,FALSE,result)
                            : operation == 0   ? SmApiBooleanUnion(raw_a, raw_b, result)
                            : operation == 1 ? SmApiBooleanIntersection(raw_a, raw_b, result)
                                             : SmApiBooleanDifference(raw_a, raw_b, result);
        if (status == SM_SUCCESS)
            cutter.release();
        check(status, "Boolean");
        require(result == raw_a, "Unexpected Boolean ownership");
        *out = owner.release();
    });
}

extern "C" int vb_solid_properties(const VbSolid *solid, double accuracy, double *volume,
                                   double bounds[6], int *manifold, char *error, size_t capacity) {
    return guarded(error, capacity, [&] {
        require(solid && volume && bounds && manifold && std::isfinite(accuracy) &&
                    accuracy >= 1e-8 && accuracy <= 0.1,
                "Invalid property query");
        SmBoolean closed = FALSE;
        check(SmApiBrepIsManifoldSolid(solid->value.get(), closed), "manifold");
        SmPoint3d lo, hi;
        check(SmApiBrepBoundingBox(solid->value.get(), TRUE, lo, hi), "bounds");
        double v = 0;
        check(SmApiBrepComputeVolume(solid->value.get(), accuracy, v), "volume");
        require(std::isfinite(v), "Nonfinite volume");
        for (int i = 0; i < 3; ++i) {
            require(std::isfinite(lo[i]) && std::isfinite(hi[i]) && lo[i] <= hi[i],
                    "Invalid bounds");
            bounds[i] = lo[i];
            bounds[i + 3] = hi[i];
        }
        *volume = v;
        *manifold = closed == TRUE;
    });
}

extern "C" int vb_solid_volume(const VbSolid *solid, double accuracy, double *volume,
                               int *integrated, char *error, size_t capacity) {
    return guarded(error, capacity, [&] {
        require(solid && volume && integrated && std::isfinite(accuracy) &&
                    accuracy >= 1e-12 && accuracy <= 0.1, "Invalid volume query");
        *integrated = 0;
        double result = 0;
        SmTArray<SmFace *> faces;
        solid->value->GetFaces(faces);
        if (faces.GetSize() != 0) {
            require(solid->value->IsManifoldSolid(), "Volume requires a manifold solid");
            SmExtent3d bounds;
            check(solid->value->CalculateBoundingBox(bounds), "volume origin");
            const auto size = bounds.GetSize();
            const double scale = std::max({size.x, size.y, size.z});
            const double estimated_area = scale * scale / 100.0;
            // Request only volume from the upstream face integrator. The B-rep
            // property query also integrates area and 24 moment components.
            // Region flags supply material/void ownership, including cavities.
            for (ULONG i = 0; i < faces.GetSize(); ++i) {
                auto *first = faces[i]->GetUpwardFaceuse();
                auto *second = first->GetMate();
                const bool first_void = first->GetShell()->GetRegion()->IsVoid();
                const bool second_void = second->GetShell()->GetRegion()->IsVoid();
                if (first_void == second_void) continue;
                const auto *material = first_void ? second : first;
                double area = 0, delta = 0;
                SmTArray<SmVector3d> moments;
                const auto status = faces[i]->ComputePreciseProperties(material->GetOrientation(),
                    accuracy, bounds.GetMid(), estimated_area, 0.0, area, delta, moments,
                    SM_PPF_VOLUME);
                // Tight requests can exhaust the native quadrature retries.
                // The caller may integrate the validated exact boundary instead.
                if (status == SM_ERR) return;
                check(status, "volume");
                result += delta;
            }
        }
        require(std::isfinite(result), "Nonfinite volume");
        *volume = result;
        *integrated = 1;
    });
}

extern "C" void vb_solid_free(VbSolid *solid) {
    std::lock_guard<std::mutex> lock(kernel_mutex);
    delete solid;
}

extern "C" int vb_solid_census(const VbSolid *solid, size_t counts[2], char *error,
                               size_t capacity) {
    return guarded(error, capacity, [&] {
        require(solid && counts, "Invalid material census");
        long material = 0, voids = 0;
        check(SmApiBrepMaterialCensus(solid->value.get(), material, voids), "material census");
        require(material >= 0 && voids >= 0, "Invalid material counts");
        counts[0] = material;
        counts[1] = voids;
    });
}

extern "C" int vb_solid_brep(const VbSolid *solid, VbBrep **out, char *error, size_t capacity) {
    if (out)
        *out = nullptr;
    return guarded(error, capacity, [&] {
        require(solid && out, "Invalid solid export");
        *out = vb_export_brep(*solid->value, 0., solid->detached_edge_faces.empty()
            ? nullptr : &solid->detached_edge_faces);
    });
}

extern "C" int vb_shape_brep(const VbSolid *shape, double approximation, VbBrep **out,
                              char *error, size_t capacity) {
    if (out)
        *out = nullptr;
    return guarded(error, capacity, [&] {
        require(shape && out && std::isfinite(approximation) && approximation > 0,
                "Invalid shape export");
        *out = vb_export_brep(*shape->value, approximation);
    });
}

extern "C" int vb_shape_surface(const VbSolid *shape, double approximation, VbSurfaceData **out,
                                 char *error, size_t capacity) {
    if (out)
        *out = nullptr;
    return guarded(error, capacity, [&] {
        require(shape && shape->value && out, "Invalid support surface export");
        *out = vb_export_single_surface(*shape->value, approximation);
    });
}

extern "C" int vb_solid_from_brep(const VbBrepView *view, double tolerance,
                                  const size_t *components, size_t component_count,
                                  const int *inward, VbSolid **out, char *error, size_t capacity) {
    if (out)
        *out = nullptr;
    return guarded(error, capacity, [&] {
        require(view && out, "Invalid B-rep import");
        auto owner = std::make_unique<VbSolid>();
        owner->value.reset(vb_import_brep(*view, tolerance, components, component_count, inward,
                                         nullptr,nullptr,false,&owner->source_faces));
        *out = owner.release();
    });
}

extern "C" int vb_sheet_from_brep(const VbBrepView *view, double tolerance,
                                  const size_t *components, size_t component_count,
                                  VbSolid **out, char *error, size_t capacity) {
    if (out)
        *out = nullptr;
    return guarded(error, capacity, [&] {
        require(view && out && component_count && component_count <= view->face_count &&
                    view->face_count <= 1'000'000,
                "Invalid sheet import");
        std::vector<int> inward(component_count, 0);
        auto owner = std::make_unique<VbSolid>();
        owner->value.reset(vb_import_brep(*view, tolerance, components, component_count,
                                         inward.data(), nullptr, nullptr, true, &owner->source_faces));
        *out = owner.release();
    });
}

extern "C" int vb_shape_shell_faces(const VbSolid *shape, const size_t *indices, size_t count,
                                     double thickness, VbSolid **out, char *error, size_t capacity) {
    if (out)
        *out = nullptr;
    return guarded(error, capacity, [&] {
        require(shape && shape->value && out && indices && count > 0 && count <= 100000 &&
                    std::isfinite(thickness) && thickness > 0, "Invalid solid shell input");
        require(shape->value->IsManifoldSolid(), "Shell requires a closed manifold solid");
        require(!shape->source_faces.empty() && shape->source_faces.size() <= 100000,
                "Shell requires original imported face identities within the resource limit");
        SmTArray<const SmFace *> faces;
        std::vector<bool> seen(shape->source_faces.size(), false);
        for (size_t i = 0; i < count; ++i) {
            require(indices[i] < shape->source_faces.size(), "Shell face index is out of range");
            if (!seen[indices[i]]) {
                seen[indices[i]] = true;
                faces.Add(shape->source_faces[indices[i]]);
            }
        }
        require(faces.GetSize() < shape->source_faces.size(),
                "Shell must retain at least one source face");
        auto owner = std::make_unique<VbSolid>();
        SmBrep *raw = nullptr;
        // Public API copies both topology and selected-face identities before mutation.
        const auto status = SmApiShellBrepFull(shape->value.get(), -thickness,
                                               TRUE, TRUE, TRUE, faces, raw);
        require(raw != shape->value.get(), "Shell returned its original source");
        owner->value.reset(raw);
        check(status, "shell selected solid faces");
        require(owner->value && owner->value->IsManifoldSolid(),
                "Shell did not produce a closed wall volume");
        SmTArray<SmFace *> output;
        owner->value->GetFaces(output);
        require(output.GetSize() > 0 && output.GetSize() <= 100000,
                "Shell output face resource limit");
        // A collapsed offset can report a closed copy of the original body.
        // Inward shelling must remove a cavity and retain material inside the source.
        SmPoint3d source_lo, source_hi, result_lo, result_hi;
        check(SmApiBrepBoundingBox(shape->value.get(), TRUE, source_lo, source_hi), "shell source bounds");
        check(SmApiBrepBoundingBox(owner->value.get(), TRUE, result_lo, result_hi), "shell result bounds");
        for (int axis = 0; axis < 3; ++axis) {
            const double scale = std::max({1.0, std::abs(source_lo[axis]), std::abs(source_hi[axis])});
            const double slack = shape->value->GetTolerance() + 64 * std::numeric_limits<double>::epsilon() * scale;
            require(std::isfinite(result_lo[axis]) && std::isfinite(result_hi[axis]) &&
                        result_lo[axis] >= source_lo[axis] - slack && result_hi[axis] <= source_hi[axis] + slack,
                    "Shell wall volume extends outside its source");
        }
        double source_volume = 0, wall_volume = 0;
        check(SmApiBrepComputeVolume(shape->value.get(), 1e-8, source_volume), "shell source volume");
        check(SmApiBrepComputeVolume(owner->value.get(), 1e-8, wall_volume), "shell wall volume");
        require(std::isfinite(source_volume) && std::isfinite(wall_volume) && source_volume > 0 &&
                    wall_volume > 0 && wall_volume < source_volume * (1.0 - 1e-7),
                "Shell did not remove a resolvable cavity");
        *out = owner.release();
    });
}

extern "C" int vb_shape_offset(const VbSolid *shape, double distance, int wall, double accuracy,
                                VbSolid **out, char *error, size_t capacity) {
    if (out)
        *out = nullptr;
    return guarded(error, capacity, [&] {
        require(shape && out && std::isfinite(distance) && distance != 0 &&
                    (wall == 0 || wall == 1) && std::isfinite(accuracy) && accuracy > SM_EFF_ZERO,
                "Invalid shape offset or accuracy");
        auto owner = std::make_unique<VbSolid>();
        std::unique_ptr<SmBrep> working(vb_copy_brep(*shape->value));
        const auto previous_tolerance = working->GetTolerance();
        working->SetTolerance(accuracy);
        struct RestoreTolerance {
            SmBrep *brep;
            double previous;
            ~RestoreTolerance() { brep->SetTolerance(previous); }
        } restore{working.get(), previous_tolerance};
        SmBrep *raw = nullptr;
        if (wall) {
            SmTArray<const SmFace *> faces;
            const auto status = SmApiShellBrepFull(working.get(), distance,
                                                  TRUE, TRUE, TRUE, faces, raw);
            owner->value.reset(raw);
            check(status, "shell boundary representation");
        } else {
            const auto status = SmApiOffsetBrepFull(working.get(), distance, TRUE, TRUE, raw);
            require(raw != working.get(), "Offset returned its input instead of a new result");
            owner->value.reset(raw);
            check(status, "offset boundary representation");
        }
        require(owner->value != nullptr, "Missing offset result");
        *out = owner.release();
    });
}

extern "C" int vb_shape_face_count(const VbSolid *shape, size_t *count, char *error, size_t capacity) {
    return guarded(error, capacity, [&] {
        require(shape && count, "Invalid face count query");
        SmTArray<SmFace *> faces;
        shape->value->GetFaces(faces);
        *count = faces.GetSize();
    });
}

extern "C" int vb_imported_shape_divide_creases(VbSolid *shape,int kinks,int tangents,double tolerance,
                                                size_t *added,char *error,size_t capacity){
    if(added)*added=0;
    return guarded(error,capacity,[&]{
        require(shape && shape->value && added && (kinks==0 || kinks==1) &&
                (tangents==0 || tangents==1) && std::isfinite(tolerance) && tolerance>0,"Invalid crease division arguments");
        const bool solid=shape->value->IsManifoldSolid();
        shape->source_faces.clear();shape->source_edges.clear();
        *added=vb_divide_face_creases(*shape->value,kinks!=0,tangents!=0,tolerance);
        require(!solid || shape->value->IsManifoldSolid(),"Crease division opened a solid");
    });
}

extern "C" int vb_imported_shape_merge_coplanar_subset(VbSolid *shape,const size_t *indices,size_t count,
                                     int region,double tolerance,double angle,size_t *removed,char *error,size_t capacity) {
    if(removed)*removed=0;
    return guarded(error,capacity,[&]{
        require(shape && shape->value && indices && removed && (region==0 || region==1) &&
                count==(region?1U:2U) && std::isfinite(tolerance) && tolerance>0 && std::isfinite(angle) && angle>0,
                "Invalid selected coplanar face arguments");
        std::vector<SmFace*> selected;
        for(size_t i=0;i<count;++i){require(indices[i]<shape->source_faces.size(),"Selected original face index is out of range");selected.push_back(shape->source_faces[indices[i]]);}
        const bool solid=shape->value->IsManifoldSolid();
        *removed=vb_merge_coplanar_faces(*shape->value,tolerance,angle,&selected,region!=0);
        if(*removed){shape->source_faces.clear();shape->source_edges.clear();}
        require(!solid || shape->value->IsManifoldSolid(),"Selected coplanar merge opened a solid");
    });
}

extern "C" int vb_shape_merge_coplanar_faces(const VbSolid *shape, double tolerance, double angle_tolerance,
                                             size_t *removed, VbSolid **out, char *error, size_t capacity) {
    if (out) *out=nullptr;
    if (removed) *removed=0;
    return guarded(error,capacity,[&] {
        require(shape && shape->value && out && removed && std::isfinite(tolerance) && tolerance>0 &&
                std::isfinite(angle_tolerance) && angle_tolerance>0,"Invalid coplanar merge arguments");
        auto owner=std::make_unique<VbSolid>();
        owner->value.reset(vb_copy_brep(*shape->value));
        const bool solid=owner->value->IsManifoldSolid();
        *removed=vb_merge_coplanar_faces(*owner->value,tolerance,angle_tolerance);
        if (!*removed) return;
        require(!solid || owner->value->IsManifoldSolid(),"Coplanar merge opened a solid");
        *out=owner.release();
    });
}

extern "C" int vb_shape_bounds(const VbSolid *shape, double bounds[6], char *error, size_t capacity) {
    return guarded(error, capacity, [&] {
        require(shape && bounds, "Invalid shape bounds query");
        SmPoint3d lo, hi;
        check(SmApiBrepBoundingBox(shape->value.get(), TRUE, lo, hi), "tight shape bounds");
        for (int i = 0; i < 3; ++i) {
            require(std::isfinite(lo[i]) && std::isfinite(hi[i]) && lo[i] <= hi[i], "Invalid shape bounds");
            bounds[i] = lo[i]; bounds[i + 3] = hi[i];
        }
    });
}

extern "C" int vb_shape_stitch(const VbSolid *shape, double distance, int ray_classify_closed, size_t *face_origins,
                                size_t face_capacity, size_t *face_count,
                                size_t *stitched_edges, double gaps[2], VbSolid **out,
                                char *error, size_t capacity) {
    if (out)
        *out = nullptr;
    return guarded(error, capacity, [&] {
        require(shape && out && face_origins && face_count && stitched_edges && gaps &&
                    std::isfinite(distance) && distance > 0 && (ray_classify_closed == 0 || ray_classify_closed == 1),
                "Invalid stitching arguments");
        auto owner = std::make_unique<VbSolid>();
        owner->value.reset(vb_copy_brep(*shape->value));
        SmTArray<SmFace *> original, faces;
        owner->value->GetFaces(original);
        require(original.GetSize() <= face_capacity, "Insufficient stitching face buffer");
        for (ULONG i = 0; i < original.GetSize(); ++i)
            original[i]->SetUserIndex1(i + 1);
        ULONG stitched = 0, lamina = 0;
        double vertex_gap = 0, edge_gap = 0;
        SmStitchCallback callback;
        // Join accepts open sheets and coincident lamina faces. Region nesting
        // during edge gluing can fail on those inputs; let the orientation pass
        // handle the resulting connected sheets and closed shells instead.
        SmStitch executive(callback, distance, FALSE);
        executive.m_bSqueezeSmallEdges = FALSE;
        executive.m_bSplitEdgesWithVertices = TRUE;
        executive.m_bMakingManifoldSolid = TRUE;
        executive.m_bRemoveLaminarSlivers = FALSE;
        executive.m_bFastEdgeCompare = FALSE;
        executive.m_bIgnoreProblems = TRUE;
        check(executive.DoStitching(owner->value.get(), nullptr, nullptr, stitched, lamina,
                                    vertex_gap, edge_gap), "stitch boundaries");
        SmBoolean maybe_open = FALSE;
        // Stitching needs consistent face normals for both open and closed
        // components. Use topology throughout; the command's exact spatial
        // witness chooses outward sense for each newly closed component.
        // Ray classification introduces unrelated surface/curve queries that
        // can reject valid translated parameter charts.
        // Preserve the previous native ray path when an exact component
        // witness is unavailable. Open assemblies still use topology.
        const bool just_unify = !ray_classify_closed || lamina > 0;
        check(owner->value->OrientTrimmedSurfaces(TRUE, maybe_open, just_unify),
              "orient stitched boundaries");
        owner->value->GetFaces(faces);
        require(faces.GetSize() <= face_capacity, "Stitching exceeded face buffer");
        for (ULONG i = 0; i < faces.GetSize(); ++i) {
            const auto index = faces[i]->GetUserIndex1();
            require(index > 0 && index <= original.GetSize(), "Stitching lost source face identity");
            face_origins[i] = index - 1;
        }
        require(std::isfinite(vertex_gap) && std::isfinite(edge_gap), "Invalid stitching gaps");
        *face_count = faces.GetSize();
        *stitched_edges = stitched;
        gaps[0] = vertex_gap;
        gaps[1] = edge_gap;
        *out = owner.release();
    });
}

extern "C" int vb_solid_from_brep_plan(const VbBrepView *view, double tolerance,
                                      const size_t *components, size_t component_count,
                                      const int *inward, size_t *parents, size_t parent_capacity,
                                      VbSolid **out, char *error, size_t capacity) {
    if (out)
        *out = nullptr;
    return guarded(error, capacity, [&] {
        require(view && out && parents && component_count && component_count <= 128 &&
                    parent_capacity >= component_count,
                "Invalid shell plan buffer");
        auto owner = std::make_unique<VbSolid>();
        std::vector<size_t> plan;
        owner->value.reset(
            vb_import_brep(*view, tolerance, components, component_count, inward, &plan,
                           &owner->source_edges,false,&owner->source_faces));
        require(plan.size() == component_count, "Incomplete native shell plan");
        std::copy(plan.begin(), plan.end(), parents);
        *out = owner.release();
    });
}

double vibo_set_ball_corner_radius(double radius);

namespace {
enum class EdgeBlend { Circular, Ball, Chamfer, Curvature };
struct BallCornerScope {
    explicit BallCornerScope(double radius) : previous(vibo_set_ball_corner_radius(radius)) {}
    ~BallCornerScope() { vibo_set_ball_corner_radius(previous); }
    double previous;
};

void blend_imported_edges(VbSolid *solid, const size_t *indices, size_t count,
                          double radius, double accuracy, EdgeBlend kind, bool between_rails,
                          bool local_merge = false, const double *sizes = nullptr,
                          const double *parameters = nullptr, const size_t *offsets = nullptr,
                          bool patches_only = false) {
    require(solid && solid->value && indices && count && count <= 100000 && std::isfinite(radius) && radius > 0,
            "Invalid edge blend parameters");
    require(std::isfinite(accuracy) && accuracy > SM_EFF_ZERO,
            "Fillet accuracy is below the native numerical floor");
    require(!solid->source_edges.empty(), "Fillet requires fresh source edge identities");
    std::vector<bool> seen(solid->source_edges.size(), false);
    SmTArray<SmEdge *> edges;
    SmTArray<double> edge_sizes;
    SmTArray<SmFilletSolverType> radius_types;
    SmTArray<SmFilletLaw *> radius_laws;
    std::vector<std::unique_ptr<SmFilletLaw>> laws;
    const auto constant_type = between_rails ? SM_FS_CONST_DIST : SM_FS_CONST_RADIUS;
    const auto &context = *SmApiGetOrCreateContext();
    for (size_t i = 0; i < count; ++i) {
        require(indices[i] < seen.size(), "Fillet source edge index is out of range");
        if (sizes) {
            require(!seen[indices[i]], "Invalid or repeated sized edge");
            const auto start = offsets[i], end = offsets[i + 1];
            require(end >= start + 2 && parameters[start] == 0. && parameters[end - 1] == 1.,
                    "Invalid edge size profile");
            const double first = sizes[start];
            bool varying = false;
            for (auto j = start; j < end; ++j) {
                require(std::isfinite(sizes[j]) && sizes[j] > 0 &&
                            (j == start || parameters[j - 1] < parameters[j]),
                        "Invalid edge size station");
                varying |= sizes[j] != first;
            }
            edge_sizes.Add(first);
            SmFilletLaw *law = nullptr;
            if (varying) {
                require(!between_rails, "Varying sizes require RollingBall rails");
                if (end - start == 2) {
                    laws.emplace_back(new (context) SmLinearFilletLaw(first, sizes[end - 1]));
                } else {
                    SmTArray<double> stations, radii;
                    for (auto j = start; j < end; ++j) {
                        stations.Add(parameters[j]);
                        radii.Add(sizes[j]);
                    }
                    SmBoolean error = FALSE;
                    // Zero end curvature allows the solver to extend open rails for corner trims.
                    // A closed edge instead needs matching slopes across its seam.
                    const SmEdge *edge = solid->source_edges[indices[i]];
                    const auto mode = edge->GetStartVertex() == edge->GetEndVertex() ? 2 : 3;
                    laws.emplace_back(new (context) SmBSplineFilletLaw(
                        context, stations, radii, mode, SmExtent1d(0., 1.), error));
                    require(!error, "Could not interpolate edge blend sizes");
                }
                law = laws.back().get();
            }
            radius_types.Add(law ? SM_FS_VARIABLE_RADIUS : constant_type);
            radius_laws.Add(law);
        }
        if (!seen[indices[i]]) {
            seen[indices[i]] = true;
            edges.Add(solid->source_edges[indices[i]]);
        }
    }
    vb_validate_boundary_intersections(*solid->value,10*accuracy);
    const auto source_edges = std::exchange(solid->source_edges, {});
    solid->source_faces.clear();
    // The executive borrows both the source and the constructed patches until destruction.
    std::unique_ptr<SmBrep> detached;
    SmFilletExecutive executive(context, solid->value.get());
    const auto cross_section = kind == EdgeBlend::Chamfer ? SM_FSG_LINEAR :
        kind == EdgeBlend::Curvature ? SM_FSG_BLEND_CURVE : SM_FSG_CIRCULAR;
    const auto continuity = kind == EdgeBlend::Curvature ? 2 : 1;
    const auto cross_section_tolerance = std::min(accuracy, 1e-10);
    if (sizes) {
        SmTArray<SmFilletSurfaceGeneratorType> cross_sections;
        cross_sections.Add(cross_section);
        check(executive.SetFilletParameters(solid->value.get(), edges, cross_sections,
              radius_types, edge_sizes, &radius_laws, accuracy, -1.0, -1.0,
              cross_section_tolerance, continuity, 1.0), "configure per-edge blend sizes");
    } else {
        check(executive.SetFilletParameters(solid->value.get(), edges, cross_section,
              constant_type, radius, nullptr, accuracy, -1.0, -1.0,
              cross_section_tolerance, continuity, 1.0), "configure precise edge fillet");
    }
    if (patches_only) {
        const BallCornerScope corner(kind == EdgeBlend::Ball ? radius : 0.);
        auto &native_context = const_cast<SmContext &>(context);
        const SmTemporaryChangeValue<SmBoolean> doing_boolean(native_context.GetDoingBooleanRef(), TRUE);
        check(executive.CreateFilletCorners(), "create edge blend corners");
        // CreateFilletBrep trims and stitches the edge and corner faces together
        // without running the merge into the parent. The caller owns this B-rep.
        const auto status = executive.CreateFilletBrep();
        detached.reset(executive.GetFilletBrep());
        if (status != SM_SUCCESS || executive.GetFilletErrorInfo()->GetErrorCode() != SM_FILERR_OK)
            throw std::runtime_error(std::string("Could not build edge blend patches: ") +
                                     executive.GetFilletErrorInfo()->m_cComment);
        require(detached && detached->GetNumFaces() > 0, "Edge blend produced no patches");
        const auto &solvers = executive.GetFilletSolvers();
        for (ULONG i = 0; i < solvers.GetSize(); ++i) {
            SmTArray<SmFilletGeom *> patches;
            solvers[i]->GetFilletGeoms(patches);
            for (ULONG j = 0; j < patches.GetSize(); ++j) {
                const auto *surface = patches[j]->GetFilletSurface();
                if (surface) {
                    const auto *face = SM_CAST_PTR(SmFace, surface->GetOwner());
                    if (face)
                        solid->detached_edge_faces.insert(face);
                }
            }
        }
        check(detached->ShrinkGeometry(), "restrict edge blend patches to their trims");
        vb_validate_boundary_intersections(*detached, 10 * accuracy, true);
        solid->value.swap(detached);
        return;
    }
    executive.SetDoGlobalMerge(kind != EdgeBlend::Curvature && !local_merge ? TRUE : FALSE);
    if (kind == EdgeBlend::Chamfer) {
        check(executive.CreateFilletCorners(), "create chamfer corners");
        auto &corners = executive.GetFilletCorners();
        for (ULONG i = 0; i < corners.GetSize(); ++i)
            corners[i]->SetBevel(TRUE);
        check(executive.DoFilleting(), "chamfer source edges");
    } else {
        using IncidentEdges = std::pair<SmPoint3d, std::vector<size_t>>;
        std::unordered_map<const SmVertex *, IncidentEdges> incident;
        if (kind == EdgeBlend::Ball) {
            for (size_t i = 0; i < source_edges.size(); ++i) {
                const SmEdge *edge = source_edges[i];
                for (const SmVertex *vertex : {edge->GetStartVertex(), edge->GetEndVertex()}) {
                    if (vertex) {
                        auto &note = incident.try_emplace(vertex, vertex->GetPoint(), std::vector<size_t>{}).first->second;
                        if (note.second.empty() || note.second.back() != i) note.second.push_back(i);
                    }
                }
            }
        }
        const BallCornerScope corner(kind == EdgeBlend::Ball ? radius : 0.);
        const auto status = executive.DoFillet();
        if (status != SM_SUCCESS) {
            const auto *info = executive.GetFilletErrorInfo();
            auto message = "Edge blend failed (" + std::to_string(status) + "): " + info->m_cComment;
            if (info->m_pFilletedEdge) {
                const auto found = std::find(source_edges.begin(), source_edges.end(), info->m_pFilletedEdge);
                if (found != source_edges.end())
                    message += " (source edge " + std::to_string(found - source_edges.begin()) + ")";
            }
            if (kind == EdgeBlend::Ball) {
                message += " (Corner=Ball)";
                if (const auto found = incident.find(info->m_pFilletedVertex); found != incident.end()) {
                    const auto &[point, edges] = found->second;
                    message += " at local source vertex " + std::to_string(point[0]) + "," +
                        std::to_string(point[1]) + "," + std::to_string(point[2]) + "; incident source edges:";
                    for (const auto edge : edges) message += " " + std::to_string(edge);
                }
            }
            throw std::runtime_error(message);
        }
    }
    require(executive.GetFilletErrorInfo()->GetErrorCode() == SM_FILERR_OK,
            "Fillet executive reported an incomplete or failed operation");
    check(solid->value->StitchAndOrient(), "orient fillet output");
    require(solid->value->IsManifoldSolid(), "Fillet output is not a manifold solid");
    // Tangential fillet intersections can locate a point at sqrt(epsilon)
    // accuracy relative to the radius. This applies only when associating
    // an isolated witness with an already shared edge or vertex.
    const double point_roundoff =
        local_merge ? radius * std::sqrt(std::numeric_limits<double>::epsilon()) : 0.0;
    vb_validate_boundary_intersections(*solid->value,10*accuracy,false,point_roundoff);
}
} // namespace
extern "C" int vb_imported_solid_tangent_edges(const VbSolid *solid, const size_t *indices,
                                               size_t count, double angle_degrees, uint8_t *tangent,
                                               char *error, size_t capacity) {
    return guarded(error, capacity, [&] {
        require(solid && solid->value && indices && tangent && count &&
                    std::isfinite(angle_degrees) && angle_degrees > 0,
                "Invalid edge tangency query");
        for (size_t i = 0; i < count; ++i) {
            require(indices[i] < solid->source_edges.size(), "Source edge index is out of range");
            tangent[i] = solid->source_edges[indices[i]]->IsTangentEdge(angle_degrees) ? 1 : 0;
        }
    });
}
extern "C" int vb_imported_solid_fillet_edges(VbSolid *solid, const size_t *indices, size_t count,
                                              double radius, double accuracy, int require_ball, int local_merge,
                                              char *error, size_t capacity) {
    return guarded(error, capacity, [&] {
        require((require_ball == 0 || require_ball == 1) && (local_merge == 0 || local_merge == 1),
                "Invalid fillet options");
        blend_imported_edges(solid, indices, count, radius, accuracy,
                             require_ball ? EdgeBlend::Ball : EdgeBlend::Circular, false, local_merge != 0);
    });
}
extern "C" int vb_imported_solid_chamfer_edges(VbSolid *solid, const size_t *indices, size_t count,
                                               double distance, double accuracy, int rail_type,
                                               char *error, size_t capacity) {
    return guarded(error, capacity, [&] {
        require(rail_type == 0 || rail_type == 1, "Invalid chamfer rail type");
        blend_imported_edges(solid, indices, count, distance, accuracy, EdgeBlend::Chamfer, rail_type == 0);
    });
}
extern "C" int vb_imported_solid_blend_edges(VbSolid *solid, const size_t *indices, size_t count,
                                             double radius, double accuracy, int rail_type,
                                             char *error, size_t capacity) {
    return guarded(error, capacity, [&] {
        require(rail_type == 0 || rail_type == 1, "Invalid blend rail type");
        blend_imported_edges(solid, indices, count, radius, accuracy, EdgeBlend::Curvature, rail_type == 0);
    });
}

extern "C" int vb_imported_solid_blend_edge_sizes(VbSolid *solid, const size_t *indices,
                                                  const double *sizes, const double *parameters, const size_t *offsets,
                                                  size_t count, double minimum,
                                                  double accuracy, int profile, int rail_type,
                                                  int local_merge, int patches_only, char *error, size_t capacity) {
    return guarded(error, capacity, [&] {
        require(sizes && parameters && offsets && profile >= 0 && profile <= 3 &&
                    (rail_type == 0 || rail_type == 1) && (patches_only == 0 || patches_only == 1) &&
                    (local_merge == 0 || (local_merge == 1 && profile == 0 && patches_only == 0)) &&
                    (profile != 3 || patches_only != 0),
                "Invalid per-edge blend options");
        const auto kind = profile == 0 ? EdgeBlend::Circular :
                          profile == 1 ? EdgeBlend::Chamfer :
                          profile == 2 ? EdgeBlend::Curvature : EdgeBlend::Ball;
        const bool between_rails = (profile == 1 || profile == 2) && rail_type == 0;
        blend_imported_edges(solid, indices, count, minimum, accuracy, kind, between_rails,
                             local_merge != 0, sizes, parameters, offsets, patches_only != 0);
    });
}

extern "C" int vb_solid_validate_boundary(const VbSolid *solid, double tolerance, double *bounds_out,
                                           char *error, size_t capacity) {
    return guarded(error,capacity,[&] {
        require(solid,"Invalid boundary validation handle");
        vb_validate_boundary_intersections(*solid->value,tolerance,false,0.,bounds_out);
    });
}

extern "C" int vb_solid_validate_endpoints(const VbSolid *solid, double tolerance,
                                            char *error, size_t capacity) {
    return guarded(error, capacity, [&] {
        require(solid && std::isfinite(tolerance) && tolerance > 0,
                "Invalid native endpoint validation input");
        SmTArray<SmEdge *> edges;
        solid->value->GetEdges(edges);
        require(edges.GetSize() <= limit, "Native endpoint validation work limit");
        for (ULONG i = 0; i < edges.GetSize(); ++i) {
            const auto *edge = edges[i];
            const auto interval = edge->GetInterval();
            for (int end = 0; end < 2; ++end) {
                SmPoint3d endpoint;
                check(edge->GetCurve()->EvaluatePoint(end ? interval.GetMax() : interval.GetMin(), endpoint),
                      "evaluate native edge endpoint");
                const auto *vertex = end ? edge->GetEndVertex() : edge->GetStartVertex();
                const double gap = endpoint.DistanceBetween(vertex->GetPoint());
                const double vertex_radius = vertex->GetTolerance(), edge_radius = edge->GetTolerance();
                const double radius = vertex_radius + edge_radius;
                require(std::isfinite(gap) && std::isfinite(radius) &&
                            vertex_radius >= 0 && edge_radius >= 0,
                        "Nonfinite native endpoint uncertainty");
                if (gap > std::max(tolerance, radius)) {
                    char detail[256];
                    std::snprintf(detail, sizeof(detail),
                        "Native edge %lu endpoint %d exceeds its native vertex/edge zone radii: gap %.17g, radius %.17g",
                        static_cast<unsigned long>(i), end, gap, radius);
                    throw std::runtime_error(detail);
                }
            }
        }
    });
}

extern "C" int vb_solid_mesh(const VbSolid *solid, const double quality[3], VbMesh **out,
                             char *error, size_t capacity) {
    if (out)
        *out = nullptr;
    return guarded(error, capacity, [&] {
        require(solid && out && finite3(quality) && quality[0] > 0 && quality[1] > 0 &&
                    quality[1] <= 180 && quality[2] > 0 && quality[2] <= 180,
                "Invalid tessellation controls");
        SmTessellationParams params;
        params.dChordHeightTol = quality[0];
        params.dCurveAngleTolDeg = quality[1];
        params.dSurfaceAngleTolDeg = quality[2];
        SmPolyBrep *raw = nullptr;
        const auto status = SmApiTessellate(solid->value.get(), raw, params);
        std::unique_ptr<SmPolyBrep> mesh(raw);
        check(status, "tessellate");
        require(raw, "Missing tessellation result");
        auto result = std::make_unique<VbMesh>();
        SmTArray<SmPolyVertex *> vertices;
        SmTArray<SmPolyFace *> faces;
        mesh->GetPolyVertices(vertices);
        mesh->GetPolyFaces(faces);
        require(vertices.GetSize() <= limit && faces.GetSize() <= limit, "Mesh resource limit");
        std::unordered_map<const SmPolyVertex *, uint32_t> indices;
        for (ULONG i = 0; i < vertices.GetSize(); ++i) {
            indices.emplace(vertices[i], static_cast<uint32_t>(i));
            const auto &p = vertices[i]->GetPoint();
            require(std::isfinite(p.x) && std::isfinite(p.y) && std::isfinite(p.z),
                    "Nonfinite mesh vertex");
            result->points.insert(result->points.end(), {p.x, p.y, p.z});
        }
        for (ULONG i = 0; i < faces.GetSize(); ++i) {
            auto *loop = faces[i]->GetOuterPolyLoop();
            require(loop, "Missing mesh face loop");
            SmTArray<SmPolyEdge *> edges;
            loop->GetPolyEdges(edges);
            require(edges.GetSize() == 3, "Expected triangular tessellation face");
            for (ULONG j = 0; j < 3; ++j)
                result->triangles.push_back(indices.at(edges[j]->GetStartPolyVertex()));
        }
        *out = result.release();
    });
}

extern "C" int vb_mesh_sizes(const VbMesh *mesh, size_t *vertices, size_t *triangles) {
    if (!mesh || !vertices || !triangles)
        return 1;
    *vertices = mesh->points.size() / 3;
    *triangles = mesh->triangles.size() / 3;
    return 0;
}
extern "C" int vb_mesh_copy(const VbMesh *mesh, double *vertices, size_t vertex_count,
                            uint32_t *triangles, size_t triangle_count) {
    if (!mesh || vertex_count != mesh->points.size() / 3 ||
        triangle_count != mesh->triangles.size() / 3 || !vertices || !triangles)
        return 1;
    std::copy(mesh->points.begin(), mesh->points.end(), vertices);
    std::copy(mesh->triangles.begin(), mesh->triangles.end(), triangles);
    return 0;
}
extern "C" void vb_mesh_free(VbMesh *mesh) { delete mesh; }

extern "C" int vb_curve_create(size_t degree, const double *points_xyzw, size_t point_count,
                               const double *knots, size_t knot_count, VbCurve **out, char *error,
                               size_t capacity) {
    if (out)
        *out = nullptr;
    return guarded(error, capacity, [&] {
        require(out && points_xyzw && knots && degree > 0 && degree <= NL_MAXDEG && point_count > degree &&
                    point_count <= limit && knot_count == point_count + degree + 1,
                "Invalid NURBS dimensions");
        SmTArray<SmPoint3d> points;
        SmTArray<double> weights, unique;
        SmTArray<ULONG> multiplicities;
        bool rational = false;
        for (size_t i = 0; i < point_count; ++i) {
            const auto *p = points_xyzw + i * 4;
            require(finite3(p) && std::isfinite(p[3]) && p[3] > 0,
                    "Native NURBS require positive finite weights");
            points.Add(SmPoint3d(p[0], p[1], p[2]));
            weights.Add(p[3]);
            rational = rational || p[3] != points_xyzw[3];
        }
        for (size_t i = 0; i < knot_count; ++i) {
            require(std::isfinite(knots[i]) && (i == 0 || knots[i] >= knots[i - 1]),
                    "Invalid knots");
            if (i == 0 || knots[i] != knots[i - 1]) {
                unique.Add(knots[i]);
                multiplicities.Add(1);
            } else
                ++multiplicities[multiplicities.GetSize() - 1];
        }
        const double start = knots[degree], end = knots[point_count];
        require(start < end, "Empty active NURBS interval");
        for (ULONG i = 0; i < unique.GetSize(); ++i)
            if (unique[i] > start && unique[i] < end)
                require(multiplicities[i] <= degree,
                        "Native bridge does not support discontinuous interior knots");
        auto owner = std::make_unique<VbCurve>();
        SmBSplineCurve *raw = nullptr;
        // A common weight is an irrelevant polynomial gauge. The existing
        // optional-weight form avoids the IGES validator's explicit-weight limits.
        const auto status = SmApiCreateCanonicalCurve(points, unique, multiplicities,
                                                      rational ? &weights : nullptr,
                                                      degree, SM_CF_UNSPECIFIED, raw);
        owner->value.reset(raw);
        check(status, "create canonical curve");
        require(raw, "Missing NURBS result");
        // CreateCanonical's existing IGES routine clamps the supplied full
        // NURBS to its active interval. Do not duplicate that operation in Rust.
        owner->degree = raw->GetDegree();
        std::vector<double> expected_knots(degree + 1, start);
        for (size_t i = 0; i < knot_count; ++i)
            if (knots[i] > start && knots[i] < end) expected_knots.push_back(knots[i]);
        expected_knots.insert(expected_knots.end(), degree + 1, end);
        require(owner->degree == degree, "Canonical creation changed degree");
        const bool restored = vb_preserve_curve_basis(*raw, expected_knots);
        if (restored) {
            std::vector<double> normalized_knots;
            const long double width = static_cast<long double>(end) - start;
            bool representable = true;
            for (const double k : expected_knots) {
                const double mapped = static_cast<double>((static_cast<long double>(k) - start) / width);
                require(std::isfinite(mapped), "Invalid normalized canonical knot");
                if (!normalized_knots.empty() && k > expected_knots[normalized_knots.size() - 1])
                    representable = representable && mapped > normalized_knots.back();
                normalized_knots.push_back(mapped);
            }
            if (representable) {
                SmBSplineCurve *query = nullptr;
                const auto copied = raw->Copy(*SmApiGetOrCreateContext(), query);
                owner->evaluation.reset(query);
                check(copied, "copy native query curve");
                require(query, "Missing native query copy");
                vb_preserve_curve_basis(*query, normalized_knots);
            }
        }
        SmTArray<SmPoint3d> exported_points;
        SmTArray<double> exported_weights, exported_knots;
        check(raw->GetControlPolygon(exported_points, exported_weights), "control polygon");
        check(raw->GetKnotsAll(exported_knots), "full knots");
        const bool polynomial = exported_weights.GetSize() == 0 && !raw->IsRational();
        const auto domain = raw->GetNaturalInterval();
        require(domain.GetMin() == start && domain.GetMax() == end,
                "Canonical creation changed the active NURBS interval");
        require(exported_points.GetSize() && exported_points.GetSize() <= limit &&
                    (polynomial || exported_points.GetSize() == exported_weights.GetSize()) &&
                    exported_knots.GetSize() == expected_knots.size(),
                "Invalid restored canonical data");
        for (ULONG i = 0; i < exported_points.GetSize(); ++i) {
            const auto &p = exported_points[i];
            const double w = polynomial ? 1.0 : exported_weights[i];
            require(std::isfinite(p.x) && std::isfinite(p.y) && std::isfinite(p.z) &&
                        std::isfinite(w) && w > 0, "Invalid canonical controls");
            owner->points.insert(owner->points.end(),
                                 {p.x, p.y, p.z, w});
        }
        owner->knots.assign(exported_knots.GetDataArray(),
                            exported_knots.GetDataArray() + exported_knots.GetSize());
        require(owner->knots == expected_knots, "Canonical creation changed the active knot data");
        *out = owner.release();
    });
}
extern "C" int vb_curve_evaluate(const VbCurve *curve, double parameter, double point[3],
                                 char *error, size_t capacity) {
    return guarded(error, capacity, [&] {
        require(curve && point && std::isfinite(parameter) &&
                    parameter >= curve->knots[curve->degree] &&
                    parameter <= curve->knots[curve->knots.size() - curve->degree - 1],
                "Parameter outside NURBS domain");
        SmVector3d result;
        SmVector3d *result_pointer = &result;
        SmVector3d *derivative = nullptr;
        SmVector3d *second_derivative = nullptr;
        auto *evaluator = curve->evaluation ? curve->evaluation.get() : curve->value.get();
        const double evaluated_parameter = curve->evaluation
            ? static_cast<double>((static_cast<long double>(parameter) - curve->knots[curve->degree]) /
                (static_cast<long double>(curve->knots[curve->knots.size() - curve->degree - 1]) -
                 curve->knots[curve->degree])) : parameter;
        check(SmApiEvaluateCurve(evaluator, evaluated_parameter, result_pointer, derivative,
                                 second_derivative),
              "evaluate curve");
        require(std::isfinite(result.x) && std::isfinite(result.y) && std::isfinite(result.z),
                "Nonfinite curve result");
        point[0] = result.x;
        point[1] = result.y;
        point[2] = result.z;
    });
}
extern "C" int vb_curve_sizes(const VbCurve *curve, size_t *degree, size_t *points, size_t *knots) {
    if (!curve || !degree || !points || !knots)
        return 1;
    *degree = curve->degree;
    *points = curve->points.size() / 4;
    *knots = curve->knots.size();
    return 0;
}
extern "C" int vb_curve_copy(const VbCurve *curve, double *points_xyzw, size_t point_count,
                             double *knots, size_t knot_count) {
    if (!curve || !points_xyzw || !knots || point_count != curve->points.size() / 4 ||
        knot_count != curve->knots.size())
        return 1;
    std::copy(curve->points.begin(), curve->points.end(), points_xyzw);
    std::copy(curve->knots.begin(), curve->knots.end(), knots);
    return 0;
}
extern "C" void vb_curve_free(VbCurve *curve) {
    std::lock_guard<std::mutex> lock(kernel_mutex);
    delete curve;
}

static std::unique_ptr<VbCurveIntersections> copy_curve_intersections(
    SmSolutionArray &solutions, const SmExtent1d &a, const SmExtent1d &b) {
        require(solutions.GetSize()<=500000,"Curve intersection exceeds event budget");
        auto result=std::make_unique<VbCurveIntersections>();
        for(ULONG i=0;i<solutions.GetSize();++i) {
            const auto &s=solutions[i];
            require(s.m_eSolutionType==SM_ST_SINGLE_VALUE || s.m_eSolutionType==SM_ST_RANGE_OF_VALUES,
                "Unsupported native curve intersection solution");
            const bool overlap=s.m_eSolutionType==SM_ST_RANGE_OF_VALUES;
            const auto parameter=[](double t,const SmExtent1d &domain) {
                const double lo=domain.GetMin(),hi=domain.GetMax();
                const double slack=64*std::numeric_limits<double>::epsilon()*
                    std::max(std::abs(lo),std::abs(hi));
                // Permit only endpoint roundoff. Rust independently checks
                // original-curve residuals and sampled overlap interiors.
                require(std::isfinite(t) && t>=lo-slack && t<=hi+slack,
                    "Invalid native curve intersection parameters");
                return std::clamp(t,lo,hi);
            };
            const double ta=parameter(s.m_vStart[0],a),tb=parameter(s.m_vStart[1],b);
            const double ea=overlap?parameter(s.m_vEnd[0],a):ta;
            const double eb=overlap?parameter(s.m_vEnd[1],b):tb;
            result->events.push_back({overlap?1:0,{ta,ea},{tb,eb}});
        }
        return result;
}
extern "C" int vb_curve_intersect(const VbCurve *first,const VbCurve *second,double tolerance,
                                  VbCurveIntersections **out,char *error,size_t capacity) {
    if(out)*out=nullptr;
    return guarded(error,capacity,[&] {
        require(first && second && out && std::isfinite(tolerance) && tolerance>0,
            "Invalid curve intersection input");
        SmSolutionArray solutions;
        const auto a=first->value->GetNaturalInterval(),b=second->value->GetNaturalInterval();
        check(first->value->GlobalCurveIntersect(a,*second->value,b,tolerance,solutions),"intersect native curves");
        *out=copy_curve_intersections(solutions,a,b).release();
    });
}
extern "C" int vb_curve_self_intersect(const VbCurve *curve,double tolerance,
                                       VbCurveIntersections **out,char *error,size_t capacity) {
    if(out)*out=nullptr;
    return guarded(error,capacity,[&] {
        require(curve && out && std::isfinite(tolerance) && tolerance>0,
            "Invalid curve self-intersection input");
        SmSolutionArray solutions;
        const auto interval=curve->value->GetNaturalInterval();
        check(curve->value->GlobalCurveSelfIntersect(interval,tolerance,solutions),"intersect native curve with itself");
        *out=copy_curve_intersections(solutions,interval,interval).release();
    });
}
extern "C" size_t vb_curve_intersections_count(const VbCurveIntersections *events) {
    std::lock_guard<std::mutex> lock(kernel_mutex);
    return events?events->events.size():0;
}
extern "C" int vb_curve_intersections_copy(const VbCurveIntersections *events,VbCurveIntersection *out,size_t count) {
    std::lock_guard<std::mutex> lock(kernel_mutex);
    if(!events || count!=events->events.size() || (count && !out))return 1;
    if(count)std::copy(events->events.begin(),events->events.end(),out);
    return 0;
}
extern "C" void vb_curve_intersections_free(VbCurveIntersections *events) {
    std::lock_guard<std::mutex> lock(kernel_mutex);delete events;
}

extern "C" int vb_curve_surface_intersect(const VbCurve *curve,const VbNurbsData *surface,
    double tolerance,VbCurveSurfaceIntersections **out,char *error,size_t capacity) {
    if(out)*out=nullptr;
    return guarded(error,capacity,[&] {
        require(curve && surface && out && std::isfinite(tolerance) && tolerance>0,
                "Invalid curve/surface intersection input");
        require(surface->degree[0]<=17 && surface->degree[1]<=17,
                "Curve/surface intersection degree limit");
        std::unique_ptr<SmSurface> imported(vb_import_query_surface(*surface));
        const auto interval=curve->value->GetNaturalInterval();
        const auto domain=imported->GetNaturalUVDomain();
        SmSolutionArray solutions;
        check(imported->GlobalCurveIntersect(domain,*curve->value,interval,tolerance,solutions),
              "intersect native curve and surface");
        require(solutions.GetSize()<=500000,"Curve/surface intersection event budget");
        auto result=std::make_unique<VbCurveSurfaceIntersections>();
        for(ULONG i=0;i<solutions.GetSize();++i) {
            const auto &s=solutions[i];
            require(s.m_lNumVariables==3 && (s.m_eSolutionType==SM_ST_SINGLE_VALUE ||
                s.m_eSolutionType==SM_ST_RANGE_OF_VALUES),"Unsupported curve/surface solution");
            VbCurveSurfaceIntersection event{};
            event.overlap=s.m_eSolutionType==SM_ST_RANGE_OF_VALUES?1:0;
            for(int end=0;end<2;++end) {
                const auto &value=end && event.overlap?s.m_vEnd:s.m_vStart;
                const double t=value[0],u=value[1],v=value[2];
                require(std::isfinite(t) && std::isfinite(u) && std::isfinite(v)
                    && t>=interval.GetMin() && t<=interval.GetMax()
                    && u>=domain.GetMin().x && u<=domain.GetMax().x
                    && v>=domain.GetMin().y && v<=domain.GetMax().y,
                    "Invalid curve/surface intersection parameters");
                event.curve[end]=t;event.u[end]=u;event.v[end]=v;
            }
            result->events.push_back(event);
        }
        *out=result.release();
    });
}
extern "C" size_t vb_curve_surface_intersections_count(const VbCurveSurfaceIntersections *events) {
    std::lock_guard<std::mutex> lock(kernel_mutex);return events?events->events.size():0;
}
extern "C" int vb_curve_surface_intersections_copy(const VbCurveSurfaceIntersections *events,
    VbCurveSurfaceIntersection *out,size_t count) {
    std::lock_guard<std::mutex> lock(kernel_mutex);
    if(!events || count!=events->events.size() || (count && !out))return 1;
    if(count)std::copy(events->events.begin(),events->events.end(),out);
    return 0;
}
extern "C" void vb_curve_surface_intersections_free(VbCurveSurfaceIntersections *events) {
    std::lock_guard<std::mutex> lock(kernel_mutex);delete events;
}

namespace {
struct OwnedIntersectionCurves {
    SmTArray<SmCurve*> values;
    ~OwnedIntersectionCurves() { for(ULONG i=0;i<values.GetSize();++i)delete values[i]; }
};
VbSurfaceData *intersection_curve_snapshot(SmCurve &curve,double tolerance) {
    if(curve.IsKindOf(SmBSplineCurve_TYPE))
        return vb_export_curve(static_cast<SmBSplineCurve&>(curve));
    SmBSplineCurve *exact=nullptr;
    const auto exact_status=curve.MakeExactBSplineIfPossible(exact);
    std::unique_ptr<SmBSplineCurve> owner(exact);
    check(exact_status,"convert exact intersection curve");
    if(!exact) {
        SmTArray<double> breaks;
        const auto interval=curve.GetNaturalInterval();
        breaks.Add(interval.GetMin());breaks.Add(interval.GetMax());
        double deviation=0;
        const auto status=curve.ApproximateCurve(*SmApiGetOrCreateContext(),breaks,tolerance,deviation,exact,TRUE,TRUE,TRUE);
        owner.reset(exact);
        check(status,"approximate parameter-matched intersection curve");
        require(std::isfinite(deviation) && deviation<=tolerance,"Intersection curve approximation gap");
    }
    require(exact,"Missing intersection spline");
    return vb_export_curve(*exact);
}
}
extern "C" int vb_shape_silhouettes(const VbSolid *shape, const double toward_eye[3],
    double approximation, double angle, int internal_edges, VbCurveList **out, char *error, size_t capacity) {
    if(out) *out=nullptr;
    return guarded(error,capacity,[&] {
        require(shape && shape->value && out && finite3(toward_eye)
            && std::isfinite(approximation) && approximation>0 && approximation*0.5>0
            && std::isfinite(angle) && angle>0 && angle<=SM_PI
            && (internal_edges==0 || internal_edges==1),"Invalid silhouette input");
        SmVector3d direction(toward_eye[0],toward_eye[1],toward_eye[2]);
        check(direction.Unitize(),"normalize silhouette view direction");
        const auto &context=*SmApiGetOrCreateContext();
        // HCR owns its transformed scene and copies its visible intervals.
        // The original native shape is borrowed and never edited.
        SmHCR hcr(context,shape->value.get(),direction,approximation*0.5,angle,
                  internal_edges!=0,internal_edges!=0);
        hcr.SetHCRForSilhouettes(internal_edges==0);
        check(hcr.ComputeGlobalVisibility(),"compute parallel silhouette visibility");
        SmTArray<SmCurve*> curves;
        hcr.GetVisibleCurves(curves); // borrowed from hcr
        require(curves.GetSize()<=limit,"Silhouette curve count limit");
        auto result=std::make_unique<VbCurveList>();
        result->curves.reserve(curves.GetSize());
        for(ULONG i=0;i<curves.GetSize();++i) {
            require(curves[i],"Missing silhouette curve");
            result->curves.emplace_back(intersection_curve_snapshot(*curves[i],approximation*0.5));
        }
        *out=result.release();
    });
}
extern "C" size_t vb_curve_list_count(const VbCurveList *curves) {
    std::lock_guard<std::mutex> lock(kernel_mutex);
    return curves?curves->curves.size():0;
}
extern "C" int vb_curve_list_take(VbCurveList *curves,size_t index,VbSurfaceData **out) {
    if(out)*out=nullptr;
    std::lock_guard<std::mutex> lock(kernel_mutex);
    if(!curves || !out || index>=curves->curves.size() || !curves->curves[index])return 1;
    *out=curves->curves[index].release();return 0;
}
extern "C" void vb_curve_list_free(VbCurveList *curves) {
    std::lock_guard<std::mutex> lock(kernel_mutex);delete curves;
}

extern "C" int vb_surface_fillet(const VbNurbsData *first,const VbNurbsData *second,
    double radius,const int sides[2],int extend,double extension_factor,double accuracy,VbSolid **out,char *error,size_t capacity) {
    if(out)*out=nullptr;
    return guarded(error,capacity,[&] {
        require(first && second && out && (extend==0 || extend==1),"Invalid surface fillet input");
        auto owner=std::make_unique<VbSolid>();
        owner->value.reset(vb_fillet_surfaces(*first,*second,radius,sides,extend!=0,extension_factor,accuracy));
        if(owner->value) *out=owner.release();
    });
}

extern "C" int vb_surface_fillet_parents(const VbNurbsData *first,const VbNurbsData *second,
    double radius,const int sides[2],int extend,double extension_factor,double accuracy,int trim,
    VbSolid *out[3],int changed[2],char *error,size_t capacity) {
    if(out) for(size_t i=0;i<3;++i) out[i]=nullptr;
    if(changed) for(size_t i=0;i<2;++i) changed[i]=0;
    return guarded(error,capacity,[&] {
        require(first && second && out && changed && (extend==0 || extend==1) && (trim==0 || trim==1),
                "Invalid surface fillet parent input");
        auto result=vb_fillet_surface_parents(*first,*second,radius,sides,extend!=0,
            extension_factor,accuracy,trim!=0);
        if(!result.fillet) return;
        std::unique_ptr<VbSolid> owners[3];
        owners[0]=std::make_unique<VbSolid>();
        owners[0]->value=std::move(result.fillet);
        int modified[2]={};
        for(size_t i=0;i<2;++i) {
            if(!vb_finish_fillet_parent(result,i)) continue;
            modified[i]=1;
            SmTArray<SmFace*> faces;
            result.parents[i]->GetFaces(faces);
            if(!faces.GetSize()) continue; // A parent can be consumed completely.
            owners[i+1]=std::make_unique<VbSolid>();
            owners[i+1]->value=std::move(result.parents[i]);
        }
        // Transfer the complete batch only after all allocation and validation.
        for(size_t i=0;i<3;++i) out[i]=owners[i].release();
        for(size_t i=0;i<2;++i) changed[i]=modified[i];
    });
}

extern "C" int vb_surface_intersect(const VbNurbsData *first,const VbNurbsData *second,
    double tolerance,double angle,VbSurfaceIntersections **out,char *error,size_t capacity) {
    if(out)*out=nullptr;
    return guarded(error,capacity,[&] {
        require(first && second && out && std::isfinite(tolerance) && tolerance>0
            && std::isfinite(angle) && angle>0,"Invalid surface intersection input");
        require(first->degree[0]<=17 && first->degree[1]<=17 && second->degree[0]<=17 && second->degree[1]<=17,
            "Surface intersection degree limit");
        std::unique_ptr<SmSurface> a(vb_import_query_surface(*first)),b(vb_import_query_surface(*second));
        OwnedIntersectionCurves xyz,uv1,uv2;
        SmTArray<SmTsectCurveType> types;SmTArray<double> deviations;
        const SmBoolean edges[]={TRUE,TRUE};const SmApproxTol3d approximation(tolerance*0.25);
        check(a->GlobalSurfaceIntersect(*SmApiGetOrCreateContext(),a->GetNaturalUVDomain(),*b,b->GetNaturalUVDomain(),
            edges,&approximation,&angle,&xyz.values,&uv1.values,&uv2.values,&types,&deviations),"intersect native surfaces");
        const ULONG count=xyz.values.GetSize();
        require(count<=500000 && uv1.values.GetSize()==count && uv2.values.GetSize()==count
            && types.GetSize()==count && deviations.GetSize()==count,"Inconsistent surface intersection arrays");
        auto result=std::make_unique<VbSurfaceIntersections>();
        for(ULONG i=0;i<count;++i) {
            require(xyz.values[i],"Missing spatial intersection curve");
            SurfaceIntersectionEntry entry{};
            entry.kind=static_cast<int>(types[i]);
            require(entry.kind>=SM_TC_TOUCHING && entry.kind<=SM_TC_REGION_BOUNDARY,"Unknown surface intersection classification");
            require(std::isfinite(deviations[i]) && deviations[i]>=0,"Invalid surface intersection deviation");
            if(types[i]==SM_TC_TOUCHING) {
                SmPoint3d point;
                check(xyz.values[i]->EvaluatePoint(xyz.values[i]->GetNaturalInterval().GetMin(),point),"evaluate surface contact point");
                entry.point[0]=point.x;entry.point[1]=point.y;entry.point[2]=point.z;
                require(finite3(entry.point),"Nonfinite surface contact point");
            } else {
                require(uv1.values[i] && uv2.values[i],"Missing surface intersection UV curve");
                entry.curves[0].reset(intersection_curve_snapshot(*xyz.values[i],tolerance*0.25));
                entry.curves[1].reset(intersection_curve_snapshot(*uv1.values[i],tolerance*0.25));
                entry.curves[2].reset(intersection_curve_snapshot(*uv2.values[i],tolerance*0.25));
            }
            result->entries.push_back(std::move(entry));
        }
        *out=result.release();
    });
}
// The high-level API fixes its fitting tolerance. Use the public surface
// operation so both the normal-drop trace and lifted image honor the caller.
extern "C" int vb_surface_pull(const VbCurve *curve,const VbNurbsData *surface,
    double tolerance,VbSurfaceIntersections **out,char *error,size_t capacity) {
    if(out)*out=nullptr;
    return guarded(error,capacity,[&] {
        require(curve && surface && out && std::isfinite(tolerance) && tolerance*0.125>0,
                "Invalid surface pull input");
        require(surface->degree[0]<=16 && surface->degree[1]<=16,"Surface pull degree limit");
        std::unique_ptr<SmSurface> target(vb_import_query_surface(*surface));
        struct OwnedSplines {
            SmTArray<SmBSplineCurve*> values;
            ~OwnedSplines() { for(ULONG i=0;i<values.GetSize();++i)delete values[i]; }
        } uv;
        const auto &context=*SmApiGetOrCreateContext();
        double drop=0,gap=0;
        const double approximation=tolerance*0.125;
        check(target->DropAndTrimCurve(context,target->GetNaturalUVDomain(),
            *curve->value,curve->value->GetNaturalInterval(),approximation,
            drop,gap,uv.values,TRUE,FALSE),"pull curve along surface normals");
        require(uv.values.GetSize()<=500000 && std::isfinite(drop) && drop>=0 &&
                std::isfinite(gap) && gap>=0 && gap<=approximation,
                "Invalid surface pull trace or normal deviation");
        auto result=std::make_unique<VbSurfaceIntersections>();
        for(ULONG i=0;i<uv.values.GetSize();++i) {
            require(uv.values[i],"Missing surface pull UV curve");
            SmBSplineCurve *lifted=nullptr;double deviation=0;
            const auto status=target->LiftCurve(context,target->GetNaturalUVDomain(),
                *uv.values[i],uv.values[i]->GetNaturalInterval(),approximation,deviation,lifted);
            std::unique_ptr<SmBSplineCurve> owner(lifted);
            check(status,"lift surface pull curve");
            require(lifted && std::isfinite(deviation) && deviation>=0 && deviation<=approximation,
                    "Invalid surface pull lift or deviation");
            SurfaceIntersectionEntry entry{};
            entry.curves[0].reset(vb_export_curve(*lifted));
            entry.curves[1].reset(vb_export_curve(*uv.values[i]));
            result->entries.push_back(std::move(entry));
        }
        *out=result.release();
    });
}
extern "C" size_t vb_surface_intersections_count(const VbSurfaceIntersections *events) {
    std::lock_guard<std::mutex> lock(kernel_mutex);return events?events->entries.size():0;
}
extern "C" int vb_surface_intersections_info(const VbSurfaceIntersections *events,size_t index,int *kind,double point[3]) {
    std::lock_guard<std::mutex> lock(kernel_mutex);
    if(!events || index>=events->entries.size() || !kind || !point)return 1;
    const auto &entry=events->entries[index];*kind=entry.kind;std::copy(entry.point,entry.point+3,point);return 0;
}
extern "C" int vb_surface_intersections_take_curve(VbSurfaceIntersections *events,size_t index,size_t part,VbSurfaceData **out) {
    if(out)*out=nullptr;
    std::lock_guard<std::mutex> lock(kernel_mutex);
    if(!events || index>=events->entries.size() || part>=3 || !out || !events->entries[index].curves[part])return 1;
    *out=events->entries[index].curves[part].release();return 0;
}
extern "C" void vb_surface_intersections_free(VbSurfaceIntersections *events) {
    std::lock_guard<std::mutex> lock(kernel_mutex);delete events;
}

extern "C" int vb_curve_offset_approx(const VbCurve *source,const double normal[3],
                                      double distance,double tolerance,VbCurve **out,
                                      char *error,size_t capacity) {
    if(out)*out=nullptr;
    return guarded(error,capacity,[&] {
        require(source && out && finite3(normal) && std::isfinite(distance)
            && std::isfinite(tolerance) && tolerance>0,"Invalid offset approximation input");
        SmVector3d n(normal[0],normal[1],normal[2]);check(n.Unitize(),"normalize offset plane");
        const auto domain=source->value->GetNaturalInterval();
        SmTArray<double> breaks;breaks.Add(domain.GetMin());
        for(double k:source->knots) {
            if(k>domain.GetMin() && k<domain.GetMax() && k!=breaks.GetLast())breaks.Add(k);
        }
        breaks.Add(domain.GetMax());
        // SmOffsetCurve uses tangent x normal (right); Rust uses normal x tangent (left).
        class BoundedOffset : public SmOffsetCurve {
            mutable size_t evaluations=0;
            void consume() const {
                require(++evaluations<=128*8192,"Offset approximation exceeds evaluation budget");
            }
        public:
            BoundedOffset(const SmCurve &curve,const SmExtent1d &interval,const SmVector3d &normal,double d)
                : SmOffsetCurve(3,curve,interval,normal,d) {}
            SmStatus Evaluate(double t,ULONG count,SmBoolean left,SmVector3d derivatives[],
                              SmBoolean nonzero=TRUE) const override {
                consume();return SmOffsetCurve::Evaluate(t,count,left,derivatives,nonzero);
            }
            SmStatus EvaluatePoint(double t,SmPoint3d &point) const override {
                consume();return SmOffsetCurve::EvaluatePoint(t,point);
            }
        } offset(*source->value,domain,n,-distance);
        SmBSplineCurve *raw=nullptr;double gap=0;
        const auto status=offset.ApproximateCurve(*SmApiGetOrCreateContext(),breaks,tolerance,gap,raw,FALSE,TRUE,FALSE);
        std::unique_ptr<SmBSplineCurve> result(raw);check(status,"approximate pointwise offset");
        require(result && std::isfinite(gap) && gap<=tolerance,"Invalid native offset approximation");
        auto owner=std::make_unique<VbCurve>();owner->degree=result->GetDegree();
        SmTArray<SmPoint3d> points;SmTArray<double> weights,knots;
        check(result->GetControlPolygon(points,weights),"export offset controls");
        require(points.GetSize()<=24577 && (weights.GetSize()==0 || weights.GetSize()==points.GetSize()),"Offset approximation exceeds control budget");
        for(ULONG i=0;i<points.GetSize();++i) {
            const auto p=points[i];owner->points.insert(owner->points.end(),{p.x,p.y,p.z,weights.GetSize()?weights[i]:1.});
        }
        check(result->GetKnotsAll(knots),"export offset knots");
        owner->knots.assign(knots.GetDataArray(),knots.GetDataArray()+knots.GetSize());
        owner->value=std::move(result);*out=owner.release();
    });
}

extern "C" int vb_curve_fillet_contacts(const VbCurve *first, const VbCurve *second,
                                        double radius, double tolerance, double parameters[2],
                                        double arc_samples[9], char *error, size_t capacity) {
    return guarded(error,capacity,[&] {
        require(first && second && parameters && arc_samples && std::isfinite(radius) && radius>0
            && std::isfinite(tolerance) && tolerance>0,"Invalid fillet contact input");
#ifdef VIBOCEROS_CURVE_FILLET_SEED_API
        class Corner : public SmCurveFilletExecutive {
        public:
            Corner(SmBSplineCurve *a,SmBSplineCurve *b,double r)
                : SmCurveFilletExecutive(a,b,r,FALSE,FALSE) {
                m_dParam1=a->GetNaturalInterval().GetMin();
                m_dParam2=b->GetNaturalInterval().GetMax();
            }
        };
        Corner worker(first->value.get(),second->value.get(),radius);
        SmBSplineCurve *raw=nullptr;
        const auto a=first->value->GetNaturalInterval(),b=second->value->GetNaturalInterval();
        const auto status=worker.DoFillet(raw,a.GetMax(),b.GetMin(),tolerance,parameters);
        std::unique_ptr<SmBSplineCurve> result(raw?raw:worker.GetResult());
        check(status,"solve native fillet contacts");
        require(result!=nullptr,"Missing native fillet arc");
        const auto domain=result->GetNaturalInterval();
        for(size_t i=0;i<3;++i) {
            SmPoint3d point;
            check(result->EvaluatePoint(domain.Evaluate(i*0.5),point),"evaluate native fillet arc");
            arc_samples[3*i]=point.x;arc_samples[3*i+1]=point.y;arc_samples[3*i+2]=point.z;
        }
#else
        throw std::runtime_error("Seeded curve filleting is unavailable in this trial kernel build");
#endif
    });
}

extern "C" int vb_curve_extrude(const VbCurve *curve, const double displacement[3],
                                VbSurfaceData **out, char *error, size_t capacity) {
    if (out) *out = nullptr;
    return guarded(error, capacity, [&] {
        require(curve && out && finite3(displacement), "Invalid extrusion arguments");
        const SmVector3d vector(displacement[0], displacement[1], displacement[2]);
        require(std::isfinite(vector.Length()) && vector.Length() > 0,
                "Invalid extrusion displacement");
        SmSurface *raw = nullptr;
        const auto status = SmApiCreateExtrude(curve->value.get(), vector, raw);
        std::unique_ptr<SmSurface> owner(raw);
        check(status, "extrude curve surface");
        require(raw && raw->IsKindOf(SmBSplineSurface_TYPE), "Missing NURBS extrusion surface");
        auto *surface = static_cast<SmBSplineSurface *>(raw);
        vb_preserve_surface_basis(*surface, {std::vector<double>{0, 0, 1, 1}, curve->knots});
        // Native extrusion is linear in U. The application uses profile U and
        // physical-distance V, so use the native chart operations to align it.
        auto swapped = vb_swapped_surface_uv(*surface);
        surface = swapped.get();
        owner.reset(swapped.release());
        check(surface->Reparameterize(SmExtent2d(curve->knots.front(), 0,
                                                curve->knots.back(), vector.Length())),
              "set extrusion distance domain");
        vb_preserve_surface_basis(*surface, {curve->knots, {0, 0, vector.Length(), vector.Length()}});
        *out = vb_export_surface(*surface);
    });
}

extern "C" int vb_curves_plane_normal(const VbCurve *const *curves, size_t count, double tolerance,
                                       int *has_plane, double normal[3], char *error, size_t capacity) {
    if (has_plane) *has_plane = 0;
    return guarded(error, capacity, [&] {
        require(curves && count && count <= limit && has_plane && normal &&
                    std::isfinite(tolerance) && tolerance > 0, "Invalid curve group plane query");
        SmTArray<SmPoint3d> controls;
        for (size_t i = 0; i < count; ++i) {
            require(curves[i], "Missing curve group plane input");
            const auto &points = curves[i]->points;
            require(controls.GetSize() <= limit - points.size() / 4, "Curve group plane resource limit");
            const SmPoint3d origin(points[0], points[1], points[2]);
            for (size_t j = 0; j < points.size(); j += 4) {
                const auto relative = SmPoint3d(points[j], points[j + 1], points[j + 2]) - origin;
                require(std::isfinite(relative.x) && std::isfinite(relative.y) && std::isfinite(relative.z),
                        "Curve group plane coordinates exceed finite range");
                controls.Add(relative);
            }
        }
        SmPointSet3d set(controls, tolerance);
        if (set.IsLinear()) {
            controls.ReSet();
            for (size_t i = 0; i < count; ++i) {
                const auto &points = curves[i]->points;
                for (size_t j = 0; j < points.size(); j += 4)
                    controls.Add(SmPoint3d(points[j], points[j + 1], points[j + 2]));
            }
            SmPointSet3d positions(controls, tolerance);
            set = positions;
        }
        if (!set.IsPlanar()) return;
        auto direction = set.GetNormal();
        // GetNormal runs a different classifier through SetUpAxes and can
        // replace the cached point-set type. Accept only its planar result.
        if (!set.IsPlanar()) return;
        check(direction.Unitize(), "normalize modeling curve group plane");
        for (int i = 0; i < 3; ++i) {
            require(std::isfinite(direction[i]), "Invalid curve group plane normal");
            normal[i] = direction[i];
        }
        *has_plane = 1;
    });
}

extern "C" int vb_curve_apex_surface(const VbCurve *curve, const double apex[3],
                                      VbSurfaceData **out, char *error, size_t capacity) {
    if (out) *out = nullptr;
    return guarded(error, capacity, [&] {
        require(curve && out, "Invalid apex surface arguments");
        auto surface = apex_surface(*curve, apex);
        *out = vb_export_surface(*surface);
    });
}

extern "C" int vb_curves_swung_surface(const VbCurve *profile, const VbCurve *rail,
                                       double scale, VbSurfaceData **out,
                                       char *error, size_t capacity) {
    if (out) *out = nullptr;
    return guarded(error, capacity, [&] {
        require(profile && rail && out && std::isfinite(scale) && scale > 0,
                "Invalid swung surface input");
        require(profile->points.size()/4 <= limit/(rail->points.size()/4),
                "Swung surface control-net resource limit");
        auto p = copy_curve(*profile);
        auto r = copy_curve(*rail);
        SmBSplineSurface *raw = nullptr;
        const auto status = SmBSplineSurface::CreateSwungSurface(
            *SmApiGetOrCreateContext(), p.get(), r.get(), scale, raw);
        std::unique_ptr<SmBSplineSurface> surface(raw);
        check(status, "construct swung surface");
        require(raw, "Missing swung surface");
        *out = vb_export_surface(*surface);
    });
}

extern "C" int vb_network_curve_fit(const double *points,const double *parameters,size_t point_count,
    const size_t *fixed,size_t fixed_count,const double *knots,size_t knot_count,
    const double *end_derivatives,int refine,double tolerance,double *maximum_error,VbSurfaceData **out,
    char *error,size_t capacity) {
    if(out) *out=nullptr;
    return guarded(error,capacity,[&] {
        require(out,"Missing network fit output");
        *out=vb_fit_network_curve(points,parameters,point_count,fixed,fixed_count,
            knots,knot_count,end_derivatives,refine,tolerance,maximum_error);
    });
}
extern "C" int vb_curves_network_surface(const VbCurve *const *u, size_t nu,
                                         const VbCurve *const *v, size_t nv,
                                         const double *u_parameters, const double *v_parameters,
                                         double tolerance, double *u_stations, double *v_stations,
                                         VbSurfaceData **out, char *error, size_t capacity) {
    if (out) *out = nullptr;
    return guarded(error, capacity, [&] {
        require(u && v && u_parameters && v_parameters && out && u_stations && v_stations && nu >= 2 && nu <= 32 && nv >= 2 && nv <= 32 &&
                std::isfinite(tolerance) && tolerance > 0, "Invalid network surface input");
        NL_STACKS stack;
        SmStackHandler cleanup(&stack);
        std::vector<std::unique_ptr<SmBSplineCurve>> owners;
        std::vector<NL_CURVE> u_data(nu), v_data(nv);
        size_t total = 0;
        auto family = [&](const VbCurve *const *input, std::vector<NL_CURVE> &data) {
            std::vector<NL_CURVE*> curves;
            for (size_t i = 0; i < data.size(); ++i) {
                require(input[i] && input[i]->degree <= 16 && input[i]->points.size()/4 <= 128,
                        "Network input curve resource limit");
                total += input[i]->points.size()/4;
                require(total <= 2048, "Network input control resource limit");
                owners.push_back(copy_curve(*input[i]));
                auto *basis=owners.back().get();
                if(basis->IsRational()) {
                    SmBSplineCurve *polynomial=nullptr;
                    const auto status=basis->ApproximateRationalCurve(*SmApiGetOrCreateContext(),
                        std::max(tolerance/64.,1e-12),polynomial);
                    std::unique_ptr<SmBSplineCurve> approximation(polynomial);
                    check(status,"Approximate rational network curve");
                    require(polynomial,"Missing polynomial network curve");
                    owners.push_back(std::move(approximation));
                    basis=owners.back().get();
                }
                require(basis->GetNumberControlPoints()<=2048,"Network polynomial curve resource limit");
                auto *curve=&data[i];
                N_CrvInitArrays(curve);
                require(N_CrvCopy(basis->GetOrCreateGwNurbPointer(),curve,&stack)==NL_NO,
                        "Copy polynomial network curve");
                N_CrvReparamToInterval(curve,NL_INTERVAL{0.,1.});
                curves.push_back(curve);
            }
            return curves;
        };
        auto prepared_u=family(u,u_data), prepared_v=family(v,v_data);
        // Reuse the checked original-curve intersections supplied by Rust.
        // Align independent native curves before making their bases compatible;
        // an initial family union would be multiplied by the alignment pass.
        auto stations = [&](const double *input, size_t count, size_t width) {
            std::vector<std::vector<double>> rows(count,std::vector<double>(width));
            for(size_t c=0;c<count;++c) {
                const double start=input[c*width], end=input[c*width+width-1];
                require(std::isfinite(start) && std::isfinite(end) && start>=0. && end<=1. && end>start,
                        "Invalid network endpoint stations");
                for(size_t j=0;j<width;++j) {
                    const double t=input[c*width+j];
                    require(std::isfinite(t) && t>=start && t<=end &&
                            (!j || t>input[c*width+j-1]),"Invalid original network station order");
                    rows[c][j]=(t-start)/(end-start);
                }
            }
            return rows;
        };
        const auto original_u=stations(u_parameters,nu,nv), original_v=stations(v_parameters,nv,nu);
        auto common_stations = [](const std::vector<std::vector<double>> &rows) {
            auto common=rows.front();
            for(size_t i=0;i<common.size();++i) {
                // An already shared station must survive bit for bit. Even
                // averaging identical nonbinary values can move it by an ulp.
                if(std::all_of(rows.begin(),rows.end(),[&](const auto &row) { return row[i]==common[i]; }))
                    continue;
                common[i]=0.;
                for(const auto &row:rows) common[i]+=row[i];
                common[i]/=double(rows.size());
            }
            return common;
        };
        auto common_u=common_stations(original_u), common_v=common_stations(original_v);
        double *us=common_u.data(), *vs=common_v.data();
        auto align = [&](std::vector<NL_CURVE*> &curves, const std::vector<double> &common,
                         bool along_u) {
            for(size_t c=0;c<curves.size();++c) {
                auto *curve=curves[c];
                std::vector<double> old(common.size());
                for(size_t j=0;j<old.size();++j) {
                    old[j] = along_u ? original_u[c][j] : original_v[c][j];
                    require(std::isfinite(old[j]) && std::isfinite(common[j]) &&
                            (!j || (old[j]>old[j-1] && common[j]>common[j-1])),
                            "Invalid network parameter alignment");
                }
                require(old.front()==0. && old.back()==1. && common.front()==0. && common.back()==1.,
                        "Network alignment must retain complete endpoint domains");
                require(curve && curve->pol && curve->p>=1 && curve->p<=16 &&
                        curve->pol->n>=curve->p && curve->pol->n<2048,
                        "Network alignment input resource limit");
                if(old==common) continue;
                // Full degree multiplicity separates adjacent affine maps.
                // Native knot insertion retains the control polygon's image.
                for(size_t j=1;j+1<old.size();++j) {
                    NL_INDEX count; double *knots;
                    N_CrvGetKnots(curve,&count,&knots);
                    const auto multiplicity=std::count(knots,knots+count+1,old[j]);
                    require(multiplicity<=curve->p, "Network alignment knot multiplicity");
                    const auto additions=curve->p-multiplicity;
                    require(curve->pol->n+additions<2048,"Network aligned curve resource limit");
                    if(additions)
                        require(N_CrvInsertKnot(curve,old[j],additions,curve,&stack,&stack)==NL_NO,
                                "Insert native network alignment knot");
                }
                NL_INDEX count; double *knots;
                N_CrvGetKnots(curve,&count,&knots);
                const std::vector<double> before(knots,knots+count+1);
                for(NL_INDEX j=0;j<=count;++j) {
                    const double t=before[j];
                    auto upper=std::upper_bound(old.begin(),old.end(),t);
                    const size_t segment=upper==old.begin() ? 0 :
                        std::min(size_t(upper-old.begin()-1),old.size()-2);
                    if(t==old[segment]) knots[j]=common[segment];
                    else if(t==old[segment+1]) knots[j]=common[segment+1];
                    else {
                        const double f=(t-old[segment])/(old[segment+1]-old[segment]);
                        knots[j]=std::fma(f,common[segment+1]-common[segment],common[segment]);
                    }
                    require(std::isfinite(knots[j]) && (!j ||
                            (before[j]==before[j-1] ? knots[j]==knots[j-1] : knots[j]>knots[j-1])),
                            "Network alignment collapsed a stored knot span");
                }
            }
            require(N_CrvsMakeCompatibleAdjKnots(curves.data(),curves.size()-1,1e-300,&stack)==NL_NO,
                    "Synchronize native aligned network bases");
        };
        // The general composition helper pushes near knots by 1% of a span.
        // Crossing-constrained refits can place knots exactly at those stations;
        // composing with that helper would therefore move the input images.
        align(prepared_u,common_u,true);
        align(prepared_v,common_v,false);
        auto bound = [&](const std::vector<NL_CURVE*> &curves, size_t stations) {
            size_t controls = 0, degree = 0;
            for (auto *curve : curves) {
                require(curve && curve->pol && curve->pol->n >= 0 && curve->pol->n < 2048,
                        "Network prepared curve resource limit");
                require(curve->p >= 1 && curve->p <= 16 && curve->pol->n >= curve->p,
                        "Network prepared curve degree limit");
                controls = std::max(controls, size_t(curve->pol->n+1));
                degree = std::max(degree, size_t(curve->p));
            }
            // Each axis merges one prepared curve basis with two loft/tensor
            // bases of `stations` controls. Degree elevation adds at most one
            // knot per distinct original knot per added degree. Count complete
            // knot-vector lengths before their union, without relying on shared
            // endpoints or identical loft/tensor knots. The former blanket 4x
            // factor also multiplied already-cubic prepared curves and rejected
            // modest independently refitted networks.
            const size_t loft_degree = std::min(size_t(3), stations-1);
            const size_t output_degree = std::max(degree, loft_degree);
            const auto elevated = [&](size_t count, size_t p) {
                return count + (output_degree-p)*(count+p+1);
            };
            return elevated(controls,degree) + 2*elevated(stations,loft_degree)
                   + 2*(output_degree+1);
        };
        const auto ub = bound(prepared_u,nv), vb = bound(prepared_v,nu);
        require(vb && ub <= limit/vb, "Network compatibility control-net resource limit");
        require(us && vs, "Missing native network stations");
        for (size_t i = 0; i < nv; ++i) {
            require(std::isfinite(us[i]) && (i==0 || us[i]>us[i-1]), "Invalid native U stations");
            u_stations[i] = us[i];
        }
        for (size_t i = 0; i < nu; ++i) {
            require(std::isfinite(vs[i]) && (i==0 || vs[i]>vs[i-1]), "Invalid native V stations");
            v_stations[i] = vs[i];
        }
        NL_SURFACE result;
        N_SrfInitArrays(&result);
        const NL_DEGREE pu = std::min(size_t(3),nv-1), pv = std::min(size_t(3),nu-1);
        require(N_CreateGordonSrf(prepared_u.data(),vs,nu-1,prepared_v.data(),us,nv-1,
                                 pu,pv,pu,pv,NL_YES,&result,&stack,&stack)==NL_NO,
                "construct native Gordon network tensor");
        NL_INDEX ku, kv;
        double *uk, *vk;
        N_SrfGetKnots(&result, &ku, &kv, &uk, &vk);
        require(uk && vk && ku>=0 && kv>=0 && ku<NL_INDEX(limit+65) && kv<NL_INDEX(limit+65),
                "Network tensor knot resource limit");
        const std::array<std::vector<double>,2> knots = {
            std::vector<double>(uk,uk+ku+1), std::vector<double>(vk,vk+kv+1)};
        SmBSplineSurface surface(reinterpret_cast<const gw_SURFACE*>(&result));
        vb_preserve_surface_basis(surface,knots);
        *out = vb_export_surface(surface);
    });
}

extern "C" int vb_curves_two_rail_sweep(const VbCurve *first, const VbCurve *second,
                                        const VbCurve *const *sections, size_t count,
                                        const double *parameters, VbSurfaceData **out,
                                        char *error, size_t capacity) {
    if (out) *out = nullptr;
    return guarded(error, capacity, [&] {
        require(first && second && sections && parameters && out && count >= 2 && count <= 32,
                "Two-rail sweep requires two rails and 2 to 32 sections");
        std::vector<std::unique_ptr<SmBSplineCurve>> owners;
        SmTArray<SmBSplineCurve*> profiles;
        SmTArray<double> stations;
        size_t controls = 0;
        auto append = [&](const VbCurve *curve) {
            require(curve && curve->value && curve->degree <= 16 && curve->points.size()/4 <= 128,
                    "Two-rail sweep curve resource limit");
            controls += curve->points.size()/4;
            require(controls <= 1024, "Two-rail sweep total control limit");
            owners.push_back(copy_curve(*curve));
            return owners.back().get();
        };
        auto *a = append(first);
        auto *b = append(second);
        for (size_t i = 0; i < count; ++i) {
            require(std::isfinite(parameters[i]) && parameters[i] >= 0 && parameters[i] <= 1 &&
                    (i == 0 || parameters[i] > parameters[i-1]), "Invalid two-rail stations");
            profiles.Add(append(sections[i]));
        }
        require(parameters[0] == 0 && parameters[count-1] == 1,
                "Two-rail sweep sections must span the rails");
        // The constructor accepts one station array for each rail. It may
        // synchronize/reparameterize rails, despite its const rail arguments.
        // Every curve here is privately owned; caller handles remain untouched.
        for (size_t rail = 0; rail < 2; ++rail)
            for (size_t i = 0; i < count; ++i) stations.Add(parameters[i]);
        SmBSplineSurface *raw = nullptr;
        require(first->degree < count && second->degree < count,
                "Two-rail sweep needs at least rail degree plus one sections");
        size_t section_controls = 0, section_degree = 1;
        for (size_t i = 0; i < count; ++i) {
            section_controls += sections[i]->points.size()/4;
            section_degree = std::max(section_degree, sections[i]->degree);
        }
        const size_t rail_bound = (first->points.size()/4 + second->points.size()/4 + count) *
                                  (std::max({size_t(3), first->degree, second->degree}) + 1);
        const size_t section_bound = section_controls * (section_degree + 1);
        require(rail_bound <= limit / section_bound,
                "Two-rail sweep compatibility control-net resource limit");
        const auto status = SmBSplineSurface::CreateSkinnedSurface(
            *SmApiGetOrCreateContext(), profiles, FALSE, SM_SP_U, 0., a, b,
            FALSE, &stations, nullptr, raw, 3);
        std::unique_ptr<SmBSplineSurface> surface(raw);
        check(status, "construct two-rail sweep");
        require(raw, "Missing two-rail sweep surface");
        *out = vb_export_surface(*surface);
    });
}

extern "C" int vb_curve_translational_sweep(const VbCurve *profile, const VbCurve *path,
                                           VbSurfaceData **out, char *error, size_t capacity) {
    if (out) *out = nullptr;
    return guarded(error, capacity, [&] {
        require(profile && path && out, "Invalid translational sweep arguments");
        auto surface = translational_sweep(*profile, *path);
        *out = vb_export_surface(*surface);
    });
}

extern "C" int vb_shape_translational_sweep(const VbCurve *profile, const VbCurve *path,
                                           double tolerance, VbSolid **out, char *error,
                                           size_t capacity) {
    if (out) *out = nullptr;
    return guarded(error, capacity, [&] {
        require(profile && path && out && std::isfinite(tolerance) && tolerance > 0,
                "Invalid capped translational sweep arguments");
        SmVector3d normal;
        require(profile->value->IsClosed(profile->value->GetNaturalInterval()) &&
                    profile->value->IsPlanar(tolerance, nullptr, &normal),
                "Capped translational sweep requires a closed planar profile");
        require(!path->value->IsClosed(path->value->GetNaturalInterval()),
                "Capped translational sweep requires an open path");
        SmPoint3d start, end;
        check(path->value->EvaluatePoint(path->value->GetNaturalInterval().GetMin(), start),
              "evaluate capped sweep path start");
        check(path->value->EvaluatePoint(path->value->GetNaturalInterval().GetMax(), end),
              "evaluate capped sweep path end");
        require(std::abs((end - start).Dot(normal)) > tolerance,
                "Capped translational sweep must leave the profile plane");
        *out = capped_surface(translational_sweep(*profile, *path), 3, tolerance).release();
    });
}

extern "C" int vb_shape_apex_solid(const VbCurve *curve, const double apex[3], double tolerance,
                                    VbSolid **out, char *error, size_t capacity) {
    if (out) *out = nullptr;
    return guarded(error, capacity, [&] {
        require(curve && out && finite3(apex) && std::isfinite(tolerance) && tolerance > 0,
                "Invalid apex solid arguments");
        SmPoint3d plane_point;
        SmVector3d normal;
        require(curve->value->IsClosed(curve->value->GetNaturalInterval()) &&
                    curve->value->IsPlanar(tolerance, &plane_point, &normal),
                "Apex solid requires a closed planar profile");
        require(std::abs((SmPoint3d(apex[0], apex[1], apex[2]) - plane_point).Dot(normal)) > tolerance,
                "Apex solid must leave the profile plane");
        *out = capped_surface(apex_surface(*curve, apex), 1, tolerance).release();
    });
}

namespace {
bool surface_control_plane_normal(SmSurface &surface,double tolerance,SmVector3d &normal) {
    require(surface.IsKindOf(SmBSplineSurface_TYPE),"Surface plane query requires NURBS");
    auto &spline=static_cast<SmBSplineSurface&>(surface);
    const size_t nu=spline.GetNumberControlPoints(SM_SP_U),nv=spline.GetNumberControlPoints(SM_SP_V);
    require(nu && nv && nu<=limit/nv,"Surface plane query control limit");
    ULONG count_u=0,count_v=0;SmTArray<SmPoint3d> points;SmTArray<double> weights;
    check(spline.GetControlPointNet(count_u,count_v,points,weights),"read surface plane controls");
    require(points.GetSize()>0,"Missing surface plane controls");
    const SmPoint3d origin=points[0];
    for(ULONG i=0;i<points.GetSize();++i) {
        points[i]-=origin;
        require(std::isfinite(points[i].x) && std::isfinite(points[i].y) && std::isfinite(points[i].z),
                "Surface plane coordinates exceed finite range");
    }
    // The generic surface predicate tests a padded pseudobox, which can
    // decline exact planes. Classify the NURBS controls using the kernel's
    // point-set classifier, as for numeric curve extrusion direction.
    SmPointSet3d set(points,tolerance);
    if(!set.IsPlanar())return false;
    normal=set.GetNormal();
    if(!set.IsPlanar())return false;
    check(normal.Unitize(),"normalize surface control plane");return true;
}
}
extern "C" int vb_shape_single_face_plane_normal(const VbSolid *shape, double tolerance,
    int *has_plane, double normal[3], char *error, size_t capacity) {
    if(has_plane)*has_plane=0;
    return guarded(error,capacity,[&] {
        require(shape && shape->value && has_plane && normal && std::isfinite(tolerance) && tolerance>0,
                "Invalid surface plane query");
        SmTArray<SmFace*> faces;shape->value->GetFaces(faces);
        require(faces.GetSize()==1,"Surface plane query requires exactly one face");
        SmVector3d direction;
        if(!surface_control_plane_normal(*faces[0]->GetSurface(),tolerance,direction))return;
        for(size_t i=0;i<3;++i)normal[i]=direction[i];
        require(finite3(normal),"Invalid surface plane normal");*has_plane=1;
    });
}

extern "C" int vb_shape_extrude_faces(const VbSolid *shape, const double displacement[3],
    int cap_ends, double tolerance, VbSolid **out, char *error, size_t capacity) {
    if(out)*out=nullptr;
    return guarded(error,capacity,[&] {
        require(shape && shape->value && out && finite3(displacement)
            && (cap_ends==0 || cap_ends==1) && std::isfinite(tolerance) && tolerance>0,
            "Invalid surface extrusion input");
        require(!shape->value->IsManifoldSolid(),"Surface extrusion requires an open sheet");
        SmVector3d direction(displacement[0],displacement[1],displacement[2]);
        const double distance=direction.Length();
        require(std::isfinite(distance) && distance>0,"Invalid surface extrusion displacement");
        check(direction.Unitize(),"normalize surface extrusion direction");
        auto owner=std::make_unique<VbSolid>();
        owner->value.reset(vb_copy_brep(*shape->value));
        owner->value->SetTolerance(tolerance,FALSE);
        SmTArray<SmFace*> faces;owner->value->GetFaces(faces);
        require(faces.GetSize()>0 && faces.GetSize()<=100000,"Surface extrusion face limit");
        for(ULONG i=0;i<faces.GetSize();++i) {
            SmVector3d normal;
            if(surface_control_plane_normal(*faces[i]->GetSurface(),tolerance,normal)) {
                require(std::abs(direction.Dot(normal))*distance>tolerance,
                        "Surface extrusion must leave a planar source face");
            }
        }
        // The primitive convenience overload redirects through boundary curves
        // under USE_NEW_ANALYTICS, rebuilding planar caps. The topology sweep
        // keeps the actual source surfaces, including curved and trimmed caps.
        owner->value->m_bEditingEnabled=TRUE;
        SmTranslationalSweepGeometry geometry(distance*direction,tolerance);
        // Analytic recognition can reparameterize a closed wall while the
        // original rim still uses its nonuniform spline knots.
        geometry.SetMakeAnalytics(FALSE);
        SmTopologySweep sweep(geometry);sweep.SetDoStitching(FALSE);
        SmTArray<SmEdge*> all_edges,edges;owner->value->GetEdges(all_edges);
        for(ULONG i=0;i<all_edges.GetSize();++i)
            if(all_edges[i]->IsLamina())edges.Add(all_edges[i]);
        require(edges.GetSize()>0,"Surface extrusion requires a boundary");
        // Sweep boundary edges higher, and copy caps to their translated
        // position. Shared interior edges stay in the cap topology; sweeping
        // them higher would introduce interior walls on connected sheets.
        check(sweep.DoSweep(owner->value.get(),owner->value->GetInfiniteRegion(),nullptr,&edges,
              nullptr,cap_ends?&faces:nullptr),"sweep surface boundaries and caps");
        if(!cap_ends) {
            for(ULONG i=0;i<faces.GetSize();++i)
                check(owner->value->DeleteFace(faces[i],TRUE,TRUE),"remove source cap from wall sweep");
        }
        check(owner->value->StitchAndOrient(),"stitch and orient surface extrusion");
        owner->value->m_bEditingEnabled=FALSE;
        faces.ReSet();owner->value->GetFaces(faces);
        require(faces.GetSize()>0,"Empty surface extrusion");
        require(!cap_ends || owner->value->IsManifoldSolid(),"Surface extrusion did not close");
        check(SmApiTurnToNurbs(owner->value.get()),"convert surface extrusion to NURBS");
        *out=owner.release();
    });
}

#include "surface_apex_extrusion.h"
#include "surface_path_walls.h"

namespace {
SmOffsetCornerType taper_corner_type(int corners) {
    switch (corners) {
    case 0: return SM_OC_LINEAR_EXTENSION;
    case 1: return SM_OC_FILLET_CORNER;
    case 2: return vb_smooth_taper_corner;
    default: throw std::runtime_error("Invalid taper corner style");
    }
}
}

extern "C" int vb_shape_extrude_faces_along_curve(const VbSolid *shape, const VbCurve *path,
    int cap_ends, int split_at_tangents, double tolerance, VbSolid **out, char *error, size_t capacity) {
    if(out)*out=nullptr;
    return guarded(error,capacity,[&] {
        require(shape && shape->value && path && path->value && out
            && (cap_ends==0 || cap_ends==1) && std::isfinite(tolerance) && tolerance>0,
            "Invalid surface path extrusion input");
        require(split_at_tangents == 0 || split_at_tangents == 1, "Invalid surface path wall split option");
        require(!shape->value->IsManifoldSolid(),"Surface path extrusion requires an open sheet");
        require(!path->value->IsDegenerate(tolerance),"Degenerate surface extrusion path");
        require(!path->value->IsClosed(path->value->GetNaturalInterval()),"Closed surface extrusion paths are not supported");
        SmTArray<SmFace*> source_faces;shape->value->GetFaces(source_faces);
        require(source_faces.GetSize()>0 && source_faces.GetSize()<=100000,"Surface path extrusion face limit");
        SmTArray<SmEdge*> all_edges,edges;shape->value->GetEdges(all_edges);
        const size_t path_controls=path->points.size()/4;
        require(path_controls>0,"Missing surface extrusion path controls");
        size_t profile_controls=0,max_degree=1;
        for(ULONG i=0;i<all_edges.GetSize();++i)if(all_edges[i]->IsLamina()) {
            auto *curve=all_edges[i]->GetCurve();
            require(curve && curve->IsKindOf(SmBSplineCurve_TYPE),"Surface path extrusion requires NURBS edges");
            const auto *nurbs=static_cast<SmBSplineCurve*>(curve);
            const size_t count=nurbs->GetNumberControlPoints();
            require(count<limit && profile_controls<limit-count,"Surface path extrusion profile resource limit");
            profile_controls+=count+1; // Allow a gap segment when native chains are assembled.
            max_degree=std::max(max_degree,static_cast<size_t>(nurbs->GetDegree()));
            edges.Add(all_edges[i]);
        }
        require(edges.GetSize()>0,"Surface path extrusion requires a boundary");
        // Budget the joined tensor-product net before curve decomposition and
        // degree elevation. The wall builder also budgets the actual segments.
        if (!split_at_tangents)
            require(profile_controls <= limit / path_controls / (max_degree + 1),
                    "Surface path extrusion control-net resource limit");
        auto owner=std::make_unique<VbSolid>();
        owner->value.reset(new (*SmApiGetOrCreateContext()) SmBrep());
        owner->value->SetTolerance(tolerance,FALSE);
        const auto *sheet = source_faces.GetSize() == 1 ? source_faces[0] : nullptr;
        vb_create_surface_path_walls(*owner->value, edges, sheet, *path,
                                     split_at_tangents != 0, tolerance);
        SmPoint3d a,b;
        const auto interval=path->value->GetNaturalInterval();
        check(path->value->EvaluatePoint(interval.GetMin(),a),"evaluate surface path start");
        check(path->value->EvaluatePoint(interval.GetMax(),b),"evaluate surface path end");
        if(cap_ends) {
            check(shape->value->CopyFaces(source_faces,owner->value.get(),nullptr,FALSE),"copy source surface caps");
            std::unique_ptr<SmBrep> translated(vb_copy_brep(*shape->value));
            SmAxis2Placement move;move.Translate(b-a);
            check(translated->Transform(move),"translate surface path caps");
            SmTArray<SmFace*> caps;translated->GetFaces(caps);
            check(translated->CopyFaces(caps,owner->value.get(),nullptr,FALSE),"copy translated surface caps");
        }
        check(owner->value->StitchAndOrient(),"stitch surface path extrusion");
        SmTArray<SmFace*> result_faces;owner->value->GetFaces(result_faces);
        require(result_faces.GetSize()>0 && result_faces.GetSize()<=100000,"Surface path extrusion output face limit");
        require(!cap_ends || owner->value->IsManifoldSolid(),"Surface path extrusion did not close");
        check(SmApiTurnToNurbs(owner->value.get()),"convert surface path extrusion to NURBS");
        *out=owner.release();
    });
}

namespace {
// An oblique draft refits one offset rail per active input span.
void append_oblique_taper_spans(const SmBSplineCurve &curve, SmTArray<SmBSplineCurve *> &spans) {
    const auto domain = curve.GetNaturalInterval();
    const auto knots = vb_curve_full_knots(curve);
    std::vector<double> ends;
    for (double knot : knots)
        if (knot > domain.GetMin() && knot < domain.GetMax() &&
            (ends.empty() || knot > ends.back())) ends.push_back(knot);
    ends.push_back(domain.GetMax());
    require(ends.size() <= 100000 - spans.GetSize() &&
        curve.GetNumberControlPoints() <= 16000000 / ends.size(), "Oblique taper span resource limit");

    auto &context = *SmApiGetOrCreateContext();
    double start = domain.GetMin();
    for (double end : ends) {
        std::unique_ptr<SmBSplineCurve> piece(new (context) SmBSplineCurve(curve));
        vb_preserve_curve_basis(*piece, knots);
        if (ends.size() > 1) {
            SmExtent1d interval(start, end);
            check(piece->Trim(interval, FALSE), "extract oblique taper profile span");
        }
        spans.Add(piece.release());
        start = end;
    }
}

// An oblique draft offsets each smooth rail in its tangent cross the pull
// direction. At kinks the resulting rails may end at different points. Keep
// the independent walls rather than intersecting or filling those gaps.
void add_oblique_taper_walls(SmBrep &output, SmTArray<SmCurve *> &profiles,
    const SmVector3d &direction, double height, double offset, double tolerance,
    bool closed, size_t &control_count) {
    auto &context = *SmApiGetOrCreateContext();
    double distance = -offset;
    if (closed) {
        SmVector3d winding;
        check(SmCurve::ComputeCrvsNormal(profiles, winding), "orient tapered profile");
        if (winding.Dot(direction) < 0.) distance = offset;
    }
    for (ULONG i = 0; i < profiles.GetSize(); ++i) {
        const auto &profile = *static_cast<const SmBSplineCurve *>(profiles[i]);
        const auto domain = profile.GetNaturalInterval();
        SmOffsetCurve offset_curve(3, profile, domain, direction, distance);
        std::unique_ptr<SmBSplineCurve> rail;
        SmAxis2Placement translate;
        SmVector3d displacement = height * direction;
        if (profile.IsLinear()) {
            // Translation keeps the original basis and parameter speed of an
            // exact line, even if it uses more than two control points.
            SmPoint3d base, end;
            check(profile.EvaluatePoint(domain.GetMin(), base), "evaluate taper profile start");
            check(offset_curve.EvaluatePoint(domain.GetMin(), end), "evaluate offset start");
            displacement += end - base;
            rail.reset(new (context) SmBSplineCurve(profile));
            vb_preserve_curve_basis(*rail, vb_curve_full_knots(profile));
        } else {
            SmTArray<double> breaks;
            breaks.Add(domain.GetMin());
            breaks.Add(domain.GetMax());
            SmBSplineCurve *fitted = nullptr;
            double gap = 0.;
            const auto status = offset_curve.ApproximateCurve(
                context, breaks, 0.01 * tolerance, gap, fitted, FALSE, TRUE);
            rail.reset(fitted);
            check(status, "fit oblique taper offset with matched parameters");
            require(rail && std::isfinite(gap) && gap <= tolerance,
                "Oblique taper offset exceeds tolerance");
        }
        translate.Translate(displacement);
        check(rail->Transform(translate), "translate oblique taper offset");
        const auto lower = profile.GetNumberControlPoints();
        const auto upper = rail->GetNumberControlPoints();
        require(lower <= limit && upper <= limit && control_count <= limit - lower
            && control_count + lower <= limit - upper, "Oblique taper control-net resource limit");
        control_count += lower + upper;
        SmBSplineSurface *wall = nullptr;
        const auto ruled = SmBSplineSurface::CreateRuledSurface(
            context, profile, *rail, SM_SP_U, wall);
        std::unique_ptr<SmBSplineSurface> owner(wall);
        check(ruled, "create oblique taper wall");
        require(wall && wall->GetNumberControlPoints(SM_SP_V) > 0
            && wall->GetNumberControlPoints(SM_SP_U) <= limit / wall->GetNumberControlPoints(SM_SP_V),
            "Oblique taper wall control-net resource limit");
        SmFace *face = nullptr;
        const auto status = output.CreateFaceFromSurface(wall, wall->GetNaturalUVDomain(), face);
        if (wall->GetOwner()) owner.release();
        check(status, "add oblique taper wall");
        require(face, "Missing oblique taper wall");
        owner.release();
    }
}
} // namespace

extern "C" int vb_shape_tapered_face(const VbSolid *shape,const double direction[3],
    double height,double angle_degrees,int corners,int cap_ends,int oblique,double tolerance,
    VbSolid **out,char *error,size_t capacity) {
    if(out)*out=nullptr;
    return guarded(error,capacity,[&] {
        require(shape && shape->value && out && finite3(direction) && std::isfinite(height) && height>0
            && std::isfinite(angle_degrees) && std::abs(angle_degrees)<90 && angle_degrees!=0
            && (cap_ends==0 || cap_ends==1)
            && std::isfinite(tolerance) && tolerance*0.001>0,"Invalid tapered surface extrusion input");
        const auto corner_type = taper_corner_type(corners);
        const double offset=height*std::tan(angle_degrees*SM_PI/180.0);
        require(std::isfinite(offset) && offset!=0,"Unrepresentable surface taper offset");
        auto *context=SmApiGetOrCreateContext();SmVector3d normal(direction[0],direction[1],direction[2]);
        check(normal.Unitize(),"normalize surface taper direction");
        SmTArray<SmFace*> source_faces;shape->value->GetFaces(source_faces);
        require(source_faces.GetSize()==1 && !shape->value->IsManifoldSolid(),"Surface taper requires one open face");
        auto *source=source_faces[0];SmTArray<SmLoop*> loops;source->GetLoops(loops);
        require(loops.GetSize()>0 && loops.GetSize()<=100000,"Surface taper loop resource limit");
        auto owner=std::make_unique<VbSolid>();owner->value.reset(new (*context) SmBrep());
        owner->value->SetTolerance(tolerance,FALSE);size_t controls=0,total_faces=0,oblique_controls=0;
        for(ULONG i=0;i<loops.GetSize();++i) {
            SmTArray<SmEdge*> edges;loops[i]->GetEdges(edges);
            require(edges.GetSize()>0,"Surface taper does not support vertex loops");
            for(ULONG j=0;j<edges.GetSize();++j) {
                require(edges[j]->IsLamina(),"Surface taper does not support seam loops");
                auto *curve=edges[j]->GetCurve();
                require(curve && curve->IsKindOf(SmBSplineCurve_TYPE),"Surface taper requires NURBS boundaries");
                const size_t count=static_cast<SmBSplineCurve*>(curve)->GetNumberControlPoints();
                require(count<=limit/2 && controls<=limit/2-count,"Surface taper control-net resource limit");controls+=count;
            }
            SmOrientType orientation;
            check(source->ComputeLoopOrientation(loops[i],orientation),"classify taper hole loops");
            require(orientation==SM_OT_SAME || orientation==SM_OT_OPPOSITE,"Unclassified surface taper boundary");
            SmTArray<ULONG> sizes;SmTArray<SmBSplineCurve*> boundary;
            SmObjsDelete<SmBSplineCurve*> boundary_cleanup(&boundary);
            check(source->CreateOrientedTrimBoundary(*context,FALSE,FALSE,sizes,boundary,loops[i]),"copy taper trim boundary");
            require(boundary.GetSize()>0 && boundary.GetSize()<=100000,"Surface taper boundary resource limit");
            SmTArray<SmCurve*> profiles;for(ULONG j=0;j<boundary.GetSize();++j)profiles.Add(boundary[j]);
            boundary_cleanup.Clear();SmObjsDelete<SmCurve*> input_cleanup(&profiles);
            SmTArray<ULONG> chains;
            require(SmCurve::FixChainCurvesList(profiles,chains,2*tolerance,TRUE)==1,"Surface taper boundary must be one closed chain");
            if (oblique) {
                SmTArray<SmBSplineCurve *> spans;
                SmObjsDelete<SmBSplineCurve *> span_cleanup(&spans);
                for (ULONG j = 0; j < profiles.GetSize(); ++j)
                    append_oblique_taper_spans(*static_cast<SmBSplineCurve *>(profiles[j]), spans);
                require(spans.GetSize() <= 100000 - total_faces, "Surface taper wall resource limit");
                total_faces += spans.GetSize();
                SmTArray<SmCurve *> rails;
                for (ULONG j = 0; j < spans.GetSize(); ++j) rails.Add(spans[j]);
                add_oblique_taper_walls(*owner->value, rails, normal, height,
                    orientation == SM_OT_OPPOSITE ? -offset : offset, tolerance, true, oblique_controls);
                continue;
            }
            std::unique_ptr<SmBrep> walls(new (*context) SmBrep());walls->SetTolerance(tolerance,FALSE);
            SmPrimitiveCreation producer(walls->GetInfiniteRegion(),0,TRUE);
            SmVector3d loop_normal=normal;
            check(producer.CreateTaperExtrude(profiles,height,orientation==SM_OT_OPPOSITE?-angle_degrees:angle_degrees,
                0,loop_normal,corner_type),"create tapered surface boundary walls");
            input_cleanup.Clear(); // successful producer consumes its copied profiles
            SmTArray<SmFace*> faces;walls->GetFaces(faces);total_faces+=faces.GetSize();
            require(faces.GetSize()>0 && total_faces<=100000,"Surface taper wall resource limit");
            check(walls->CopyFaces(faces,owner->value.get(),nullptr,FALSE),"collect surface taper walls");
        }
        if(cap_ends) {
            check(shape->value->CopyFaces(source_faces,owner->value.get(),nullptr,FALSE),"retain original taper base cap");
        }
        if(cap_ends && !oblique) {
            check(owner->value->StitchAndOrient(),"stitch surface taper base");
            // With the actual base attached, only the offset end stays naked.
            // The native planar-face builder classifies nested top loops together.
            SmTArray<SmEdge*> edges;owner->value->GetEdges(edges);
            SmTArray<SmCurve*> profiles;std::vector<std::unique_ptr<SmCurve>> copies;
            size_t cap_controls=0;
            for(ULONG i=0;i<edges.GetSize();++i)if(edges[i]->IsLamina()) {
                auto *original=edges[i]->GetCurve();
                require(original && original->IsKindOf(SmBSplineCurve_TYPE),"Taper top requires NURBS edges");
                auto *spline=static_cast<SmBSplineCurve*>(original);
                const size_t count=spline->GetNumberControlPoints();
                require(count<=limit && cap_controls<=limit-count,"Surface taper cap resource limit");cap_controls+=count;
                std::unique_ptr<SmBSplineCurve> copy(new (*context) SmBSplineCurve(*spline));
                vb_preserve_curve_basis(*copy,vb_curve_full_knots(*spline));
                auto interval=edges[i]->GetInterval();check(copy->Trim(interval,FALSE),"trim tapered top edge");
                profiles.Add(copy.get());copies.emplace_back(std::move(copy));
            }
            require(profiles.GetSize()>0,"Surface taper has no offset boundary");
            SmTArray<SmFace*> caps;
            const auto status=owner->value->CreatePlanarFacesWith3DCurves(owner->value->GetInfiniteRegion(),profiles,tolerance,caps);
            if(status!=SM_SUCCESS) {
                SmTArray<SmEdge*> attached;owner->value->GetEdges(attached);
                for(ULONG i=0;i<attached.GetSize();++i)for(ULONG j=0;j<profiles.GetSize();++j)
                    if(attached[i]->GetCurve()==profiles[j]){attached[i]->SetCurve(nullptr,FALSE,FALSE,FALSE);break;}
                check(status,"cap tapered surface offset boundary");
            }
            for(auto &copy:copies)copy.release();
            require(caps.GetSize()>0,"Surface taper could not cap its offset end");
        }
        check(owner->value->StitchAndOrient(),"stitch tapered surface extrusion");
        SmTArray<SmFace*> result_faces;owner->value->GetFaces(result_faces);
        require(result_faces.GetSize()>0 && result_faces.GetSize()<=100000,"Surface taper output resource limit");
        require(!cap_ends || oblique || owner->value->IsManifoldSolid(),"Tapered surface extrusion did not close");
        check(SmApiTurnToNurbs(owner->value.get()),"convert surface taper to NURBS");*out=owner.release();
    });
}

extern "C" int vb_shape_tapered_extrusion(const VbCurve *curve, const double direction[3],
    double height, double angle_degrees, int corners, int cap_ends, int mode, double tolerance,
    const double *cuts, size_t cut_count, VbSolid **out, char *error, size_t capacity) {
    if(out)*out=nullptr;
    return guarded(error,capacity,[&] {
        require(curve && curve->value && out && finite3(direction)
            && std::isfinite(height) && height!=0
            && std::isfinite(angle_degrees) && std::abs(angle_degrees)<90 && angle_degrees!=0
            && (cap_ends==0 || cap_ends==1)
            && std::isfinite(tolerance) && tolerance*0.001>0,"Invalid tapered extrusion input");
        require((cuts || cut_count == 0) && cut_count < 4096 &&
            curve->points.size() / 4 <= 16'000'000 / (cut_count + 1), "Taper profile partition limit");
        enum { normal_taper, oblique_taper, directed_oblique_taper };
        require(mode >= normal_taper && mode <= directed_oblique_taper, "Invalid taper mode");
        const bool oblique = mode != normal_taper;
        const auto corner_type = taper_corner_type(corners);
        const double offset=height*std::tan(angle_degrees*SM_PI/180.0);
        require(std::isfinite(offset) && offset!=0,"Unrepresentable tapered extrusion offset");
        SmVector3d normal(direction[0],direction[1],direction[2]);
        check(normal.Unitize(),"normalize tapered extrusion direction");
        SmPoint3d origin;SmVector3d plane_normal;
        require(curve->value->IsPlanar(tolerance,&origin,&plane_normal),
                "Tapered extrusion requires a planar profile");
        require(!cap_ends || curve->value->IsClosed(curve->value->GetNaturalInterval()),
                "Capped tapered extrusion requires a closed profile");
        require(!curve->value->IsDegenerate(tolerance),"Degenerate tapered extrusion profile");
        auto *context=SmApiGetOrCreateContext();
        SmTArray<SmBSplineCurve*> segments;
        SmObjsDelete<SmBSplineCurve*> segment_cleanup(&segments);
        if (oblique) {
            append_oblique_taper_spans(*curve->value, segments);
        } else if (cuts) {
            const auto domain = curve->value->GetNaturalInterval();
            double start = domain.GetMin();
            for (size_t i = 0; i <= cut_count; ++i) {
                const double end = i == cut_count ? domain.GetMax() : cuts[i];
                require(end > start && (i == cut_count || end < domain.GetMax()),
                        "Taper partition parameters must be ordered and inside the profile domain");
                auto segment = copy_curve(*curve);
                SmExtent1d interval(start, end);
                if (cut_count != 0) check(segment->Trim(interval, FALSE), "trim taper profile segment");
                segments.Add(segment.release());
                start = end;
            }
        } else {
            auto copy = copy_curve(*curve);
            check(copy->SubdivideAtDiscontinuity(*context,SM_CT_G1,segments),"split taper profile");
        }
        require(segments.GetSize()>0 && segments.GetSize()<=100000,"Taper profile segment limit");
        SmTArray<SmCurve*> profiles;
        for(ULONG i=0;i<segments.GetSize();++i)profiles.Add(segments[i]);
        segment_cleanup.Clear();
        SmObjsDelete<SmCurve*> input_cleanup(&profiles);
        SmTArray<ULONG> chains;
        require(SmCurve::FixChainCurvesList(profiles,chains,2*tolerance,TRUE)==1,
                "Taper profile must form one connected chain");
        auto owner=std::make_unique<VbSolid>();
        owner->value.reset(new (*context) SmBrep());
        owner->value->SetTolerance(tolerance,FALSE);
        if (oblique) {
            size_t controls = 0;
            add_oblique_taper_walls(*owner->value, profiles, normal, height, offset, tolerance,
                mode == oblique_taper && curve->value->IsClosed(curve->value->GetNaturalInterval()),
                controls);
            if (cap_ends) {
                SmFace *base = nullptr;
                const auto status = owner->value->CreatePlanarFaceWith3DCurves(
                    owner->value->GetInfiniteRegion(), profiles, tolerance, base);
                if (status == SM_SUCCESS) {
                    input_cleanup.Clear();
                } else {
                    // Keep failure cleanup single-owner even after a partial cap.
                    SmTArray<SmEdge *> edges;
                    owner->value->GetEdges(edges);
                    for (ULONG i = 0; i < edges.GetSize(); ++i) {
                        auto *edge = edges[i];
                        for (ULONG j = 0; j < profiles.GetSize(); ++j) {
                            if (edge->GetCurve() == profiles[j]) {
                                edge->SetCurve(nullptr, FALSE, FALSE, FALSE);
                                break;
                            }
                        }
                    }
                }
                check(status, "cap oblique taper base");
                require(base, "Missing oblique taper base cap");
            }
            check(owner->value->StitchAndOrient(), "stitch oblique taper walls");
        } else {
            SmPrimitiveCreation producer(owner->value->GetInfiniteRegion(),0,TRUE);
            // On failure before caps the upstream producer retains these profiles.
            // Success consumes them; clear the guard before further validation.
            SmTemporaryChangeValue<bool> partitions(vb_taper_use_supplied_partitions, cuts != nullptr);
            check(producer.CreateTaperExtrude(profiles,height,angle_degrees,cap_ends?3:0,normal,
                corner_type),"create tapered extrusion");
            input_cleanup.Clear();
        }
        SmTArray<SmFace*> faces;owner->value->GetFaces(faces);
        require(faces.GetSize()>0,"Empty tapered extrusion");
        require(!cap_ends || oblique || owner->value->IsManifoldSolid(),"Tapered extrusion did not close");
        check(SmApiTurnToNurbs(owner->value.get()),"convert tapered extrusion to NURBS");
        *out=owner.release();
    });
}

extern "C" int vb_shape_linear_sweep(const VbCurve *const *curves, size_t count,
                                      const double displacement[3], int cap_ends, double tolerance,
                                      VbSolid **out, char *error, size_t capacity) {
    if (out) *out = nullptr;
    return guarded(error, capacity, [&] {
        require(curves && count && count <= 128 && out && finite3(displacement) &&
                    (cap_ends == 0 || cap_ends == 1) && std::isfinite(tolerance) && tolerance > 0,
                "Invalid linear sweep arguments");
        auto *context = SmApiGetOrCreateContext();
        SmTArray<SmCurve *> profiles;
        std::vector<std::unique_ptr<SmCurve>> copies;
        for (size_t i = 0; i < count; ++i) {
            require(curves[i] && curves[i]->value, "Missing linear sweep profile");
            auto copy = copy_curve(*curves[i]);
            profiles.Add(copy.get());
            copies.emplace_back(std::move(copy));
        }
        SmVector3d vector(displacement[0], displacement[1], displacement[2]);
        const double distance = vector.Length();
        require(std::isfinite(distance) && distance > 0, "Invalid linear sweep displacement");
        check(vector.Unitize(), "normalize linear sweep direction");
        if (cap_ends) {
            SmVector3d normal;
            require(profiles[0]->AreCoPlanar(profiles, tolerance, nullptr, &normal),
                    "Capped sweep requires coplanar profiles");
            require(std::abs(vector.Dot(normal)) * distance > tolerance,
                    "A capped sweep must cross the profile plane");
        }
        auto owner = std::make_unique<VbSolid>();
        owner->value.reset(new (*context) SmBrep());
        owner->value->SetTolerance(tolerance, FALSE);
        // SM_API has no creation-tolerance argument. Invoke the same upstream
        // producer on an explicitly configured B-rep. It consumes the private
        // profile copies, including its failure path; originals stay owned.
        SmPrimitiveCreation producer(owner->value->GetInfiniteRegion(), 0, TRUE);
        for (auto &copy : copies) copy.release();
        check(producer.CreateLinearSweep(profiles, vector, distance, 1, cap_ends),
              "create linear sweep");
        require(!cap_ends || owner->value->IsManifoldSolid(),
                "Capped sweep did not produce a manifold solid");
        check(SmApiTurnToNurbs(owner->value.get()), "convert exact linear sweep to NURBS");
        *out = owner.release();
    });
}

extern "C" int vb_curve_revolve(const VbCurve *curve, const double origin[3], const double axis[3],
                                 double angle_degrees, double parameter_length, VbSurfaceData **out,
                                 char *error, size_t capacity) {
    if (out) *out = nullptr;
    return guarded(error, capacity, [&] {
        require(curve && out && finite3(origin) && finite3(axis) &&
                    std::isfinite(angle_degrees) && angle_degrees > 0 && angle_degrees <= 360 &&
                    std::isfinite(parameter_length) && parameter_length > 0,
                "Invalid surface revolution arguments");
        SmVector3d direction(axis[0], axis[1], axis[2]);
        check(direction.Unitize(), "normalize revolution axis");
        SmBSplineSurface *raw = nullptr;
        auto working = canonical_working_curve(*curve);
        auto *profile = working ? working.get() : curve->value.get();
        // The high-level wrapper returns only the first surface after splitting
        // profile kinks. The existing tensor constructor retains the full curve.
        // Its bSwapUV header description is inverted in the pinned release:
        // FALSE constructs circular U and profile V.
        const auto status = SmBSplineSurface::CreateSurfOfRevolution(*SmApiGetOrCreateContext(),
            profile, SmPoint3d(origin[0], origin[1], origin[2]), direction,
            angle_degrees, raw, FALSE);
        std::unique_ptr<SmBSplineSurface> owner(raw);
        check(status, "create revolution surface");
        require(raw, "Missing revolution surface");
        auto knots = vb_surface_full_knots(*raw);
        knots[1] = vb_curve_full_knots(*profile);
        vb_preserve_surface_basis(*raw, knots);
        const auto domain = raw->GetNaturalUVDomain();
        check(raw->Reparameterize(SmExtent2d(0, domain.GetMin().y,
                                            parameter_length, domain.GetMax().y)),
              "set revolution parameter domain");
        knots = vb_surface_full_knots(*raw);
        // Circular U is generated by the native circle producer. Only restore
        // the supplied profile V basis, keeping those native circular controls.
        knots[1] = curve->knots;
        vb_preserve_surface_basis(*raw, knots);
        *out = vb_export_surface(*raw);
    });
}

extern "C" int vb_shape_planar_faces(const VbCurve *const *curves, size_t count,
                                      double tolerance, VbSolid **out, char *error, size_t capacity) {
    if (out) *out = nullptr;
    return guarded(error, capacity, [&] {
        require(curves && count && count <= 128 && out && std::isfinite(tolerance) && tolerance > 0,
                "Invalid planar-face arguments");
        auto *context = SmApiGetOrCreateContext();
        auto owner = std::make_unique<VbSolid>();
        owner->value.reset(new (*context) SmBrep());
        owner->value->SetTolerance(tolerance, FALSE);
        SmTArray<SmCurve *> profiles;
        std::vector<std::unique_ptr<SmCurve>> copies;
        for (size_t i = 0; i < count; ++i) {
            require(curves[i] && curves[i]->value, "Missing planar-face profile");
            auto copy = copy_curve(*curves[i]);
            profiles.Add(copy.get());
            copies.emplace_back(std::move(copy));
        }
        SmTArray<SmFace *> faces;
        const auto status = owner->value->CreatePlanarFacesWith3DCurves(
            owner->value->GetInfiniteRegion(), profiles, tolerance, faces);
        if (status != SM_SUCCESS) {
            // The same failure contract as SM_API: originals are caller-owned
            // on failure even when a partial B-rep already attached some curves.
            SmTArray<SmEdge *> edges;
            owner->value->GetEdges(edges);
            for (ULONG i = 0; i < edges.GetSize(); ++i)
                for (ULONG j = 0; j < profiles.GetSize(); ++j)
                    if (edges[i]->GetCurve() == profiles[j]) {
                        edges[i]->SetCurve(nullptr, FALSE, FALSE, FALSE);
                        break;
                    }
            check(status, "create planar faces");
        }
        for (auto &copy : copies) copy.release();
        require(faces.GetSize() > 0, "No planar faces were created");
        check(SmApiTurnToNurbs(owner->value.get()), "convert exact planar faces to NURBS");
        *out = owner.release();
    });
}

extern "C" int vb_curves_coplanar(const VbCurve *const *curves, size_t count, double tolerance,
                                    int *coplanar, char *error, size_t capacity) {
    return guarded(error, capacity, [&] {
        require(curves && count && count <= 128 && coplanar && std::isfinite(tolerance) && tolerance > 0,
                "Invalid coplanar curve query");
        SmTArray<SmCurve *> values;
        for (size_t i = 0; i < count; ++i) {
            require(curves[i] && curves[i]->value, "Missing coplanar curve");
            values.Add(curves[i]->value.get());
        }
        *coplanar = values[0]->AreCoPlanar(values, tolerance);
    });
}

extern "C" int vb_solid_empty(const VbSolid *solid, int *empty, char *error, size_t capacity) {
    return guarded(error, capacity, [&] {
        require(solid && empty, "Invalid empty query");
        SmTArray<SmFace *> faces;
        solid->value->GetFaces(faces);
        *empty = faces.GetSize() == 0;
    });
}

extern "C" int vb_solid_parts(const VbSolid *solid, VbParts **out, char *error, size_t capacity) {
    if (out)
        *out = nullptr;
    return guarded(error, capacity, [&] {
        require(solid && out, "Invalid solid parts query");
        SmBrep *raw = nullptr;
        const auto copied = SmApiBrepCopy(solid->value.get(), raw);
        std::unique_ptr<SmBrep> copy(raw);
        check(copied, "copy for material parts");
        SmTArray<SmBrep *> bodies;
        SmBrep *separate = copy.release();
        struct Cleanup {
            SmBrep *&source;
            SmTArray<SmBrep *> &bodies;
            ~Cleanup() {
                bool listed = false;
                for (ULONG i = 0; i < bodies.GetSize(); ++i) {
                    if (bodies[i] == source)
                        listed = true;
                    delete bodies[i];
                }
                if (!listed)
                    delete source;
            }
        } cleanup{separate, bodies};
        check(SmBrep::CreateOneBrepPerBody(separate, bodies, FALSE), "separate material bodies");
        require(bodies.GetSize() <= 128, "Material part resource limit");
        auto parts = std::make_unique<VbParts>();
        parts->values.reserve(bodies.GetSize());
        for (ULONG i = 0; i < bodies.GetSize(); ++i) {
            auto item = std::make_unique<VbSolid>();
            item->value.reset(bodies[i]);
            if (separate == bodies[i])
                separate = nullptr;
            bodies[i] = nullptr;
            parts->values.push_back(std::move(item));
        }
        separate = nullptr;
        *out = parts.release();
    });
}
extern "C" size_t vb_parts_count(const VbParts *parts) { return parts ? parts->values.size() : 0; }
extern "C" VbSolid *vb_parts_take(VbParts *parts, size_t index) {
    return parts && index < parts->values.size() ? parts->values[index].release() : nullptr;
}
extern "C" void vb_parts_free(VbParts *parts) {
    std::lock_guard<std::mutex> lock(kernel_mutex);
    delete parts;
}

extern "C" int vb_solid_boundary_contact(const VbSolid *a, const VbSolid *b, double tolerance,
                                         int *contact, char *error, size_t capacity) {
    return guarded(error, capacity, [&] {
        require(a && b && contact && std::isfinite(tolerance) && tolerance > 0,
                "Invalid boundary contact query");
        *contact = 0;
        SmTArray<SmFace *> first, second;
        a->value->GetFaces(first);
        b->value->GetFaces(second);
        const vb::FaceIndex index(second, tolerance);
        size_t work = 0;
        for (ULONG i = 0; i < first.GetSize(); ++i)
            for (const auto j : index.candidates(first[i])) {
                require(++work <= 65536, "Boundary contact work limit");
                SmTArray<SmCurve *> curves;
                SmTArray<SmPoint3d> points;
                const auto status = SmApiIntersectFaces(first[i], second[j], curves, &points);
                struct Cleanup {
                    SmTArray<SmCurve *> &curves;
                    ~Cleanup() {
                        for (ULONG k = 0; k < curves.GetSize(); ++k)
                            delete curves[k];
                    }
                } cleanup{curves};
                check(status, "intersect boundaries for contact");
                if (curves.GetSize() > 0) {
                    *contact = 1;
                    return;
                }
            }
    });
}

extern "C" int vb_solid_copy(const VbSolid *solid, VbSolid **out, char *error, size_t capacity) {
    if (out)
        *out = nullptr;
    return guarded(error, capacity, [&] {
        require(solid && out, "Invalid solid copy");
        auto owner = std::make_unique<VbSolid>();
        SmBrep *raw = nullptr;
        const auto status = SmApiBrepCopy(solid->value.get(), raw);
        owner->value.reset(raw);
        check(status, "copy native solid");
        *out = owner.release();
    });
}

// Shared native minimum proposal; the extrema path retains its final witness checks.
static void curve_minimum_distance(const VbCurve *first, const VbCurve *second,
    const double intervals[4], double tolerance, double parameters[2]) {
        require(first && second && intervals && parameters && std::isfinite(tolerance) && tolerance>0.,
                "Invalid curve distance query");
        require(first->points.size()/4<=4096 && second->points.size()/4<=4096,
                "Curve distance query exceeds control budget");
        const auto ad=first->value->GetNaturalInterval(),bd=second->value->GetNaturalInterval();
        for(size_t i=0;i<4;++i) require(std::isfinite(intervals[i]),"Nonfinite curve distance interval");
        require(intervals[0]>=ad.GetMin() && intervals[1]<=ad.GetMax() && intervals[0]<intervals[1]
             && intervals[2]>=bd.GetMin() && intervals[3]<=bd.GetMax() && intervals[2]<intervals[3],
                "Curve distance interval left active domain");
        SmExtent1d a(intervals[0],intervals[1]),b(intervals[2],intervals[3]);
        SmSolutionArray solutions;
        check(first->value->GlobalCurveSolve(a,*second->value,b,SM_SO_MINIMIZE,tolerance,
                nullptr,nullptr,SM_SR_SINGLE,solutions),"minimum curve distance");
        require(solutions.GetSize()>0,"Native curve minimum returned no location");
        parameters[0]=solutions[0].m_vStart[0];parameters[1]=solutions[0].m_vStart[1];
}

extern "C" int vb_curve_minimum_distance(const VbCurve *first, const VbCurve *second,
    const double intervals[4], double tolerance, double parameters[2],
    char *error, size_t capacity) {
    return guarded(error,capacity,[&] {
        curve_minimum_distance(first,second,intervals,tolerance,parameters);
        for(size_t i=0;i<2;++i) {
            require(std::isfinite(parameters[i]),"Nonfinite curve minimum parameter");
            const double low=intervals[2*i], high=intervals[2*i+1];
            const double bounded=std::clamp(parameters[i],low,high);
            const double roundoff=64.*std::numeric_limits<double>::epsilon()
                *std::max({1.,std::abs(low),std::abs(high)});
            require(std::abs(parameters[i]-bounded)<=roundoff,"Curve minimum left active interval");
            parameters[i]=bounded;
        }
    });
}

extern "C" int vb_curve_distance_extrema(const VbCurve *first, const VbCurve *second,
    const double intervals[4], double tolerance, double parameters[4],
    char *error, size_t capacity) {
    return guarded(error,capacity,[&] {
        require(parameters,"Missing curve distance output");
        curve_minimum_distance(first,second,intervals,tolerance,parameters+2);
        SmExtent1d a(intervals[0],intervals[1]),b(intervals[2],intervals[3]);
        double maximum[2]{},pa[2]{},pb[2]{};
        check(first->value->CurveMaxDistanceBetween(a,*second->value,b.GetMin(),b.GetMax(),0,
                nullptr,maximum[0],&pa[0],&pb[0]),"first directed curve deviation");
        check(second->value->CurveMaxDistanceBetween(b,*first->value,a.GetMin(),a.GetMax(),0,
                nullptr,maximum[1],&pb[1],&pa[1]),"second directed curve deviation");
        // The upstream precise query supplies candidates. Its local curve
        // maximizer can leave the nearest-point branch (e.g. a circle/chord).
        // Reproject every candidate with the global point query before ranking.
        const SmCurve *curves[2]={first->value.get(),second->value.get()};
        const SmExtent1d domains[2]={a,b};
        double best_distance=-1.;
        struct Candidate { double parameter[2]; double distance; };
        auto project=[&](size_t source,double t) {
            SmPoint3d point,foot;
            check(curves[source]->EvaluatePoint(t,point),"evaluate curve distance seed");
            SmSolutionArray feet;
            check(curves[1-source]->GlobalPointSolve(domains[1-source],SM_SO_MINIMIZE,point,
                tolerance,nullptr,nullptr,SM_SR_SINGLE,feet),"project curve distance seed");
            require(feet.GetSize()>0,"Curve distance seed has no closest point");
            const double u=feet[0].m_vStart[0];
            require(std::isfinite(u) && u>=domains[1-source].GetMin() && u<=domains[1-source].GetMax(),
                "Curve distance projection left interval");
            check(curves[1-source]->EvaluatePoint(u,foot),"evaluate curve distance foot");
            const double distance=std::hypot(std::hypot(point.x-foot.x,point.y-foot.y),point.z-foot.z);
            require(std::isfinite(distance),"Nonfinite projected curve distance");
            Candidate candidate{};candidate.parameter[source]=t;candidate.parameter[1-source]=u;candidate.distance=distance;
            if(distance>best_distance) {
                best_distance=distance;parameters[0]=candidate.parameter[0];parameters[1]=candidate.parameter[1];
            }
            return candidate;
        };
        for(size_t source=0;source<2;++source) {
            project(source,source?pb[0]:pa[0]);project(source,source?pb[1]:pa[1]);
            SmTArray<double> knots;curves[source]->GetKnots(knots);
            std::vector<double> sites={domains[source].GetMin(),domains[source].GetMax()};
            for(ULONG i=0;i<knots.GetSize();++i)
                if(knots[i]>domains[source].GetMin() && knots[i]<domains[source].GetMax()) sites.push_back(knots[i]);
            require(sites.size()<=16384,"Curve deviation exceeds knot budget");
            std::sort(sites.begin(),sites.end());sites.erase(std::unique(sites.begin(),sites.end()),sites.end());
            const size_t breaks=sites.size();
            for(size_t i=1;i<breaks;++i) {
                const double midpoint=sites[i-1]*.5+sites[i]*.5;
                if(midpoint>sites[i-1] && midpoint<sites[i]) sites.push_back(midpoint);
            }
            for(size_t i=1;i<64;++i) sites.push_back(domains[source].Evaluate(double(i)/64.));
            std::sort(sites.begin(),sites.end());sites.erase(std::unique(sites.begin(),sites.end()),sites.end());
            std::vector<Candidate> seeds;for(double t:sites) seeds.push_back(project(source,t));
            // Refine all sampled local peaks with the existing kernel solver.
            // Even a returned farthest-pair solution is only a new seed; it
            // must pass the same independent closest-point reprojection.
            for(size_t i=1;i+1<seeds.size();++i) {
                const auto &seed=seeds[i];
                if(seed.distance<seeds[i-1].distance || seed.distance<seeds[i+1].distance) continue;
                SmBoolean found=FALSE;SmSolution solution;
                const auto status=first->value->LocalCurveSolve(a,*second->value,b,SM_SO_MAXIMIZE,
                    tolerance,nullptr,nullptr,seed.parameter[0],seed.parameter[1],found,solution);
                if(status==SM_SUCCESS && found) {
                    const double t=solution.m_vStart[source];
                    if(std::isfinite(t) && t>=domains[source].GetMin() && t<=domains[source].GetMax()) project(source,t);
                }
            }
        }
        for(size_t i=0;i<4;++i) require(std::isfinite(parameters[i]),"Nonfinite curve distance parameter");
        for(size_t i=0;i<4;++i) {
            const auto &domain=(i%2)?b:a;
            // Solver roundoff can cross an active bound by a few normalized
            // arithmetic epsilons, even for constant-distance arc pairs.
            // Clamp only those returned proposals; caller ranges stay strict.
            // Rust reevaluates the clamped images and independently validates
            // nearest-pair membership on the original requested portions.
            const double roundoff=64.*std::numeric_limits<double>::epsilon()
                *std::max({1.,std::abs(domain.GetMin()),std::abs(domain.GetMax())});
            const double bounded=std::clamp(parameters[i],domain.GetMin(),domain.GetMax());
            if(std::abs(parameters[i]-bounded)<=roundoff) parameters[i]=bounded;
            if(parameters[i]<domain.GetMin() || parameters[i]>domain.GetMax()) {
                char detail[192];
                std::snprintf(detail,sizeof(detail),"Native curve distance parameter %zu=%.17g left [%.17g, %.17g]",
                    i,parameters[i],domain.GetMin(),domain.GetMax());
                require(false,detail);
            }
        }
    });
}

#include "mesh_boolean.h"
#include "mesh_intersections.h"

#include "mesh_split.h"

#include "surface_offset.h"
#include "surface_merge.h"
