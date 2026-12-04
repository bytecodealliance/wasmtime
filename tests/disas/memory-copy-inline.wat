;;! target = 'x86_64'
;;! test = 'optimize'

;; A constant-length `memory.copy` is expanded inline as wide loads followed by
;; stores (every byte is loaded before any is stored, so overlapping ranges keep
;; `memmove` semantics) instead of calling the `memory_copy` libcall.

(module
  (memory 1)
  (func $copy (param i32 i32)
    (memory.copy (local.get 0) (local.get 1) (i32.const 16))
  )
)
;; function u0:0(i64 vmctx, i64, i32, i32) tail {
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     region2 = 603979776 "VMMemoryDefinition+0x0"
;;     region3 = 603979784 "VMMemoryDefinition+0x8"
;;     region4 = 201326592 "DefinedMemory(StaticModuleIndex(0), DefinedMemoryIndex(0))"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32):
;; @0024                               v5 = load.i64 notrap aligned region3 v0+64
;; @0024                               v6 = uextend.i64 v2
;;                                     v39 = iconst.i64 16
;; @0024                               v10 = iadd v6, v39  ; v39 = 16
;; @0024                               v11 = icmp ugt v10, v5
;; @0024                               trapnz v11, heap_oob
;; @0024                               v20 = uextend.i64 v3
;; @0024                               v24 = iadd v20, v39  ; v39 = 16
;; @0024                               v25 = icmp ugt v24, v5
;; @0024                               trapnz v25, heap_oob
;;                                     v40 = iconst.i64 0
;; @0024                               v12 = load.i64 notrap aligned readonly can_move region2 v0+56
;; @0024                               v30 = iadd v12, v20
;; @0024                               v32 = select_spectre_guard v25, v40, v30  ; v40 = 0
;; @0024                               v38 = load.i8x16 notrap aligned little region4 v32
;; @0024                               v16 = iadd v12, v6
;; @0024                               v18 = select_spectre_guard v11, v40, v16  ; v40 = 0
;; @0024                               store notrap aligned little region4 v38, v18
;; @0028                               jump block1
;;
;;                                 block1:
;; @0028                               return
;; }
