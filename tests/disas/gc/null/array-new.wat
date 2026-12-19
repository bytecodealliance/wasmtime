;;! target = "x86_64"
;;! flags = "-W function-references,gc -C collector=null"
;;! test = "optimize"

(module
  (type $ty (array (mut i64)))

  (func (param i64 i32) (result (ref $ty))
    (array.new $ty (local.get 0) (local.get 1))
  )
)
;; function u0:0(i64 vmctx, i64, i64, i32) -> i32 tail {
;;     ss0 = explicit_slot 4, align = 4
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 65 ""
;;     region3 = 177 ""
;;     region4 = 196 ""
;;     region5 = 160 ""
;;     region6 = 130 ""
;;     region7 = 134 ""
;;     region8 = 77 ""
;;     region9 = 87 ""
;;     region10 = 108 ""
;;     region11 = 5 ""
;;     region12 = 256 "stack map"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     sig0 = (i64 vmctx, i64) -> i8 tail
;;     fn0 = colocated u805306368:22 sig0
;;     stack_map_regions = 256..288
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i64, v3: i32):
;; @0022                               v5 = uextend.i64 v3
;;                                     v98 = iconst.i64 3
;;                                     v99 = ishl v5, v98  ; v98 = 3
;; @0022                               v8 = iconst.i64 32
;; @0022                               v9 = ushr v99, v8  ; v8 = 32
;; @0022                               trapnz v9, user18
;; @0022                               v4 = iconst.i32 16
;;                                     v105 = iconst.i32 3
;;                                     v106 = ishl v3, v105  ; v105 = 3
;; @0022                               v11 = uadd_overflow_trap v4, v106, user18  ; v4 = 16
;; @0022                               v13 = iconst.i32 -67108864
;; @0022                               v14 = band v11, v13  ; v13 = -67108864
;; @0022                               trapnz v14, user18
;; @0022                               v15 = load.i64 notrap aligned readonly can_move region2 v0+32
;; @0022                               v16 = load.i32 notrap aligned region3 v15
;;                                     v109 = iconst.i32 7
;; @0022                               v19 = uadd_overflow_trap v16, v109, user18  ; v109 = 7
;;                                     v115 = iconst.i32 -8
;; @0022                               v21 = band v19, v115  ; v115 = -8
;;                                     v97 = stack_addr.i64 ss0
;;                                     store notrap aligned region12 v21, v97
;; @0022                               v22 = uadd_overflow_trap v21, v11, user18
;; @0022                               v24 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0022                               v25 = load.i64 notrap aligned region4 v24+32
;; @0022                               v23 = uextend.i64 v22
;; @0022                               v26 = icmp ule v23, v25
;; @0022                               brif v26, block2, block3
;;
;;                                 block2:
;;                                     v94 = load.i32 notrap aligned region12 v97
;; @0022                               v33 = iconst.i32 -1476395008
;;                                     v116 = bor.i32 v11, v33  ; v33 = -1476395008
;; @0022                               v30 = load.i64 notrap aligned readonly can_move region5 v24+24
;; @0022                               v31 = uextend.i64 v94
;; @0022                               v32 = iadd v30, v31
;; @0022                               store user2 region8 v116, v32
;; @0022                               v35 = load.i64 notrap aligned readonly can_move region6 v0+40
;; @0022                               v36 = load.i32 notrap aligned readonly can_move region7 v35
;; @0022                               store user2 region9 v36, v32+4
;; @0022                               store.i32 notrap aligned region3 v22, v15
;; @0022                               v6 = iconst.i64 8
;; @0022                               v38 = iadd v32, v6  ; v6 = 8
;; @0022                               store.i32 user2 region10 v3, v38
;; @0022                               trapz v94, user16
;; @0022                               v74 = load.i64 notrap aligned region4 v24+32
;; @0022                               v58 = iconst.i64 16
;; @0022                               v59 = iadd v32, v58  ; v58 = 16
;; @0022                               v76 = uadd_overflow_trap v59, v99, user2
;; @0022                               v75 = iadd v30, v74
;; @0022                               v77 = icmp ugt v76, v75
;; @0022                               trapnz v77, user2
;; @0022                               v39 = iconst.i32 0
;;                                     v133 = icmp.i32 eq v3, v39  ; v39 = 0
;; @0022                               v78 = iadd v59, v99
;; @0022                               brif v133, block5, block4(v59)
;;
;;                                 block4(v81: i64):
;; @0022                               store.i64 user2 little region11 v2, v81
;; @0022                               v135 = iconst.i64 8
;; @0022                               v136 = iadd v81, v135  ; v135 = 8
;; @0022                               v84 = icmp eq v136, v78
;; @0022                               brif v84, block5, block4(v136)
;;
;;                                 block5:
;; @0025                               jump block1
;;
;;                                 block3 cold:
;; @0022                               v27 = isub.i64 v23, v25
;; @0022                               v28 = call fn0(v0, v27), stack_map=[i32 @ ss0+0]
;; @0022                               jump block2
;;
;;                                 block1:
;; @0025                               return v94
;; }
