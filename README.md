# autodesk-import.zip: a build of the branch `main`

An unofficial build of the SolidCraft plugin from this fork, for trying the Fusion features of
[patrickiel/solidcraft-autodesk-import#20](https://github.com/patrickiel/solidcraft-autodesk-import/issues/20)
on top of the official 0.5.1. The official releases are at
[patrickiel/solidcraft-autodesk-import](https://github.com/patrickiel/solidcraft-autodesk-import/releases).

- Built from commit `f3e15fbbb906f8eb79e724755d1985cbe2069b34`. The code targets SolidCraft 0.72.1; it was tested on 0.73.0 only.
- It carries the version number 0.5.1, the same as the code it is based on: it is not the official 0.5.1.
- New: the dimensions and constraints of a Fusion sketch open as editable ones when that gives
  the stored solid; else the sketch stays fixed as before. Not read yet: polygons, offsets of
  curves, ellipses, links to projected curves.
- SHA-256: `90c6c1580baf02f8b235b12e6a034a4eec3b23f8a5077cf99d7b3e0e948c7f32`
- Tested: `solidcraft-cli plugin check` and an import of the five designs of
  the branch `sample-files`, each opened with its feature history, and 24 changes
  of a sketch dimension in plain test parts, each with the expected volume. The project's full corpus of
  designs was not run.

Install: download `autodesk-import.zip`, then in SolidCraft Preferences > Plugins >
Install plugin….

Licensed as the project is (`LICENSE-MIT`, `LICENSE-APACHE`); the libraries in it are listed
in `THIRD-PARTY-NOTICES.md`.
