# Planar surface construction

[PlanarSrf behavior and qualification](commands/planar-srf.md) ·
[Native modeling](native-modeling.md)

The planner distinguishes stored seam parity from whole-loop hole admission,
isolates source planes and preserves Rhino's observed duplicate-encoding
behavior. It admits each profile once as a native curve. Each output region
has one outer loop and its assigned holes.

SMLib builds the region with `CreatePlanarFacesWith3DCurves`. When the
high-level constructor rejects a concave profile or changes the number of
loops, the planner supplies explicit UV topology to the SMLib sheet importer.
Both routes require a validated native export with the requested loop count.
The receiving B-rep gets the document tolerance explicitly because the upstream
wrapper ignores its numeric tolerance argument.

[PlanarMesh](commands/planar-mesh.md) uses the same construction with a
different containment rule. Contacting boundaries stay independent. Candidates
must pass native coplanarity and strict containment before becoming holes.

Repeated polygon hole loops remain in the model. Triangulation coalesces only
identical sampled polygon walks, keeping constraints and area audits on their
geometric region. The boundary audit shares a witness only between complete
identical same-face linear edges; a shared segment cannot hide a missing hole.
For crossing sibling holes, a constrained arrangement adds mesh intersection
vertices while retaining every exact model loop. See [crossing-hole qualification](commands/planar-crossings.md).

The [original six-case comparison](smlib-planar-comparison.json) remains immutable
as a record of the previous builds. The [expanded validation](planar-regions-validation.json)
retains full native definitions, independent overlap/contact/plane cases,
application history, output archives and normal-mesh checks. These checks do not
establish arbitrary self-intersection handling or complete native parameter and
performance parity.
