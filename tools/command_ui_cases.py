"""Small, disposable documents for the command UI audit."""

from pathlib import Path

LINE = "Line 1,0,0 3,0,0"
PLANE = "Plane 0,0,0 3,2,0"
MESH = "MeshBox 0,0,0 3,3,0 3"
CURVE = "ControlPointCurve 3 0,0,0 1,2,0 2,2,0 3,0,0 4,1,0"
POLYLINE = "Polyline 0,0,0 2,1,0 3,0,0 5,0,0"
CIRCLE = "Circle 0,0,0 2"

# These commands require arguments on the same line. Exercise a valid call
# whenever an empty invocation reports missing arguments.
ARGUMENTS = {
    "Array": "2 2 1 5 5 0",
    "ArrayLinear": "3 0,0,0 0,3,0",
    "ArrayPolar": "4 0,0,0 360",
    "ChangeDegree": "4",
    "ChangeLayer": "Audit",
    "ControlPointCurve": CURVE.partition(" ")[2],
    "CopyToLayer": "Audit",
    "CreaseSplitting": "Enable",
    "DisableOsnap": "Disable",
    "Export3dm": "export.3dm",
    "ExportStep": "export.step",
    "ExportStl": "export.stl",
    "ExtendSrf": "Edge=East Distance=2",
    "ExtractMeshFacesByArea": "LargerThan=1 MakeCopy=Yes",
    "ExtractMeshFacesByAspectRatio": "AspectRatio=1 MakeCopy=Yes",
    "ExtractMeshFacesByEdgeLength": "EdgeLength=1 Select=Longer MakeCopy=Yes",
    "ExtractSubCrv": "Segments=0,2 Copy=Yes",
    "ExtrudeMesh": "2 Faces=0",
    "Import3dm": "input.3dm",
    "ImportStep": "input.step",
    "ImportStl": "input.stl",
    "Open3dm": "input.3dm",
    "Options": "View Zoom ScaleFactor=1.2",
    "OrthoAngle": "45",
    "OrthoSnapToCPlaneZ": "Enable",
    "PatchSingleFace": "Vertices=0,1,2",
    "ReadViewportsFromFile": "input.3dm",
    "SaveAs": "saved.3dm",
    "SelBlockInstanceNamed": "Part",
    "SelColor": "0,0,0",
    "SelGroup": "Assembly",
    "SelID": "{id}",
    "SelKey": "part",
    "SelKeyValue": "part sample",
    "SelLayer": "Default",
    "SelLayerNumber": "0",
    "SelName": "sample",
    "SelShortCrv": "10",
    "SelSmall": "10",
    "SelValue": "sample",
    "SetActiveViewport": "Top",
    "SetDisplayMode": "Mode=Shaded",
    "SetMaximizedViewport": "Top",
    "SetObjectColor": "12,34,56",
    "SetObjectName": "sample",
    "SetOrtho": "On",
    "SetPlanar": "On",
    "SetSnap": "On",
    "SetUserText": "part sample",
    "SmartTrack": "On",
    "SnapToMeshes": "Enable",
    "ViewportProperties": "Title Audit",
}


def with_arguments(model, name):
    model.new()
    source = LINE
    if "Mesh" in name or name == "ExportStl":
        source = "MeshBox 0,0,0 6,3,0 2"
    elif name in ("ExtendSrf", "ImportStep", "ExportStep"):
        source = PLANE
    elif name == "ChangeDegree":
        source = CURVE
    elif name == "ExtractSubCrv":
        source = POLYLINE
    elif name == "PatchSingleFace":
        source = "MeshPlane 0,0,0 3,3,0 XCount=1 YCount=1"
    obj, = model.run(source).added
    model.select(obj)
    if name in ("ChangeLayer", "CopyToLayer"):
        model.run("Layer New Audit")
    elif name in ("Import3dm", "Open3dm", "ReadViewportsFromFile", "ImportStep", "ImportStl"):
        if name == "ImportStl":
            model.run(MESH)
        model.export(Path(ARGUMENTS[name]).resolve())
        model.new()
    elif name.startswith("Sel"):
        if name == "SelGroup":
            model.run("Group Assembly")
        elif name == "SelBlockInstanceNamed":
            model.run("Block 0,0,0 Part")
        else:
            model.run("SetObjectName sample", "SetUserText part sample")
        model.select()
    return model.run(f"{name} {ARGUMENTS[name].format(id=obj)}")


# A removed button cannot be found by enumerating the current UI.
# Keep independent expectations for key workflows.
REQUIRED = {
    "3DFace": "Output PolygonType Mode FromEdge Append",
    "Arc": "StartPoint Tangent Extension",
    "Circle": "2Point 3Point Tangent Vertical Deformable",
    "Connect": "Join ExtendArcsBy ExtendOtherCurvesBy SubCrv",
    "CPlane": "World View Curve Object Surface 3Point",
    "CurveBoolean": "SubCrv CombineRegions SimplifyCurves Output DeleteInput",
    "Extend": "Type Join ExtensionLength",
    "Line": "Tangent Perpendicular BothSides Normal",
    "MeshFromLines": "MaxSidesPerFace DeleteInput OutputLayer",
    "SelChain": "Direction ChainContinuity GapTolerance AngleTolerance",
    "SubCrv": "Mode FromMidpoint Copy",
    "Sweep1": "ChainEdges",
    "Sweep2": "ChainEdges",
    **dict.fromkeys(("InsertEditPoint", "InsertKink", "InsertKnot", "RemoveKnot"), "SubCrv"),
    **dict.fromkeys(("SelWindow", "SelCrossing", "SelRectangular", "SelCircular", "Lasso",
                     "SelBoundary", "SelBox", "SelVolumeSphere", "SelVolumeObject",
                     "SelVolumePipe"), "Window Crossing InvertWindow InvertCrossing"),
}


# Prompts reached after source selection or a sequence of mode changes.
# Each case must expose the listed choices. Also test every other button in
# that state, including overflow entries.
SOURCES = {
    **dict.fromkeys(("ExtrudeCrv", "ExtrudeCrvToPoint", "Revolve", "Mirror",
                     "Move", "Orient", "Orient3Pt", "Align", "Rotate", "Scale",
                     "Shear", "Copy", "Offset", "Project", "Ribbon"), LINE),
    **dict.fromkeys(("ExtrudeSrf", "ExtrudeSrfToPoint", "OffsetSrf", "Dir"), PLANE),
    "OffsetMesh": MESH,
    "CrvSeam": CIRCLE,
    "CurveBoolean": CIRCLE,
}

STAGES = {
    "Line": [("Tangent", "Point"), ("Perpendicular", "Point")],
    "Circle": [("Tangent", "Point"), ("0,0,0", "Radius Diameter")],
    "Arc": [("StartPoint 0,0,0", "Direction ThroughPoint Center")],
    "Rectangle": [("Center", "3Point")],
    "3DFace": [("Output", "Mesh SubD"), ("PolygonType", "Triangle Quad Ngon"),
               ("Mode", "SingleFace MultipleFaces")],
    "CPlane": [("World", "Top Front Back Right Left Bottom"),
               ("3Point 0,0,0", "Vertical ZAxis")],
    "SelChain": [("ChainContinuity", "Position Tangency Curvature"),
                 ("Direction", "Forward Backward Both")],
    "Sweep1": [("ChainEdges", "Direction ChainContinuity AutoChain")],
    "Sweep2": [("ChainEdges", "Direction ChainContinuity AutoChain")],
    "Connect": [("ExtendArcsBy", "Arc Line"), ("ExtendOtherCurvesBy", "Line Smooth")],
    "Extend": [("Type", "Arc Line Natural Smooth"), ("Join", "Merge Yes No")],
    "Offset": [("Corner", "Sharp Round Smooth Chamfer None"), ("Cap", "Flat Round None")],
    "OffsetMesh": [("DirectionMethod", "UseVertexNormals UserSelectedDirection")],
    "EvaluatePt": [("CoordinateSystem", "CPlane World"), ("Style", "Leader Dot")],
    "Ribbon": [("Corner", "Sharp Round Smooth Chamfer None"), ("OutputLayer", "Input Current")],
    "SetView": [("World", "Top Front Right")],
    "Volume": [("Units", "Meter Millimeter")],
    "Parabola3Pt": [("Mode", "Focus Vertex ThroughPoint"), ("PickOrder", "Default EndsFirst EndsLast")],
    "ExtrudeCrv": [("1,2,0 Output=SubD", "BothSides DeleteInput Output")],
    "Dir": [("Mode", "FlipNormal FlipU FlipV SwapUV")],
}


# Exercise the step after accepting picked objects. Six commands that need
# specific mesh topology use in-memory meshes in object_selection/sources/tests.rs.
PAIR = ("Line 0,0,0 2,0,0", "Line 0,0,0 0,3,0")
PICK_THEN_CONTINUE = {
    **dict.fromkeys(("ExtrudeCrv", "ExtrudeCrvToPoint", "Revolve", "Split"), (LINE,)),
    "Trim": PAIR,
    **dict.fromkeys(("DupEdge", "DupFaceBorder", "ExtractIsocurve"), (PLANE,)),
    **dict.fromkeys(("DeleteFaces", "CollapseMeshEdge", "DupMeshEdge", "DupMeshHoleBoundary",
                     "ExtractConnectedMeshFaces", "ExtractMeshFaces", "ExtractMeshPart",
                     "FillMeshHole", "SplitMeshEdge", "SwapMeshEdge"), (MESH,)),
}
PICK_THEN_APPLY = {
    "BoundingBox": (PLANE,),
    **dict.fromkeys(("GetUserText", "Group", "Hide", "Lock", "Isolate",
                     "IsolateLock", "ProjectToCPlane", "CrvEnd", "CrvStart"), (LINE,)),
    **dict.fromkeys(("Ungroup", "UngroupAll"), (LINE, "SelAll", "Group")),
    **dict.fromkeys(("Explode", "CloseCrv", "CurveThroughPolyline", "FitCrv"), (POLYLINE,)),
    "CurveThroughPt": ("Point 0,0,0", "Point 1,0,0", "Point 2,1,0", "Point 3,2,0"),
    **dict.fromkeys(("EdgeSrf", "ExtrudeCrvAlongCrv", "Intersect", "TweenCurves"), PAIR),
    "MakeNonPeriodic": (CIRCLE, "SelAll", "MakePeriodic"),
    "MakePeriodic": (CIRCLE,),
    "MakeUniform": (CURVE,),
    "RemoveMultiKnot": (CURVE, "SelAll", "InsertKnot 0.5 Multiplicity=2"),
    **dict.fromkeys(("MakeUniformUV", "DupBorder", "ExtractWireframe", "Mesh"), (PLANE,)),
    **dict.fromkeys(("AlignVertices", "CombineIdenticalMeshVertices", "ExtractMeshEdges",
                     "MatchMeshEdge", "Unweld", "Weld"), (MESH,)),
}
