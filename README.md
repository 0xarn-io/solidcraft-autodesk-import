# autodesk-import.zip: a build of the branch `main`

An unofficial build of the SolidCraft plugin from this fork, for trying the Fusion features of
[patrickiel/solidcraft-autodesk-import#20](https://github.com/patrickiel/solidcraft-autodesk-import/issues/20)
on top of the official 0.5.1. The official releases are at
[patrickiel/solidcraft-autodesk-import](https://github.com/patrickiel/solidcraft-autodesk-import/releases).

- Built from commit `066d042e9e32f0e12e5592a5a1ee726035e64f36`. The code targets SolidCraft 0.72.1; it was tested on 0.73.0 only.
- It carries the version number 0.5.1, the same as the code it is based on: it is not the official 0.5.1.
- New: lines, circles and arcs a Fusion sketch projects from a body or from another sketch follow
  the edge they are taken from, and fillets and chamfers stay on their edges when the body
  changes size, when that gives the stored solid. Fillets and chamfers without their tangent
  chain keep their history on SolidCraft 0.73.0.
- As before: nearly all relations, dimensions and curves of a Fusion sketch open as editable ones,
  with their parameters. Splines through points, conics and projected ellipses and splines stay
  fixed; the rest of their sketch follows, and the import report names them.
- SHA-256: `d076d4ec640a333d1bd59fc481585a59ab56b7cb848b458dfe15c9bd03086243`
- Tested: `solidcraft-cli plugin check` and an import of the five designs of
  the branch `sample-files`, each opened with its feature history, and changes of
  one parameter in plain test designs, compared with Fusion's volume and centre: 43 of 43 with
  projected edges, 73 of 73 with fillets and chamfers, 166 of 205 in 46 other sketches (the
  earlier "209 of 250" here counted the unchanged designs too). The other 39 are the fixed curves above,
  sketches that are not fully dimensioned, and holes moved onto the rim. The project's full corpus of
  designs was not run.

Install: download `autodesk-import.zip`, then in SolidCraft Preferences > Plugins >
Install plugin….

Licensed as the project is (`LICENSE-MIT`, `LICENSE-APACHE`); the libraries in it are listed
in `THIRD-PARTY-NOTICES.md`.
