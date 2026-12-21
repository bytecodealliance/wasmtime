;;! target = "x86_64"
;;! flags = "-W function-references,gc -C collector=drc"
;;! test = "optimize"

(module
  (type $ty (array (mut anyref)))

  (func (param anyref anyref anyref) (result (ref $ty))
    (array.new_fixed $ty 3 (local.get 0) (local.get 1) (local.get 2))
  )
)
;; function u0:0(i64 vmctx, i64, i32, i32, i32) -> i32 tail {
;;     ss0 = explicit_slot 4, align = 4
;;     ss1 = explicit_slot 4, align = 4
;;     ss2 = explicit_slot 4, align = 4
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 130 ""
;;     region3 = 134 ""
;;     region4 = 160 ""
;;     region5 = 108 ""
;;     region6 = 196 ""
;;     region7 = 5 ""
;;     region8 = 115 ""
;;     region9 = 256 "stack map"
;;     region10 = 257 "stack map"
;;     region11 = 258 "stack map"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     sig0 = (i64 vmctx, i32, i32, i32, i32) -> i32 tail
;;     fn0 = colocated u805306368:23 sig0
;;     stack_map_regions = 256..288
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32):
;;                                     v163 = stack_addr.i64 ss2
;;                                     store notrap aligned region11 v2, v163
;;                                     v164 = stack_addr.i64 ss1
;;                                     store notrap aligned region10 v3, v164
;;                                     v165 = stack_addr.i64 ss0
;;                                     store notrap aligned region9 v4, v165
;; @0025                               v14 = iconst.i32 -1476395008
;; @0025                               v15 = load.i64 notrap aligned readonly can_move region2 v0+40
;; @0025                               v16 = load.i32 notrap aligned readonly can_move region3 v15
;;                                     v177 = iconst.i32 40
;; @0025                               v17 = iconst.i32 8
;; @0025                               v18 = call fn0(v0, v14, v16, v177, v17), stack_map=[i32 @ ss2+0, i32 @ ss1+0, i32 @ ss0+0]  ; v14 = -1476395008, v177 = 40, v17 = 8
;; @0025                               v5 = iconst.i32 3
;; @0025                               v19 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0025                               v20 = load.i64 notrap aligned readonly can_move region4 v19+24
;; @0025                               v21 = uextend.i64 v18
;; @0025                               v22 = iadd v20, v21
;; @0025                               v23 = iconst.i64 24
;; @0025                               v24 = iadd v22, v23  ; v23 = 24
;; @0025                               store user2 region5 v5, v24  ; v5 = 3
;; @0025                               trapz v18, user16
;;                                     v162 = load.i32 notrap aligned region11 v163
;; @0025                               v40 = iconst.i32 1
;; @0025                               v41 = band v162, v40  ; v40 = 1
;; @0025                               v25 = iconst.i32 0
;; @0025                               v43 = icmp eq v162, v25  ; v25 = 0
;; @0025                               v44 = uextend.i32 v43
;; @0025                               v45 = bor v41, v44
;; @0025                               brif v45, block3, block2
;;
;;                                 block2:
;; @0025                               v46 = uextend.i64 v162
;; @0025                               v49 = iadd.i64 v20, v46
;; @0025                               v50 = iconst.i64 8
;; @0025                               v51 = iadd v49, v50  ; v50 = 8
;; @0025                               v52 = load.i64 user2 region8 v51
;; @0025                               v53 = iconst.i64 1
;; @0025                               v54 = iadd v52, v53  ; v53 = 1
;; @0025                               store user2 region8 v54, v51
;; @0025                               jump block3
;;
;;                                 block3:
;; @0025                               v38 = iconst.i64 28
;; @0025                               v39 = iadd.i64 v22, v38  ; v38 = 28
;; @0025                               store.i32 user2 little region7 v162, v39
;;                                     v152 = load.i32 notrap aligned region10 v164
;; @0025                               v198 = iconst.i32 1
;; @0025                               v199 = band v152, v198  ; v198 = 1
;; @0025                               v200 = iconst.i32 0
;; @0025                               v201 = icmp eq v152, v200  ; v200 = 0
;; @0025                               v80 = uextend.i32 v201
;; @0025                               v81 = bor v199, v80
;; @0025                               brif v81, block5, block4
;;
;;                                 block4:
;; @0025                               v82 = uextend.i64 v152
;; @0025                               v85 = iadd.i64 v20, v82
;; @0025                               v202 = iconst.i64 8
;; @0025                               v87 = iadd v85, v202  ; v202 = 8
;; @0025                               v88 = load.i64 user2 region8 v87
;; @0025                               v203 = iconst.i64 1
;; @0025                               v90 = iadd v88, v203  ; v203 = 1
;; @0025                               store user2 region8 v90, v87
;; @0025                               jump block5
;;
;;                                 block5:
;; @0025                               v10 = iconst.i64 32
;; @0025                               v75 = iadd.i64 v22, v10  ; v10 = 32
;; @0025                               store.i32 user2 little region7 v152, v75
;;                                     v142 = load.i32 notrap aligned region9 v165
;; @0025                               v204 = iconst.i32 1
;; @0025                               v205 = band v142, v204  ; v204 = 1
;; @0025                               v206 = iconst.i32 0
;; @0025                               v207 = icmp eq v142, v206  ; v206 = 0
;; @0025                               v116 = uextend.i32 v207
;; @0025                               v117 = bor v205, v116
;; @0025                               brif v117, block7, block6
;;
;;                                 block6:
;; @0025                               v118 = uextend.i64 v142
;; @0025                               v121 = iadd.i64 v20, v118
;; @0025                               v208 = iconst.i64 8
;; @0025                               v123 = iadd v121, v208  ; v208 = 8
;; @0025                               v124 = load.i64 user2 region8 v123
;; @0025                               v209 = iconst.i64 1
;; @0025                               v126 = iadd v124, v209  ; v209 = 1
;; @0025                               store user2 region8 v126, v123
;; @0025                               jump block7
;;
;;                                 block7:
;; @0025                               v110 = iconst.i64 36
;; @0025                               v111 = iadd.i64 v22, v110  ; v110 = 36
;; @0025                               store.i32 user2 little region7 v142, v111
;; @0029                               jump block1
;;
;;                                 block1:
;; @0029                               return v18
;; }
