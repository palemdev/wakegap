# Trial: smooth radar drawing

![Radar with 60 aircraft](radar.png)

Built: `TbStroke` in the C/Vulkan backend, the package `//game/scope`, and `//game/scope/lab`, which draws the
pictures and measures them. The lab writes PPM images.

## Results

RTX 3080, driver 620.85.02, 1920x1080, median of 1,000 images, `display_ns`, with the GPU to itself.

| Condition | Result |
| --- | --- |
| At most 1 ms on the GPU for 5,000 strokes and 60 labels | **Pass**: 0.034 ms (1 in 100: 0.044 ms) |
| Readable at 1920x1080 | **Pass**, judged by eye: labels legible, none overlap, lines smooth |
| No Vulkan validation errors | **Pass**: 0 in the lab, and the one provoked on purpose was seen |
| `tools/rbuild build //game //game/scope //backend/...` | **Pass** |
| Existing tests | **Pass**, except `gfx_window_test` with the address sanitiser, which the old code fails too |

For comparison: the scene of 60 aircraft (1,701 strokes, 1,115 quads) takes 0.020 ms. 5,000 lines that each cross the
whole window take 0.98 ms, so length costs more than number. Most strokes of the measured picture are short dashes.

`backend/build.sh` stops each test after 180 s. On this busy PC `gfx_fault_test` ran into that, and passed with a longer
limit, in both builds. `gfx_window_test` checks frame times: its plain build failed once (4.03 ms, limit 4) and passed
when run again. Its sanitiser build never passed, nor did that of the old code, in 3 runs of each taken in turns at a
load of 25 to 53. Repeated at a load of 17 to 21, the old code passed 2 of 3 runs and the new code 1 of 3, on the same
limits of time as before. The old code also failed at line 241, about frames on another workspace. So the
test depends on the load, and a run on an idle PC is still missing. The plain build passed 1 of 2 runs then.

## Surprises

- The usual one-pixel soft edge makes diagonal lines up to 12% brighter or darker than level ones. The edge now is as
  wide as the pixel is across the line, and a test holds 24 directions within 3%.
- Placing the labels costs far more than drawing: 1.5 to 3.3 ms of CPU for a picture. Do it once per radar turn.
- Labels hid the numbers of the range rings until those counted as obstacles too.
- `math::clamp_finite` turns a number that isn't finite into 0, so a scale can become 0. `scope` uses `clamp`.

## Not done

- `backend/web` draws no strokes.
- Pieces of a see-through bent line overlap at the joints, which shows as brighter dots.
- High ground is an outline without a filling.
- The lab has `proved = False`, like `//game/menu/lab`.
