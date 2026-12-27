# Fixtures

Inventor 2024 parts made by the project's author and published with the project under its licence
(`MIT OR Apache-2.0`). Unlike `corpus/inventor/files/`, these are part of the repository.

`nist/` holds third-party parts in the public domain (NIST PMI test cases, Inventor 2021); see
`nist/README.md` for their source and licence. They are not under the project's licence.

| File | Contains |
|---|---|
| `seitenteil.ipt` | two extrudes, three fillets, a sketch on a face |
| `verbinder copy.ipt` | one symmetric extrude |
| `verbinder.ipt` | three extrudes, a mirror, two fillets |
| `bar.ipt` | arcs, tangency, symmetry, two extrudes, fillets, a hole, a mirror (not fully imported yet) |

`fusion/` holds a Fusion design its author gave for issue 18, to be published here under the
project's licence (`MIT OR Apache-2.0`). The designs in `fusion/dimensions/`, `fusion/appearances/`, `fusion/joints/`, `fusion/meshes/`, `fusion/pictures/` and `fusion/views/` were made for this
project, from plain shapes, to show how a sketch keeps its dimensions and constraints.

| File | Contains |
|---|---|
| `fusion/dimensions/study.f3d`, `study2.f3d` | a sketch for each kind of dimension and constraint, named after it; no body |
| `fusion/dimensions/plate.f3d` | a rectangle centred by its diagonal, sized by user parameters, a hole and a round boss cut |
| `fusion/dimensions/bracket.f3d` | an angle, a sketch fillet, a hole in a sketch with projected edges |
| `fusion/dimensions/step.f3d`, `trapezoid.f3d` | a turned stepped profile; symmetry about a construction line |
| `fusion/dimensions/link2.f3d` | an arc that stands on the origin and is not held there |
| `fusion/dimensions/nut.f3d`, `hexnut.f3d` | a hexagon of the polygon tool, alone and sized, with a bore |
| `fusion/dimensions/symcurves.f3d`, `lindia.f3d`, `equalell.f3d` | symmetry of lines and circles; linear diameters; two ellipses and a tangent |
| `fusion/dimensions/tandist.f3d`, `cirfar.f3d`, `drivenkinds.f3d` | distances to a circle's near and far tangent; each kind of driven dimension |
| `fusion/dimensions/framein.f3d`, `slotoff.f3d` | an offset inwards of a rectangle; one of a slot |
| `fusion/dimensions/rectext.f3d`, `rectsym.f3d`, `patshape.f3d`, `circpart.f3d` | patterns: over an extent, to both sides, of a shape, over a part of a turn |
| `fusion/dimensions/cvspline.f3d`, `fitspline.f3d` | a spline by control points; one through points (held fixed) |
| `fusion/dimensions/onface.f3d`, `untied.f3d` | a sketch on a face with projected edges; points at one place that nothing ties |
| `fusion/dimensions/pjface.f3d`, `pjvert.f3d`, `pjsk.f3d` | a circle placed from a face's projected outline; from a projected corner; from the projected lines of another sketch |
| `fusion/dimensions/plshift.f3d`, `plang.f3d`, `plmid.f3d` | sketches on a construction plane: beside a face; at an angle about an edge; half way between two faces |
| `fusion/dimensions/plpts.f3d`, `pledges.f3d`, `plpath.f3d`, `xnorm.f3d` | sketches on a plane through three corners, through two edges, across an edge at a quarter; a pattern about an axis square to a face at a corner |
| `fusion/dimensions/tooffs.f3d`, `startface.f3d`, `miroff.f3d` | an extrude past a construction plane; one from a face; a mirror about a plane beside a face |
| `fusion/dimensions/blends.f3d` | a fillet of two sets; a chamfer of two distances without its tangent chain, on an edge that runs into a rounded corner |
| `fusion/dimensions/xsym.f3d`, `xtwo.f3d`, `rvsym.f3d` | a symmetric pattern about a bore; one about a construction axis where two planes meet; a revolve to both sides |
| `fusion/dimensions/points.f3d`, `points2.f3d` | construction points on a body and a named plane; on a sketch, an axis along an edge and the origin's axes |
| `fusion/dimensions/hpts.f3d`, `hbore.f3d`, `hedgecb.f3d` | holes on sketch points, on the centre of a bore's edge, at distances from two edges |
| `fusion/dimensions/mvxyz.f3d`, `mvalong.f3d`, `mvrot.f3d`, `drafts.f3d` | Moves by distances, along an edge, about an edge; a draft of class version 6 |
| `fusion/dimensions/mvcon.f3d`, `mvsketch.f3d` | Moves from a point to a point: a corner to a construction point; between points of two sketches |
| `fusion/appearances/kinds.f3d` | four bodies: a metal, a see-through, a wood and a carbon fibre appearance |
| `fusion/appearances/priority.f3d` | a component placed twice, one placement with an appearance; in it a body with one of its own and a face with another, and a body with none |
| `fusion/joints/limits.f3d` | a cylindrical joint: one freedom with two limits, one with one |
| `fusion/joints/linked.f3d` | a revolute joint whose offset and angle follow user parameters, one more, a motion link between them |
| `fusion/joints/kinds.f3d` | a joint to the root's own body, a slider, a suppressed ball, a rigid group, a grounded part |
| `fusion/joints/nested.f3d` | a component placed twice with a joint inside; two joints of the root to parts in it |
| `fusion/pictures/planes.f3d` | a canvas on a construction plane above a block, one on its side, a decal on its top |
| `fusion/pictures/suppressed.f3d` | a canvas and a decal, and a suppressed one of each |
| `fusion/pictures/mirrored.f3d` | a canvas turned upside down |
| `fusion/meshes/two.f3d` | a cylinder beside two mesh bodies, of 4 and of 264 triangles |
| `fusion/meshes/moved.f3d` | a mesh body turned and moved |
| `fusion/meshes/tessellated.f3d` | two cylinders, one made a mesh by a Tessellate |
| `fusion/views/bodies.f3d` | a hidden folder of bodies, a hidden body in a component and a hidden placement of it |
| `fusion/views/names.f3d` | bodies, sketches and features the user named, two bodies of one name in two components |
| `fusion/views/items.f3d` | hidden sketches, construction plane, axis and point, a hidden placement two levels down |
| `fusion/pictures/decals.f3d` | a decal turned by 0.4, one over the edge of its face, one on a cylinder |
| `fusion/features/filvarm.f3d` | a fillet of 2 to 5 mm along one edge, 4 mm at 0.4 of it |
| `fusion/features/loft3.f3d`, `loftpt.f3d` | a loft through three circles; one from a square to a point |
| `fusion/features/sweeptwist.f3d` | a square swept along a line with a twist |
| `fusion/features/combine.f3d` | two boxes combined to what they have in common |
| `fusion/features/patch.f3d`, `stitch.f3d` | a circle's patch thickened; a circle extruded as a surface, two patches on its ends, sewn to a solid |
| `fusion/features/pathpattern.f3d`, `pathstart.f3d` | a peg repeated along a line and an arc, turned along them; one that starts within its path |
| `fusion/features/offsetsurface.f3d` | the top of a box offset as a surface, then thickened |
| `fusion/features/replaceface.f3d` | the top of a box replaced by a construction plane above it |
| `fusion/features/apart.f3d` | a boss on a plate repeated three times about the plate's edge, the last copy beside the plate |
| `fusion/dimensions/conic.f3d` | a sketch closed by a conic of rho 0.5 |
| `fusion/features/web.f3d` | a web of 5 mm depth across an open box |
| `fusion/features/sweeptaper.f3d` | a rectangle swept along a line with a taper |
| `fusion/features/sweepgroove.f3d` | a groove cut round a closed path in a plate |
| `fusion/features/sweeprail.f3d`, `sweepparallel.f3d` | a rectangle swept along a line and stretched toward a guide rail; a circle held parallel to itself |
| `fusion/features/surfaceonly.f3d`, `extend.f3d`, `trim.f3d` | a swept surface and no solid; an extruded surface made longer by an Extend; one cut at another by a Trim |
| `fusion/features/sweepsurface.f3d` | an arc swept as a surface, then thickened |
| `fusion/features/pipepart.f3d`, `pipesquare.f3d`, `pipetriangle.f3d` | a pipe over 0.8 of its path; a square tube round a corner; a triangular bar |
| `fusion/features/boundaryfill.f3d`, `boundaryfillremoved.f3d` | two cells of a block and a cylinder parted by a plane, filled; one cell of two blocks that go with it |
| `fusion/features/chamfercorner.f3d`, `chamfermitre.f3d` | a box, the three edges of one corner chamfered by 3 mm: a flat face across the corner; the planes meet in a point |
| `fusion/features/timelinegroup.f3d` | two components with a block each, all but the first item in one timeline group |
| `fusion/features/tobody.f3d` | a block from 8 to 20 mm and an extrude from a plane at 30 mm to that body |
| `fusion/features/threadpart.f3d` | a cosmetic thread of 12 mm, 2 mm in from the top of a shaft of 10 × 30 mm |
| `fusion/features/threadleft.f3d` | a left-handed modelled thread of 5 mm at the top of a shaft of 10 × 8 mm |
| `fusion/features/drafttwo.f3d` | two faces drafted by 5° and 8° on the two sides of a plane |
| `fusion/Plant Platform.f3d` | an extrude of two bodies, a join that makes them one, a cut, a chamfer, a circular pattern and a Combine of its copies |
