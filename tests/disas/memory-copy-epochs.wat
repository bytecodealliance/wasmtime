;;! target = 'x86_64'
;;! test = 'optimize'
;;! flags = '-Wepoch-interruption'

(module
  (memory 1)
  (func $copy (param i32 i32 i32)
    (memory.copy (local.get 0) (local.get 1) (local.get 2))
  )
)
;; function u0:0(i64 vmctx, i64, i32, i32, i32) tail {
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 235 ""
;;     region3 = 6 ""
;;     region4 = 109 ""
;;     region5 = 215 ""
;;     region6 = 105 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     sig0 = (i64 vmctx) preserve_all
;;     sig1 = (i64 vmctx, i64, i64, i64) tail
;;     fn0 = colocated u1073741824:12 sig0
;;     fn1 = colocated u805306368:1 sig1
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32):
;; @001e                               v5 = load.i64 notrap aligned region2 v0+24
;; @001e                               v6 = load.i64 notrap aligned region3 v5
;; @001e                               v7 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @001e                               v8 = load.i64 notrap aligned region4 v7+8
;; @001e                               v9 = icmp uge v6, v8
;; @001e                               brif v9, block3, block2(v8)
;;
;;                                 block3 cold:
;; @001e                               call fn0(v0)
;; @001e                               v11 = load.i64 notrap aligned region4 v7+8
;; @001e                               jump block2(v11)
;;
;;                                 block2(v42: i64):
;; @0025                               v15 = load.i64 notrap aligned region6 v0+64
;; @0025                               v16 = uextend.i64 v2
;; @0025                               v17 = uextend.i64 v4
;; @0025                               v20 = iadd v16, v17
;; @0025                               v21 = icmp ugt v20, v15
;; @0025                               trapnz v21, heap_oob
;; @0025                               v28 = uextend.i64 v3
;; @0025                               v32 = iadd v28, v17
;; @0025                               v33 = icmp ugt v32, v15
;; @0025                               trapnz v33, heap_oob
;; @0025                               v22 = load.i64 notrap aligned readonly can_move region5 v0+56
;; @0025                               v26 = iadd v22, v16
;; @0025                               v38 = iadd v22, v28
;; @0025                               call fn1(v0, v26, v38, v17)
;; @0025                               v41 = load.i64 notrap aligned region3 v5
;; @0025                               v43 = icmp uge v41, v42
;; @0025                               brif v43, block5, block4
;;
;;                                 block5 cold:
;; @0025                               v45 = load.i64 notrap aligned region4 v7+8
;; @0025                               v46 = icmp.i64 uge v41, v45
;; @0025                               brif v46, block6, block4
;;
;;                                 block6 cold:
;; @0025                               call fn0(v0)
;; @0025                               v48 = load.i64 notrap aligned region4 v7+8
;; @0025                               jump block4
;;
;;                                 block4:
;; @0029                               jump block1
;;
;;                                 block1:
;; @0029                               return
;; }
