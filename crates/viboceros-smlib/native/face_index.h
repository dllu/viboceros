#pragma once

#include <SmBrep.h>
#include <SmFace.h>
#include <SmTree.h>
#include <SmSurface.h>
#include <algorithm>
#include <cmath>
#include <limits>
#include <memory>
#include <stdexcept>
#include <unordered_map>
#include <vector>

namespace vb {
// Temporary index for one immutable operand, used only under the kernel lock.
// Bound the expensive narrow phase, not the number of faces in a sparse model.
class FaceIndex {
    std::vector<SmExtent3d> boxes;
    std::unordered_map<SmObject *, ULONG> indices;
    std::unique_ptr<SmTree> tree;
    double tolerance;

    SmExtent3d bounds(SmFace *face) const {
        SmExtent3d box;
        // SmFace uses the edge hull for any degree-one direction. Only
        // a single linear span guarantees no interior extrema along it.
        auto *surface = face->GetSurface();
        const auto linear = [&](SmSurfParamType dir) {
            return surface->GetDegree(dir) == 1 && surface->GetNumberControlPoints(dir) == 2;
        };
        const auto status = linear(SM_SP_U) || linear(SM_SP_V)
            ? face->CalculateBoundingBox(box)
            : surface->CalculateBoundingBox(face->GetUVDomain(), &box);
        if (status != SM_SUCCESS)
            throw std::runtime_error("Cannot bound native face");
        double scale = 1.;
        for (ULONG axis = 0; axis < 3; ++axis) {
            const double a = box.GetMin(axis), b = box.GetMax(axis);
            if (!std::isfinite(a) || !std::isfinite(b) || a > b)
                throw std::runtime_error("Invalid native face bounds");
            scale = std::max({scale, std::abs(a), std::abs(b)});
        }
        // SmApiIntersectFaces uses the first face's inherited tolerance.
        const double inherited = face->GetTolerance();
        if (!std::isfinite(inherited) || inherited < 0)
            throw std::runtime_error("Invalid native face tolerance");
        box.ExpandAbsolute(std::max(tolerance, inherited) +
                           32 * std::numeric_limits<double>::epsilon() * scale);
        return box;
    }

public:
    FaceIndex(const SmTArray<SmFace *> &faces, double tolerance, double *bounds_out = nullptr)
        : tolerance(tolerance) {
        if (!faces.GetSize())
            return;
        boxes.reserve(faces.GetSize());
        indices.reserve(faces.GetSize());
        SmExtent3d extent;
        for (ULONG i = 0; i < faces.GetSize(); ++i) {
            boxes.push_back(bounds(faces[i]));
            extent.Union(boxes.back(), extent);
            indices.emplace(faces[i], i);
        }
        if (bounds_out) {
            for (ULONG axis = 0; axis < 3; ++axis) {
                bounds_out[axis] = extent.GetMin(axis);
                bounds_out[axis + 3] = extent.GetMax(axis);
            }
        }
        tree.reset(new (*faces[0]->GetContext()) SmTree(extent));
        for (ULONG i = 0; i < faces.GetSize(); ++i)
            if (tree->AddToSpatialTree(boxes[i], faces[i]) != SM_SUCCESS)
                throw std::runtime_error("Cannot index native face");
    }

    // Preserve source order and early exit for contact queries. Self queries
    // visit each unordered pair once and reuse the indexed bounds.
    std::vector<ULONG> candidates(SmFace *face, bool self = false) const {
        std::vector<ULONG> result;
        if (!tree)
            return result;
        const auto own = indices.find(face);
        if (self && own == indices.end())
            throw std::logic_error("Self query outside native face index");
        const auto box = own == indices.end() ? bounds(face) : boxes[own->second];
        SmTArray<SmObject *> hits;
        if (tree->GetObjectsInBox(box, hits) != SM_SUCCESS)
            throw std::runtime_error("Cannot query native face index");
        result.reserve(hits.GetSize());
        for (ULONG i = 0; i < hits.GetSize(); ++i) {
            const auto j = indices.at(hits[i]);
            if (!self || j > own->second)
                result.push_back(j);
        }
        std::sort(result.begin(), result.end());
        return result;
    }
};
} // namespace vb
