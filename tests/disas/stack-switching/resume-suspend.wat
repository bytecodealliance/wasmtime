;;! target = "x86_64-unknown-linux-gnu"
;;! flags = "-W stack-switching=y -W exceptions=y -W function-references=y"
;;! test = "optimize"

(module
  (type $ft (func))
  (tag $t (type $ft))
  (type $ct (cont $ft))

  (func $target (suspend $t))
  (elem declare func $target)

  (func (export "minimal_suspend")
    (local $k (ref null $ct))
    (local.set $k (cont.new $ct (ref.func $target)))
    (block $h (result (ref null $ct))
      (resume $ct (on $t $h) (local.get $k))
      ;; continuation suspended back...
      (ref.null $ct)
    )
    (drop)
  )
)

;; function u0:0(i64 vmctx, i64) tail {
;;     ss0 = explicit_slot 16, align = 16
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 209 ""
;;     region3 = 206 ""
;;     region4 = 139 ""
;;     region5 = 234 ""
;;     region6 = 82 ""
;;     region7 = 153 ""
;;     region8 = 145 ""
;;     region9 = 144 ""
;;     region10 = 192 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     sig0 = (i64 vmctx, i32) -> i8 tail
;;     fn0 = colocated u805306368:44 sig0
;;     stack_map_regions = 256..288
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64):
;; @003b                               v4 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @003b                               v5 = load.i64 notrap aligned region2 v4+80
;; @003b                               v8 = iconst.i64 40
;; @003b                               v12 = iconst.i32 0
;; @003b                               jump block2(v5)
;;
;;                                 block2(v6: i64):
;; @003b                               v7 = load.i64 notrap aligned region3 v6+88
;; @003b                               trapz v7, user22
;; @003b                               jump block3
;;
;;                                 block3:
;; @003b                               v64 = iconst.i64 40
;; @003b                               v65 = iadd.i64 v7, v64  ; v64 = 40
;; @003b                               v10 = load.i64 notrap aligned region4 v65+8
;; @003b                               v11 = load.i32 notrap aligned region5 v7+56
;; @003b                               v66 = iconst.i32 0
;;                                     v58 = iconst.i32 3
;; @003b                               v2 = iconst.i64 48
;; @003b                               v3 = iadd.i64 v0, v2  ; v2 = 48
;; @003b                               v21 = iconst.i32 1
;; @003b                               jump block4(v66)  ; v66 = 0
;;
;;                                 block4(v13: i32):
;; @003b                               v14 = icmp ult v13, v11
;; @003b                               brif v14, block5, block2(v7)
;;
;;                                 block5:
;;                                     v67 = iconst.i32 3
;;                                     v68 = ishl.i32 v13, v67  ; v67 = 3
;; @003b                               v17 = uextend.i64 v68
;; @003b                               v18 = iadd.i64 v10, v17
;; @003b                               v19 = load.i64 notrap aligned region6 v18
;; @003b                               v69 = iadd.i64 v0, v2  ; v2 = 48
;; @003b                               v70 = icmp eq v19, v69
;; @003b                               v71 = iconst.i32 1
;; @003b                               v72 = iadd.i32 v13, v71  ; v71 = 1
;; @003b                               brif v70, block6, block4(v72)
;;
;;                                 block6:
;; @003b                               store.i64 notrap aligned region7 v6, v5+96
;; @003b                               v73 = iconst.i32 1
;; @003b                               v23 = iconst.i64 160
;; @003b                               v24 = iadd.i64 v5, v23  ; v23 = 160
;; @003b                               store notrap aligned region8 v73, v24+4  ; v73 = 1
;; @003b                               v26 = stack_addr.i64 ss0
;; @003b                               store notrap aligned region4 v26, v24+8
;;                                     v74 = iconst.i32 3
;; @003b                               store notrap aligned region9 v74, v5+32  ; v74 = 3
;; @003b                               v28 = iconst.i64 0
;; @003b                               store notrap aligned region3 v28, v6+88  ; v28 = 0
;; @003b                               v34 = iconst.i64 112
;; @003b                               v35 = iadd.i64 v6, v34  ; v34 = 112
;; @003b                               v36 = load.i64 notrap aligned region10 v35
;; @003b                               v37 = iconst.i64 -24
;; @003b                               v38 = iadd v36, v37  ; v37 = -24
;; @003b                               v32 = uextend.i64 v13
;;                                     v61 = iconst.i64 0x0002_0000_0000
;;                                     v62 = bor v32, v61  ; v61 = 0x0002_0000_0000
;; @003b                               v39 = stack_switch v38, v38, v62
;; @003b                               v30 = iconst.i64 32
;; @003b                               v41 = ushr v39, v30  ; v30 = 32
;; @003b                               v42 = iconst.i64 5
;; @003b                               v43 = icmp eq v41, v42  ; v42 = 5
;; @003b                               brif v43, block8, block9
;;
;;                                 block8 cold:
;; @003b                               v78 = iadd.i64 v5, v23  ; v23 = 160
;; @003b                               v46 = load.i64 notrap aligned region4 v78+8
;; @003b                               v47 = load.i32 notrap aligned region6 v46
;; @003b                               v79 = iconst.i32 0
;; @003b                               store notrap aligned region4 v79, v78  ; v79 = 0
;; @003b                               store notrap aligned region8 v79, v78+4  ; v79 = 0
;; @003b                               v80 = iconst.i64 0
;; @003b                               store notrap aligned region4 v80, v78+8  ; v80 = 0
;; @003b                               v51 = call fn0(v0, v47)
;; @003b                               trap user12
;;
;;                                 block9:
;; @003b                               v75 = iadd.i64 v5, v23  ; v23 = 160
;; @003b                               v54 = load.i64 notrap aligned region4 v75+8
;; @003b                               v76 = iconst.i32 0
;; @003b                               store notrap aligned region4 v76, v75  ; v76 = 0
;; @003b                               store notrap aligned region8 v76, v75+4  ; v76 = 0
;; @003b                               v77 = iconst.i64 0
;; @003b                               store notrap aligned region4 v77, v75+8  ; v77 = 0
;; @003d                               jump block1
;;
;;                                 block1:
;; @003d                               return
;; }
;;
;; function u0:1(i64 vmctx, i64) tail {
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
;; @0043                               v10 = func_addr.i64 fn1
;; @0043                               store notrap aligned region4 v10, v0+88
;; @0043                               v9 = func_addr.i64 fn0
;; @0043                               store notrap aligned region5 v9, v0+96
;; @0043                               store notrap aligned region6 v0, v0+112
;; @0043                               v11 = load.i64 notrap aligned readonly can_move region2 v0+40
;; @0043                               v12 = load.i32 notrap aligned readonly can_move region3 v11
;; @0043                               store notrap aligned region7 v12, v0+104
;; @0043                               v13 = iconst.i64 88
;; @0043                               v14 = iadd v0, v13  ; v13 = 88
;; @0045                               trapz v14, user16
;; @0045                               v15 = iconst.i32 0
;; @0045                               v18 = call fn2(v0, v14, v15, v15, v15)  ; v15 = 0, v15 = 0, v15 = 0
;; @0045                               v19 = load.i64 notrap aligned region8 v18+104
;; @004e                               jump block3
;;
;;                                 block3:
;; @0045                               v21 = uextend.i128 v19
;; @0040                               v5 = iconst.i64 64
;;                                     v147 = ishl v21, v5  ; v5 = 64
;;                                     v149 = ireduce.i64 v147
;;                                     v151 = bor v149, v18
;; @004e                               trapz v151, user16
;; @004e                               v31 = load.i64 notrap aligned region8 v151+104
;; @0045                               v20 = uextend.i128 v18
;; @0045                               v25 = bor v147, v20
;;                                     v153 = ushr v25, v5  ; v5 = 64
;; @004e                               v30 = ireduce.i64 v153
;; @004e                               v32 = icmp eq v31, v30
;; @004e                               trapz v32, user23
;; @004e                               v33 = iconst.i64 1
;; @004e                               v34 = iadd v31, v33  ; v33 = 1
;; @004e                               store notrap aligned region8 v34, v151+104
;; @004e                               v35 = load.i64 notrap aligned region9 v151+96
;; @004e                               v36 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @004e                               v37 = load.i64 notrap aligned region10 v36+80
;; @004e                               store notrap aligned region11 v37, v35+88
;; @0040                               v2 = iconst.i64 0
;; @004e                               store notrap aligned region9 v2, v151+96  ; v2 = 0
;; @004e                               store notrap aligned region10 v151, v36+80
;; @004e                               v40 = iconst.i32 1
;; @004e                               store notrap aligned region12 v40, v151+32  ; v40 = 1
;; @004e                               v41 = iconst.i32 2
;; @004e                               store notrap aligned region12 v41, v37+32  ; v41 = 2
;; @004e                               v45 = load.i64 notrap aligned region13 v36+64
;; @004e                               v46 = load.i64 notrap aligned region14 v36+56
;; @004e                               v47 = load.i64 notrap aligned region15 v36+72
;; @004e                               store notrap aligned region6 v45, v37+8
;; @004e                               store notrap aligned region16 v46, v37+16
;; @004e                               store notrap aligned region17 v47, v37+24
;; @004e                               v48 = load.i64 notrap aligned region1 v36+16
;; @004e                               store notrap aligned region18 v48, v37
;; @004e                               v51 = load.i64 notrap aligned region18 v151
;; @004e                               store notrap aligned region1 v51, v36+16
;; @004e                               v52 = load.i64 notrap aligned region6 v151+8
;; @004e                               store notrap aligned region13 v52, v36+64
;; @004e                               v53 = load.i64 notrap aligned region16 v151+16
;; @004e                               store notrap aligned region14 v53, v36+56
;; @004e                               v54 = load.i64 notrap aligned region17 v151+24
;; @004e                               store notrap aligned region15 v54, v36+72
;; @004e                               v55 = iconst.i64 40
;; @004e                               v56 = iadd v37, v55  ; v55 = 40
;; @004e                               store notrap aligned region19 v40, v56+4  ; v40 = 1
;; @004e                               v58 = stack_addr.i64 ss0
;; @004e                               store notrap aligned region20 v58, v56+8
;; @004e                               v59 = iconst.i64 48
;; @004e                               v60 = iadd.i64 v0, v59  ; v59 = 48
;; @004e                               store notrap aligned region21 v60, v58
;; @004e                               store notrap aligned region20 v40, v56  ; v40 = 1
;; @004e                               store notrap aligned region22 v40, v37+56  ; v40 = 1
;; @004e                               v67 = iconst.i64 112
;; @004e                               v68 = iadd v35, v67  ; v67 = 112
;; @004e                               v69 = load.i64 notrap aligned region23 v68
;; @004e                               v70 = iconst.i64 -24
;; @004e                               v71 = iadd v69, v70  ; v70 = -24
;;                                     v155 = iconst.i64 0x0001_0000_0000
;; @004e                               v72 = stack_switch v71, v71, v155  ; v155 = 0x0001_0000_0000
;; @004e                               v74 = load.i64 notrap aligned region10 v36+80
;; @004e                               store notrap aligned region10 v37, v36+80
;; @004e                               store notrap aligned region12 v40, v37+32  ; v40 = 1
;; @0045                               v158 = iconst.i32 0
;; @004e                               store notrap aligned region20 v158, v56  ; v158 = 0
;; @004e                               store notrap aligned region19 v158, v56+4  ; v158 = 0
;; @004e                               store notrap aligned region20 v2, v56+8  ; v2 = 0
;; @004e                               store notrap aligned region22 v2, v37+56  ; v2 = 0
;; @004e                               brif v72, block7, block4
;;
;;                                 block7:
;; @004e                               v65 = iconst.i64 32
;; @004e                               v81 = ushr.i64 v72, v65  ; v65 = 32
;; @004e                               v82 = iconst.i64 4
;; @004e                               v83 = icmp eq v81, v82  ; v82 = 4
;; @004e                               brif v83, block6, block5
;;
;;                                 block6 cold:
;; @004e                               v84 = iconst.i32 5
;; @004e                               store notrap aligned region12 v84, v74+32  ; v84 = 5
;; @004e                               v87 = load.i64 notrap aligned region18 v37
;; @004e                               store notrap aligned region1 v87, v36+16
;; @004e                               v88 = load.i64 notrap aligned region6 v37+8
;; @004e                               store notrap aligned region13 v88, v36+64
;; @004e                               v89 = load.i64 notrap aligned region16 v37+16
;; @004e                               store notrap aligned region14 v89, v36+56
;; @004e                               v90 = load.i64 notrap aligned region17 v37+24
;; @004e                               store notrap aligned region15 v90, v36+72
;; @0045                               v167 = iconst.i32 0
;; @004e                               v168 = iconst.i64 136
;; @004e                               v169 = iadd.i64 v74, v168  ; v168 = 136
;; @004e                               store notrap aligned region20 v167, v169  ; v167 = 0
;; @004e                               store notrap aligned region19 v167, v169+4  ; v167 = 0
;; @0040                               v170 = iconst.i64 0
;; @004e                               store notrap aligned region20 v170, v169+8  ; v170 = 0
;; @004e                               v171 = iconst.i64 160
;; @004e                               v172 = iadd.i64 v74, v171  ; v171 = 160
;; @004e                               store notrap aligned region20 v167, v172  ; v167 = 0
;; @004e                               store notrap aligned region19 v167, v172+4  ; v167 = 0
;; @004e                               store notrap aligned region20 v170, v172+8  ; v170 = 0
;; @004e                               call fn3(v0)
;; @004e                               trap user12
;;
;;                                 block5:
;; @004e                               v103 = load.i64 notrap aligned region13 v36+64
;; @004e                               v104 = load.i64 notrap aligned region14 v36+56
;; @004e                               v105 = load.i64 notrap aligned region15 v36+72
;; @004e                               store notrap aligned region6 v103, v74+8
;; @004e                               store notrap aligned region16 v104, v74+16
;; @004e                               store notrap aligned region17 v105, v74+24
;; @004e                               v108 = load.i64 notrap aligned region18 v37
;; @004e                               store notrap aligned region1 v108, v36+16
;; @004e                               v109 = load.i64 notrap aligned region6 v37+8
;; @004e                               store notrap aligned region13 v109, v36+64
;; @004e                               v110 = load.i64 notrap aligned region16 v37+16
;; @004e                               store notrap aligned region14 v110, v36+56
;; @004e                               v111 = load.i64 notrap aligned region17 v37+24
;; @004e                               store notrap aligned region15 v111, v36+72
;; @004e                               v113 = load.i64 notrap aligned region8 v74+104
;; @004e                               jump block8
;;
;;                                 block9 cold:
;; @004e                               trap user12
;;
;;                                 block10:
;; @004e                               v120 = iconst.i64 160
;; @004e                               v121 = iadd.i64 v74, v120  ; v120 = 160
;; @004e                               v122 = load.i64 notrap aligned region20 v121+8
;; @0045                               v164 = iconst.i32 0
;; @004e                               store notrap aligned region20 v164, v121  ; v164 = 0
;; @004e                               v115 = uextend.i128 v113
;; @0040                               v165 = iconst.i64 64
;;                                     v166 = ishl v115, v165  ; v165 = 64
;; @004e                               v114 = uextend.i128 v74
;; @004e                               v119 = bor v166, v114
;; @004e                               jump block2(v119)
;;
;;                                 block8:
;; @004e                               v112 = ireduce.i32 v72
;; @004e                               br_table v112, block9, [block10]
;;
;;                                 block4:
;; @004e                               v126 = load.i64 notrap aligned region18 v37
;; @004e                               store notrap aligned region1 v126, v36+16
;; @004e                               v127 = load.i64 notrap aligned region6 v37+8
;; @004e                               store notrap aligned region13 v127, v36+64
;; @004e                               v128 = load.i64 notrap aligned region16 v37+16
;; @004e                               store notrap aligned region14 v128, v36+56
;; @004e                               v129 = load.i64 notrap aligned region17 v37+24
;; @004e                               store notrap aligned region15 v129, v36+72
;; @004e                               v130 = iconst.i32 4
;; @004e                               store notrap aligned region12 v130, v74+32  ; v130 = 4
;; @004e                               v131 = iconst.i64 136
;; @004e                               v132 = iadd.i64 v74, v131  ; v131 = 136
;; @004e                               v133 = load.i64 notrap aligned region20 v132+8
;; @0045                               v159 = iconst.i32 0
;; @004e                               store notrap aligned region20 v159, v132  ; v159 = 0
;; @004e                               store notrap aligned region19 v159, v132+4  ; v159 = 0
;; @0040                               v160 = iconst.i64 0
;; @004e                               store notrap aligned region20 v160, v132+8  ; v160 = 0
;; @0040                               v161 = uextend.i128 v160  ; v160 = 0
;; @0040                               v162 = iconst.i64 64
;;                                     v163 = ishl v161, v162  ; v162 = 64
;; @0040                               v8 = bor v163, v161
;; @0056                               jump block2(v8)
;;
;;                                 block2(v144: i128):
;; @0058                               jump block1
;;
;;                                 block1:
;; @0058                               return
;; }
