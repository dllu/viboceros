# Modeling The Part

[Build Viboceros](../README.md#build-and-run), then run these commands from
the checkout. The [Python example](../examples/the_part.py) uses the regular
modeling commands in an empty document. The builds below need only the
local SDK.

```sh
python3 -m examples.the_part cage cage.3dm --full
python3 -m examples.the_part band flange.3dm --full
python3 -m examples.the_part shoulder shoulder.3dm
python3 -m examples.the_part housing housing.3dm
python3 -m examples.ribbed_housing ribbed.3dm
python3 -m examples.ribbed_housing integrated.3dm --gussets
```

Omit `--full` on the cage or flange to make a single 45° or 60° sector.
The shoulder and housing always go all the way around. Each run checks the
result, saves it, reopens it in a fresh process and checks edge pairing again.
Use a `.step` output name to test editable STEP. The basic and gusseted
housings both retained the face and edge counts below in 3DM and STEP.
Viboceros writes these STEP models as shells and recovers one closed B-rep
on import. Other readers may require sewing. Dimensions are in mm. The
document tolerance is 0.00002 mm and STEP records any larger inherited
edge or vertex tolerance in its uncertainty field.

| Feature | Faces | Paired edges | Construction |
| --- | ---: | ---: | --- |
| Cage | 444 | 1,304 | Revolve the stock. Round eight connected recess cutter edges together with `FilletEdge` R3 and `Corner=Ball`. Apply `FilletCorners` to two triangular sketches per drafted aperture, then straight `Loft` and `Cap`. Pattern tools and radial drills. |
| Flange | 298 | 978 | Round one sharp pitch at R6, join the root arcs and round their junctions at R5. Array eighteen pitches. Extrude the planar annulus with `SplitAtTangents=Yes`. Fillet four radial edges of a wedge cutter at R3, cut the windows and drill through their edges. |
| Shoulder | 124 | 359 | Turn the meridian and use `FilletEdge` on two circular rims at R6 and R3. Cut fifteen R2 pilot bores through the cone and twelve drafted R3 windows through the skirt. |
| Housing | 879 | 2,656 | Extend the machined shoulder up through the cage and union it with the flange. Subtract all 102 remaining patterned tools in one ordered `BooleanDifference`. |
| [Ribbed housing](../examples/ribbed_housing.py) | 1,156 | 3,418 | Turn the R32.5 fin profiles through 1.04° with `SplitAtTangents=Yes`. Cap and array four fins six times. Turn the six inclined and six radial bearing seats, round the inclined necks at R3 and drill each seat along its own axis. |
| Ribbed housing with gussets | 1,336 | 3,873 | Leave stock inside the cone. Add fifteen rounded clearance tools to the final subtraction for 117 cutters in all. |

The recess radius uses the full depth of the cut. Rounding the untrimmed tool
avoids a zero-width face in the stock. The archived Rhino 8 comparison also
rejected a post-cut R3 fillet on this feature.

The ribbed example keeps the radial fin boundaries on the seating plane with
`BooleanUnion MergeCoplanarFaces=No`. Merging this plane can leave an interior
seam that OpenNURBS rejects. Only `--gussets` includes the inner webs. All
housings use simplified stock and omit the helical bore, engraving and
secondary blends. The checks cover topology and replay. They do not certify
dimensional parity with the complete assembly.

## Inner gussets

The [gusset example](../examples/gussets.py) cuts and drills all fifteen webs
in one `BooleanDifference`. Run `python3 -m examples.gussets gussets.3dm` or
save the 24° clearance tool separately for design iterations.

```sh
python3 -m examples.gussets gusset-tool.3dm --tool-only
python3 -m examples.gussets gussets.3dm --tool gusset-tool.3dm
```

Use `Revolve` and `Cap` for the clearance, then `FilletEdge` R6 at the throat.
Subtract an extruded R8 nose profile. Round its three roots together with
`FilletEdge` R3 and repeat the cutter with `ArrayPolar`. Put the stock seam at
−30° on a pitch boundary. A seam inside a pitch can produce a zero-area
loop between successive cuts. The reopened tool had 17 faces and 41 paired
edges. The drilled shoulder had 206 faces and 502 paired edges.

## Flange with a measured bore

The [optional cutter example](../examples/helical_bore.py) requires NumPy,
SciPy and the radial gauge table in the revision 5 foot directory. It reads
only the dimensions from `bore_measurements.py`. No STEP file is required.

```sh
PYTHONPATH=../viboceros-thepart/revision5/foot python3 -m examples.helical_bore bore.3dm
python3 -m examples.the_part band foot.3dm --bore-cutter bore.3dm
```

One spline wall covers −1° to 61°. Join it to two ruled radial sides, then
use `Cap` for both ends. The resulting five-face tool extends past Z0 and Z25.
The band starts with an R73.8 pilot bore. It takes two rounded slots, all
three mounting drills and the helical cutter in one subtraction. The reopened
sector had 55 faces and 174 paired edges.

Use integer tenths for the height grid before combining it with the measured
stations. The archived `sector_bore.py` produced separate heights for 0.6 and
its neighboring binary float. Interpolating that tiny interval folded the
wall. For that earlier five-panel sketch, deduplicate the heights with
`np.unique(np.round(heights, 12))` before interpolation and rotate the cutter
30° about Z for this sector. The earlier tool gave 61 faces and 198 paired
edges with the same slot and drill operations.
