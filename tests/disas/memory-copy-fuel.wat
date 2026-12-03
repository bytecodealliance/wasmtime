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
;;     sig0 = (i64 vmctx) preserve_all
;;     sig1 = (i64 vmctx, i64, i64, i64) tail
;;     fn0 = colocated u1073741824:11 sig0
;;     fn1 = colocated u805306368:1 sig1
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
;; @001e                               v59 = iadd.i64 v6, v7  ; v7 = 1
;; @001e                               store notrap aligned region2 v59, v5
;; @001e                               call fn0(v0)
;; @001e                               v13 = load.i64 notrap aligned region2 v5
;; @001e                               jump block3(v13)
;;
;;                                 block3(v42: i64):
;; @0025                               v17 = load.i64 notrap aligned region4 v0+64
;; @0025                               v18 = uextend.i64 v2
;; @0025                               v19 = uextend.i64 v4
;; @0025                               v22 = iadd v18, v19
;; @0025                               v23 = icmp ugt v22, v17
;; @0025                               trapnz v23, heap_oob
;; @0025                               v30 = uextend.i64 v3
;; @0025                               v34 = iadd v30, v19
;; @0025                               v35 = icmp ugt v34, v17
;; @0025                               trapnz v35, heap_oob
;; @0025                               v24 = load.i64 notrap aligned readonly can_move region3 v0+56
;; @0025                               v28 = iadd v24, v18
;; @0025                               v40 = iadd v24, v30
;; @0025                               call fn1(v0, v28, v40, v19)
;; @0025                               v43 = iconst.i64 4
;; @0025                               v44 = iadd v42, v43  ; v43 = 4
;; @0025                               v48 = iadd v44, v19
;; @001e                               v60 = iconst.i64 0
;; @0025                               v61 = icmp sge v48, v60  ; v60 = 0
;; @0025                               brif v61, block4, block5(v48)
;;
;;                                 block4 cold:
;; @0025                               store.i64 notrap aligned region2 v48, v5
;; @0025                               call fn0(v0)
;; @0025                               v53 = load.i64 notrap aligned region2 v5
;; @0025                               jump block5(v53)
;;
;;                                 block5(v55: i64):
;; @0029                               jump block1
;;
;;                                 block1:
;; @0029                               store.i64 notrap aligned region2 v55, v5
;; @0029                               return
;; }
