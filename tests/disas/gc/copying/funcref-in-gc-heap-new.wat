;;! target = "x86_64"
;;! flags = "-W function-references,gc -C collector=copying"
;;! test = "optimize"
(module
  (type $ty (struct (field (mut funcref))))

  (func (param funcref) (result (ref $ty))
    (struct.new $ty (local.get 0))
  )
)
;; function u0:0(i64 vmctx, i64, i64) -> i32 tail {
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 65 ""
;;     region3 = 210 ""
;;     region4 = 115 ""
;;     region5 = 130 ""
;;     region6 = 134 ""
;;     region7 = 160 ""
;;     region8 = 77 ""
;;     region9 = 87 ""
;;     region10 = 175 ""
;;     region11 = 147 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     sig0 = (i64 vmctx, i64) -> i64 tail
;;     sig1 = (i64 vmctx, i32, i32, i32, i32) -> i32 tail
;;     fn0 = colocated u805306368:24 sig0
;;     fn1 = colocated u805306368:23 sig1
;;     stack_map_regions = 256..288
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i64):
;; @0020                               v3 = call fn0(v0, v2)
;; @0020                               v6 = load.i64 notrap aligned readonly can_move region2 v0+32
;; @0020                               v7 = load.i32 notrap aligned region3 v6
;; @0020                               v8 = load.i32 notrap aligned region4 v6+4
;; @0020                               v14 = uextend.i64 v7
;;                                     v39 = iconst.i64 32
;; @0020                               v15 = iadd v14, v39  ; v39 = 32
;; @0020                               v16 = uextend.i64 v8
;; @0020                               v17 = icmp ule v15, v16
;; @0020                               brif v17, block2, block3
;;
;;                                 block2:
;; @0020                               v55 = iconst.i32 32
;;                                     v53 = iadd.i32 v7, v55  ; v55 = 32
;; @0020                               store notrap aligned region3 v53, v6
;; @0020                               v56 = iconst.i32 -1342177278
;; @0020                               v57 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0020                               v58 = load.i64 notrap aligned readonly can_move region7 v57+24
;; @0020                               v31 = iadd v58, v14
;; @0020                               store user2 region8 v56, v31  ; v56 = -1342177278
;; @0020                               v59 = load.i64 notrap aligned readonly can_move region5 v0+40
;; @0020                               v60 = load.i32 notrap aligned readonly can_move region6 v59
;; @0020                               store user2 region9 v60, v31+4
;;                                     v61 = iconst.i64 32
;; @0020                               istore32 user2 region10 v61, v31+8  ; v61 = 32
;; @0020                               jump block4(v7, v31)
;;
;;                                 block3 cold:
;; @0020                               v18 = iconst.i32 -1342177278
;; @0020                               v19 = load.i64 notrap aligned readonly can_move region5 v0+40
;; @0020                               v20 = load.i32 notrap aligned readonly can_move region6 v19
;; @0020                               v5 = iconst.i32 32
;; @0020                               v21 = iconst.i32 16
;; @0020                               v22 = call fn1(v0, v18, v20, v5, v21)  ; v18 = -1342177278, v5 = 32, v21 = 16
;; @0020                               v23 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0020                               v24 = load.i64 notrap aligned readonly can_move region7 v23+24
;; @0020                               v25 = uextend.i64 v22
;; @0020                               v26 = iadd v24, v25
;; @0020                               jump block4(v22, v26)
;;
;;                                 block4(v35: i32, v36: i64):
;; @0020                               v4 = ireduce.i32 v3
;; @0020                               v37 = iconst.i64 16
;; @0020                               v38 = iadd v36, v37  ; v37 = 16
;; @0020                               store user2 little region11 v4, v38
;; @0023                               jump block1
;;
;;                                 block1:
;; @0023                               return v35
;; }
