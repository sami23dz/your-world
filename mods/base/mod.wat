;; The base game is a mod: it registers the blocks and shapes the world.
;; block(name_ptr, name_len, top_rgb, side_rgb, bottom_rgb, pattern) -> id
;;   pattern: 0 speckle, 1 grass, 2 dirt, 3 stone, 4 wood, 5 leaves, 6 water, 7 snow
;; The generator finds its materials by these names:
;;   grass dirt stone wood leaves sand water snow pine_leaves
;; and the trees of each biome: birch_log birch_leaves spruce_log (pine_leaves) acacia_log
;; acacia_leaves jungle_log jungle_leaves. "wood" and "leaves" are the oak.
;; New blocks are always added at the end, so saves keep their block numbers.
;; setting(name_ptr, name_len, value) changes world generation and the world clock
;; (day_length is the seconds from one sunrise to the next).
(module
  (import "game" "block" (func $block (param i32 i32 i32 i32 i32 i32) (result i32)))
  (import "game" "setting" (func $setting (param i32 i32 f32)))
  (memory (export "memory") 1)
  (data (i32.const 0)   "grass")
  (data (i32.const 8)   "dirt")
  (data (i32.const 16)  "stone")
  (data (i32.const 24)  "wood")
  (data (i32.const 32)  "leaves")
  (data (i32.const 40)  "sand")
  (data (i32.const 48)  "water")
  (data (i32.const 56)  "snow")
  (data (i32.const 64)  "sea_level")
  (data (i32.const 80)  "hill_height")
  (data (i32.const 96)  "mountain_height")
  (data (i32.const 112) "forest_amount")
  (data (i32.const 128) "tree_density")
  (data (i32.const 144) "cave_size")
  (data (i32.const 160) "day_length")
  (data (i32.const 176) "pine_leaves")
  (data (i32.const 192) "birch_log")
  (data (i32.const 208) "spruce_log")
  (data (i32.const 224) "acacia_log")
  (data (i32.const 240) "jungle_log")
  (data (i32.const 256) "birch_leaves")
  (data (i32.const 272) "acacia_leaves")
  (data (i32.const 288) "jungle_leaves")
  (data (i32.const 304) "palm_log")
  (data (i32.const 320) "palm_leaves")
  (data (i32.const 336) "willow_log")
  (data (i32.const 352) "willow_leaves")
  ;; A log: top and bottom are the cut wood, the sides are the bark.
  (func $log (param $name i32) (param $len i32) (param $cut i32) (param $bark i32) (param $pattern i32)
    (drop (call $block (local.get $name) (local.get $len)
      (local.get $cut) (local.get $bark) (local.get $cut) (local.get $pattern))))
  (func $one (param $name i32) (param $len i32) (param $rgb i32) (param $pattern i32)
    (drop (call $block (local.get $name) (local.get $len)
      (local.get $rgb) (local.get $rgb) (local.get $rgb) (local.get $pattern))))
  (func (export "init")
    (drop (call $block (i32.const 0) (i32.const 5)
      (i32.const 0x5a9f3f) (i32.const 0x5a9f3f) (i32.const 0x5a9f3f) (i32.const 1)))
    (call $one (i32.const 8) (i32.const 4) (i32.const 0x86593a) (i32.const 2))
    (call $one (i32.const 16) (i32.const 5) (i32.const 0x909193) (i32.const 3))
    (drop (call $block (i32.const 24) (i32.const 4)
      (i32.const 0xc79a5b) (i32.const 0x70573d) (i32.const 0xc79a5b) (i32.const 4)))
    (call $one (i32.const 32) (i32.const 6) (i32.const 0x4a9444) (i32.const 5))
    (call $one (i32.const 40) (i32.const 4) (i32.const 0xe6d193) (i32.const 0))
    (call $one (i32.const 48) (i32.const 5) (i32.const 0x2f7fd0) (i32.const 6))
    (call $one (i32.const 56) (i32.const 4) (i32.const 0xf2f6fa) (i32.const 7))
    (call $one (i32.const 176) (i32.const 11) (i32.const 0x2c6e52) (i32.const 5))
    ;; Real colours: birch is white-barked with pale yellow-green leaves, spruce has red-brown
    ;; bark, acacia grey-brown bark under olive leaves, the jungle giants pale grey-green bark
    ;; under very dark green leaves.
    (call $log (i32.const 192) (i32.const 9)  (i32.const 0xd9b98a) (i32.const 0xe8e4d8) (i32.const 8))
    (call $log (i32.const 208) (i32.const 10) (i32.const 0xc2985f) (i32.const 0x5e4433) (i32.const 4))
    (call $log (i32.const 224) (i32.const 10) (i32.const 0xcfa66a) (i32.const 0x857059) (i32.const 4))
    (call $log (i32.const 240) (i32.const 10) (i32.const 0xb9a47c) (i32.const 0x8d9078) (i32.const 4))
    (call $one (i32.const 256) (i32.const 12) (i32.const 0x78ad3f) (i32.const 5))
    (call $one (i32.const 272) (i32.const 13) (i32.const 0x6f8b3a) (i32.const 5))
    (call $one (i32.const 288) (i32.const 13) (i32.const 0x206b30) (i32.const 5))
    ;; Palm: ringed grey-brown trunk, bright green fronds. Willow: grey-brown bark, silvery green.
    (call $log (i32.const 304) (i32.const 8)  (i32.const 0xcdb27a) (i32.const 0x8a7a63) (i32.const 4))
    (call $log (i32.const 336) (i32.const 10) (i32.const 0xc5ad7e) (i32.const 0x6f6a5c) (i32.const 4))
    (call $one (i32.const 320) (i32.const 11) (i32.const 0x5f9e3c) (i32.const 5))
    (call $one (i32.const 352) (i32.const 13) (i32.const 0x86a464) (i32.const 5))
    (call $setting (i32.const 64) (i32.const 9) (f32.const 64))
    (call $setting (i32.const 80) (i32.const 11) (f32.const 22))
    (call $setting (i32.const 96) (i32.const 15) (f32.const 150))
    (call $setting (i32.const 112) (i32.const 13) (f32.const 0.5))
    (call $setting (i32.const 128) (i32.const 12) (f32.const 1.0))
    (call $setting (i32.const 144) (i32.const 9) (f32.const 1.0))
    (call $setting (i32.const 160) (i32.const 10) (f32.const 600))))
