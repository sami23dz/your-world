# Horizon "before" screenshots

Taken by C1 on 2026-12-07 from `main` at the commit that merged the Worlds screen (31de19f) plus the capture variables of this branch. Purpose: a fixed baseline for ChatGPT's review and for comparing "after" shots later.

**Setup (same for every shot):** seed 42, morning (`YW_TIME=0.3`, clock frozen), view distance 8, shadows medium, horizon 64 chunks (setting 3), software Vulkan (llvmpipe) at 1280x720 under Xvfb, 2 CPU cores, about 150 s per shot so chunks and horizon tiles had time to load. FPS in the corner is about 1-2 and means nothing: **this is not a phone and says nothing about speed.**

**Recipe:** `settings.txt` with `view=8`, `shadows=medium`, `horizon=3`, then
`YW_DIR=<dir> YW_SEED=42 YW_PLAY=1 YW_TIME=0.3 YW_CAM=x,z,yaw,pitch,lift WGPU_BACKEND=vulkan yourworld`

| File | `YW_CAM` (x,z,yaw,pitch,lift) | Shows |
| --- | --- | --- |
| 01_ground_forest_north | -649,875,0,0,2 | Ground level in forest, looking north |
| 02_hill_panorama_north | -649,875,0,-4,70 | From a hill, near and far land and the cliff plateau |
| 03_hill_mountains | -649,875,20,2,70 | Same hill, turned toward the mountains |
| 04_forest_and_cliff_east | -49,175,-90,-3,15 | Forest canopy, cliff face, far trees on the right (meant as a shoreline; no water in view) |
| 05_forest_far_trees | -349,875,-90,-3,25 | Forest from above, where real trees meet far trees |
| 06_hill_looking_down | -649,875,0,-22,100 | From a high hill, ground rings and lakes |

**Not captured:** a shoreline with water and a moving capture of the ring changes (yaw positive turns left, 0 looks north).

## What C1 sees in these pictures

- **Far trees are smooth, untextured boxes.** Beside the textured real trees (01, 02, 05) they look like a different art style, and the swap happens in plain view. Strongest visible problem.
- **Far trees look bigger and blockier than the real trees,** so the silhouette changes where they swap (05).
- **Far ground is flat colour** with no grass texture; at distance this is soft and fine, but the colour step from textured near grass is visible in 06.
- **Ring bands:** none clearly visible in these stills. Not tested while moving.
- **Lighting seam:** the far land gets no sun shadows; no obvious seam in these stills.
- **Player edits at a distance:** not visible in pictures. By the code, edits beyond the loaded chunks do not appear on the horizon.
