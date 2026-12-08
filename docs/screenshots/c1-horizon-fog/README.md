# Foggy horizon

C1, 2026-12-08. Same camera as `c1-horizon-textured/` but horizon 36 chunks (new default 576 blocks). Far land keeps 1 to 3 block cells out to about 290 blocks and fades into fog (haze starts at about 57 blocks and is opaque at the reach). Looks only, software Vulkan, no phone. Triangles with the eye at the origin (`cargo test horizon_cost -- --ignored --nocapture`): reach 288: 189k, 576: 537k, 1152: 913k. Before this change reach 1024 was a few times fewer.
