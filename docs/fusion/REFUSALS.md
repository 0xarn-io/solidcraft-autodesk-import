# Fusion histories SolidCraft refuses

What SolidCraft 0.68.0 says of a feature of a Fusion history that is read, where the file's
stored solid shows the feature built. For a report to SolidCraft's maintainers: each case has
a small design of our own in `docs/fusion/refusals/` (written by `make.py` there; no byte,
name or number of a third-party file) and one command that shows it. Third-party files are
not attached.

Every design below was run on 0.68.0 on 2026-12-19: SolidCraft still refuses the five cases,
the first, the second and both of the fourth in the words 0.62.0 had, the third in new words;
the three designs that show a feature possible still build. The counts and the words of the
corpus are run 13's, on 0.62.0, with the check run again on 2026-12-18 for the files concerned
(`python3 tools/fusion_blockers.py --whole`, list 2): 83 components of 51 files have a blend
or an offset SolidCraft refuses; 22 files are held back by nothing else. Both are upper
bounds: our reading was checked on the smallest file of a row only, and one such file was
ours (below). Cases 5 and 6 were added and run on 2026-12-20, from a design outside the
corpus: they are in no count. Case 7 was added and run on 2026-12-21, from another design
outside the corpus; there the stored solid does not show that our reading of the features
before the Shell is right (below).

## To see a case again

    solidcraft-cli eval docs/fusion/refusals/NAME.json --quiet

prints the feature and SolidCraft's words and exits 1; a design that builds prints nothing and
exits 0. Run it with a data folder of the test's own (`XDG_DATA_HOME=out/sc-data`).

## Reproduced in a design of our own

| | Design (`NAME.json`) | SolidCraft 0.68.0 | In the corpus (0.62.0): components / files | Smallest file |
|---|---|---|---|---|
| 1 | `round-wider-than-cylinder` | "the fillet is larger than the faces beside its edges allow, at the edge at (-5.000, -0.000, 10.000): the rolling ball does not fit a face it rolls on; it builds at a radius of 5 mm" | 3 / 3, the same words | `github/Magum23__DTS-diy-wheel-truing-stand/pin.f3d` |
| 2 | `round-wider-than-the-face-above` | "the fillet is larger than the faces beside its edges allow" | 12 / 12, the same words | `github/sahko123__Analog-Watch/analclock v1/finger shim v4.f3d` |
| 3 | `chamfer-on-an-edge-a-hole-cuts-short` | "the chamfer is larger than the faces beside its edges allow, at the edge at (7.998, 20.208, 10.000): the round runs past the edge where it should end, into an opening beside its end; the largest distance that fits is 0.097 mm" (0.62.0: the same without the words between the colon and the semicolon) | 4 / 4 with these words; 9 / 8 with "the chamfer's contact line leaves the face it runs along", the sample's words | `github/liangy10__APP2/single chanel end bit (spring).f3d` |
| 4 | `round-at-a-foot-onto-a-rounded-edge` | "the fillet is larger than the faces beside its edges allow" (at 0.2 mm too) | 8 / 7 with "a contact line leaves the face it rolls on", the sample's words | `github/matthewlloyd__Voron-Parametric/Voron-2/VORON2.4/Panel_Mounting/Handles/handle_a_x2.f3d` |
| 4b | `round-at-a-foot-onto-a-rounded-edge.both-pieces` | "the fillet meets a corner of this kind, which SMLib's blends do not handle yet (where its edges run on tangentially into each other, or meet in a way no blend corner builds)" | 3 / 3 with these words (not looked at) | |
| 5 | `round-a-little-wider-than-the-ring-around-a-rod` | "the fillet is larger than the faces beside its edges allow, at the edge at (-6.000, 0.000, 0.000), limited by the face containing (-3.639, 19.666, 0.000): a contact line leaves the face it rolls on; it builds at a radius of 13.99 mm" | not counted; outside it 1, the same words | `private-a.f3d` (outside the corpus) |
| 6 | `full-round-of-a-rim-past-rounded-corners` | "SMLib fillet: operation: the blend failed (status 1001): not_found: the fillet edge matches none of the 27 edges of the fillet B-rep" | not counted; outside it 1, with "Fillet Surface Computation Failure: Fillet Face Creation Error" | `private-a.f3d` (outside the corpus) |
| 7 | `shell-of-a-loft-from-a-rounded-notch` | "SMLib shell: SMLib's check refuses the result: 2 failed tests: SmBSplineCurve::Test #13 Bad CurveCusp: 2D BSplineCurve Warning: Extremely small radius of curvature (often an almost kink point - sometimes what's desired) (offset=5.8908616e-05, tolerance=0.00011296407) [owner SmBSplineCurve] [edge 71]" and the same of edge 77 | not counted; outside it 1, the same words for the loft alone, others with the plate on it | `private-c.f3d` (outside the corpus) |

1. **A round larger than the cylinder it rolls in.** A pin of radius 5 mm with a conical tip
   (revolve), the edge between cylinder and cone rounded with 20 mm. The round is a piece of a
   torus that crosses its own axis (centre circle of radius 15 mm). That it is possible:
   `round-wider-than-cylinder.possible` is the same solid revolved from the outline with the
   arc in it, and builds (4 faces, 1068.86 mm³ against 1099.56 unrounded). The sample: radius
   6 mm, round 28.5 mm; its stored solid holds the face (`DEGENERATE_TOROIDAL_SURFACE`, radii
   22.5 and 28.5 = 28.5 − 6). Ruled out on our side: the radius and the edge are the file's,
   and the stored solid has exactly that torus.
2. **A round wider than the face above its edge.** A boss that stands 0.5 mm out of a block's
   side, its top edge rounded with 2 mm: the round takes the whole top face of the boss and
   ends on the block's side. `round-narrower-than-the-face-above` (0.3 mm) builds. The
   sample: a ring that stands 0.35 mm out of both sides of a plate, rounded with 2 mm; its
   stored solid has the two faces (splines between the ring's cylinder of 3.1 mm and the
   plate's sides). No design of our own shows it possible: SolidCraft has no other way to
   that face.
3. **A chamfer on an edge that a hole cuts short.** A notch with a round wall in a block's
   side and a hole that takes 0.1 mm off one tip of the notch's floor; the edge between floor
   and wall chamfered with 2.5 mm. SolidCraft gives the width the hole takes off as the
   largest distance (0.03, 0.1, 0.5 and 1 mm tried). That it is possible:
   `chamfer-on-an-edge-a-hole-cuts-short.possible` chamfers before the hole is cut, the same
   solid, and builds. Without the hole the chamfer builds too. The sample: chamfer 2 mm,
   "the largest distance that fits is 1.113 mm", the hole taking 0.025 mm; its stored solid
   has the chamfer's cone (half angle 45°). Without the sample's hole SolidCraft builds its
   chamfer.
4. **A round at the foot of a wall that runs from a plate onto the plate's rounded edge.**
   The plate's top face narrows beside the wall to 0.3 mm and its outer edge is rounded with
   1 mm, so the last 3 mm of the foot stand on that round. Refused at every radius tried
   (0.2, 1.5, 3 mm); with the plate's edge sharp, or rounded with 0.2 mm (the wall then stays
   on the plane), it builds. Picked by both pieces of the foot (4b) the words are those of a
   corner. The sample: the foot's four pieces are picked, three of them on the round (0.01 to
   0.73 mm below the plate's top), radius 2 mm; its stored solid has three spline faces
   there. No design of our own shows it possible.
5. **A round at the foot of a rod, a little wider than the ring of the disc around it.** A
   rod of radius 6 mm on the middle of a disc of radius 20 mm, its foot rounded with 15 mm:
   the ring is 14 mm wide, so the ball touches the rod and the disc's rim. Refused at 15
   mm; `round-as-wide-as-the-ring-around-a-rod` (14 mm) builds, and so does
   `round-much-wider-than-the-ring-around-a-rod` (25 mm: 16347.08 mm³, the solid of the
   outline with the arc from the rod to the rim in it). That it is possible at 15 mm:
   `round-a-little-wider-than-the-ring-around-a-rod.possible` is that outline revolved, and
   builds (13604.32 mm³ against 13219.23 at 14 mm). The sample: a pipe of 14 mm that
   leaves the flat end of a disc of radius 21 mm at a slant, off its middle, its foot
   rounded with 27 mm ("it builds at a radius of 6.13 mm"). Ruled out on our side: the
   radius and the edge are the file's; that the stored solid has the round was not looked
   at.
6. **Both edges of a thin curved rim rounded with half its width, past rounded corners.** A
   wall 2 mm thick on a cylinder of radius 20 mm over 80°, 50 mm high; the two upper
   corners rounded with 10 mm (the edges across the wall), then both edges of the upper
   rim with 1 mm. Refused; with 0.9 mm it builds
   (`full-round-of-a-rim-past-rounded-corners.narrower`), without the corners it builds
   (`.no-corners`), and one of the two edges alone builds. On a flat plate of 2 mm the
   same steps build. The sample: a surface of revolution thickened by 2 mm, two corners
   rounded with 13.5 mm, then the faces of its rim picked for a round of 1 mm; the words
   there are another failure of the same step. Not the cause: a fillet of a picked face is
   given every edge of that face, and four of the 18 are the smooth edges where the corner
   rounds end; SolidCraft passes over a smooth edge among sharp ones
   (`docs/WORKING-NOTES.md`), and with those left out the fillet fails as before. No
   design of our own shows it possible.
7. **A shell of a loft from an outline with a rounded notch to one without.** A square of
   60 mm with corners of 5 mm and a notch 20 mm wide and 10 deep in one side, the notch's
   four corners rounded with 4 mm, lofted 10 mm down to the same square without the notch
   (SolidCraft's loft: a wall for each of the 16 curves of the notched outline); hollowed to
   walls of 1 mm, the lower face taken away. Refused, and so at 0.8, 1.2, 1.5 and 2 mm and
   with the notch rounded with 3.5, 4.5 or 5 mm. It builds with walls of 0.5 mm
   (`.thinner`, 2840.14 mm³), with the notch rounded with 3 mm (`.smaller-rounds`, 5554.43
   mm³) and with the upper face taken away in place of the lower (`.upper-face`, 5740.89
   mm³), so the walls of 1 mm fit the shape. The sample: a loft from an outline of 24
   curves (four notches, rounded with 4 mm) to one of 12, joined to a plate, then a Shell of
   1 mm with two faces taken away. Its loft alone, shelled, has these words; with the
   plate on it: "SMLib shell: operation: solidcore: boolean::topology_intersector::p1::
   relate: relating the operands' entities failed: the vertex at ... of the B-rep is
   related to the vertex at ... and was asked for the vertex at ...: another entity is
   already related to the other one" (with either face alone and at 0.99 mm too; at 0.5 mm
   "imprinting on a face failed: a merged vertex needs tolerance 0.0011..."). **Not ruled
   out on our side**: the Shell is the first feature of that design SolidCraft does not
   build, so its stored solid has not confirmed the loft as we write it (which corner goes
   to which is SolidCraft's own pairing, `docs/fusion/MAPPING.md` "Loft"); the design of
   our own is SolidCraft's loft and SolidCraft's shell whatever the sample means.

## Not reproduced, reading not checked beyond the words

By components / files, the words without names and places. No design of our own exists for
them, and whether our reading is right was not looked at; they are not ready for a report.

- Fillet, "larger than the faces beside its edges allow": "the blend runs off a face into the
  material" 4 / 4 (`github/jyjblrd__single-propeller-drone/prop plate.f3d`), "no corner where
  its rounds meet could be built at this size" 2 / 2, "one blend runs inside the band another
  takes off a face they share" 2 / 2.
- Chamfer, the same family: "the chamfer's offset does not fit a face it runs along" 5 / 4,
  "the blend runs off a face into the material" 1.
- Corners: "a fillet corner where a convex and a concave round leave the vertex along one
  tangent, so that their contact lines cross before the corner" 4 / 4, "SmBlendSetback: a
  round must be one Bezier span across its rails" 3 / 3, a chamfer's corner 1
  (`autodesk-learn-dts-design-a-device-stand-course-resources/Design a device stand course
  resources/Datasets/Device Clip.f3d` has the three fillet kinds).
- "a face beside its edge narrows to a point, where the edge touches another edge of that
  face tangentially": fillet 1, chamfer 1.
- SMLib's own failures, 1 file each: "SMLib's result is not a closed solid"
  (`Exercises/Exercise1_Tweezers/Tweezers.f3d` of the repository named below), "Fillet Corner Error: Corner Geometry Computation
  Failure", "Unable to Make Topology", "Fillet Surface Computation Failure" (fillet 1,
  chamfer "no distance tried builds" 2 / 2), "the fillet edge matches none of the N edges of
  the fillet B-rep", "trim_leaks", "SMLib's check refuses the result".
- OffsetFaces: "the offset is refused at face N: how far its neighbours extend to meet it has
  no certified bound" 4 / 4, "a blend on a moved face could not be taken off" 1; a thread:
  "its surface opens across its seam" 1, "an offset edge use's UV trim curve does not span
  its edge's interval" 1.
- Base-feature solids (32 components of 24 files; the solid is the file's, not a history):
  "N seam edges added to faces that wind around their surface" 15 / 14, "N edges lie off
  their faces' surfaces by more than N mm" 12 / 10, "healed SMLib's check failures: N curve
  pieces of no length cut out" 3 / 3, "needs repair before it can be modelled" 2 / 2.

- Outside the corpus, `private-b.f3d` (on 0.68.0), the only feature of its history that
  does not build: a fillet of 13.5 mm on the two edges across a wall 3 mm thick, at the
  upper corners of a thickened surface of revolution whose upper rim is slanted ("Fillet
  Surface Computation Failure", at one of the two edges; the other, its mirror image,
  builds alone). 14 mm and 5 mm build, 12 and 13 mm fail the same way, 10 mm is refused
  as "the blend would cut the part in pieces; it builds at a radius of 6.57199 mm". The
  same without the wall's seam at the sketch's plane. No design of our own yet.
- Outside the corpus, `private-a.f3d` (on 0.68.0): a fillet of 5 mm on ten edges where a
  thickened wall meets the disc it is joined to, "no corner where its rounds meet could be
  built at this size". It comes behind the two fillets of cases 5 and 6, which do not
  build, so the body it is tried on is not the file's: not a case until they do.

## Looked at and ours

- "the ball is as wide as a face it rolls on, so its centre stays put and the round cannot
  end at the edge's end" (4 / 4; `github/JonathanCastilla__P4HBionics-Introduction-To-Parametric-Design-In-Fusion360/Exercises/Exercise2_ElbowBracket/ElbowBracket.f3d`):
  in that file three fillets of 7.5 mm are read and the stored solid has two such cylinders.
  The points of `Fillet2`'s edges lie on no edge of the body (the sketch was changed under
  it); SolidCraft rounds the bar's end with it all the same, and `Fillet4`, whose end it is,
  finds it round. A full round on a slanted or a square end of a bar builds in a design of
  our own. The other three files were not looked at.
