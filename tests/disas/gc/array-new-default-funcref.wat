;;! target = 'x86_64'
;;! test = 'optimize'
;;! flags = '-Wgc'

(module
  (type $a (array (mut funcref)))

  (func $fill (param $len i32) (result (ref $a))
    (array.new_default $a (local.get $len))
  )
)
;; function u0:0(i64 vmctx, i64, i32) -> i32 tail {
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
;;     sig0 = (i64 vmctx, i64) -> i64 tail
;;     sig1 = (i64 vmctx, i32, i32, i32, i32) -> i32 tail
;;     fn0 = colocated u805306368:24 sig0
;;     fn1 = colocated u805306368:23 sig1
;;     stack_map_regions = 256..288
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32):
;; @001f                               v3 = iconst.i64 0
;; @001f                               v4 = call fn0(v0, v3)  ; v3 = 0
;; @001f                               v7 = uextend.i64 v2
;;                                     v93 = iconst.i64 2
;;                                     v94 = ishl v7, v93  ; v93 = 2
;; @001f                               v10 = iconst.i64 32
;; @001f                               v11 = ushr v94, v10  ; v10 = 32
;; @001f                               trapnz v11, user18
;; @001f                               v6 = iconst.i32 20
;;                                     v100 = iconst.i32 2
;;                                     v101 = ishl v2, v100  ; v100 = 2
;; @001f                               v13 = uadd_overflow_trap v6, v101, user18  ; v6 = 20
;; @001f                               v14 = load.i64 notrap aligned readonly can_move region2 v0+32
;; @001f                               v15 = load.i32 notrap aligned region3 v14
;; @001f                               v16 = load.i32 notrap aligned region4 v14+4
;; @001f                               v22 = uextend.i64 v15
;; @001f                               v17 = uextend.i64 v13
;; @001f                               v18 = iconst.i64 15
;; @001f                               v20 = iadd v17, v18  ; v18 = 15
;; @001f                               v19 = iconst.i64 -16
;; @001f                               v21 = band v20, v19  ; v19 = -16
;; @001f                               v23 = iadd v22, v21
;; @001f                               v24 = uextend.i64 v16
;; @001f                               v25 = icmp ule v23, v24
;; @001f                               brif v25, block2, block3
;;
;;                                 block2:
;;                                     v109 = iconst.i32 15
;;                                     v110 = iadd.i32 v13, v109  ; v109 = 15
;;                                     v113 = iconst.i32 -16
;;                                     v114 = band v110, v113  ; v113 = -16
;;                                     v116 = iadd.i32 v15, v114
;; @001f                               store notrap aligned region3 v116, v14
;; @001f                               v133 = iconst.i32 -1476395002
;; @001f                               v134 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @001f                               v135 = load.i64 notrap aligned readonly can_move region7 v134+24
;; @001f                               v39 = iadd v135, v22
;; @001f                               store user2 region8 v133, v39  ; v133 = -1476395002
;; @001f                               v136 = load.i64 notrap aligned readonly can_move region5 v0+40
;; @001f                               v137 = load.i32 notrap aligned readonly can_move region6 v136
;; @001f                               store user2 region9 v137, v39+4
;; @001f                               v138 = band.i64 v20, v19  ; v19 = -16
;; @001f                               istore32 user2 region10 v138, v39+8
;; @001f                               jump block4(v15, v39)
;;
;;                                 block3 cold:
;; @001f                               v26 = iconst.i32 -1476395002
;; @001f                               v27 = load.i64 notrap aligned readonly can_move region5 v0+40
;; @001f                               v28 = load.i32 notrap aligned readonly can_move region6 v27
;; @001f                               v29 = iconst.i32 16
;; @001f                               v30 = call fn1(v0, v26, v28, v13, v29)  ; v26 = -1476395002, v29 = 16
;; @001f                               v31 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @001f                               v32 = load.i64 notrap aligned readonly can_move region7 v31+24
;; @001f                               v33 = uextend.i64 v30
;; @001f                               v34 = iadd v32, v33
;; @001f                               jump block4(v30, v34)
;;
;;                                 block4(v43: i32, v44: i64):
;; @001f                               v45 = iconst.i64 16
;; @001f                               v46 = iadd v44, v45  ; v45 = 16
;; @001f                               store.i32 user2 region11 v2, v46
;; @001f                               trapz v43, user16
;; @001f                               v139 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @001f                               v140 = load.i64 notrap aligned readonly can_move region7 v139+24
;; @001f                               v48 = uextend.i64 v43
;; @001f                               v51 = iadd v140, v48
;; @001f                               v53 = iadd v51, v45  ; v45 = 16
;; @001f                               v54 = load.i32 user2 readonly region11 v53
;; @001f                               v55 = uextend.i64 v54
;; @001f                               v61 = icmp.i64 ugt v7, v55
;; @001f                               trapnz v61, user17
;; @001f                               v82 = load.i64 notrap aligned region12 v139+32
;; @001f                               v66 = iconst.i64 20
;; @001f                               v67 = iadd v51, v66  ; v66 = 20
;; @001f                               v141 = iconst.i64 0
;; @001f                               v142 = select_spectre_guard v61, v141, v67  ; v141 = 0
;; @001f                               v143 = select_spectre_guard v61, v141, v7  ; v141 = 0
;;                                     v144 = iconst.i64 2
;;                                     v145 = ishl v143, v144  ; v144 = 2
;; @001f                               v84 = uadd_overflow_trap v142, v145, user2
;; @001f                               v83 = iadd v140, v82
;; @001f                               v85 = icmp ugt v84, v83
;; @001f                               trapnz v85, user2
;; @001f                               v146 = icmp eq v143, v141  ; v141 = 0
;; @001f                               v5 = ireduce.i32 v4
;; @001f                               v8 = iconst.i64 4
;; @001f                               v86 = iadd v142, v145
;; @001f                               brif v146, block6, block5(v142)
;;
;;                                 block5(v89: i64):
;; @001f                               store.i32 notrap aligned little region13 v5, v89
;; @001f                               v147 = iconst.i64 4
;; @001f                               v148 = iadd v89, v147  ; v147 = 4
;; @001f                               v92 = icmp eq v148, v86
;; @001f                               brif v92, block6, block5(v148)
;;
;;                                 block6:
;; @0022                               jump block1
;;
;;                                 block1:
;; @0022                               return v43
;; }
