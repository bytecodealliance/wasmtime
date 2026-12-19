;;! target = "x86_64"
;;! flags = "-W function-references,gc -C collector=null"
;;! test = "optimize"

(module
  (type $ty (struct (field (mut funcref))))

  (func (param funcref) (result (ref $ty))
    (struct.new $ty (local.get 0))
  )
)
;; function u0:0(i64 vmctx, i64, i64) -> i32 tail {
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
;;     region10 = 147 ""
;;     region11 = 256 "stack map"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     sig0 = (i64 vmctx, i64) -> i64 tail
;;     sig1 = (i64 vmctx, i64) -> i8 tail
;;     fn0 = colocated u805306368:24 sig0
;;     fn1 = colocated u805306368:22 sig1
;;     stack_map_regions = 256..288
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i64):
;; @0020                               v3 = call fn0(v0, v2)
;; @0020                               v9 = load.i64 notrap aligned readonly can_move region2 v0+32
;; @0020                               v10 = load.i32 notrap aligned region3 v9
;;                                     v46 = iconst.i32 7
;; @0020                               v13 = uadd_overflow_trap v10, v46, user18  ; v46 = 7
;;                                     v52 = iconst.i32 -8
;; @0020                               v15 = band v13, v52  ; v52 = -8
;;                                     v39 = stack_addr.i64 ss0
;;                                     store notrap aligned region11 v15, v39
;; @0020                               v5 = iconst.i32 16
;; @0020                               v16 = uadd_overflow_trap v15, v5, user18  ; v5 = 16
;; @0020                               v18 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0020                               v19 = load.i64 notrap aligned region4 v18+32
;; @0020                               v17 = uextend.i64 v16
;; @0020                               v20 = icmp ule v17, v19
;; @0020                               brif v20, block2, block3
;;
;;                                 block2:
;;                                     v36 = load.i32 notrap aligned region11 v39
;;                                     v53 = iconst.i32 -1342177264
;; @0020                               v24 = load.i64 notrap aligned readonly can_move region5 v18+24
;; @0020                               v25 = uextend.i64 v36
;; @0020                               v26 = iadd v24, v25
;; @0020                               store user2 region8 v53, v26  ; v53 = -1342177264
;; @0020                               v29 = load.i64 notrap aligned readonly can_move region6 v0+40
;; @0020                               v30 = load.i32 notrap aligned readonly can_move region7 v29
;; @0020                               store user2 region9 v30, v26+4
;; @0020                               store.i32 notrap aligned region3 v16, v9
;; @0020                               v4 = ireduce.i32 v3
;; @0020                               v31 = iconst.i64 8
;; @0020                               v32 = iadd v26, v31  ; v31 = 8
;; @0020                               store user2 little region10 v4, v32
;; @0023                               jump block1
;;
;;                                 block3 cold:
;; @0020                               v21 = isub.i64 v17, v19
;; @0020                               v22 = call fn1(v0, v21), stack_map=[i32 @ ss0+0]
;; @0020                               jump block2
;;
;;                                 block1:
;; @0023                               return v36
;; }
