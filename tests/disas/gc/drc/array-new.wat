;;! target = "x86_64"
;;! flags = "-W function-references,gc -C collector=drc"
;;! test = "optimize"

(module
  (type $ty (array (mut i64)))

  (func (param i64 i32) (result (ref $ty))
    (array.new $ty (local.get 0) (local.get 1))
  )
)
;; function u0:0(i64 vmctx, i64, i64, i32) -> i32 tail {
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 130 ""
;;     region3 = 134 ""
;;     region4 = 160 ""
;;     region5 = 108 ""
;;     region6 = 196 ""
;;     region7 = 5 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     sig0 = (i64 vmctx, i32, i32, i32, i32) -> i32 tail
;;     fn0 = colocated u805306368:23 sig0
;;     stack_map_regions = 256..288
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i64, v3: i32):
;; @0022                               v5 = uextend.i64 v3
;;                                     v69 = iconst.i64 3
;;                                     v70 = ishl v5, v69  ; v69 = 3
;; @0022                               v8 = iconst.i64 32
;; @0022                               v9 = ushr v70, v8  ; v8 = 32
;; @0022                               trapnz v9, user18
;; @0022                               v4 = iconst.i32 32
;;                                     v76 = iconst.i32 3
;;                                     v77 = ishl v3, v76  ; v76 = 3
;; @0022                               v11 = uadd_overflow_trap v4, v77, user18  ; v4 = 32
;; @0022                               v12 = iconst.i32 -1476395008
;; @0022                               v13 = load.i64 notrap aligned readonly can_move region2 v0+40
;; @0022                               v14 = load.i32 notrap aligned readonly can_move region3 v13
;;                                     v74 = iconst.i32 8
;; @0022                               v16 = call fn0(v0, v12, v14, v11, v74)  ; v12 = -1476395008, v74 = 8
;; @0022                               v17 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0022                               v18 = load.i64 notrap aligned readonly can_move region4 v17+24
;; @0022                               v19 = uextend.i64 v16
;; @0022                               v20 = iadd v18, v19
;; @0022                               v21 = iconst.i64 24
;; @0022                               v22 = iadd v20, v21  ; v21 = 24
;; @0022                               store user2 region5 v3, v22
;; @0022                               trapz v16, user16
;; @0022                               v58 = load.i64 notrap aligned region6 v17+32
;; @0022                               v43 = iadd v20, v8  ; v8 = 32
;; @0022                               v60 = uadd_overflow_trap v43, v70, user2
;; @0022                               v59 = iadd v18, v58
;; @0022                               v61 = icmp ugt v60, v59
;; @0022                               trapnz v61, user2
;; @0022                               v23 = iconst.i32 0
;;                                     v95 = icmp eq v3, v23  ; v23 = 0
;; @0022                               v6 = iconst.i64 8
;; @0022                               v62 = iadd v43, v70
;; @0022                               brif v95, block3, block2(v43)
;;
;;                                 block2(v65: i64):
;; @0022                               store.i64 user2 little region7 v2, v65
;; @0022                               v97 = iconst.i64 8
;; @0022                               v98 = iadd v65, v97  ; v97 = 8
;; @0022                               v68 = icmp eq v98, v62
;; @0022                               brif v68, block3, block2(v98)
;;
;;                                 block3:
;; @0025                               jump block1
;;
;;                                 block1:
;; @0025                               return v16
;; }
