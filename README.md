# autodesk-import.zip: a build of the branch `merge-upstream`

An unofficial build of the SolidCraft plugin from this fork, for trying the Fusion features of
[patrickiel/solidcraft-autodesk-import#20](https://github.com/patrickiel/solidcraft-autodesk-import/issues/20)
on top of the official 0.5.1. The official releases are at
[patrickiel/solidcraft-autodesk-import](https://github.com/patrickiel/solidcraft-autodesk-import/releases).

- Built from commit `0f31720e23b95a486d7247355a2afc1857ef74ce`. The code targets SolidCraft 0.72.1; it was tested on 0.73.0 only.
- It carries the version number 0.5.1, the same as the code it is based on: it is not the official 0.5.1.
- SHA-256: `f990296bd261826679f2b0d54c5cc3c9eee39dc818434d48867e24cd8fb4a7d5`
- Tested: `solidcraft-cli plugin check` and an import of the five designs of
  the branch `sample-files`, each opened with its feature history. The project's full corpus of
  designs was not run.

Install: download `autodesk-import.zip`, then in SolidCraft Preferences > Plugins >
Install plugin….

Licensed as the project is (`LICENSE-MIT`, `LICENSE-APACHE`); the libraries in it are listed
in `THIRD-PARTY-NOTICES.md`.
