# Independent review: current visual/rendering state

- **Date:** 2026-12-07
- **Scope:** source-code and documentation inspection of the current repository state available during this review.
- **Primary files inspected:** `src/horizon.rs`, `src/render.rs`, `src/blocks.wesl`, `src/material.rs`, `src/sky.rs`, `src/sky.wesl`, `src/lighting.rs`, `src/stream.rs`, `src/generate.rs`, `src/water.rs`, `src/cave_light.rs`, `src/particles.rs`, `src/mods.rs`, `mods/base/mod.wat`, `src/settings.rs`, `src/player.rs`, plus the corresponding design and system documentation.
- **Not performed:** no code changes, build, test run, APK/device test, or fresh in-game screenshot inspection.

## Overall verdict

**REWORK — the visual foundation exists, but several key systems are still closer to a functional prototype than a cohesive, finished Minecraft-Java-quality presentation.**

The project already has meaningful rendering systems: chunk meshes, a texture atlas/array, custom block shading, sky and time-of-day, fog/haze, directional shadows, leaf wind, water, particles, cave glow and a distant horizon. The issue is not simply that a shader is missing. The bigger gaps are material authorship and consistency, distant-world geometry/transition quality, environmental composition, and the way lighting and water integrate those elements.

This is a source-code audit, not a claim that every observation is visibly obvious in the current build. Actual screenshots and device testing are needed to judge the final appearance and performance.

## Findings

### 1. High — Horizon representation and transitions are the largest structural visual risk

**Evidence:** `src/horizon.rs` builds distant terrain in eleven rings with cell sizes from 2 to 64 blocks. Distant cells are sampled from the procedural column generator and represented as simplified top/side geometry. Far trees are simplified box representations. The horizon shader path does not participate in the same directional shadow calculations as nearby chunk geometry.

**Why it matters:** a distant world made from coarse height samples can read as a cheap, flattened imitation rather than a continuous extension of the playable world. Ring-based resolution changes can create visible bands or abrupt changes in silhouette/detail if there is no effective morphing or overlap strategy. Simplified trees can lose the silhouette language that makes forests convincing. The lack of equivalent shadowing also risks a visual seam between near and far terrain.

**Additional correctness concern:** the horizon is generated from the seed generator rather than a complete representation of edited/modified chunk state. Player-built structures or terrain edits may therefore not be represented at distance.

**Review direction:** prioritize silhouette continuity, ring transitions, distant vegetation silhouettes, matching lighting/fog, and a deliberate strategy for propagating world edits. Do not assume simply increasing horizon distance or polygon count solves the problem.

### 2. High — Block textures read as procedural placeholders, not a cohesive authored material set

**Evidence:** `src/render.rs` describes the texture path as placeholder 16×16 textures and generates material patterns procedurally. Pattern variation is largely based on block and face, so repeated faces can share the same recognizable pattern. Dirt uses a limited set of brown tones, clustered noise and occasional pale pebble details.

**Why it matters:** procedural noise alone does not create a convincing pixel-art material. Each block needs a readable material identity, intentional pixel clusters, a coherent scale, and a consistent palette. Repetition becomes especially visible across large terrain surfaces. Dirt is a particular weak point because a few scattered pixels do not establish convincing soil structure.

**Review direction:** keep 16×16 as the baseline for now; resolution is not the main problem. Author the pixel clusters and value structure deliberately, then add a small set of deterministic variants selected by world position/face so repetition is reduced without visual flicker. Dirt should have a stronger soil pattern and clearer cluster structure; grass sides need a more natural irregular transition; stone needs a more legible mineral/chip structure. Apply the same art direction across wood, leaves, sand and other blocks rather than improving one texture in isolation.

### 3. Medium–High — Lighting has useful foundations, but ambient grounding is incomplete

**Evidence:** `src/lighting.rs` contains directional sun/shadow work and a screen-space AO path that is disabled through `SSAO_READY = false`. The block renderer has baked corner/face shading, so it is inaccurate to say the game has no ambient occlusion at all. Horizon geometry does not receive the same directional shadow treatment as nearby geometry. The player camera uses `Tonemapping::None`; Android disables MSAA for compatibility.

**Why it matters:** baked shading helps block corners, but it is not a full substitute for ambient contact/occlusion across more complex geometry. A mismatch between near and distant lighting can flatten the horizon. At the same time, adding post-processing indiscriminately is unlikely to fix weak textures or geometry.

**Review direction:** first make the existing lighting consistent across near terrain, horizon, trees and caves. Revisit SSAO only with its known leaf-edge artifacts understood and tested. Treat Android MSAA and tonemapping choices as deliberate compatibility/visual trade-offs, not automatic bugs.

### 4. Medium — Water lacks a dedicated visual identity

**Evidence:** `src/water.rs` and the material/shader path support flowing water and ripple-like texture behavior, but the inspected implementation does not show a complete dedicated animated water-surface treatment with the usual depth/shoreline cues.

**Why it matters:** water is a large, visually dominant surface in the current world. If it reads as a transparent block material rather than a designed surface, it weakens oceans, lakes and shorelines.

**Review direction:** evaluate animated surface motion, depth-dependent tint, shoreline transitions, shallow-water readability, underwater fog and restrained highlights. These should be designed as one coherent water treatment and profiled on Android.

### 5. Medium — The world needs more environmental dressing and biome-specific identity

**Evidence:** `src/generate.rs` defines the current biome set and tree generation. The inspected plant-generation path focuses on trees; a broad ground-decoration system for grasses, flowers, ferns, shrubs, rocks, logs, reeds and similar details was not evident. Biome palettes also appear comparatively limited.

**Why it matters:** large areas of terrain can feel empty even when the terrain generator and trees work. Distinct biome palettes and small-scale dressing help the world feel composed rather than like a heightmap with repeated trees.

**Review direction:** establish a small, reusable decoration vocabulary and distinct biome palettes. Use deterministic placement, density controls and distance-aware rendering so the added detail does not overwhelm mobile performance.

## What is not the main problem

- **A higher texture resolution:** not the first fix. Better-authored 16×16 textures with coherent palettes and variants are likely to produce more value per byte and per draw than simply increasing resolution.
- **More post-processing:** bloom, motion blur or sharpening cannot compensate for weak material design, poor silhouettes or visible LOD transitions.
- **No rendering system at all:** incorrect. The project already has custom materials, shading, shadows, sky, haze, wind, water and particles. The challenge is cohesion and quality, not starting from zero.
- **Android MSAA disabled / no tonemapping:** these are explicit renderer choices and should be judged against device compatibility and screenshots, not labeled defects without testing.

## Suggested priority order

1. **Horizon quality:** make distant terrain feel like the same world as the loaded chunks; address silhouettes, ring transitions, far vegetation, lighting continuity and edit propagation.
2. **Material art direction:** improve the complete block set together, starting with dirt/grass/stone and deterministic variants.
3. **Lighting integration:** make near/far lighting coherent and validate ambient grounding without reintroducing known artifacts.
4. **World composition:** add biome-specific palettes and carefully budgeted environmental decoration.
5. **Water treatment:** give lakes and oceans a convincing, coherent surface/shoreline appearance.
6. **Capture and profile:** compare consistent screenshots at ground level, in a forest, on a mountain, beside water and at the horizon; test representative Android hardware before choosing expensive effects.

This is a review priority list, **not an approved roadmap**. Sami decides what is worth doing and when.

## Evidence and confidence

- **High confidence:** the architectural observations about ring-based horizon construction, simplified far trees, procedural texture generation, disabled SSAO flag, and existing rendering subsystems, based on direct source inspection.
- **Medium confidence:** the expected visual impact and priority ranking; these are reasoned judgments that should be checked against current screenshots.
- **Not verified:** actual frame rate, device compatibility, perceived visual quality in a running build, shader compilation on target devices, or whether recent uninspected commits changed these systems.

## Follow-up evidence that would improve this review

A fresh build or screenshots from the current commit: normal ground-level view, a broad dirt/grass area, forest at near and far distances, mountain skyline, and water shoreline. A short video while moving toward the horizon would help reveal LOD transitions.
