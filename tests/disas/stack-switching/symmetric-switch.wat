;;! target = "x86_64-unknown-linux-gnu"
;;! flags = "-W stack-switching=y -W exceptions=y -W function-references=y"

(module
  (type $fta (func))
  (type $cta (cont $fta))

  (type $ftb (func (param (ref $cta))))
  (type $ctb (cont $ftb))

  (tag $yield)

  (func $task_a (type $fta)
    (cont.new $ctb (ref.func $task_b))
    (switch $ctb $yield)
  )

  (func $task_b (type $ftb))

  (elem declare func $task_a $task_b)

  (func (export "entry")
    (cont.new $cta (ref.func $task_a))
    (resume $cta (on $yield switch))
  )
)

;; function u0:0(i64 vmctx, i64) tail {
;;     ss0 = explicit_slot 16, align = 16
;;     ss1 = explicit_slot 24, align = 8
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 130 ""
;;     region3 = 116 ""
;;     region4 = 44 ""
;;     region5 = 120 ""
;;     region6 = 100 ""
;;     region7 = 160 ""
;;     region8 = 191 ""
;;     region9 = 209 ""
;;     region10 = 206 ""
;;     region11 = 139 ""
;;     region12 = 234 ""
;;     region13 = 82 ""
;;     region14 = 153 ""
;;     region15 = 145 ""
;;     region16 = 144 ""
;;     region17 = 243 ""
;;     region18 = 72 ""
;;     region19 = 231 ""
;;     region20 = 176 ""
;;     region21 = 62 ""
;;     region22 = 198 ""
;;     region23 = 192 ""
;;     region24 = 187 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     sig0 = (i64 vmctx, i64, i128) tail
;;     sig1 = (i64 vmctx, i64, i64, i64) -> i8 system_v
;;     sig2 = (i64 vmctx, i64, i32, i32, i32) -> i64 tail
;;     sig3 = (i64 vmctx, i32) -> i8 tail
;;     fn0 = colocated u0:1 sig0
;;     fn1 = colocated u268435456:1 sig1
;;     fn2 = colocated u805306368:42 sig2
;;     fn3 = colocated u805306368:44 sig3
;;     stack_map_regions = 256..288
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64):
;; @003a                               v2 = func_addr.i64 fn0
;; @003a                               v3 = func_addr.i64 fn1
;; @003a                               v4 = load.i64 notrap aligned readonly can_move region2 v0+40
;; @003a                               v5 = load.i32 notrap aligned readonly can_move region3 v4+8
;; @003a                               store notrap aligned region4 v3, v0+120
;; @003a                               store notrap aligned region5 v2, v0+128
;; @003a                               store notrap aligned region6 v0, v0+144
;; @003a                               store notrap aligned region7 v5, v0+136
;; @003a                               v6 = iconst.i64 120
;; @003a                               v7 = iadd v0, v6  ; v6 = 120
;; @003c                               trapz v7, user16
;; @003c                               v8 = iconst.i32 1
;; @003c                               v9 = iconst.i32 0
;; @003c                               v10 = iconst.i32 0
;; @003c                               v11 = call fn2(v0, v7, v8, v9, v10)  ; v8 = 1, v9 = 0, v10 = 0
;; @003c                               v12 = load.i64 notrap aligned region8 v11+104
;; @003c                               v13 = uextend.i128 v11
;; @003c                               v14 = uextend.i128 v12
;; @003c                               v15 = iconst.i64 64
;; @003c                               v16 = uextend.i128 v15  ; v15 = 64
;; @003c                               v17 = ishl v14, v16
;; @003c                               v18 = bor v17, v13
;; @003e                               v19 = ireduce.i64 v18
;; @003e                               v20 = iconst.i64 64
;; @003e                               v21 = uextend.i128 v20  ; v20 = 64
;; @003e                               v22 = ushr v18, v21
;; @003e                               v23 = ireduce.i64 v22
;; @003e                               trapz v19, user16
;; @003e                               v24 = load.i64 notrap aligned region8 v19+104
;; @003e                               v25 = icmp eq v24, v23
;; @003e                               trapz v25, user23
;; @003e                               v26 = iconst.i64 1
;; @003e                               v27 = iadd v24, v26  ; v26 = 1
;; @003e                               store notrap aligned region8 v27, v19+104
;; @003e                               v28 = iconst.i64 48
;; @003e                               v29 = iadd v0, v28  ; v28 = 48
;; @003e                               v30 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @003e                               v31 = load.i64 notrap aligned region9 v30+80
;; @003e                               jump block2(v31)
;;
;;                                 block2(v32: i64):
;; @003e                               v33 = load.i64 notrap aligned region10 v32+88
;; @003e                               brif v33, block3, block7
;;
;;                                 block3:
;; @003e                               v34 = iconst.i64 40
;; @003e                               v35 = iadd.i64 v33, v34  ; v34 = 40
;; @003e                               v36 = load.i64 notrap aligned region11 v35+8
;; @003e                               v37 = load.i32 notrap aligned region12 v33+56
;; @003e                               v38 = load.i32 notrap aligned region11 v35
;; @003e                               jump block4(v37)
;;
;;                                 block4(v39: i32):
;; @003e                               v40 = icmp ult v39, v38
;; @003e                               brif v40, block5, block2(v33)
;;
;;                                 block5:
;; @003e                               v41 = iconst.i32 8
;; @003e                               v42 = imul.i32 v39, v41  ; v41 = 8
;; @003e                               v43 = uextend.i64 v42
;; @003e                               v44 = iadd.i64 v36, v43
;; @003e                               v45 = load.i64 notrap aligned region13 v44
;; @003e                               v46 = icmp eq v45, v29
;; @003e                               v47 = iconst.i32 1
;; @003e                               v48 = iadd.i32 v39, v47  ; v47 = 1
;; @003e                               brif v46, block6, block4(v48)
;;
;;                                 block7 cold:
;; @003e                               trap user22
;;
;;                                 block6:
;; @003e                               store.i64 notrap aligned region14 v32, v31+96
;; @003e                               v49 = iconst.i64 160
;; @003e                               v50 = iadd.i64 v31, v49  ; v49 = 160
;; @003e                               v51 = iconst.i32 1
;; @003e                               v52 = stack_addr.i64 ss0
;; @003e                               store notrap aligned region15 v51, v50+4  ; v51 = 1
;; @003e                               store notrap aligned region11 v52, v50+8
;; @003e                               v53 = iconst.i32 3
;; @003e                               store notrap aligned region16 v53, v31+32  ; v53 = 3
;; @003e                               v54 = iconst.i64 0
;; @003e                               store notrap aligned region10 v54, v32+88  ; v54 = 0
;; @003e                               v55 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @003e                               v56 = iconst.i64 0
;; @003e                               v57 = iadd.i64 v31, v56  ; v56 = 0
;; @003e                               v58 = load.i64 notrap aligned region17 v55+64
;; @003e                               v59 = load.i64 notrap aligned region18 v55+56
;; @003e                               v60 = load.i64 notrap aligned region19 v55+72
;; @003e                               store notrap aligned region6 v58, v57+8
;; @003e                               store notrap aligned region20 v59, v57+16
;; @003e                               store notrap aligned region21 v60, v57+24
;; @003e                               v61 = load.i64 notrap aligned region8 v31+104
;; @003e                               v62 = uextend.i128 v31
;; @003e                               v63 = uextend.i128 v61
;; @003e                               v64 = iconst.i64 64
;; @003e                               v65 = uextend.i128 v64  ; v64 = 64
;; @003e                               v66 = ishl v63, v65
;; @003e                               v67 = bor v66, v62
;; @003e                               v69 = load.i32 notrap aligned region16 v19+32
;; @003e                               v70 = iconst.i32 0
;; @003e                               v71 = icmp ne v69, v70  ; v70 = 0
;; @003e                               brif v71, block9, block8
;;
;;                                 block8:
;; @003e                               v72 = iconst.i64 136
;; @003e                               v73 = iadd.i64 v19, v72  ; v72 = 136
;; @003e                               v74 = load.i64 notrap aligned region11 v73+8
;; @003e                               v75 = load.i32 notrap aligned region11 v73
;; @003e                               v76 = load.i32 notrap aligned region15 v73+4
;; @003e                               v77 = uextend.i64 v75
;; @003e                               v78 = uextend.i64 v76
;; @003e                               v79 = iconst.i64 1
;; @003e                               v80 = iadd v77, v79  ; v79 = 1
;; @003e                               v81 = icmp ule v80, v78
;; @003e                               trapz v81, user1
;; @003e                               v82 = ireduce.i32 v80
;; @003e                               store notrap aligned region11 v82, v73
;; @003e                               v83 = iconst.i64 16
;; @003e                               v84 = imul v77, v83  ; v83 = 16
;; @003e                               v85 = iadd v74, v84
;; @003e                               jump block10(v85)
;;
;;                                 block9:
;; @003e                               v86 = iconst.i64 160
;; @003e                               v87 = iadd.i64 v19, v86  ; v86 = 160
;; @003e                               v88 = load.i64 notrap aligned region11 v87+8
;; @003e                               v89 = load.i32 notrap aligned region11 v87
;; @003e                               v90 = load.i32 notrap aligned region15 v87+4
;; @003e                               v91 = uextend.i64 v89
;; @003e                               v92 = uextend.i64 v90
;; @003e                               v93 = iconst.i64 1
;; @003e                               v94 = iadd v91, v93  ; v93 = 1
;; @003e                               v95 = icmp ule v94, v92
;; @003e                               trapz v95, user1
;; @003e                               v96 = ireduce.i32 v94
;; @003e                               store notrap aligned region11 v96, v87
;; @003e                               v97 = iconst.i64 16
;; @003e                               v98 = imul v91, v97  ; v97 = 16
;; @003e                               v99 = iadd v88, v98
;; @003e                               jump block10(v99)
;;
;;                                 block10(v68: i64):
;; @003e                               store.i128 notrap aligned region13 v67, v68
;; @003e                               v100 = iconst.i32 1
;; @003e                               store notrap aligned region16 v100, v19+32  ; v100 = 1
;; @003e                               v101 = load.i64 notrap aligned region14 v19+96
;; @003e                               store.i64 notrap aligned region10 v33, v101+88
;; @003e                               v102 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @003e                               store.i64 notrap aligned region9 v19, v102+80
;; @003e                               v103 = iconst.i64 0
;; @003e                               v104 = iadd.i64 v19, v103  ; v103 = 0
;; @003e                               v105 = load.i64 notrap aligned region22 v104
;; @003e                               store notrap aligned region1 v105, v55+16
;; @003e                               v106 = load.i64 notrap aligned region6 v104+8
;; @003e                               store notrap aligned region17 v106, v55+64
;; @003e                               v107 = load.i64 notrap aligned region20 v104+16
;; @003e                               store notrap aligned region18 v107, v55+56
;; @003e                               v108 = load.i64 notrap aligned region21 v104+24
;; @003e                               store notrap aligned region19 v108, v55+72
;; @003e                               v109 = iconst.i64 112
;; @003e                               v110 = iadd.i64 v32, v109  ; v109 = 112
;; @003e                               v111 = load.i64 notrap aligned region23 v110
;; @003e                               v112 = iconst.i64 -24
;; @003e                               v113 = iadd v111, v112  ; v112 = -24
;; @003e                               v114 = iconst.i64 112
;; @003e                               v115 = iadd v101, v114  ; v114 = 112
;; @003e                               v116 = load.i64 notrap aligned region23 v115
;; @003e                               v117 = iconst.i64 -24
;; @003e                               v118 = iadd v116, v117  ; v117 = -24
;; @003e                               v119 = stack_addr.i64 ss1
;; @003e                               v120 = load.i64 notrap aligned region13 v118
;; @003e                               store notrap aligned region24 v120, v119
;; @003e                               v121 = load.i64 notrap aligned region13 v113
;; @003e                               store notrap aligned region13 v121, v118
;; @003e                               v122 = load.i64 notrap aligned region13 v118+8
;; @003e                               store notrap aligned region24 v122, v119+8
;; @003e                               v123 = load.i64 notrap aligned region13 v113+8
;; @003e                               store notrap aligned region13 v123, v118+8
;; @003e                               v124 = load.i64 notrap aligned region13 v118+16
;; @003e                               store notrap aligned region24 v124, v119+16
;; @003e                               v125 = load.i64 notrap aligned region13 v113+16
;; @003e                               store notrap aligned region13 v125, v118+16
;; @003e                               v126 = iconst.i64 3
;; @003e                               v127 = iconst.i64 32
;; @003e                               v128 = ishl v126, v127  ; v126 = 3, v127 = 32
;; @003e                               v129 = stack_switch v113, v119, v128
;; @003e                               v130 = iconst.i64 32
;; @003e                               v131 = ushr v129, v130  ; v130 = 32
;; @003e                               v132 = iconst.i64 5
;; @003e                               v133 = icmp eq v131, v132  ; v132 = 5
;; @003e                               brif v133, block11, block12
;;
;;                                 block11 cold:
;; @003e                               v134 = iconst.i64 160
;; @003e                               v135 = iadd.i64 v31, v134  ; v134 = 160
;; @003e                               v136 = load.i64 notrap aligned region11 v135+8
;; @003e                               v137 = load.i32 notrap aligned region13 v136
;; @003e                               v138 = iconst.i32 0
;; @003e                               store notrap aligned region11 v138, v135  ; v138 = 0
;; @003e                               v139 = iconst.i32 0
;; @003e                               store notrap aligned region15 v139, v135+4  ; v139 = 0
;; @003e                               v140 = iconst.i64 0
;; @003e                               store notrap aligned region11 v140, v135+8  ; v140 = 0
;; @003e                               v141 = call fn3(v0, v137)
;; @003e                               trap user12
;;
;;                                 block12:
;; @003e                               v142 = iconst.i64 160
;; @003e                               v143 = iadd.i64 v31, v142  ; v142 = 160
;; @003e                               v144 = load.i64 notrap aligned region11 v143+8
;; @003e                               v145 = iconst.i32 0
;; @003e                               store notrap aligned region11 v145, v143  ; v145 = 0
;; @003e                               v146 = iconst.i32 0
;; @003e                               store notrap aligned region15 v146, v143+4  ; v146 = 0
;; @003e                               v147 = iconst.i64 0
;; @003e                               store notrap aligned region11 v147, v143+8  ; v147 = 0
;; @0041                               jump block1
;;
;;                                 block1:
;; @0041                               return
;; }
;;
;; function u0:1(i64 vmctx, i64, i128) tail {
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     stack_map_regions = 256..288
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i128):
;; @0044                               jump block1
;;
;;                                 block1:
;; @0044                               return
;; }
;;
;; function u0:2(i64 vmctx, i64) tail {
;;     ss0 = explicit_slot 8, align = 8
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 130 ""
;;     region3 = 134 ""
;;     region4 = 44 ""
;;     region5 = 120 ""
;;     region6 = 100 ""
;;     region7 = 160 ""
;;     region8 = 191 ""
;;     region9 = 153 ""
;;     region10 = 209 ""
;;     region11 = 206 ""
;;     region12 = 144 ""
;;     region13 = 243 ""
;;     region14 = 72 ""
;;     region15 = 231 ""
;;     region16 = 176 ""
;;     region17 = 62 ""
;;     region18 = 198 ""
;;     region19 = 145 ""
;;     region20 = 139 ""
;;     region21 = 82 ""
;;     region22 = 234 ""
;;     region23 = 192 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     sig0 = (i64 vmctx, i64) tail
;;     sig1 = (i64 vmctx, i64, i64, i64) -> i8 system_v
;;     sig2 = (i64 vmctx, i64, i32, i32, i32) -> i64 tail
;;     sig3 = (i64 vmctx) tail
;;     fn0 = colocated u0:0 sig0
;;     fn1 = colocated u268435456:0 sig1
;;     fn2 = colocated u805306368:42 sig2
;;     fn3 = colocated u805306368:40 sig3
;;     stack_map_regions = 256..288
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64):
;; @0047                               v2 = func_addr.i64 fn0
;; @0047                               v3 = func_addr.i64 fn1
;; @0047                               v4 = load.i64 notrap aligned readonly can_move region2 v0+40
;; @0047                               v5 = load.i32 notrap aligned readonly can_move region3 v4
;; @0047                               store notrap aligned region4 v3, v0+88
;; @0047                               store notrap aligned region5 v2, v0+96
;; @0047                               store notrap aligned region6 v0, v0+112
;; @0047                               store notrap aligned region7 v5, v0+104
;; @0047                               v6 = iconst.i64 88
;; @0047                               v7 = iadd v0, v6  ; v6 = 88
;; @0049                               trapz v7, user16
;; @0049                               v8 = iconst.i32 0
;; @0049                               v9 = iconst.i32 0
;; @0049                               v10 = iconst.i32 0
;; @0049                               v11 = call fn2(v0, v7, v8, v9, v10)  ; v8 = 0, v9 = 0, v10 = 0
;; @0049                               v12 = load.i64 notrap aligned region8 v11+104
;; @0049                               v13 = uextend.i128 v11
;; @0049                               v14 = uextend.i128 v12
;; @0049                               v15 = iconst.i64 64
;; @0049                               v16 = uextend.i128 v15  ; v15 = 64
;; @0049                               v17 = ishl v14, v16
;; @0049                               v18 = bor v17, v13
;; @004b                               jump block2
;;
;;                                 block2:
;; @004b                               v19 = ireduce.i64 v18
;; @004b                               v20 = iconst.i64 64
;; @004b                               v21 = uextend.i128 v20  ; v20 = 64
;; @004b                               v22 = ushr.i128 v18, v21
;; @004b                               v23 = ireduce.i64 v22
;; @004b                               trapz v19, user16
;; @004b                               v24 = load.i64 notrap aligned region8 v19+104
;; @004b                               v25 = icmp eq v24, v23
;; @004b                               trapz v25, user23
;; @004b                               v26 = iconst.i64 1
;; @004b                               v27 = iadd v24, v26  ; v26 = 1
;; @004b                               store notrap aligned region8 v27, v19+104
;; @004b                               v28 = load.i64 notrap aligned region9 v19+96
;; @004b                               v29 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @004b                               v30 = load.i64 notrap aligned region10 v29+80
;; @004b                               store notrap aligned region11 v30, v28+88
;; @004b                               v31 = iconst.i64 0
;; @004b                               store notrap aligned region9 v31, v19+96  ; v31 = 0
;; @004b                               v32 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @004b                               store notrap aligned region10 v19, v32+80
;; @004b                               v33 = iconst.i32 1
;; @004b                               store notrap aligned region12 v33, v19+32  ; v33 = 1
;; @004b                               v34 = iconst.i32 2
;; @004b                               store notrap aligned region12 v34, v30+32  ; v34 = 2
;; @004b                               v35 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @004b                               v36 = iconst.i64 0
;; @004b                               v37 = iadd v30, v36  ; v36 = 0
;; @004b                               v38 = load.i64 notrap aligned region13 v35+64
;; @004b                               v39 = load.i64 notrap aligned region14 v35+56
;; @004b                               v40 = load.i64 notrap aligned region15 v35+72
;; @004b                               store notrap aligned region6 v38, v37+8
;; @004b                               store notrap aligned region16 v39, v37+16
;; @004b                               store notrap aligned region17 v40, v37+24
;; @004b                               v41 = load.i64 notrap aligned region1 v35+16
;; @004b                               store notrap aligned region18 v41, v37
;; @004b                               v42 = iconst.i64 0
;; @004b                               v43 = iadd v19, v42  ; v42 = 0
;; @004b                               v44 = load.i64 notrap aligned region18 v43
;; @004b                               store notrap aligned region1 v44, v35+16
;; @004b                               v45 = load.i64 notrap aligned region6 v43+8
;; @004b                               store notrap aligned region13 v45, v35+64
;; @004b                               v46 = load.i64 notrap aligned region16 v43+16
;; @004b                               store notrap aligned region14 v46, v35+56
;; @004b                               v47 = load.i64 notrap aligned region17 v43+24
;; @004b                               store notrap aligned region15 v47, v35+72
;; @004b                               v48 = iconst.i64 40
;; @004b                               v49 = iadd v30, v48  ; v48 = 40
;; @004b                               v50 = iconst.i32 1
;; @004b                               v51 = stack_addr.i64 ss0
;; @004b                               store notrap aligned region19 v50, v49+4  ; v50 = 1
;; @004b                               store notrap aligned region20 v51, v49+8
;; @004b                               v52 = iconst.i64 48
;; @004b                               v53 = iadd.i64 v0, v52  ; v52 = 48
;; @004b                               v54 = iconst.i32 1
;; @004b                               v55 = load.i64 notrap aligned region20 v49+8
;; @004b                               store notrap aligned region21 v53, v55
;; @004b                               store notrap aligned region20 v54, v49  ; v54 = 1
;; @004b                               v56 = iconst.i32 0
;; @004b                               store notrap aligned region22 v56, v30+56  ; v56 = 0
;; @004b                               v57 = iconst.i64 1
;; @004b                               v58 = iconst.i64 32
;; @004b                               v59 = ishl v57, v58  ; v57 = 1, v58 = 32
;; @004b                               v60 = iconst.i64 112
;; @004b                               v61 = iadd v28, v60  ; v60 = 112
;; @004b                               v62 = load.i64 notrap aligned region23 v61
;; @004b                               v63 = iconst.i64 -24
;; @004b                               v64 = iadd v62, v63  ; v63 = -24
;; @004b                               v65 = stack_switch v64, v64, v59
;; @004b                               v66 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @004b                               v67 = load.i64 notrap aligned region10 v66+80
;; @004b                               v68 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @004b                               store notrap aligned region10 v30, v68+80
;; @004b                               v69 = iconst.i32 1
;; @004b                               store notrap aligned region12 v69, v30+32  ; v69 = 1
;; @004b                               v70 = iconst.i32 0
;; @004b                               store notrap aligned region20 v70, v49  ; v70 = 0
;; @004b                               v71 = iconst.i32 0
;; @004b                               store notrap aligned region19 v71, v49+4  ; v71 = 0
;; @004b                               v72 = iconst.i64 0
;; @004b                               store notrap aligned region20 v72, v49+8  ; v72 = 0
;; @004b                               store notrap aligned region22 v31, v30+56  ; v31 = 0
;; @004b                               brif v65, block6, block3
;;
;;                                 block6:
;; @004b                               v73 = iconst.i64 32
;; @004b                               v74 = ushr.i64 v65, v73  ; v73 = 32
;; @004b                               v75 = iconst.i64 4
;; @004b                               v76 = icmp eq v74, v75  ; v75 = 4
;; @004b                               brif v76, block5, block4
;;
;;                                 block5 cold:
;; @004b                               v77 = iconst.i32 5
;; @004b                               store notrap aligned region12 v77, v67+32  ; v77 = 5
;; @004b                               v78 = iconst.i64 0
;; @004b                               v79 = iadd.i64 v30, v78  ; v78 = 0
;; @004b                               v80 = load.i64 notrap aligned region18 v79
;; @004b                               store notrap aligned region1 v80, v35+16
;; @004b                               v81 = load.i64 notrap aligned region6 v79+8
;; @004b                               store notrap aligned region13 v81, v35+64
;; @004b                               v82 = load.i64 notrap aligned region16 v79+16
;; @004b                               store notrap aligned region14 v82, v35+56
;; @004b                               v83 = load.i64 notrap aligned region17 v79+24
;; @004b                               store notrap aligned region15 v83, v35+72
;; @004b                               v84 = iconst.i64 136
;; @004b                               v85 = iadd.i64 v67, v84  ; v84 = 136
;; @004b                               v86 = iconst.i32 0
;; @004b                               store notrap aligned region20 v86, v85  ; v86 = 0
;; @004b                               v87 = iconst.i32 0
;; @004b                               store notrap aligned region19 v87, v85+4  ; v87 = 0
;; @004b                               v88 = iconst.i64 0
;; @004b                               store notrap aligned region20 v88, v85+8  ; v88 = 0
;; @004b                               v89 = iconst.i64 160
;; @004b                               v90 = iadd.i64 v67, v89  ; v89 = 160
;; @004b                               v91 = iconst.i32 0
;; @004b                               store notrap aligned region20 v91, v90  ; v91 = 0
;; @004b                               v92 = iconst.i32 0
;; @004b                               store notrap aligned region19 v92, v90+4  ; v92 = 0
;; @004b                               v93 = iconst.i64 0
;; @004b                               store notrap aligned region20 v93, v90+8  ; v93 = 0
;; @004b                               call fn3(v0)
;; @004b                               trap user12
;;
;;                                 block4:
;; @004b                               v94 = iconst.i64 0
;; @004b                               v95 = iadd.i64 v67, v94  ; v94 = 0
;; @004b                               v96 = load.i64 notrap aligned region13 v35+64
;; @004b                               v97 = load.i64 notrap aligned region14 v35+56
;; @004b                               v98 = load.i64 notrap aligned region15 v35+72
;; @004b                               store notrap aligned region6 v96, v95+8
;; @004b                               store notrap aligned region16 v97, v95+16
;; @004b                               store notrap aligned region17 v98, v95+24
;; @004b                               v99 = iconst.i64 0
;; @004b                               v100 = iadd.i64 v30, v99  ; v99 = 0
;; @004b                               v101 = load.i64 notrap aligned region18 v100
;; @004b                               store notrap aligned region1 v101, v35+16
;; @004b                               v102 = load.i64 notrap aligned region6 v100+8
;; @004b                               store notrap aligned region13 v102, v35+64
;; @004b                               v103 = load.i64 notrap aligned region16 v100+16
;; @004b                               store notrap aligned region14 v103, v35+56
;; @004b                               v104 = load.i64 notrap aligned region17 v100+24
;; @004b                               store notrap aligned region15 v104, v35+72
;; @004b                               v105 = ireduce.i32 v65
;; @004b                               v106 = load.i64 notrap aligned region8 v67+104
;; @004b                               v107 = uextend.i128 v67
;; @004b                               v108 = uextend.i128 v106
;; @004b                               v109 = iconst.i64 64
;; @004b                               v110 = uextend.i128 v109  ; v109 = 64
;; @004b                               v111 = ishl v108, v110
;; @004b                               v112 = bor v111, v107
;; @004b                               jump block7
;;
;;                                 block8 cold:
;; @004b                               trap user12
;;
;;                                 block7:
;; @004b                               br_table v105, block8, []
;;
;;                                 block3:
;; @004b                               v113 = iconst.i64 0
;; @004b                               v114 = iadd.i64 v30, v113  ; v113 = 0
;; @004b                               v115 = load.i64 notrap aligned region18 v114
;; @004b                               store notrap aligned region1 v115, v35+16
;; @004b                               v116 = load.i64 notrap aligned region6 v114+8
;; @004b                               store notrap aligned region13 v116, v35+64
;; @004b                               v117 = load.i64 notrap aligned region16 v114+16
;; @004b                               store notrap aligned region14 v117, v35+56
;; @004b                               v118 = load.i64 notrap aligned region17 v114+24
;; @004b                               store notrap aligned region15 v118, v35+72
;; @004b                               v119 = iconst.i32 4
;; @004b                               store notrap aligned region12 v119, v67+32  ; v119 = 4
;; @004b                               v120 = iconst.i64 136
;; @004b                               v121 = iadd.i64 v67, v120  ; v120 = 136
;; @004b                               v122 = load.i64 notrap aligned region20 v121+8
;; @004b                               v123 = iconst.i32 0
;; @004b                               store notrap aligned region20 v123, v121  ; v123 = 0
;; @004b                               v124 = iconst.i32 0
;; @004b                               store notrap aligned region19 v124, v121+4  ; v124 = 0
;; @004b                               v125 = iconst.i64 0
;; @004b                               store notrap aligned region20 v125, v121+8  ; v125 = 0
;; @0050                               jump block1
;;
;;                                 block1:
;; @0050                               return
;; }
