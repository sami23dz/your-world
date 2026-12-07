# Visual direction

**Status:** working direction based on Sami's decisions. This document guides implementation; it does not authorize a feature or override the game design.

## Target

Your World should feel like a cohesive, polished voxel-fantasy world, not a collection of technically impressive rendering effects. The visual target is Minecraft-Java-level readability and world richness, with its own identity.

- **Material language:** a deliberate mix of authored pixel-art textures and procedural material detail. Procedural generation should add controlled variation, not replace art direction with random noise.
- **Texture scale:** 16×16 is the current baseline, not an unchangeable limit. Increase resolution only when a demonstrated visual need justifies the memory, bandwidth and authoring cost.
- **Palette:** warm, vivid and natural, with readable differences between materials and biomes. Avoid indiscriminate saturation and noisy detail.
- **World shape:** recognizable block silhouettes remain central to the default world. Terrain, trees, cliffs and distant mountains should have intentional silhouettes.
- **Environment:** biomes should be distinguishable through terrain, palette, vegetation and small environmental details, not just different ground colors.
- **Lighting and atmosphere:** sky, time of day, shadows, haze, caves and near/far terrain should feel like parts of one lighting model.
- **Water:** oceans, lakes, shorelines and underwater views need a consistent visual treatment.
- **UI:** purposeful, restrained and coherent with the game's world. Avoid generic placeholder UI.

## Rendering priorities

1. Readable materials with controlled, deterministic variation.
2. Consistent near-to-far terrain silhouettes and LOD transitions.
3. Cohesive lighting, atmosphere and contact shading.
4. Biome identity and environmental composition.
5. Water surface, depth and shoreline treatment.
6. Secondary effects only when they improve the scene without obscuring readability.

## Android constraints

Visual quality and Android performance are joint requirements. Prefer deterministic variation, instancing/batching where appropriate, distance-aware detail and scalable quality settings. Do not assume a desktop screenshot proves mobile performance.

## Screenshot review protocol

For visual changes, capture before/after images using the same seed, camera position, view direction, time of day, settings and device when possible. Include ground-level material, broad terrain, forest near/far, mountain/horizon and water/shoreline views when relevant. Use a short moving capture for LOD transitions when relevant.

Repeatable capture recipe: see `docs/reviews/screenshots/2026-12-07-horizon-before/README.md` (`YW_SEED`, `YW_PLAY`, `YW_TIME`, `YW_CAM`, and a `settings.txt` with fixed view distance, shadows and horizon). Put screenshots for review in `docs/reviews/screenshots/<date>-<topic>/` with a README.

Report device, build/commit, graphics settings and capture limitations. A screenshot is evidence of appearance, not proof of frame rate or memory use.

## Decision boundary

This document describes the target, not a mandatory implementation. New rendering techniques, shaders, post-processing and asset pipelines still require technical justification, Android profiling and Sami's approval for significant design changes.
