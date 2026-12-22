//! Classify disjoint curved trim loops without changing any STEP p-curve.
use super::*;
use viboceros_geometry::{BoundingBox3, CurveCurveIntersectionEvent, GeometryError};
use viboceros_smlib::{curve_intersection_events, curve_self_intersection_events};

/// Relative to the unit UV chart used for interaction queries only.
const EPS: f64 = 1e-9;

pub(super) fn face(
    surface: NurbsSurface,
    reversed: bool,
    mut rings: Vec<Vec<BrepTrim>>,
    id: u64,
) -> Result<BrepFace, StepError> {
    // Preserve the exact polygons and convex Bézier certificates, including
    // very small holes. Only more general curved loops need a kernel query.
    let mut curved = rings
        .iter()
        .filter(|ring| {
            ring.iter()
                .any(|t| t.curve().degree() > 1 && !t.curve().is_straight_segment())
        })
        .peekable();
    if curved.peek().is_none() {
        return Ok(BrepFace::try_from_certified_boundaries(
            surface, reversed, rings,
        )?);
    }
    let unsupported = |reason| StepError::UnsupportedNativeShell { shell: id, reason };
    if rings.len() > 512
        || rings.iter().any(Vec::is_empty)
        || rings.iter().map(Vec::len).sum::<usize>() > 4096
    {
        return Err(unsupported("curved face loop work limit"));
    }
    if curved.all(|boundary| boundary.len() == 1) {
        match BrepFace::try_from_certified_boundaries(surface.clone(), reversed, rings.clone()) {
            Ok(face) => return Ok(face),
            Err(GeometryError::InvalidPlanarFaceBoundary) => {}
            Err(error) => return Err(error.into()),
        }
    }
    let tol = Tolerance::try_new(EPS, 1e-12, 1e-9)?;
    let outer = classify(&surface, &rings, id, tol)?;
    rings[..=outer].rotate_right(1);
    let loops = rings
        .into_iter()
        .enumerate()
        .map(|(i, b)| {
            BrepLoop::try_new(
                if i == 0 {
                    BrepLoopType::Outer
                } else {
                    BrepLoopType::Inner
                },
                b,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    // Brep::try_new still checks winding, closure and edge correspondence.
    Ok(BrepFace::try_new(surface, reversed, loops)?)
}

fn classify(
    surface: &NurbsSurface,
    rings: &[Vec<BrepTrim>],
    id: u64,
    tol: Tolerance,
) -> Result<usize, StepError> {
    let unsupported = |reason| StepError::UnsupportedNativeShell { shell: id, reason };
    let chart = [surface.domain_u(), surface.domain_v()];
    let mut segments = Vec::new();
    let mut probes = Vec::new();
    for (ring, boundary) in rings.iter().enumerate() {
        probes.push(boundary[0].curve().start_point()?);
        for (slot, trim) in boundary.iter().enumerate() {
            let curve = lift(trim.curve(), &chart)?;
            let next = (slot + 1) % boundary.len();
            let start = curve.evaluate(*curve.domain().start())?;
            let end = curve.evaluate(*curve.domain().end())?;
            let next_start = normalized(boundary[next].curve().start_point()?, &chart)?;
            if trim.vertices()[1] != boundary[next].vertices()[0]
                || end.distance_to(next_start)? > EPS
            {
                return Err(GeometryError::InvalidPlanarFaceBoundary.into());
            }
            if !trim.curve().is_straight_segment() {
                let events = curve_self_intersection_events(&curve, tol)
                    .map_err(|_| unsupported("curved trim self-intersection query failed"))?
                    .ok_or_else(|| {
                        unsupported("curved trim is outside native intersection limits")
                    })?;
                let domain = curve.domain();
                let roundoff = (domain.end() - domain.start()) * 4096. * f64::EPSILON;
                for event in events {
                    // Polishing may leave the closed seam a few ulps inside
                    // the parameter interval. Only accept both terminal visits.
                    if let CurveCurveIntersectionEvent::Point(p) = event
                        && boundary.len() == 1
                        && (p.first_parameter() - domain.start()).abs() <= roundoff
                        && (p.second_parameter() - domain.end()).abs() <= roundoff
                        && start.distance_to(p.point())? <= EPS
                        && end.distance_to(p.point())? <= EPS
                    {
                        continue;
                    }
                    return Err(unsupported("self-intersecting curved trim"));
                }
            }
            segments.push(Segment {
                start,
                end,
                bounds: curve.control_point_bounds(),
                curve,
                ring,
                slot,
                next,
            });
        }
    }
    check_contacts(segments, id, tol)?;
    // With intersections excluded, one point per connected ring determines
    // nesting. Exactly one ring must surround all others, with no islands.
    let mut outer = None;
    for (i, ring) in rings.iter().enumerate() {
        let mut low = [f64::INFINITY; 2];
        let mut high = [f64::NEG_INFINITY; 2];
        for p in ring.iter().flat_map(|t| t.curve().control_points()) {
            for (k, value) in p.point().to_array().into_iter().enumerate() {
                low[k] = low[k].min(value);
                high[k] = high[k].max(value);
            }
        }
        let mut possible = probes
            .iter()
            .enumerate()
            .filter(|(j, p)| {
                i != *j
                    && p.to_array()
                        .iter()
                        .enumerate()
                        .all(|(k, v)| (low[k]..=high[k]).contains(v))
            })
            .peekable();
        if possible.peek().is_none() {
            continue;
        }
        let view = BrepFace::try_new(
            surface.clone(),
            false,
            vec![BrepLoop::try_new(BrepLoopType::Outer, ring.clone())?],
        )?;
        let mut count = 0;
        for (_, p) in possible {
            if view.contains_parameters(p.x(), p.y(), tol)? {
                count += 1;
            }
        }
        if count > 0 && (count + 1 != rings.len() || outer.replace(i).is_some()) {
            return Err(unsupported("nested or ambiguous curved trim boundaries"));
        }
    }
    outer.ok_or_else(|| unsupported("curved trim boundaries have no common outer loop"))
}

fn check_contacts(mut segments: Vec<Segment>, id: u64, tol: Tolerance) -> Result<(), StepError> {
    let unsupported = |reason| StepError::UnsupportedNativeShell { shell: id, reason };
    segments.sort_by(|a, b| a.bounds.min().x().total_cmp(&b.bounds.min().x()));
    let mut work = 0;
    for (i, a) in segments.iter().enumerate() {
        for b in &segments[i + 1..] {
            if b.bounds.min().x() > a.bounds.max().x() + EPS {
                break;
            }
            work += 1;
            if work > 1_000_000 {
                return Err(unsupported("curved trim pair work limit"));
            }
            // Disjoint positive-weight control hulls cannot cross. Adjacent
            // trims can have a roundoff gap, already bounded above.
            let adjacent = a.ring == b.ring && (a.next == b.slot || b.next == a.slot);
            let pad = if adjacent { 0. } else { EPS };
            if b.bounds.min().x() > a.bounds.max().x() + pad
                || b.bounds.min().y() > a.bounds.max().y() + pad
                || b.bounds.max().y() + pad < a.bounds.min().y()
            {
                continue;
            }
            for event in curve_intersection_events(&a.curve, &b.curve, tol)
                .map_err(|_| unsupported("curved trim intersection query failed"))?
            {
                if let CurveCurveIntersectionEvent::Point(p) = event
                    && a.ring == b.ring
                    && ((a.next == b.slot
                        && a.end.distance_to(p.point())? <= EPS
                        && b.start.distance_to(p.point())? <= EPS)
                        || (b.next == a.slot
                            && b.end.distance_to(p.point())? <= EPS
                            && a.start.distance_to(p.point())? <= EPS))
                {
                    continue;
                }
                return Err(unsupported("curved trim boundaries touch or cross"));
            }
        }
    }

    Ok(())
}

struct Segment {
    start: Point3,
    end: Point3,
    curve: NurbsCurve,
    bounds: BoundingBox3,
    ring: usize,
    slot: usize,
    next: usize,
}

fn normalized(
    p: Point2,
    chart: &[std::ops::RangeInclusive<f64>; 2],
) -> Result<Point3, GeometryError> {
    let xy = p.to_array();
    let uv = |i: usize| (xy[i] - chart[i].start()) / (chart[i].end() - chart[i].start());
    Point3::try_new(uv(0), uv(1), 0.)
}

fn lift(
    curve: &NurbsCurve2,
    chart: &[std::ops::RangeInclusive<f64>; 2],
) -> Result<NurbsCurve, GeometryError> {
    // Both the sweep and the nesting filter rely on the convex hull property.
    let sign = curve.control_points()[0].weight().is_sign_positive();
    if curve
        .control_points()
        .iter()
        .any(|p| p.weight().is_sign_positive() != sign)
    {
        return Err(GeometryError::InvalidPlanarFaceBoundary);
    }
    let controls = curve
        .control_points()
        .iter()
        .map(|p| WeightedPoint3::try_new(normalized(p.point(), chart)?, p.weight()))
        .collect::<Result<Vec<_>, _>>()?;
    NurbsCurve::try_new_rational(curve.degree(), controls, curve.knots().to_vec())
}

#[cfg(test)]
mod tests;
