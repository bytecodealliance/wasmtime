;;! target = "x86_64"

;; Test basic code generation for i32 memory WebAssembly instructions.

(module
  (memory 1)
  (func (export "i32.load16_s") (param i32) (result i32)
    local.get 0
    i32.load16_s))

;; function u0:0(i64 vmctx, i64, i32) -> i32 tail {
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 215 ""
;;     region3 = 105 ""
;;     region4 = 171 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     stack_map_regions = 256..288
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32):
;; @0032                               v3 = uextend.i64 v2
;; @0032                               v4 = load.i64 notrap aligned readonly can_move region2 v0+56
;; @0032                               v5 = iadd v4, v3
;; @0032                               v6 = sload16.i32 little region4 v5
;; @0035                               jump block1
;;
;;                                 block1:
;; @0035                               return v6
;; }
