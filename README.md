# autodesk-import.zip: a build of the branch `main`

An unofficial build of the SolidCraft plugin from this fork, for trying the Fusion features of
[patrickiel/solidcraft-autodesk-import#20](https://github.com/patrickiel/solidcraft-autodesk-import/issues/20)
on top of the official 0.5.1. The official releases are at
[patrickiel/solidcraft-autodesk-import](https://github.com/patrickiel/solidcraft-autodesk-import/releases).

- Built from commit `325c79ec8175493b2149307eca9e4a8fb98429dd`. The code targets SolidCraft 0.72.1; it was tested on 0.73.0 only.
- It carries the version number 0.5.1, the same as the code it is based on: it is not the official 0.5.1.
- New: nearly all relations, dimensions and curves of a Fusion sketch open as editable ones, with
  their parameters, when that gives the stored solid: now also polygons, offsets, patterns,
  ellipses and control-point splines. Splines through points, conics and edges taken from a body
  stay fixed; the rest of their sketch follows, and the import report names them.
- SHA-256: `d3307f8d7d30225bc51ae047b8e55c0dbe281e1e496098b441ca5650cc75b39c`
- Tested: `solidcraft-cli plugin check` and an import of the five designs of
  the branch `sample-files`, each opened with its feature history, and 250 changes
  of one parameter in 46 plain test sketches: 209 give Fusion's volume and position. The others are
  the fixed curves above, sketches that are not fully dimensioned, and one unsuitable test. The project's full corpus of
  designs was not run.

Install: download `autodesk-import.zip`, then in SolidCraft Preferences > Plugins >
Install plugin….

Licensed as the project is (`LICENSE-MIT`, `LICENSE-APACHE`); the libraries in it are listed
in `THIRD-PARTY-NOTICES.md`.
