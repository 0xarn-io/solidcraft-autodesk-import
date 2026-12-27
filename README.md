# autodesk-import.zip: a build of the branch `main`

An unofficial build of the SolidCraft plugin from this fork, for trying the Fusion features of
[patrickiel/solidcraft-autodesk-import#20](https://github.com/patrickiel/solidcraft-autodesk-import/issues/20)
on top of the official 0.5.1. The official releases are at
[patrickiel/solidcraft-autodesk-import](https://github.com/patrickiel/solidcraft-autodesk-import/releases).

- Built from commit `c13f2495e73b96e15cd485591ec5434d520a65c1`. The code targets SolidCraft 0.72.1; it was tested on 0.74.0 only.
- It carries the version number 0.5.1, the same as the code it is based on: it is not the official 0.5.1.
- New for Fusion designs: colours and materials, joints with their motion links and grounds, mesh
  bodies, canvases and decals, threads over a part of a face, timeline groups, construction points
  and planes; what Fusion hides stays hidden, and bodies and sketches keep their names. More
  fillets, lofts, sweeps, pipes, patterns, webs, surfaces and boundary fills open as history, and
  sketches on a face, extrudes, holes, patterns and moves follow the body when it changes.
- New since the build of bfe08de: surface Extend and Trim are features; construction planes and axes
  made from points, edges or a path follow them, with the sketches on them; surface bodies and designs
  of sketches alone come in. A feature that cannot be built stands in the history as its finished
  result, and the features around it stay editable.
- A rigid group holds every part where the file places it: delete it to move the parts by their
  joints.
- Not editable yet: ruled surfaces, embosses, ribs, some lofts, webs, sweeps and fillets, and some
  kinds of Extend and Trim come in as their finished result, or the design opens as its exact solid.
  Splines through points, conics and projected ellipses and splines stay fixed. The import report
  names what is left out.
- SHA-256: `ff3b12656638d760004c6ceea2e4a819e670688b98ae926d06f565eb1c2517a6`
- Tested: `solidcraft-cli plugin check` and an import of the five designs of
  the branch `sample-files`, each opened with its feature history, and 1172
  changes of one parameter in plain test designs, compared with Fusion's volume and centre: 1082
  the same, 21 with the right volume in another place, 69 different. The project's full corpus of
  designs was not run.

Install: download `autodesk-import.zip`, then in SolidCraft Preferences > Plugins >
Install plugin….

Licensed as the project is (`LICENSE-MIT`, `LICENSE-APACHE`); the libraries in it are listed
in `THIRD-PARTY-NOTICES.md`.
