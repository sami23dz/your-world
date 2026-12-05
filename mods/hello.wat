;; Test mod: logs a message and picks the cube's color.
(module
  (import "game" "log" (func $log (param i32 i32)))
  (import "game" "set_cube_color" (func $color (param f32 f32 f32)))
  (memory (export "memory") 1)
  (data (i32.const 0) "Hello from a mod!")
  (func (export "init")
    (call $log (i32.const 0) (i32.const 17))
    (call $color (f32.const 1.0) (f32.const 0.55) (f32.const 0.1))))
