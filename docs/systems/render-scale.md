# Resolution scale

Setting "Resolution" (Video tab): 100%, 85%, 75%, 60%, 50% of the screen. Phones default to 75%, desktop to 100%. Saved as `scale=<index>` in `settings.txt`.

At 100% nothing extra exists. Below it, `src/scale.rs` makes the 3D camera draw into an image (window pixels x scale), spawns a `Camera2d` (the default UI camera) and a full-screen UI `ImageNode` at `GlobalZIndex(-1000)` showing that image with a linear sampler. The HUD is normal UI on top, so it stays sharp. The image is resized when the window or the setting changes.

Not tested on a phone. Possible next step: let Auto lower the scale when the frame rate stays low.
