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
project's licence (`MIT OR Apache-2.0`). The designs in `fusion/dimensions/` were made for this
project, from plain shapes, to show how a sketch keeps its dimensions and constraints.

| File | Contains |
|---|---|
| `fusion/dimensions/study.f3d`, `study2.f3d` | a sketch for each kind of dimension and constraint, named after it; no body |
| `fusion/dimensions/plate.f3d` | a rectangle centred by its diagonal, sized by user parameters, a hole and a round boss cut |
| `fusion/dimensions/bracket.f3d` | an angle, a sketch fillet, a hole in a sketch with projected edges |
| `fusion/dimensions/step.f3d`, `trapezoid.f3d` | a turned stepped profile; symmetry about a construction line |
| `fusion/dimensions/link2.f3d` | an arc that stands on the origin and is not held there |
| `fusion/dimensions/nut.f3d` | a hexagon (not read) with a bore that follows its diameter |
| `fusion/Plant Platform.f3d` | an extrude of two bodies, a join that makes them one, a cut, a chamfer, a circular pattern and a Combine of its copies |
