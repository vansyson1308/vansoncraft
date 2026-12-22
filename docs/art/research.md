# Research behind the scene tools

> **Status:** first release, 2026-12-22. Sources were found by search and read at the level of titles, abstracts and
> project pages unless a line says otherwise. No code, data or artwork was taken from any of them.

Each direction says: the problem, the source, the principle taken, what it cost in Rust, its limits, a hypothesis that
can be tested, the smallest experiment, and what evidence would settle it.

## 1. A pose is one line before it is limbs

- **Problem.** Language models place limbs one by one; the figure stands like a post.
- **Source.** Guay, Cani, Ronfard, [The Line of Action](https://hal-univ-tlse3.archives-ouvertes.fr/INRIA/hal-00861503) (2013): poses
  driven by one curve through the body. Harold Speed, *The Practice and Science of Drawing* (1913, public domain), on
  rhythm and the governing curve (see [../speed](../speed/README.md)).
- **Principle taken.** Mood sets lean, curl, sway, nod, turn and tilt of one spine; hands and feet are placed by what
  they do; two-bone solving fills in elbows and knees; the hips shift until the weight is over the feet.
- **Cost.** About 1,500 lines, no dependency; a scene with one figure compiles in about 30 ms in a debug build.
- **Limits.** One spine curve, two-bone limbs, simple hands. No extreme foreshortening.
- **Hypothesis.** A pose given as `mood` reads as intended more often than joints placed by a small model.
- **Smallest experiment.** Silhouettes only, shown without the brief: name the feeling. Not done. What was done: one
  reviewer (a model that saw only eight finished images) told every story as intended.
- **Would settle it.** The same test with 20 or more people.

## 2. Which lines to draw

- **Problem.** An outline round every shape makes a picture look traced and flat.
- **Source.** Cole and others, [Where Do People Draw Lines?](https://pixl.cs.princeton.edu/pubs/Cole_2008_WDP/index.php) (2008):
  artists largely agree on where lines go, and most of them are occluding contours; a share follows no known rule.
- **Principle taken.** Contour first, then creases and contact; the shaded side heavier, the lit side broken; the
  engine leaves out interior lines it has no reason for.
- **Limits.** The unexplained share is the interesting one. This does not reach it.
- **Hypothesis.** Broken contour on the lit side reads as light without any fill.
- **Smallest experiment.** The ink vase with and without it, chosen between by people. Not done.

## 3. Hatching that turns with the form

- **Problem.** Hatching at one angle flattens a round vase.
- **Sources.** Winkenbach, Salesin, [rendering parametric surfaces in pen and ink](https://history.siggraph.org/?p=117027) (1996);
  Hertzmann, Zorin, [Illustrating Smooth Surfaces](https://cs.nyu.edu/~dzorin/papers/hertzmann2000iss.pdf) (2000).
- **Principle taken.** Lines run round a turned form where the light leaves it, spaced by tone. `study.hatch` gained
  `bend` for shapes that have no scene.
- **Limits.** No curvature field for arbitrary surfaces: only forms the engine built itself have directions.

## 4. Trees grown, not stamped

- **Problem.** A trunk with a green cloud on it.
- **Source.** Runions, Lane, Prusinkiewicz, [Modeling Trees with a Space Colonization Algorithm](https://www.algorithmicbotany.org/papers/colonization.egwnp2007.html) (2007).
- **Principle taken.** Branches compete for room, fork and taper; thickness adds up towards the root. Written from the
  idea with a much smaller procedure; wind and age are causes, not noise.
- **Limits.** Foliage is masses with some single leaves, not a leaf for every twig.

## 5. Balance and order of attention

- **Problem.** A score for beauty would be false.
- **Source.** Wilson, Chatterjee, [The assessment of preference for balance](https://neuroaesthetics.med.upenn.edu/assets/user-content/documents/publications/wilson-chatterjee-2005-01.pdf) (2005);
  later studies found mixed support for balance as a driver of preference.
- **Principle taken.** Measure what can be checked (is the body over its feet, does the hand reach, what has the
  strongest edge) and report it with evidence. No overall score.

## 6. Models that judge their own pictures

- **Problem.** The model that drew a picture likes it.
- **Source.** Panickssery, Bowman, Feng, [LLM Evaluators Recognize and Favor Their Own Generations](https://arxiv.org/abs/2404.13076v1) (2024).
- **Principle taken.** The critique in the engine is measured, not asked. For visual judgement, use a fresh reviewer
  that sees only the image, and prefer a person.

## 7. Sketching by language models

- **Source.** Vinker and others, [SketchAgent](https://arxiv.org/abs/2411.17673v1) (CVPR 2025): a multimodal model draws
  strokes on a numbered grid, in turns with a person.
- **What it suggests.** Turn-taking and visible steps matter. Our choice differs: the model gives relations, not
  coordinates, since coordinates are where small models failed in [benchmark.md](benchmark.md).

## Next

1. People, not models, in the silhouette and preference tests.
2. More kinds, chosen by what users ask for and are told the engine can't draw.
3. Freehand and scene together: a strong model's own drawing inside the scene's light, ground and shadow.
4. Hands, and two figures that touch.
