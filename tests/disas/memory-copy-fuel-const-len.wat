;;! target = 'x86_64'
;;! test = 'optimize'
;;! flags = '-Wfuel=100'

(module
  (memory 1)
  (func $copy_16 (param i32 i32)
    (memory.copy (local.get 0) (local.get 1) (i32.const 16))
  )
  (func $fill_128 (param i32)
    (memory.fill (local.get 0) (i32.const 0) (i32.const 128))
  )
  (func $fill_4096 (param i32)
    (memory.fill (local.get 0) (i32.const 0) (i32.const 4096))
  )
)
;; function u0:0(i64 vmctx, i64, i32, i32) tail {
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 7 ""
;;     region3 = 215 ""
;;     region4 = 105 ""
;;     region5 = 171 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     sig0 = (i64 vmctx) preserve_all
;;     fn0 = colocated u1073741824:11 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32):
;; @0023                               v4 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0023                               v5 = load.i64 notrap aligned region2 v4
;; @0023                               v6 = iconst.i64 1
;; @0023                               v7 = iadd v5, v6  ; v6 = 1
;; @0023                               v8 = iconst.i64 0
;; @0023                               v9 = icmp sge v7, v8  ; v8 = 0
;; @0023                               brif v9, block2, block3(v7)
;;
;;                                 block2 cold:
;; @0023                               v57 = iadd.i64 v5, v6  ; v6 = 1
;; @0023                               store notrap aligned region2 v57, v4
;; @0023                               call fn0(v0)
;; @0023                               v12 = load.i64 notrap aligned region2 v4
;; @0023                               jump block3(v12)
;;
;;                                 block3(v42: i64):
;; @002a                               v16 = load.i64 notrap aligned region4 v0+64
;; @002a                               v17 = uextend.i64 v2
;;                                     v46 = iconst.i64 16
;; @002a                               v21 = iadd v17, v46  ; v46 = 16
;; @002a                               v22 = icmp ugt v21, v16
;; @002a                               trapnz v22, heap_oob
;; @002a                               v29 = uextend.i64 v3
;; @002a                               v33 = iadd v29, v46  ; v46 = 16
;; @002a                               v34 = icmp ugt v33, v16
;; @002a                               trapnz v34, heap_oob
;; @002a                               v23 = load.i64 notrap aligned readonly can_move region3 v0+56
;; @002a                               v39 = iadd v23, v29
;; @002a                               v41 = load.i8x16 notrap little region5 v39
;; @002a                               v27 = iadd v23, v17
;; @002a                               store notrap little region5 v41, v27
;; @002e                               jump block1
;;
;;                                 block1:
;; @002e                               v43 = iconst.i64 20
;; @002e                               v44 = iadd.i64 v42, v43  ; v43 = 20
;; @002e                               store notrap aligned region2 v44, v4
;; @002e                               return
;; }
;;
;; function u0:1(i64 vmctx, i64, i32) tail {
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 7 ""
;;     region3 = 215 ""
;;     region4 = 105 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     sig0 = (i64 vmctx) preserve_all
;;     sig1 = (i64 vmctx, i64, i32, i64) tail
;;     fn0 = colocated u1073741824:11 sig0
;;     fn1 = colocated u805306368:2 sig1
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32):
;; @0030                               v3 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0030                               v4 = load.i64 notrap aligned region2 v3
;; @0030                               v5 = iconst.i64 1
;; @0030                               v6 = iadd v4, v5  ; v5 = 1
;; @0030                               v7 = iconst.i64 0
;; @0030                               v8 = icmp sge v6, v7  ; v7 = 0
;; @0030                               brif v8, block2, block3(v6)
;;
;;                                 block2 cold:
;; @0030                               v42 = iadd.i64 v4, v5  ; v5 = 1
;; @0030                               store notrap aligned region2 v42, v3
;; @0030                               call fn0(v0)
;; @0030                               v11 = load.i64 notrap aligned region2 v3
;; @0030                               jump block3(v11)
;;
;;                                 block3(v28: i64):
;; @0038                               v15 = load.i64 notrap aligned region4 v0+64
;; @0038                               v16 = uextend.i64 v2
;;                                     v32 = iconst.i64 128
;; @0038                               v20 = iadd v16, v32  ; v32 = 128
;; @0038                               v21 = icmp ugt v20, v15
;; @0038                               trapnz v21, heap_oob
;; @0038                               v22 = load.i64 notrap aligned readonly can_move region3 v0+56
;; @0038                               v26 = iadd v22, v16
;; @0033                               v13 = iconst.i32 0
;; @0038                               call fn1(v0, v26, v13, v32)  ; v13 = 0, v32 = 128
;; @003b                               jump block1
;;
;;                                 block1:
;; @003b                               v29 = iconst.i64 132
;; @003b                               v30 = iadd.i64 v28, v29  ; v29 = 132
;; @003b                               store notrap aligned region2 v30, v3
;; @003b                               return
;; }
;;
;; function u0:2(i64 vmctx, i64, i32) tail {
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 7 ""
;;     region3 = 215 ""
;;     region4 = 105 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     sig0 = (i64 vmctx) preserve_all
;;     sig1 = (i64 vmctx, i64, i32, i64) tail
;;     fn0 = colocated u1073741824:11 sig0
;;     fn1 = colocated u805306368:2 sig1
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32):
;; @003d                               v3 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @003d                               v4 = load.i64 notrap aligned region2 v3
;; @003d                               v5 = iconst.i64 1
;; @003d                               v6 = iadd v4, v5  ; v5 = 1
;; @003d                               v7 = iconst.i64 0
;; @003d                               v8 = icmp sge v6, v7  ; v7 = 0
;; @003d                               brif v8, block2, block3(v6)
;;
;;                                 block2 cold:
;; @003d                               v48 = iadd.i64 v4, v5  ; v5 = 1
;; @003d                               store notrap aligned region2 v48, v3
;; @003d                               call fn0(v0)
;; @003d                               v11 = load.i64 notrap aligned region2 v3
;; @003d                               jump block3(v11)
;;
;;                                 block3(v28: i64):
;; @0045                               v15 = load.i64 notrap aligned region4 v0+64
;; @0045                               v16 = uextend.i64 v2
;;                                     v38 = iconst.i64 4096
;; @0045                               v20 = iadd v16, v38  ; v38 = 4096
;; @0045                               v21 = icmp ugt v20, v15
;; @0045                               trapnz v21, heap_oob
;; @0045                               v22 = load.i64 notrap aligned readonly can_move region3 v0+56
;; @0045                               v26 = iadd v22, v16
;; @0040                               v13 = iconst.i32 0
;; @0045                               call fn1(v0, v26, v13, v38)  ; v13 = 0, v38 = 4096
;; @0045                               v29 = iconst.i64 4100
;; @0045                               v30 = iadd v28, v29  ; v29 = 4100
;; @003d                               v49 = iconst.i64 0
;; @0045                               v50 = icmp sge v30, v49  ; v49 = 0
;; @0045                               brif v50, block4, block5(v30)
;;
;;                                 block4 cold:
;; @0045                               v51 = iadd.i64 v28, v29  ; v29 = 4100
;; @0045                               store notrap aligned region2 v51, v3
;; @0045                               call fn0(v0)
;; @0045                               v35 = load.i64 notrap aligned region2 v3
;; @0045                               jump block5(v35)
;;
;;                                 block5(v37: i64):
;; @0048                               jump block1
;;
;;                                 block1:
;; @0048                               store.i64 notrap aligned region2 v37, v3
;; @0048                               return
;; }
