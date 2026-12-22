//! Native closed-solid set operations, staged independently of document edits.
use super::*;
use std::rc::Rc;
use viboceros_smlib::{BooleanOperation, Solid};
mod compound_intersection;
pub(crate) type Output = (ObjectId, Geometry, BTreeMap<String, String>);
pub(crate) struct UnionOutput {
    pub copies: Vec<Output>,
    pub consumed: Vec<ObjectId>,
}

fn unsupported(context: &str) -> CommandError {
    viboceros_smlib::Error::Kernel(context.into()).into()
}
pub(crate) fn epsilon(breps: &[&Brep], tolerance: Tolerance) -> Result<f64, CommandError> {
    let mut scale = 0_f64;
    for b in breps {
        scale = scale.max(b.bounds().min().distance_to(b.bounds().max())?);
    }
    Ok(tolerance.absolute() * scale * scale + tolerance.relative() * scale * scale * scale)
}
pub(crate) fn imports(
    breps: &[&Brep],
    tolerance: Tolerance,
) -> Result<Vec<Rc<Solid>>, CommandError> {
    if breps.len() > MAX_OPERANDS {
        return Err(GeometryError::BrepBooleanWorkLimit.into());
    }
    breps
        .iter()
        .enumerate()
        .map(|(index, b)| {
            let solid = Solid::from_brep(b, tolerance)?;
            solid
                .validate_boundary_intersections(tolerance)
                .map_err(|error| match error {
                    viboceros_smlib::Error::Kernel(message) => {
                        viboceros_smlib::Error::Kernel(format!("{message} (operand {})", index + 1))
                    }
                    other => other,
                })?;
            Ok(Rc::new(solid))
        })
        .collect()
}
pub(crate) fn parts(solid: &Solid, tolerance: Tolerance) -> Result<Vec<Brep>, CommandError> {
    Ok(solid
        .material_parts()?
        .into_iter()
        .map(|b| b.to_boolean_brep(tolerance))
        .collect::<Result<_, _>>()?)
}

/// Queries borrow the already-imported operand for a single boundary.
/// Cavities in a compound must be queried as outward-oriented solids.
pub(crate) struct Boundary {
    pub faces: Vec<usize>,
    pub solid: Rc<Solid>,
    inward: bool,
}

pub(crate) fn shells(
    brep: &Brep,
    solid: &Rc<Solid>,
    tolerance: Tolerance,
) -> Result<Vec<Boundary>, CommandError> {
    let mut components = brep.edge_connected_face_components();
    if components.len() == 1 {
        return Ok(vec![Boundary {
            faces: components.pop().unwrap(),
            solid: Rc::clone(solid),
            inward: false,
        }]);
    }
    components
        .into_iter()
        .map(|faces| {
            let mut shell = brep.sub_brep(&faces, tolerance)?;
            let inward = shell.signed_volume(tolerance)? < 0.;
            if inward {
                shell.reverse_orientation();
            }
            Ok(Boundary {
                faces,
                solid: Rc::new(Solid::from_brep(&shell, tolerance)?),
                inward,
            })
        })
        .collect()
}

pub(super) fn participating_output(
    solid: &Solid,
    active: &[Rc<Solid>],
    tolerance: Tolerance,
) -> Result<Vec<Brep>, CommandError> {
    let result = solid.to_boolean_brep(tolerance)?;
    let mut outputs = Vec::new();
    for component in result.edge_connected_face_components() {
        let mut shell = result.sub_brep(&component, tolerance)?;
        if !shell.is_solid() {
            // The material boundary exporter retains native edge contacts.
            // They have no solid volume or declared outward orientation.
            outputs.push(shell);
            continue;
        }
        if shell.signed_volume(tolerance)? < 0. {
            shell.reverse_orientation();
        }
        let boundary = Solid::from_brep(&shell, tolerance)?;
        for source in active {
            if boundary.boundary_contact(source, tolerance)? {
                outputs.push(shell);
                break;
            }
        }
    }
    Ok(outputs)
}
fn root(parents: &[usize], mut i: usize) -> usize {
    while parents[i] != i {
        i = parents[i];
    }
    i
}

pub(crate) fn union(
    breps: &[&Brep],
    objects: &[&viboceros_document::Object],
    merge: bool,
    tolerance: Tolerance,
) -> Result<UnionOutput, CommandError> {
    let native = imports(breps, tolerance)?;
    let mut parents = (0..breps.len()).collect::<Vec<_>>();
    let mut contacts = Vec::new();
    let mut equal = vec![vec![false; breps.len()]; breps.len()];
    for a in 0..breps.len() {
        for b in a + 1..breps.len() {
            // Delegate set coverage to the kernel. Small positive material
            // must not disappear merely because it has small integrated volume.
            let covered_a = native[a]
                .boolean(&native[b], BooleanOperation::Difference)?
                .is_empty()?;
            let covered_b = native[b]
                .boolean(&native[a], BooleanOperation::Difference)?
                .is_empty()?;
            if covered_a && covered_b {
                equal[a][b] = true;
                equal[b][a] = true;
                let x = root(&parents, a);
                let y = root(&parents, b);
                parents[y] = x;
                continue;
            }
            let contact = native[a].boundary_contact(&native[b], tolerance)?;
            if contact || covered_a || covered_b {
                let x = root(&parents, a);
                let y = root(&parents, b);
                parents[y] = x;
                if contact {
                    contacts.push([a, b]);
                }
            }
        }
    }
    let mut groups = BTreeMap::<usize, Vec<usize>>::new();
    for i in 0..breps.len() {
        groups.entry(root(&parents, i)).or_default().push(i);
    }
    let mut copies = Vec::new();
    let mut consumed = Vec::new();
    for group in groups.values().filter(|g| {
        contacts
            .iter()
            .any(|pair| g.contains(&pair[0]) && g.contains(&pair[1]))
    }) {
        let mut result = native[group[0]].boolean_with_postprocess(
            &native[group[1]],
            BooleanOperation::Union,
            merge,
        )?;
        for &i in &group[2..] {
            result = result.boolean_with_postprocess(&native[i], BooleanOperation::Union, merge)?;
        }
        let mut contributors = Vec::new();
        for (position, &i) in group.iter().enumerate() {
            // A contained input can still own a coincident exterior face.
            // Native boundary queries decide participation; material volume
            // cannot identify those contributors. Earlier equal inputs win.
            if group[..position].iter().any(|&j| equal[i][j]) {
                continue;
            }
            if native[i].boundary_contact(&result, tolerance)? {
                contributors.push(i);
            }
        }
        if contributors.is_empty() {
            return Err(unsupported("Union boundary contributors are ambiguous"));
        }
        let owner = contributors[0];
        let geometry_owner = *contributors.last().unwrap();
        let mut active = Vec::new();
        for &i in group {
            for Boundary { solid: shell, .. } in shells(breps[i], &native[i], tolerance)? {
                for &j in group {
                    if i != j && shell.boundary_contact(&native[j], tolerance)? {
                        active.push(shell);
                        break;
                    }
                }
            }
        }
        // Rhino returns participating connected boundaries as separate outward
        // objects, including opened cavity boundaries. Material-body extraction
        // alone would keep those cavities attached to the surrounding object.
        let mut outputs = participating_output(&result, &active, tolerance)?;
        let text = if outputs.len() == 1 {
            objects[geometry_owner].geometry_user_text().clone()
        } else {
            BTreeMap::new()
        };
        for mut b in outputs.drain(..) {
            if merge {
                b = b
                    .try_merge_coplanar_polygon_faces_in_groups(
                        &vec![0; b.faces().len()],
                        tolerance,
                    )?
                    .unwrap_or(b);
            }
            copies.push((objects[owner].id(), Geometry::Brep(b), text.clone()));
        }
        consumed.extend(group.iter().map(|&i| objects[i].id()));
    }
    if copies.is_empty() {
        return Err(CommandError::NothingUnioned);
    }
    consumed.sort_unstable();
    consumed.dedup();
    Ok(UnionOutput { copies, consumed })
}

pub(crate) fn intersection(
    breps: &[&Brep],
    objects: &[&viboceros_document::Object],
    first: usize,
    common: bool,
    tolerance: Tolerance,
) -> Result<Vec<Output>, CommandError> {
    let native = imports(breps, tolerance)?;
    if common {
        if breps
            .iter()
            .any(|b| b.edge_connected_face_components().len() > 1)
        {
            return compound_common(breps, &native, objects, tolerance);
        }
        return common_intersection(&native, objects, tolerance);
    }
    if breps
        .iter()
        .any(|b| b.edge_connected_face_components().len() > 1)
    {
        return compound_intersection::sets(breps, &native, objects, first, tolerance);
    }
    // Intersect each original pair, then union intersecting pair regions per material body.
    let mut regions = Vec::<(Solid, [usize; 2])>::new();
    let mut crossed = false;
    for a in 0..first {
        for b in first..native.len() {
            let region = native[a].boolean(&native[b], BooleanOperation::Intersection)?;
            if !(covered_by(&native[a], &native[b])? && covered_by(&native[b], &native[a])?) {
                crossed |= native[a].boundary_contact(&native[b], tolerance)?;
            }
            if !region.is_empty()? {
                if regions.len() >= 128 {
                    return Err(GeometryError::BrepBooleanWorkLimit.into());
                }
                regions.push((region, [a, b]));
            }
        }
    }
    if !crossed || regions.is_empty() {
        return Err(CommandError::NothingIntersected);
    }
    let mut merged = regions[0].0.try_clone()?;
    for (r, _) in &regions[1..] {
        merged = merged.boolean(r, BooleanOperation::Union)?;
    }
    // Coverage is independent of the output body. Classify each region
    // once, retaining the earliest owner among geometrically equal regions.
    let mut maximal = Vec::new();
    for (index, (region, pair)) in regions.iter().enumerate() {
        let mut covered = false;
        for (other, (container, _)) in regions.iter().enumerate() {
            if index != other
                && covered_by(region, container)?
                && (other < index || !covered_by(container, region)?)
            {
                covered = true;
                break;
            }
        }
        if !covered {
            maximal.push((region, pair[0]));
        }
    }
    let mut outputs = Vec::new();
    for body in merged.material_parts()? {
        let mut contributors = Vec::new();
        for &(region, owner) in &maximal {
            if !region
                .boolean(&body, BooleanOperation::Intersection)?
                .is_empty()?
            {
                contributors.push(owner);
            }
        }
        if contributors.is_empty() {
            return Err(unsupported("Intersection contributors are ambiguous"));
        }
        contributors.sort_unstable();
        let owner = contributors[0];
        let last = *contributors.last().unwrap();
        outputs.push((
            objects[owner].id(),
            Geometry::Brep(body.to_boolean_brep(tolerance)?),
            objects[last].geometry_user_text().clone(),
        ));
    }
    let mut counts = BTreeMap::new();
    for (id, _, _) in &outputs {
        *counts.entry(*id).or_insert(0) += 1;
    }
    for (id, _, text) in &mut outputs {
        if counts[id] > 1 {
            text.clear();
        }
    }
    Ok(outputs)
}

fn covered_by(a: &Solid, b: &Solid) -> Result<bool, CommandError> {
    Ok(a.boolean(b, BooleanOperation::Difference)?.is_empty()?)
}

fn compound_common(
    breps: &[&Brep],
    inputs: &[Rc<Solid>],
    objects: &[&viboceros_document::Object],
    tolerance: Tolerance,
) -> Result<Vec<Output>, CommandError> {
    let originals = breps
        .iter()
        .zip(inputs)
        .map(|(b, s)| shells(b, s, tolerance))
        .collect::<Result<Vec<_>, _>>()?;
    let mut owners = BTreeSet::new();
    let mut active = Vec::new();
    for a in 0..inputs.len() {
        for b in a + 1..inputs.len() {
            for Boundary { solid: left, .. } in &originals[a] {
                for Boundary { solid: right, .. } in &originals[b] {
                    if covered_by(left, right)? && covered_by(right, left)? {
                        continue;
                    }
                    if left.boundary_contact(right, tolerance)? {
                        owners.extend([a, b]);
                        active.push(Rc::clone(left));
                        active.push(Rc::clone(right));
                    }
                }
            }
        }
    }
    let Some(&first) = owners.first() else {
        return Err(CommandError::NothingIntersected);
    };
    let mut current = inputs[0].try_clone()?;
    for input in &inputs[1..] {
        current = current.boolean(input, BooleanOperation::Intersection)?;
        if current.is_empty()? {
            return Err(CommandError::NothingIntersected);
        }
    }
    let outputs = participating_output(&current, &active, tolerance)?;
    if outputs.is_empty() {
        return Err(CommandError::NothingIntersected);
    }
    let text = if outputs.len() == 1 {
        objects[*owners.last().unwrap()]
            .geometry_user_text()
            .clone()
    } else {
        BTreeMap::new()
    };
    let mut result = Vec::new();
    for output in outputs {
        let mut owner = first;
        if output.is_solid() {
            let boundary = Solid::from_brep(&output, tolerance)?;
            for &i in &owners {
                if covered_by(&boundary, &inputs[i])? && covered_by(&inputs[i], &boundary)? {
                    owner = i;
                    break;
                }
            }
        }
        result.push((objects[owner].id(), Geometry::Brep(output), text.clone()));
    }
    Ok(result)
}

fn common_intersection(
    inputs: &[Rc<Solid>],
    objects: &[&viboceros_document::Object],
    tolerance: Tolerance,
) -> Result<Vec<Output>, CommandError> {
    let mut current = inputs[0].try_clone()?;
    let mut owners = vec![0];
    let mut interacted = false;
    for (i, input) in inputs.iter().enumerate().skip(1) {
        let current_inside = covered_by(&current, input)?;
        let input_inside = covered_by(input, &current)?;
        if current_inside && input_inside {
            return Err(unsupported("Equal common-intersection operands"));
        }
        let crossing = current.boundary_contact(input, tolerance)?;
        if !crossing {
            if input_inside {
                current = input.try_clone()?;
                owners = vec![i];
            } else if !current_inside {
                current = current.boolean(input, BooleanOperation::Intersection)?;
                if current.is_empty()? {
                    return Err(CommandError::NothingIntersected);
                }
            }
            continue;
        }
        let mut retained = Vec::new();
        for owner in owners {
            let keep = if input_inside {
                inputs[owner].boundary_contact(input, tolerance)?
            } else {
                !covered_by(input, &inputs[owner])?
            };
            if keep {
                retained.push(owner);
            }
        }
        retained.push(i);
        owners = retained;
        current = current.boolean(input, BooleanOperation::Intersection)?;
        if current.is_empty()? {
            return Err(CommandError::NothingIntersected);
        }
        interacted = true;
    }
    if !interacted {
        return Err(CommandError::NothingIntersected);
    }
    let result = parts(&current, tolerance)?;
    let owner = owners[0];
    let text = if result.len() == 1 {
        objects[*owners.last().unwrap()]
            .geometry_user_text()
            .clone()
    } else {
        BTreeMap::new()
    };
    Ok(result
        .into_iter()
        .map(|b| (objects[owner].id(), Geometry::Brep(b), text.clone()))
        .collect())
}

#[cfg(test)]
mod tests;
