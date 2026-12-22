# Modeling The Part

[Build Viboceros](../README.md#build-and-run), then run these commands from
the checkout. The [Python example](../examples/the_part.py) uses the regular
modeling commands in an empty document. The four builds below need only the
local SDK.

```sh
python3 -m examples.the_part cage cage.3dm --full
python3 -m examples.the_part band flange.3dm --full
python3 -m examples.the_part shoulder shoulder.3dm
python3 -m examples.the_part housing housing.3dm
```

Omit `--full` on the cage or flange to make a single 45° or 60° sector.
The shoulder and housing always go all the way around. Each run checks the
result, saves it, reopens it in a fresh process and checks edge pairing again.
Dimensions are in mm and absolute tolerance is 0.00002 mm.

| Feature | Faces | Paired edges | Construction |
| --- | ---: | ---: | --- |
| Cage | 444 | 1,304 | Revolve the stock. Round eight connected recess cutter edges together with `FilletEdge` R3 and `Corner=Ball`. Apply `FilletCorners` to two triangular sketches per drafted aperture, then straight `Loft` and `Cap`. Pattern tools and radial drills. |
| Flange | 298 | 978 | Round one sharp pitch at R6, join the root arcs and round their junctions at R5. Array eighteen pitches. Extrude the planar annulus with `SplitAtTangents=Yes`. Fillet four radial edges of a wedge cutter at R3, cut the windows and drill through their edges. |
| Shoulder | 124 | 359 | Turn the meridian and use `FilletEdge` on two circular rims at R6 and R3. Cut fifteen R2 pilot bores through the cone and twelve drafted R3 windows through the skirt. |
| Housing | 879 | 2,656 | Extend the machined shoulder up through the cage and union it with the flange. Subtract all 102 remaining patterned tools in one ordered `BooleanDifference`. |

The recess radius uses the full depth of the cut. Rounding the untrimmed tool
avoids a zero-width face in the stock. The archived Rhino 8 comparison also
rejected a post-cut R3 fillet on this feature.

The housing uses simplified stock. It omits the helical bore, gussets, fins,
inclined bosses, engraving and secondary blends. The checks cover topology
and replay. They do not certify dimensional parity with the complete assembly.

## Flange with a measured bore

The optional cutter is a separate 3DM containing one closed solid, covering
angles 0° to 60° and extending beyond both ends of the stock at Z0 and Z25.
It is specific to the measured part and is not included in the repository.

```sh
python3 -m examples.the_part band foot.3dm --bore-cutter bore-cutter.3dm
```

This starts the scalloped stock at R73.8 and cuts two rounded slots, all
three mounting bores and the helical profile. The measured sector test
produced one 61-face body with 198 paired edges after readback.

For the archived revision 5 foot sketch, combine the decimal grid and
measured heights with `np.unique(np.round(heights, 12))` **before** cubic
interpolation in `sector_bore.py`. Otherwise 0.6 and its neighboring binary
float become distinct stations, folding the interpolated wall. The original
sketch covers −31° to 31°. Rotate its cutter 30° about Z for the sector above.
