# Edits on the horizon

C1, 2026-12-08. Test world: seed 42 plus a hand-made save (`cargo test tower_save -- --ignored`) with a stone tower, a snow tower and a wood house 300-400 blocks north of the camera, far outside the loaded chunks. View 8, shadows medium, horizon 64, `YW_CAM=-649,875,0,-4,70`, software Vulkan at 1280x720 (looks only, not speed).

Before this change the horizon was built from the seed alone, so none of these would show. Now they do (grey tower, white tower, brown house in the middle of the picture). Not tested: a phone, many edits at once, editing while the horizon is being built.
