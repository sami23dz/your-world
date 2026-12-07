(module
  (import "game" "block" (func $block (param i32 i32 i32 i32 i32 i32) (result i32)))
  (memory (export "memory") 1)
  (data (i32.const 0) "ruby_block")
  (func (export "init")
    (drop (call $block (i32.const 0) (i32.const 10)
      (i32.const 0xc8203c) (i32.const 0xc8203c) (i32.const 0xc8203c) (i32.const 3)))))
