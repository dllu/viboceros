//! Finite planar sheet partitions retain source-face and branch lineage.
use super::*;
use crate::boolean_solids::native::Output;

pub(super) fn split(
    refs: &[&Brep],
    objects: &[&viboceros_document::Object],
    ids: &[ObjectId],
    first: &[ObjectId],
    second: &[ObjectId],
    tolerance: Tolerance,
) -> Result<(Vec<Output>, Vec<ObjectId>), CommandError> {
    let closed = refs
        .iter()
        .map(|b| {
            b.is_solid()
                .then(|| viboceros_smlib::Solid::from_brep(b, tolerance))
                .transpose()
        })
        .collect::<Result<Vec<_>, _>>()?;
    let indices = ids
        .iter()
        .enumerate()
        .map(|(i, id)| (*id, i))
        .collect::<BTreeMap<_, _>>();
    let mut copies = Vec::new();
    let mut changed = Vec::new();
    for &target in first {
        let index = indices[&target];
        let mut cutters = Vec::new();
        for id in second {
            let j = indices[id];
            if j == index {
                continue;
            }
            if let (Some(a), Some(b)) = (&closed[index], &closed[j])
                && !a.boundary_contact(b, tolerance)?
            {
                continue;
            }
            cutters.push(refs[j]);
        }
        if cutters.is_empty() {
            continue;
        }
        let mut pieces = partition(refs[index], &cutters, tolerance)?;
        if refs[index].is_solid() {
            let components = refs[index].edge_connected_face_components();
            if components.len() > 1 {
                let active_faces = pieces
                    .iter()
                    .filter(|(_, s, _)| s.iter().any(|p| p[0] > 0))
                    .flat_map(|(_, s, _)| s.iter().filter(|p| p[0] == 0).map(|p| p[1]))
                    .collect::<BTreeSet<_>>();
                let faces = components
                    .iter()
                    .filter(|c| c.iter().any(|i| active_faces.contains(i)))
                    .flatten()
                    .copied()
                    .collect::<Vec<_>>();
                if !faces.is_empty() && faces.len() < refs[index].faces().len() {
                    let active = refs[index].duplicate_faces(&faces, tolerance)?;
                    pieces = partition(&active, &cutters, tolerance)?;
                }
            }
        }
        if pieces.len() <= 1 {
            continue;
        }
        changed.push(target);
        for (brep, sources, branches) in pieces {
            let text = if branches.iter().all(|&n| n == 1) {
                objects[index].geometry_user_text().clone()
            } else {
                BTreeMap::new()
            };
            let brep = boolean_solids::merged(brep, &sources, tolerance)?;
            copies.push((target, Geometry::Brep(brep), text));
        }
    }
    if changed.is_empty() {
        return Err(CommandError::NothingSplit);
    }
    Ok((copies, changed))
}

type PartitionPiece = (Brep, Vec<[usize; 2]>, Vec<usize>);
fn partition(
    target: &Brep,
    cutters: &[&Brep],
    tolerance: Tolerance,
) -> Result<Vec<PartitionPiece>, GeometryError> {
    if !target.is_solid() {
        Ok(
            viboceros_geometry::split_open_polyhedral_brep_with_lineage(
                target, cutters, tolerance,
            )?
            .into_iter()
            .map(|p| (p.brep, p.face_sources, vec![p.branch_component_count]))
            .collect(),
        )
    } else {
        let pieces = viboceros_geometry::split_polyhedral_brep_by_trimmed_sheets(
            target, cutters, tolerance,
        )?;
        if !pieces
            .iter()
            .any(|p| p.cut_sides.iter().any(Option::is_some))
        {
            return Ok(vec![]);
        }
        Ok(pieces
            .into_iter()
            .map(|p| (p.brep, p.face_sources, p.branch_component_counts))
            .collect())
    }
}
