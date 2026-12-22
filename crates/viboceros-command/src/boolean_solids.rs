//! Operand admission and result policy shared by B-rep Boolean commands.
use super::*;
use std::borrow::Cow;
use viboceros_document::Object;

pub(super) mod native;
const MAX_OPERANDS: usize = 128;

/// Resolve just the requested IDs in one document pass. Keep the original
/// pick order because it controls both ownership and subtraction order.
pub(super) fn operands<'a>(
    doc: &'a Document,
    ids: &[ObjectId],
    usage: &'static str,
) -> Result<Vec<&'a Object>, CommandError> {
    if ids.len() > MAX_OPERANDS {
        return Err(GeometryError::BrepBooleanWorkLimit.into());
    }
    let mut requested = ids.iter().map(|&id| (id, None)).collect::<BTreeMap<_, _>>();
    if requested.len() != ids.len() {
        return Err(CommandError::Usage(usage));
    }
    for object in doc.selectable_objects().chain(doc.selected_objects()) {
        if let Some(slot) = requested.get_mut(&object.id()) {
            *slot = Some(object);
        }
    }
    ids.iter()
        .map(|id| match requested[id] {
            Some(object) if ObjectSelectionFilter::SurfaceComponents.accepts_object(object) => {
                Ok(object)
            }
            None if doc.object(*id).is_none() => Err(DocumentError::ObjectNotFound(*id).into()),
            _ => Err(CommandError::Usage(usage)),
        })
        .collect()
}

/// Only sheet operations need to construct faces from bare surface charts.
pub(super) fn shapes<'a>(
    objects: &[&'a Object],
    tolerance: Tolerance,
) -> Result<Vec<Cow<'a, Brep>>, CommandError> {
    objects
        .iter()
        .map(|object| match object.geometry() {
            Geometry::Brep(b) => Ok(Cow::Borrowed(b)),
            Geometry::NurbsSurface(s) => {
                Ok(Cow::Owned(Brep::try_surface_face(s.clone(), tolerance)?))
            }
            _ => Err(CommandError::Usage("Surface or polysurface required")),
        })
        .collect()
}

pub(super) fn solids<'a>(objects: &[&'a Object]) -> Result<Vec<&'a Brep>, CommandError> {
    if objects.len() > MAX_OPERANDS {
        return Err(GeometryError::BrepBooleanWorkLimit.into());
    }
    objects
        .iter()
        .map(|object| match object.geometry() {
            Geometry::Brep(b) => Ok(b),
            _ => Err(viboceros_smlib::Error::Kernel(
                "Import requires a closed manifold B-rep".into(),
            )
            .into()),
        })
        .collect()
}

#[cfg(test)]
mod tests;

pub(super) fn parse_ids(value: &str, usage: &'static str) -> Result<Vec<ObjectId>, CommandError> {
    let ids = value
        .split(',')
        .map(str::parse)
        .collect::<Result<Vec<ObjectId>, _>>()
        .map_err(|_| CommandError::Usage(usage))?;
    if ids.is_empty() || ids.iter().collect::<BTreeSet<_>>().len() != ids.len() {
        return Err(CommandError::Usage(usage));
    }
    Ok(ids)
}
pub(super) fn merged(
    brep: Brep,
    sources: &[[usize; 2]],
    tolerance: Tolerance,
) -> Result<Brep, GeometryError> {
    let mut labels = BTreeMap::new();
    let groups = sources
        .iter()
        .map(|source| {
            let next = labels.len();
            *labels.entry(*source).or_insert(next)
        })
        .collect::<Vec<_>>();
    finish_boundary(
        brep.try_merge_coplanar_polygon_faces_in_groups(&groups, tolerance)?
            .unwrap_or(brep),
        tolerance,
    )
}

pub(super) fn finish_boundary(brep: Brep, tolerance: Tolerance) -> Result<Brep, GeometryError> {
    if brep.is_manifold() {
        brep.try_merge_all_edges(0., tolerance)
    } else {
        // The exact boundary exporter retains intentional four-use edges.
        // Generic edge coalescing only certifies manifold inputs; preserve
        // these valid boundaries instead of rejecting a native command result.
        Ok(brep)
    }
}
