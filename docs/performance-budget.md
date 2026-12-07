# Performance budget

**Status: baseline and measurement policy. Numeric budgets are not yet approved.** Do not invent a pass/fail target or claim the game meets a budget until Sami approves targets and measurements exist.

## Target platform

- Android is the first-class target.
- PC is a later platform and must not be used as a substitute for Android validation.
- Test at least one representative mid-range Android device. Record exact device, OS, resolution, build mode and graphics settings.

## Metrics to establish

| Area | Record |
|---|---|
| Frame pacing | Average FPS plus 1% low / frame-time distribution |
| CPU | Main-thread and worker-thread frame time |
| GPU | GPU frame time where available; resolution and graphics settings |
| Memory | Peak and steady-state RAM; allocations during chunk movement |
| World streaming | Chunk generation, meshing and upload time; jobs in flight |
| Rendering | Draw calls, visible chunks, triangles/vertices and texture memory where available |
| Stability | Thermal behavior, long-session stability and crashes |

## Measurement rules

1. Establish a repeatable baseline before optimization.
2. Use the same seed, location, view distance, resolution, graphics settings and device for comparisons.
3. Separate cold start, steady-state exploration and rapid movement into new chunks.
4. Measure representative scenes: open plains, dense forest, mountains, caves and water.
5. Record both visual correctness and performance. A faster result that removes required visual detail is not automatically an improvement.
6. Do not infer phone FPS from software-rendered desktop screenshots or cloud sandboxes.

## Quality tiers

The game should eventually expose scalable graphics settings. Define tier-specific targets only after measuring representative devices and agreeing on a minimum supported device class. Until then, record measurements without labeling them as passing a numeric budget.

## Optimization review

Every optimization proposal should state the measured bottleneck and method, expected benefit and affected systems, memory/visual/compatibility/complexity trade-offs, before/after results on the same target device, and regression tests/fallback behavior.

Packed vertices, custom shaders, compression, culling and thread-pool changes are not inherently improvements; justify each against measurements and correctness.
