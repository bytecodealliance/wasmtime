;;! target = 'x86_64'
;;! test = 'optimize'
;;! flags = '-Wfuel=100'

(module
  (memory 1)
  (func $copy (param i32 i32 i32)
    (memory.copy (local.get 0) (local.get 1) (local.get 2))
  )
)
;; function u0:0(i64 vmctx, i64, i32, i32, i32) tail {
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 7 ""
;;     region3 = 215 ""
;;     region4 = 105 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     sig0 = (i64 vmctx) -> i8 tail
;;     sig1 = (i64 vmctx, i64, i64, i64) tail
;;     fn0 = colocated u805306368:11 sig0
;;     fn1 = colocated u805306368:1 sig1
;;     stack_map_regions = 256..288
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32):
;; @001e                               v5 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @001e                               v6 = load.i64 notrap aligned region2 v5
;; @001e                               v7 = iconst.i64 1
;; @001e                               v8 = iadd v6, v7  ; v7 = 1
;; @001e                               v9 = iconst.i64 0
;; @001e                               v10 = icmp sge v8, v9  ; v9 = 0
;; @001e                               brif v10, block2, block3(v8)
;;
;;                                 block2 cold:
;; @001e                               v69 = iadd.i64 v6, v7  ; v7 = 1
;; @001e                               store notrap aligned region2 v69, v5
;; @001e                               v12 = call fn0(v0)
;; @001e                               v14 = load.i64 notrap aligned region2 v5
;; @001e                               jump block3(v14)
;;
;;                                 block3(v51: i64):
;; @0025                               v18 = load.i64 notrap aligned region4 v0+64
;; @0025                               v19 = uextend.i64 v2
;; @0025                               v20 = uextend.i64 v4
;; @0025                               v23 = iadd v19, v20
;; @0025                               v24 = icmp ugt v23, v18
;; @0025                               trapnz v24, heap_oob
;; @0025                               v33 = uextend.i64 v3
;; @0025                               v37 = iadd v33, v20
;; @0025                               v38 = icmp ugt v37, v18
;; @0025                               trapnz v38, heap_oob
;; @0025                               v25 = load.i64 notrap aligned readonly can_move region3 v0+56
;; @0025                               v29 = iadd v25, v19
;; @001e                               v70 = iconst.i64 0
;; @0025                               v71 = select_spectre_guard v24, v70, v29  ; v70 = 0
;; @0025                               v43 = iadd v25, v33
;; @0025                               v72 = select_spectre_guard v38, v70, v43  ; v70 = 0
;; @0025                               v73 = select_spectre_guard v24, v70, v20  ; v70 = 0
;; @0025                               v74 = select_spectre_guard v38, v70, v73  ; v70 = 0
;; @0025                               call fn1(v0, v71, v72, v74)
;; @0025                               v52 = iconst.i64 4
;; @0025                               v53 = iadd v51, v52  ; v52 = 4
;; @0025                               v57 = iadd v53, v20
;; @0025                               v75 = icmp sge v57, v70  ; v70 = 0
;; @0025                               brif v75, block4, block5(v57)
;;
;;                                 block4 cold:
;; @0025                               store.i64 notrap aligned region2 v57, v5
;; @0025                               v61 = call fn0(v0)
;; @0025                               v63 = load.i64 notrap aligned region2 v5
;; @0025                               jump block5(v63)
;;
;;                                 block5(v65: i64):
;; @0029                               jump block1
;;
;;                                 block1:
;; @0029                               store.i64 notrap aligned region2 v65, v5
;; @0029                               return
;; }
