# Block textures

Textures are 16x16 pixel art painted by code in `src/render.rs` (`pixel`), in a classic blocky style: each pixel is one of a few close tones. A mod's own `textures/*.png` replaces the painting for that block and face.

**Variants.** Each block face has one painting. The mesher gives every block a turn: it picks one of 8 (4 quarter turns, with or without a mirror) from the block's world position and face (`variant_of`, `turn_of`), so it is the same every time and neighbours differ. Grass sides stay upright (mirror only) and bark keeps its grain (mirror or half turn); water is not turned. The turn travels with the mesh in the layer value (`layer + 1024 * turn`, turn 0 = none) and the shader (`turned` in `blocks.wesl`, and the same lines in `prepass.wesl` so leaf shadows match) rotates and mirrors the picture inside each block. Faces with different turns do not merge, so flat ground has about as many triangles as with the earlier painted variants (+26% over merged faces). Mod textures are turned the same way. Before this, each face had 3 to 8 separately painted variants (git history, PR #17); the pictures were replaced to save texture layers.

**Layers.** `Layout` gives each block's texture layers (face, leaves have a second set with holes filled). The card's real limit (`max_texture_array_layers`, 256 is guaranteed, many phones allow 2048) is read once at start by `detect_layer_limit` and capped at 496 (vertex data and the far-land code hold a layer in 9 bits); the budget is 16 below it (240 on a 256 card). With one painting per face a block needs 3 layers (leaves 6), so the 16 base blocks use about 63 and a 256-layer card still has room for about 60 mod blocks. The same limit caps how many blocks a mod may add. The shader reads the layer number and the turn from the mesh.

Grass sides show the colour of the block named "dirt" under a ragged green fringe.

Tools: `YW_ATLAS=out.ppm cargo test dump_variants -- --ignored` writes all variants as a picture; `cargo test vertex_count -- --ignored --nocapture` counts vertices.

Wood and leaves use the original painting (broken upright bark, many small leaves with small gaps); Sami asked for it back after a rework.

**Turf on steps.** A grass side face whose lower neighbor in that direction is also grass (a one-block step) uses the top texture, so hillsides read green. Cliffs and dug holes still show dirt. The horizon does the same on gentle grass steps.

Grass, dirt and stone use a narrow range of tones (about 0.9 to 1.1 of the base colour) with rare specks, so large areas look calm. Raise the tone range and speck rates in `pixel` for a rougher look.

**Water surface.** In `blocks.wesl` (WATER branch) the top face of water gets two-octave ripples (quarter-block steps, moving with `wind.x`), a ripple-tilted normal, a fresnel mix of sky colour into the water (more at a low angle), and a sun glint tinted by `warm` and scaled by daylight. It is a fake reflection: no mirror image, no extra texture or pass, so the cost is a few maths operations per water pixel. Shore foam is not done yet (needs shore info per face).

**Golden hour.** The `sun.w` glow (strongest at sunrise and sunset) also drives the lighting in `blocks.wesl`: the sun term is warmer and stronger (0.38 up to 0.68), the sky ambient shifts toward violet, and haze on the sun side is denser and warmer so far land glows. Day and night are unchanged. `YW_TIME` in screenshots: 0.29 sunrise, 0.5 noon, 0.73 sunset.

**Valley mist and sun rays.** In `blocks.wesl` the mist layer fades out between y 60 and 125 (not just near sea level) and drifts in slow patches (two sines of world position and time); its strength still follows `warm.a`, so it is thick at dawn and dusk and thin at noon. In `sky.wesl` the sun gets soft rays: an angle fan around the sun direction, scaled by `sun.w`, so they only show near sunrise and sunset. Do not name a WESL variable `patch`: it is a reserved word and the whole shader fails to build.
