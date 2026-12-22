//! Stage union components, ownership and participating boundaries.
use super::*;

pub(crate) struct UnionOutput {
    pub copies: Vec<Output>,
    pub consumed: Vec<ObjectId>,
}

pub(crate) fn union(
    breps: &[&Brep],
    objects: &[&viboceros_document::Object],
    merge: bool,
    tolerance: Tolerance,
) -> Result<UnionOutput, CommandError> {
    let inputs = validated_inputs(breps, tolerance)?;
    let native = &inputs.solids;
    let mut parents = (0..breps.len()).collect::<Vec<_>>();
    let mut touching = vec![false; breps.len()];
    let mut equal = vec![vec![false; breps.len()]; breps.len()];
    for a in 0..breps.len() {
        for b in a + 1..breps.len() {
            // Expanded face bounds include tolerance. Only overlapping
            // operands need Difference to distinguish enclosure and equality.
            if inputs.disjoint(a, b) {
                continue;
            }
            let covered_a = covered_by(&native[a], &native[b])?;
            if covered_a && covered_by(&native[b], &native[a])? {
                equal[a][b] = true;
                equal[b][a] = true;
            } else if native[a].boundary_contact(&native[b], tolerance)? {
                touching[a] = true;
                touching[b] = true;
            } else if !covered_a && !covered_by(&native[b], &native[a])? {
                continue;
            }
            let x = root(&parents, a);
            let y = root(&parents, b);
            parents[y] = x;
        }
    }
    let mut groups = BTreeMap::<usize, Vec<usize>>::new();
    for i in 0..breps.len() {
        groups.entry(root(&parents, i)).or_default().push(i);
    }
    let mut copies = Vec::new();
    let mut consumed = Vec::new();
    for group in groups.values().filter(|g| g.iter().any(|&i| touching[i])) {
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
            // The complete boundary already participated in a face
            // contact query. Only compound inputs need another query to
            // identify which of their individual shells touched.
            if touching[i] && breps[i].edge_connected_face_components().len() == 1 {
                active.push(Rc::clone(&native[i]));
                continue;
            }
            for Boundary { solid: shell, .. } in shells(breps[i], &native[i], tolerance)? {
                for &j in group {
                    if i != j
                        && !inputs.disjoint(i, j)
                        && shell.boundary_contact(&native[j], tolerance)?
                    {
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
