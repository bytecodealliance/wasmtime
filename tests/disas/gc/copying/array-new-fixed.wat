;;! target = "x86_64"
;;! flags = "-W function-references,gc -C collector=copying"
;;! test = "optimize"
(module
  (type $ty (array (mut i64)))

  (func (param i64 i64 i64) (result (ref $ty))
    (array.new_fixed $ty 3 (local.get 0) (local.get 1) (local.get 2))
  )
)
;; function u0:0(i64 vmctx, i64, i64, i64, i64) -> i32 tail {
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
;;     region11 = 108 ""
;;     region12 = 196 ""
;;     region13 = 5 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     sig0 = (i64 vmctx, i32, i32, i32, i32) -> i32 tail
;;     fn0 = colocated u805306368:23 sig0
;;     stack_map_regions = 256..288
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i64, v3: i64, v4: i64):
;; @0025                               v14 = load.i64 notrap aligned readonly can_move region2 v0+32
;; @0025                               v15 = load.i32 notrap aligned region3 v14
;; @0025                               v16 = load.i32 notrap aligned region4 v14+4
;; @0025                               v22 = uextend.i64 v15
;;                                     v102 = iconst.i64 48
;; @0025                               v23 = iadd v22, v102  ; v102 = 48
;; @0025                               v24 = uextend.i64 v16
;; @0025                               v25 = icmp ule v23, v24
;; @0025                               brif v25, block2, block3
;;
;;                                 block2:
;;                                     v126 = iconst.i32 48
;;                                     v116 = iadd.i32 v15, v126  ; v126 = 48
;; @0025                               store notrap aligned region3 v116, v14
;; @0025                               v127 = iconst.i32 -1476395002
;; @0025                               v128 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0025                               v129 = load.i64 notrap aligned readonly can_move region7 v128+24
;; @0025                               v39 = iadd v129, v22
;; @0025                               store user2 region8 v127, v39  ; v127 = -1476395002
;; @0025                               v130 = load.i64 notrap aligned readonly can_move region5 v0+40
;; @0025                               v131 = load.i32 notrap aligned readonly can_move region6 v130
;; @0025                               store user2 region9 v131, v39+4
;;                                     v132 = iconst.i64 48
;; @0025                               istore32 user2 region10 v132, v39+8  ; v132 = 48
;; @0025                               jump block4(v15, v39)
;;
;;                                 block3 cold:
;; @0025                               v26 = iconst.i32 -1476395002
;; @0025                               v27 = load.i64 notrap aligned readonly can_move region5 v0+40
;; @0025                               v28 = load.i32 notrap aligned readonly can_move region6 v27
;;                                     v101 = iconst.i32 48
;; @0025                               v29 = iconst.i32 16
;; @0025                               v30 = call fn0(v0, v26, v28, v101, v29)  ; v26 = -1476395002, v101 = 48, v29 = 16
;; @0025                               v31 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0025                               v32 = load.i64 notrap aligned readonly can_move region7 v31+24
;; @0025                               v33 = uextend.i64 v30
;; @0025                               v34 = iadd v32, v33
;; @0025                               jump block4(v30, v34)
;;
;;                                 block4(v43: i32, v44: i64):
;; @0025                               v5 = iconst.i32 3
;; @0025                               v45 = iconst.i64 16
;; @0025                               v46 = iadd v44, v45  ; v45 = 16
;; @0025                               store user2 region11 v5, v46  ; v5 = 3
;; @0025                               trapz v43, user16
;; @0025                               v133 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0025                               v134 = load.i64 notrap aligned readonly can_move region7 v133+24
;; @0025                               v48 = uextend.i64 v43
;; @0025                               v51 = iadd v134, v48
;; @0025                               v53 = iadd v51, v45  ; v45 = 16
;; @0025                               v54 = load.i32 user2 readonly region11 v53
;; @0025                               trapz v54, user17
;;                                     v93 = iconst.i64 24
;; @0025                               v61 = iadd v51, v93  ; v93 = 24
;; @0025                               store.i64 user2 little region13 v2, v61
;; @0025                               v62 = iconst.i32 1
;;                                     v122 = icmp ugt v54, v62  ; v62 = 1
;; @0025                               trapz v122, user17
;; @0025                               v10 = iconst.i64 32
;; @0025                               v76 = iadd v51, v10  ; v10 = 32
;; @0025                               store.i64 user2 little region13 v3, v76
;; @0025                               v77 = iconst.i32 2
;;                                     v124 = icmp ugt v54, v77  ; v77 = 2
;; @0025                               trapz v124, user17
;; @0025                               v90 = iconst.i64 40
;; @0025                               v91 = iadd v51, v90  ; v90 = 40
;; @0025                               store.i64 user2 little region13 v4, v91
;; @0029                               jump block1
;;
;;                                 block1:
;; @0029                               return v43
;; }
