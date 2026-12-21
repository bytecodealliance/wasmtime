;;! target = "x86_64"
;;! flags = "-W function-references,gc -C collector=null"
;;! test = "optimize"

(module
  (type $ty (array (mut i64)))

  (func (param i64 i64 i64) (result (ref $ty))
    (array.new_fixed $ty 3 (local.get 0) (local.get 1) (local.get 2))
  )
)
;; function u0:0(i64 vmctx, i64, i64, i64, i64) -> i32 tail {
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
;;                                 block0(v0: i64, v1: i64, v2: i64, v3: i64, v4: i64):
;; @0025                               v17 = load.i64 notrap aligned readonly can_move region2 v0+32
;; @0025                               v18 = load.i32 notrap aligned region3 v17
;;                                     v128 = iconst.i32 7
;; @0025                               v21 = uadd_overflow_trap v18, v128, user18  ; v128 = 7
;;                                     v134 = iconst.i32 -8
;; @0025                               v23 = band v21, v134  ; v134 = -8
;;                                     v110 = stack_addr.i64 ss0
;;                                     store notrap aligned region12 v23, v110
;;                                     v121 = iconst.i32 40
;; @0025                               v24 = uadd_overflow_trap v23, v121, user18  ; v121 = 40
;; @0025                               v26 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0025                               v27 = load.i64 notrap aligned region4 v26+32
;; @0025                               v25 = uextend.i64 v24
;; @0025                               v28 = icmp ule v25, v27
;; @0025                               brif v28, block2, block3
;;
;;                                 block2:
;;                                     v107 = load.i32 notrap aligned region12 v110
;;                                     v135 = iconst.i32 -1476394968
;; @0025                               v32 = load.i64 notrap aligned readonly can_move region5 v26+24
;; @0025                               v33 = uextend.i64 v107
;; @0025                               v34 = iadd v32, v33
;; @0025                               store user2 region8 v135, v34  ; v135 = -1476394968
;; @0025                               v37 = load.i64 notrap aligned readonly can_move region6 v0+40
;; @0025                               v38 = load.i32 notrap aligned readonly can_move region7 v37
;; @0025                               store user2 region9 v38, v34+4
;; @0025                               store.i32 notrap aligned region3 v24, v17
;; @0025                               v5 = iconst.i32 3
;; @0025                               v8 = iconst.i64 8
;; @0025                               v40 = iadd v34, v8  ; v8 = 8
;; @0025                               store user2 region10 v5, v40  ; v5 = 3
;; @0025                               trapz v107, user16
;; @0025                               v54 = iconst.i64 16
;; @0025                               v55 = iadd v34, v54  ; v54 = 16
;; @0025                               store.i64 user2 little region11 v2, v55
;;                                     v112 = iconst.i64 24
;; @0025                               v70 = iadd v34, v112  ; v112 = 24
;; @0025                               store.i64 user2 little region11 v3, v70
;; @0025                               v10 = iconst.i64 32
;; @0025                               v85 = iadd v34, v10  ; v10 = 32
;; @0025                               store.i64 user2 little region11 v4, v85
;; @0029                               jump block1
;;
;;                                 block3 cold:
;; @0025                               v29 = isub.i64 v25, v27
;; @0025                               v30 = call fn0(v0, v29), stack_map=[i32 @ ss0+0]
;; @0025                               jump block2
;;
;;                                 block1:
;; @0029                               return v107
;; }
