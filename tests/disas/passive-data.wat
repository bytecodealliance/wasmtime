;;! target = "x86_64"

(module
  (data $passive "this is a passive data segment")
  (memory 0)

  (func (export "init") (param i32 i32 i32)
    local.get 0 ;; dst
    local.get 1 ;; src
    local.get 2 ;; cnt
    memory.init $passive)

  (func (export "drop")
    data.drop $passive))

;; function u0:0(i64 vmctx, i64, i32, i32, i32) tail {
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     region2 = 603979776 "VMMemoryDefinition+0x0"
;;     region3 = 603979784 "VMMemoryDefinition+0x8"
;;     region4 = 152 "VMContext+0x98"
;;     region5 = 144 "VMContext+0x90"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     sig0 = (i64 vmctx, i64, i64, i64) tail
;;     fn0 = colocated u805306368:1 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32):
;; @003d                               v5 = load.i64 notrap aligned region3 v0+64
;; @003d                               v6 = uextend.i64 v2
;; @003d                               v7 = uextend.i64 v4
;; @003d                               v8 = iconst.i64 1
;; @003d                               v9 = imul v7, v8  ; v8 = 1
;; @003d                               v10 = iadd v6, v9
;; @003d                               v11 = icmp ugt v10, v5
;; @003d                               trapnz v11, heap_oob
;; @003d                               v12 = load.i64 notrap aligned readonly can_move region2 v0+56
;; @003d                               v13 = uextend.i64 v2
;; @003d                               v14 = iconst.i64 1
;; @003d                               v15 = imul v13, v14  ; v14 = 1
;; @003d                               v16 = iadd v12, v15
;; @003d                               v17 = iconst.i64 0
;; @003d                               v18 = select_spectre_guard v11, v17, v16  ; v17 = 0
;; @003d                               v19 = load.i32 notrap aligned region4 v0+152
;; @003d                               v20 = uextend.i64 v19
;; @003d                               v21 = uextend.i64 v3
;; @003d                               v22 = uextend.i64 v4
;; @003d                               v23 = iconst.i64 1
;; @003d                               v24 = imul v22, v23  ; v23 = 1
;; @003d                               v25 = iadd v21, v24
;; @003d                               v26 = icmp ugt v25, v20
;; @003d                               trapnz v26, heap_oob
;; @003d                               v27 = load.i64 notrap aligned region5 v0+144
;; @003d                               v28 = uextend.i64 v3
;; @003d                               v29 = iadd v27, v28
;; @003d                               v30 = iconst.i64 0
;; @003d                               v31 = select_spectre_guard v26, v30, v29  ; v30 = 0
;; @003d                               v32 = uextend.i64 v4
;; @003d                               v33 = iconst.i64 0
;; @003d                               v34 = select_spectre_guard v11, v33, v32  ; v33 = 0
;; @003d                               v35 = iconst.i64 0
;; @003d                               v36 = select_spectre_guard v26, v35, v34  ; v35 = 0
;; @003d                               call fn0(v0, v18, v31, v36)
;; @0041                               jump block1
;;
;;                                 block1:
;; @0041                               return
;; }
;;
;; function u0:1(i64 vmctx, i64) tail {
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     region2 = 152 "VMContext+0x98"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64):
;; @0044                               v2 = iconst.i32 0
;; @0044                               store notrap aligned region2 v2, v0+152  ; v2 = 0
;; @0047                               jump block1
;;
;;                                 block1:
;; @0047                               return
;; }
