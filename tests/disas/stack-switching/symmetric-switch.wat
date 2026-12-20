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
;; @003c                               v13 = iconcat v11, v12
;; @003e                               v14, v15 = isplit v13
;; @003e                               trapz v14, user16
;; @003e                               v16 = load.i64 notrap aligned region8 v14+104
;; @003e                               v17 = icmp eq v16, v15
;; @003e                               trapz v17, user23
;; @003e                               v18 = iconst.i64 1
;; @003e                               v19 = iadd v16, v18  ; v18 = 1
;; @003e                               store notrap aligned region8 v19, v14+104
;; @003e                               v20 = iconst.i64 48
;; @003e                               v21 = iadd v0, v20  ; v20 = 48
;; @003e                               v22 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @003e                               v23 = load.i64 notrap aligned region9 v22+80
;; @003e                               jump block2(v23)
;;
;;                                 block2(v24: i64):
;; @003e                               v25 = load.i64 notrap aligned region10 v24+88
;; @003e                               brif v25, block3, block7
;;
;;                                 block3:
;; @003e                               v26 = iconst.i64 40
;; @003e                               v27 = iadd.i64 v25, v26  ; v26 = 40
;; @003e                               v28 = load.i64 notrap aligned region11 v27+8
;; @003e                               v29 = load.i32 notrap aligned region12 v25+56
;; @003e                               v30 = load.i32 notrap aligned region11 v27
;; @003e                               jump block4(v29)
;;
;;                                 block4(v31: i32):
;; @003e                               v32 = icmp ult v31, v30
;; @003e                               brif v32, block5, block2(v25)
;;
;;                                 block5:
;; @003e                               v33 = iconst.i32 8
;; @003e                               v34 = imul.i32 v31, v33  ; v33 = 8
;; @003e                               v35 = uextend.i64 v34
;; @003e                               v36 = iadd.i64 v28, v35
;; @003e                               v37 = load.i64 notrap aligned region13 v36
;; @003e                               v38 = icmp eq v37, v21
;; @003e                               v39 = iconst.i32 1
;; @003e                               v40 = iadd.i32 v31, v39  ; v39 = 1
;; @003e                               brif v38, block6, block4(v40)
;;
;;                                 block7 cold:
;; @003e                               trap user22
;;
;;                                 block6:
;; @003e                               store.i64 notrap aligned region14 v24, v23+96
;; @003e                               v41 = iconst.i64 160
;; @003e                               v42 = iadd.i64 v23, v41  ; v41 = 160
;; @003e                               v43 = iconst.i32 1
;; @003e                               v44 = stack_addr.i64 ss0
;; @003e                               store notrap aligned region15 v43, v42+4  ; v43 = 1
;; @003e                               store notrap aligned region11 v44, v42+8
;; @003e                               v45 = iconst.i32 3
;; @003e                               store notrap aligned region16 v45, v23+32  ; v45 = 3
;; @003e                               v46 = iconst.i64 0
;; @003e                               store notrap aligned region10 v46, v24+88  ; v46 = 0
;; @003e                               v47 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @003e                               v48 = iconst.i64 0
;; @003e                               v49 = iadd.i64 v23, v48  ; v48 = 0
;; @003e                               v50 = load.i64 notrap aligned region17 v47+64
;; @003e                               v51 = load.i64 notrap aligned region18 v47+56
;; @003e                               v52 = load.i64 notrap aligned region19 v47+72
;; @003e                               store notrap aligned region6 v50, v49+8
;; @003e                               store notrap aligned region20 v51, v49+16
;; @003e                               store notrap aligned region21 v52, v49+24
;; @003e                               v53 = load.i64 notrap aligned region8 v23+104
;; @003e                               v54 = iconcat.i64 v23, v53
;; @003e                               v56 = load.i32 notrap aligned region16 v14+32
;; @003e                               v57 = iconst.i32 0
;; @003e                               v58 = icmp ne v56, v57  ; v57 = 0
;; @003e                               brif v58, block9, block8
;;
;;                                 block8:
;; @003e                               v59 = iconst.i64 136
;; @003e                               v60 = iadd.i64 v14, v59  ; v59 = 136
;; @003e                               v61 = load.i64 notrap aligned region11 v60+8
;; @003e                               v62 = load.i32 notrap aligned region11 v60
;; @003e                               v63 = load.i32 notrap aligned region15 v60+4
;; @003e                               v64 = uextend.i64 v62
;; @003e                               v65 = uextend.i64 v63
;; @003e                               v66 = iconst.i64 1
;; @003e                               v67 = iadd v64, v66  ; v66 = 1
;; @003e                               v68 = icmp ule v67, v65
;; @003e                               trapz v68, user1
;; @003e                               v69 = ireduce.i32 v67
;; @003e                               store notrap aligned region11 v69, v60
;; @003e                               v70 = iconst.i64 16
;; @003e                               v71 = imul v64, v70  ; v70 = 16
;; @003e                               v72 = iadd v61, v71
;; @003e                               jump block10(v72)
;;
;;                                 block9:
;; @003e                               v73 = iconst.i64 160
;; @003e                               v74 = iadd.i64 v14, v73  ; v73 = 160
;; @003e                               v75 = load.i64 notrap aligned region11 v74+8
;; @003e                               v76 = load.i32 notrap aligned region11 v74
;; @003e                               v77 = load.i32 notrap aligned region15 v74+4
;; @003e                               v78 = uextend.i64 v76
;; @003e                               v79 = uextend.i64 v77
;; @003e                               v80 = iconst.i64 1
;; @003e                               v81 = iadd v78, v80  ; v80 = 1
;; @003e                               v82 = icmp ule v81, v79
;; @003e                               trapz v82, user1
;; @003e                               v83 = ireduce.i32 v81
;; @003e                               store notrap aligned region11 v83, v74
;; @003e                               v84 = iconst.i64 16
;; @003e                               v85 = imul v78, v84  ; v84 = 16
;; @003e                               v86 = iadd v75, v85
;; @003e                               jump block10(v86)
;;
;;                                 block10(v55: i64):
;; @003e                               store.i128 notrap aligned region13 v54, v55
;; @003e                               v87 = iconst.i32 1
;; @003e                               store notrap aligned region16 v87, v14+32  ; v87 = 1
;; @003e                               v88 = load.i64 notrap aligned region14 v14+96
;; @003e                               store.i64 notrap aligned region10 v25, v88+88
;; @003e                               v89 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @003e                               store.i64 notrap aligned region9 v14, v89+80
;; @003e                               v90 = iconst.i64 0
;; @003e                               v91 = iadd.i64 v14, v90  ; v90 = 0
;; @003e                               v92 = load.i64 notrap aligned region22 v91
;; @003e                               store notrap aligned region1 v92, v47+16
;; @003e                               v93 = load.i64 notrap aligned region6 v91+8
;; @003e                               store notrap aligned region17 v93, v47+64
;; @003e                               v94 = load.i64 notrap aligned region20 v91+16
;; @003e                               store notrap aligned region18 v94, v47+56
;; @003e                               v95 = load.i64 notrap aligned region21 v91+24
;; @003e                               store notrap aligned region19 v95, v47+72
;; @003e                               v96 = iconst.i64 112
;; @003e                               v97 = iadd.i64 v24, v96  ; v96 = 112
;; @003e                               v98 = load.i64 notrap aligned region23 v97
;; @003e                               v99 = iconst.i64 -24
;; @003e                               v100 = iadd v98, v99  ; v99 = -24
;; @003e                               v101 = iconst.i64 112
;; @003e                               v102 = iadd v88, v101  ; v101 = 112
;; @003e                               v103 = load.i64 notrap aligned region23 v102
;; @003e                               v104 = iconst.i64 -24
;; @003e                               v105 = iadd v103, v104  ; v104 = -24
;; @003e                               v106 = stack_addr.i64 ss1
;; @003e                               v107 = load.i64 notrap aligned region13 v105
;; @003e                               store notrap aligned region24 v107, v106
;; @003e                               v108 = load.i64 notrap aligned region13 v100
;; @003e                               store notrap aligned region13 v108, v105
;; @003e                               v109 = load.i64 notrap aligned region13 v105+8
;; @003e                               store notrap aligned region24 v109, v106+8
;; @003e                               v110 = load.i64 notrap aligned region13 v100+8
;; @003e                               store notrap aligned region13 v110, v105+8
;; @003e                               v111 = load.i64 notrap aligned region13 v105+16
;; @003e                               store notrap aligned region24 v111, v106+16
;; @003e                               v112 = load.i64 notrap aligned region13 v100+16
;; @003e                               store notrap aligned region13 v112, v105+16
;; @003e                               v113 = iconst.i64 3
;; @003e                               v114 = iconst.i64 32
;; @003e                               v115 = ishl v113, v114  ; v113 = 3, v114 = 32
;; @003e                               v116 = stack_switch v100, v106, v115
;; @003e                               v117 = iconst.i64 32
;; @003e                               v118 = ushr v116, v117  ; v117 = 32
;; @003e                               v119 = iconst.i64 5
;; @003e                               v120 = icmp eq v118, v119  ; v119 = 5
;; @003e                               brif v120, block11, block12
;;
;;                                 block11 cold:
;; @003e                               v121 = iconst.i64 160
;; @003e                               v122 = iadd.i64 v23, v121  ; v121 = 160
;; @003e                               v123 = load.i64 notrap aligned region11 v122+8
;; @003e                               v124 = load.i32 notrap aligned region13 v123
;; @003e                               v125 = iconst.i32 0
;; @003e                               store notrap aligned region11 v125, v122  ; v125 = 0
;; @003e                               v126 = iconst.i32 0
;; @003e                               store notrap aligned region15 v126, v122+4  ; v126 = 0
;; @003e                               v127 = iconst.i64 0
;; @003e                               store notrap aligned region11 v127, v122+8  ; v127 = 0
;; @003e                               v128 = call fn3(v0, v124)
;; @003e                               trap user12
;;
;;                                 block12:
;; @003e                               v129 = iconst.i64 160
;; @003e                               v130 = iadd.i64 v23, v129  ; v129 = 160
;; @003e                               v131 = load.i64 notrap aligned region11 v130+8
;; @003e                               v132 = iconst.i32 0
;; @003e                               store notrap aligned region11 v132, v130  ; v132 = 0
;; @003e                               v133 = iconst.i32 0
;; @003e                               store notrap aligned region15 v133, v130+4  ; v133 = 0
;; @003e                               v134 = iconst.i64 0
;; @003e                               store notrap aligned region11 v134, v130+8  ; v134 = 0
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
;; @0049                               v13 = iconcat v11, v12
;; @004b                               jump block2
;;
;;                                 block2:
;; @004b                               v14, v15 = isplit.i128 v13
;; @004b                               trapz v14, user16
;; @004b                               v16 = load.i64 notrap aligned region8 v14+104
;; @004b                               v17 = icmp eq v16, v15
;; @004b                               trapz v17, user23
;; @004b                               v18 = iconst.i64 1
;; @004b                               v19 = iadd v16, v18  ; v18 = 1
;; @004b                               store notrap aligned region8 v19, v14+104
;; @004b                               v20 = load.i64 notrap aligned region9 v14+96
;; @004b                               v21 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @004b                               v22 = load.i64 notrap aligned region10 v21+80
;; @004b                               store notrap aligned region11 v22, v20+88
;; @004b                               v23 = iconst.i64 0
;; @004b                               store notrap aligned region9 v23, v14+96  ; v23 = 0
;; @004b                               v24 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @004b                               store notrap aligned region10 v14, v24+80
;; @004b                               v25 = iconst.i32 1
;; @004b                               store notrap aligned region12 v25, v14+32  ; v25 = 1
;; @004b                               v26 = iconst.i32 2
;; @004b                               store notrap aligned region12 v26, v22+32  ; v26 = 2
;; @004b                               v27 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @004b                               v28 = iconst.i64 0
;; @004b                               v29 = iadd v22, v28  ; v28 = 0
;; @004b                               v30 = load.i64 notrap aligned region13 v27+64
;; @004b                               v31 = load.i64 notrap aligned region14 v27+56
;; @004b                               v32 = load.i64 notrap aligned region15 v27+72
;; @004b                               store notrap aligned region6 v30, v29+8
;; @004b                               store notrap aligned region16 v31, v29+16
;; @004b                               store notrap aligned region17 v32, v29+24
;; @004b                               v33 = load.i64 notrap aligned region1 v27+16
;; @004b                               store notrap aligned region18 v33, v29
;; @004b                               v34 = iconst.i64 0
;; @004b                               v35 = iadd v14, v34  ; v34 = 0
;; @004b                               v36 = load.i64 notrap aligned region18 v35
;; @004b                               store notrap aligned region1 v36, v27+16
;; @004b                               v37 = load.i64 notrap aligned region6 v35+8
;; @004b                               store notrap aligned region13 v37, v27+64
;; @004b                               v38 = load.i64 notrap aligned region16 v35+16
;; @004b                               store notrap aligned region14 v38, v27+56
;; @004b                               v39 = load.i64 notrap aligned region17 v35+24
;; @004b                               store notrap aligned region15 v39, v27+72
;; @004b                               v40 = iconst.i64 40
;; @004b                               v41 = iadd v22, v40  ; v40 = 40
;; @004b                               v42 = iconst.i32 1
;; @004b                               v43 = stack_addr.i64 ss0
;; @004b                               store notrap aligned region19 v42, v41+4  ; v42 = 1
;; @004b                               store notrap aligned region20 v43, v41+8
;; @004b                               v44 = iconst.i64 48
;; @004b                               v45 = iadd.i64 v0, v44  ; v44 = 48
;; @004b                               v46 = iconst.i32 1
;; @004b                               v47 = load.i64 notrap aligned region20 v41+8
;; @004b                               store notrap aligned region21 v45, v47
;; @004b                               store notrap aligned region20 v46, v41  ; v46 = 1
;; @004b                               v48 = iconst.i32 0
;; @004b                               store notrap aligned region22 v48, v22+56  ; v48 = 0
;; @004b                               v49 = iconst.i64 1
;; @004b                               v50 = iconst.i64 32
;; @004b                               v51 = ishl v49, v50  ; v49 = 1, v50 = 32
;; @004b                               v52 = iconst.i64 112
;; @004b                               v53 = iadd v20, v52  ; v52 = 112
;; @004b                               v54 = load.i64 notrap aligned region23 v53
;; @004b                               v55 = iconst.i64 -24
;; @004b                               v56 = iadd v54, v55  ; v55 = -24
;; @004b                               v57 = stack_switch v56, v56, v51
;; @004b                               v58 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @004b                               v59 = load.i64 notrap aligned region10 v58+80
;; @004b                               v60 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @004b                               store notrap aligned region10 v22, v60+80
;; @004b                               v61 = iconst.i32 1
;; @004b                               store notrap aligned region12 v61, v22+32  ; v61 = 1
;; @004b                               v62 = iconst.i32 0
;; @004b                               store notrap aligned region20 v62, v41  ; v62 = 0
;; @004b                               v63 = iconst.i32 0
;; @004b                               store notrap aligned region19 v63, v41+4  ; v63 = 0
;; @004b                               v64 = iconst.i64 0
;; @004b                               store notrap aligned region20 v64, v41+8  ; v64 = 0
;; @004b                               store notrap aligned region22 v23, v22+56  ; v23 = 0
;; @004b                               brif v57, block6, block3
;;
;;                                 block6:
;; @004b                               v65 = iconst.i64 32
;; @004b                               v66 = ushr.i64 v57, v65  ; v65 = 32
;; @004b                               v67 = iconst.i64 4
;; @004b                               v68 = icmp eq v66, v67  ; v67 = 4
;; @004b                               brif v68, block5, block4
;;
;;                                 block5 cold:
;; @004b                               v69 = iconst.i32 5
;; @004b                               store notrap aligned region12 v69, v59+32  ; v69 = 5
;; @004b                               v70 = iconst.i64 0
;; @004b                               v71 = iadd.i64 v22, v70  ; v70 = 0
;; @004b                               v72 = load.i64 notrap aligned region18 v71
;; @004b                               store notrap aligned region1 v72, v27+16
;; @004b                               v73 = load.i64 notrap aligned region6 v71+8
;; @004b                               store notrap aligned region13 v73, v27+64
;; @004b                               v74 = load.i64 notrap aligned region16 v71+16
;; @004b                               store notrap aligned region14 v74, v27+56
;; @004b                               v75 = load.i64 notrap aligned region17 v71+24
;; @004b                               store notrap aligned region15 v75, v27+72
;; @004b                               v76 = iconst.i64 136
;; @004b                               v77 = iadd.i64 v59, v76  ; v76 = 136
;; @004b                               v78 = iconst.i32 0
;; @004b                               store notrap aligned region20 v78, v77  ; v78 = 0
;; @004b                               v79 = iconst.i32 0
;; @004b                               store notrap aligned region19 v79, v77+4  ; v79 = 0
;; @004b                               v80 = iconst.i64 0
;; @004b                               store notrap aligned region20 v80, v77+8  ; v80 = 0
;; @004b                               v81 = iconst.i64 160
;; @004b                               v82 = iadd.i64 v59, v81  ; v81 = 160
;; @004b                               v83 = iconst.i32 0
;; @004b                               store notrap aligned region20 v83, v82  ; v83 = 0
;; @004b                               v84 = iconst.i32 0
;; @004b                               store notrap aligned region19 v84, v82+4  ; v84 = 0
;; @004b                               v85 = iconst.i64 0
;; @004b                               store notrap aligned region20 v85, v82+8  ; v85 = 0
;; @004b                               call fn3(v0)
;; @004b                               trap user12
;;
;;                                 block4:
;; @004b                               v86 = iconst.i64 0
;; @004b                               v87 = iadd.i64 v59, v86  ; v86 = 0
;; @004b                               v88 = load.i64 notrap aligned region13 v27+64
;; @004b                               v89 = load.i64 notrap aligned region14 v27+56
;; @004b                               v90 = load.i64 notrap aligned region15 v27+72
;; @004b                               store notrap aligned region6 v88, v87+8
;; @004b                               store notrap aligned region16 v89, v87+16
;; @004b                               store notrap aligned region17 v90, v87+24
;; @004b                               v91 = iconst.i64 0
;; @004b                               v92 = iadd.i64 v22, v91  ; v91 = 0
;; @004b                               v93 = load.i64 notrap aligned region18 v92
;; @004b                               store notrap aligned region1 v93, v27+16
;; @004b                               v94 = load.i64 notrap aligned region6 v92+8
;; @004b                               store notrap aligned region13 v94, v27+64
;; @004b                               v95 = load.i64 notrap aligned region16 v92+16
;; @004b                               store notrap aligned region14 v95, v27+56
;; @004b                               v96 = load.i64 notrap aligned region17 v92+24
;; @004b                               store notrap aligned region15 v96, v27+72
;; @004b                               v97 = ireduce.i32 v57
;; @004b                               v98 = load.i64 notrap aligned region8 v59+104
;; @004b                               v99 = iconcat.i64 v59, v98
;; @004b                               jump block7
;;
;;                                 block8 cold:
;; @004b                               trap user12
;;
;;                                 block7:
;; @004b                               br_table v97, block8, []
;;
;;                                 block3:
;; @004b                               v100 = iconst.i64 0
;; @004b                               v101 = iadd.i64 v22, v100  ; v100 = 0
;; @004b                               v102 = load.i64 notrap aligned region18 v101
;; @004b                               store notrap aligned region1 v102, v27+16
;; @004b                               v103 = load.i64 notrap aligned region6 v101+8
;; @004b                               store notrap aligned region13 v103, v27+64
;; @004b                               v104 = load.i64 notrap aligned region16 v101+16
;; @004b                               store notrap aligned region14 v104, v27+56
;; @004b                               v105 = load.i64 notrap aligned region17 v101+24
;; @004b                               store notrap aligned region15 v105, v27+72
;; @004b                               v106 = iconst.i32 4
;; @004b                               store notrap aligned region12 v106, v59+32  ; v106 = 4
;; @004b                               v107 = iconst.i64 136
;; @004b                               v108 = iadd.i64 v59, v107  ; v107 = 136
;; @004b                               v109 = load.i64 notrap aligned region20 v108+8
;; @004b                               v110 = iconst.i32 0
;; @004b                               store notrap aligned region20 v110, v108  ; v110 = 0
;; @004b                               v111 = iconst.i32 0
;; @004b                               store notrap aligned region19 v111, v108+4  ; v111 = 0
;; @004b                               v112 = iconst.i64 0
;; @004b                               store notrap aligned region20 v112, v108+8  ; v112 = 0
;; @0050                               jump block1
;;
;;                                 block1:
;; @0050                               return
;; }
