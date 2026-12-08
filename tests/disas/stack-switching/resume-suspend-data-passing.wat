;;! target = "x86_64-unknown-linux-gnu"
;;! flags = "-W stack-switching=y -W exceptions=y -W function-references=y"
;;! test = "optimize"

(module
  (type $ft (func))
  (tag $t (param i32))
  (type $ct (cont $ft))

  (func $countdown
    (local $i i32)
    (local.set $i (i32.const 10))
    (loop $loop
      ;; suspend and pass countdown to our consumer
      (suspend $t (local.get $i))
      ;; decrement i; break if we're at 0
      (local.tee $i (i32.sub (local.get $i) (i32.const 1)))
      (br_if $loop)
    )
  )
  (elem declare func $countdown)

  (func (export "main")
    (local $c (ref $ct))
    (local.set $c (cont.new $ct (ref.func $countdown)))
    (loop $loop
      (block $on_gen (result i32 (ref $ct))
        (resume $ct (on $t $on_gen) (local.get $c))
        ;; no more data, return
        (return)
      )
      ;; stack contains [i32 (ref $ct)]
      (local.set $c)
      (drop) ;; could print here
      (br $loop)
    )
  )
)

;; function u0:0(i64 vmctx, i64) tail {
;;     ss0 = explicit_slot 16, align = 16
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 209 ""
;;     region3 = 125 ""
;;     region4 = 139 ""
;;     region5 = 234 ""
;;     region6 = 82 ""
;;     region7 = 192 ""
;;     region8 = 145 ""
;;     region9 = 144 ""
;;     region10 = 124 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     sig0 = (i64 vmctx, i32) -> i8 tail
;;     fn0 = colocated u805306368:44 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64):
;; @003c                               v3 = iconst.i32 10
;; @0044                               v7 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0044                               v31 = iconst.i64 168
;; @0044                               v34 = stack_addr.i64 ss0
;; @0044                               v37 = iconst.i64 0
;; @0044                               v47 = iconst.i64 120
;; @0044                               v50 = iconst.i64 -24
;;                                     v78 = iconst.i64 0x0002_0000_0000
;; @0044                               v43 = iconst.i64 32
;; @0044                               v55 = iconst.i64 5
;; @0040                               jump block2(v3)  ; v3 = 10
;;
;;                                 block2(v4: i32):
;; @0044                               v8 = load.i64 notrap aligned region2 v7+80
;; @0044                               v9 = load.i64 notrap aligned region2 v7+88
;; @0044                               v12 = iconst.i64 1
;; @0044                               v16 = iconst.i64 40
;; @003a                               v2 = iconst.i32 0
;; @0044                               jump block4(v8, v9, v4)
;;
;;                                 block4(v10: i64, v11: i64, v72: i32):
;; @0044                               v81 = iconst.i64 1
;; @0044                               v82 = icmp eq v10, v81  ; v81 = 1
;; @0044                               trapnz v82, user22
;; @0044                               jump block5
;;
;;                                 block5:
;; @0044                               v14 = load.i64 notrap aligned region3 v11+88
;; @0044                               v15 = load.i64 notrap aligned region3 v11+96
;; @0044                               v83 = iconst.i64 40
;; @0044                               v84 = iadd v15, v83  ; v83 = 40
;; @0044                               v18 = load.i64 notrap aligned region4 v84+8
;; @0044                               v19 = load.i32 notrap aligned region5 v15+56
;; @003a                               v85 = iconst.i32 0
;;                                     v75 = iconst.i32 3
;; @0044                               v5 = iconst.i64 48
;; @0044                               v6 = iadd.i64 v0, v5  ; v5 = 48
;; @0044                               v29 = iconst.i32 1
;; @0044                               jump block6(v85)  ; v85 = 0
;;
;;                                 block6(v21: i32):
;; @0044                               v22 = icmp ult v21, v19
;; @0044                               brif v22, block7, block4(v14, v15, v72)
;;
;;                                 block7:
;;                                     v86 = iconst.i32 3
;;                                     v87 = ishl.i32 v21, v86  ; v86 = 3
;; @0044                               v25 = uextend.i64 v87
;; @0044                               v26 = iadd.i64 v18, v25
;; @0044                               v27 = load.i64 notrap aligned region6 v26
;; @0044                               v88 = iadd.i64 v0, v5  ; v5 = 48
;; @0044                               v89 = icmp eq v27, v88
;; @0044                               v90 = iconst.i32 1
;; @0044                               v91 = iadd.i32 v21, v90  ; v90 = 1
;; @0044                               brif v89, block8, block6(v91)
;;
;;                                 block8:
;; @0044                               store.i64 notrap aligned region7 v11, v9+112
;; @0044                               v92 = iconst.i32 1
;; @0044                               v93 = iconst.i64 168
;; @0044                               v94 = iadd.i64 v9, v93  ; v93 = 168
;; @0044                               store notrap aligned region8 v92, v94+4  ; v92 = 1
;; @0044                               store.i64 notrap aligned region4 v34, v94+8
;; @0044                               store.i32 notrap aligned region6 v4, v34
;; @0044                               store notrap aligned region4 v92, v94  ; v92 = 1
;;                                     v95 = iconst.i32 3
;; @0044                               store notrap aligned region9 v95, v9+32  ; v95 = 3
;; @0044                               v96 = iconst.i64 0
;; @0044                               store notrap aligned region3 v96, v11+88  ; v96 = 0
;; @0044                               store notrap aligned region3 v96, v11+96  ; v96 = 0
;; @0044                               v97 = iconst.i64 120
;; @0044                               v98 = iadd.i64 v11, v97  ; v97 = 120
;; @0044                               v49 = load.i64 notrap aligned region10 v98
;; @0044                               v99 = iconst.i64 -24
;; @0044                               v100 = iadd v49, v99  ; v99 = -24
;; @0044                               v45 = uextend.i64 v21
;;                                     v101 = iconst.i64 0x0002_0000_0000
;;                                     v102 = bor v45, v101  ; v101 = 0x0002_0000_0000
;; @0044                               v52 = stack_switch v100, v100, v102
;; @0044                               v103 = iconst.i64 32
;; @0044                               v104 = ushr v52, v103  ; v103 = 32
;; @0044                               v105 = iconst.i64 5
;; @0044                               v106 = icmp eq v104, v105  ; v105 = 5
;; @0044                               brif v106, block10, block11
;;
;;                                 block10 cold:
;; @0044                               v112 = iadd.i64 v9, v93  ; v93 = 168
;; @0044                               v59 = load.i64 notrap aligned region4 v112+8
;; @0044                               v60 = load.i32 notrap aligned region6 v59
;; @003a                               v113 = iconst.i32 0
;; @0044                               store notrap aligned region4 v113, v112  ; v113 = 0
;; @0044                               store notrap aligned region8 v113, v112+4  ; v113 = 0
;; @0044                               v114 = iconst.i64 0
;; @0044                               store notrap aligned region4 v114, v112+8  ; v114 = 0
;; @0044                               v64 = call fn0(v0, v60)
;; @0044                               trap user12
;;
;;                                 block11:
;; @0044                               v107 = iadd.i64 v9, v93  ; v93 = 168
;; @0044                               v67 = load.i64 notrap aligned region4 v107+8
;; @003a                               v108 = iconst.i32 0
;; @0044                               store notrap aligned region4 v108, v107  ; v108 = 0
;; @0044                               store notrap aligned region8 v108, v107+4  ; v108 = 0
;; @0044                               v109 = iconst.i64 0
;; @0044                               store notrap aligned region4 v109, v107+8  ; v109 = 0
;; @0044                               v110 = iconst.i32 1
;; @004a                               v111 = isub.i32 v72, v110  ; v110 = 1
;; @004d                               brif v111, block2(v111), block12
;;
;;                                 block12:
;; @004f                               jump block3
;;
;;                                 block3:
;; @0050                               jump block1
;;
;;                                 block1:
;; @0050                               return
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
;;     region9 = 192 ""
;;     region10 = 209 ""
;;     region11 = 125 ""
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
;;     region23 = 124 ""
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
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64):
;; @0056                               v3 = func_addr.i64 fn1
;; @0056                               store notrap aligned region4 v3, v0+88
;; @0056                               v2 = func_addr.i64 fn0
;; @0056                               store notrap aligned region5 v2, v0+96
;; @0056                               store notrap aligned region6 v0, v0+112
;; @0056                               v4 = load.i64 notrap aligned readonly can_move region2 v0+40
;; @0056                               v5 = load.i32 notrap aligned readonly can_move region3 v4
;; @0056                               store notrap aligned region7 v5, v0+104
;; @0056                               v6 = iconst.i64 88
;; @0056                               v7 = iadd v0, v6  ; v6 = 88
;; @0058                               trapz v7, user16
;; @0058                               v8 = iconst.i32 0
;; @0058                               v11 = call fn2(v0, v7, v8, v8, v8)  ; v8 = 0, v8 = 0, v8 = 0
;; @0058                               v12 = load.i64 notrap aligned region8 v11+104
;; @0058                               v14 = uextend.i128 v12
;; @0058                               v15 = iconst.i64 64
;;                                     v143 = ishl v14, v15  ; v15 = 64
;; @0058                               v13 = uextend.i128 v11
;; @0058                               v18 = bor v143, v13
;; @0062                               v27 = iconst.i64 1
;; @0062                               v30 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0062                               v33 = iconst.i64 0
;; @0062                               v34 = iconst.i64 2
;; @0062                               v38 = iconst.i32 1
;; @0062                               v39 = iconst.i32 2
;; @0062                               v53 = iconst.i64 40
;; @0062                               v56 = stack_addr.i64 ss0
;; @0062                               v57 = iconst.i64 48
;; @0062                               v58 = iadd v0, v57  ; v57 = 48
;; @0062                               v65 = iconst.i64 120
;; @0062                               v68 = iconst.i64 -24
;;                                     v147 = iconst.i64 0x0001_0000_0000
;; @0062                               v63 = iconst.i64 32
;; @0062                               v81 = iconst.i64 4
;; @0062                               v123 = iconst.i64 168
;; @005c                               jump block2(v18)
;;
;;                                 block2(v19: i128):
;; @0062                               jump block5
;;
;;                                 block5:
;; @0062                               v20 = ireduce.i64 v19
;; @0062                               trapz v20, user16
;; @0062                               v25 = load.i64 notrap aligned region8 v20+104
;; @0058                               v150 = iconst.i64 64
;;                                     v151 = ushr.i128 v19, v150  ; v150 = 64
;; @0062                               v24 = ireduce.i64 v151
;; @0062                               v26 = icmp eq v25, v24
;; @0062                               trapz v26, user23
;; @0062                               v152 = iconst.i64 1
;; @0062                               v153 = iadd v25, v152  ; v152 = 1
;; @0062                               store notrap aligned region8 v153, v20+104
;; @0062                               v29 = load.i64 notrap aligned region9 v20+112
;; @0062                               v31 = load.i64 notrap aligned region10 v30+80
;; @0062                               v32 = load.i64 notrap aligned region10 v30+88
;; @0062                               store notrap aligned region11 v31, v29+88
;; @0062                               store notrap aligned region11 v32, v29+96
;; @0062                               v154 = iconst.i64 0
;; @0062                               store notrap aligned region9 v154, v20+112  ; v154 = 0
;; @0062                               v155 = iconst.i64 2
;; @0062                               store notrap aligned region10 v155, v30+80  ; v155 = 2
;; @0062                               store notrap aligned region10 v20, v30+88
;; @0062                               v156 = iconst.i32 1
;; @0062                               store notrap aligned region12 v156, v20+32  ; v156 = 1
;; @0062                               v157 = iconst.i32 2
;; @0062                               store notrap aligned region12 v157, v32+32  ; v157 = 2
;; @0062                               v43 = load.i64 notrap aligned region13 v30+64
;; @0062                               v44 = load.i64 notrap aligned region14 v30+56
;; @0062                               v45 = load.i64 notrap aligned region15 v30+72
;; @0062                               store notrap aligned region6 v43, v32+8
;; @0062                               store notrap aligned region16 v44, v32+16
;; @0062                               store notrap aligned region17 v45, v32+24
;; @0062                               v46 = load.i64 notrap aligned region1 v30+16
;; @0062                               store notrap aligned region18 v46, v32
;; @0062                               v49 = load.i64 notrap aligned region18 v20
;; @0062                               store notrap aligned region1 v49, v30+16
;; @0062                               v50 = load.i64 notrap aligned region6 v20+8
;; @0062                               store notrap aligned region13 v50, v30+64
;; @0062                               v51 = load.i64 notrap aligned region16 v20+16
;; @0062                               store notrap aligned region14 v51, v30+56
;; @0062                               v52 = load.i64 notrap aligned region17 v20+24
;; @0062                               store notrap aligned region15 v52, v30+72
;; @0062                               v158 = iconst.i64 40
;; @0062                               v159 = iadd v32, v158  ; v158 = 40
;; @0062                               store notrap aligned region19 v156, v159+4  ; v156 = 1
;; @0062                               store.i64 notrap aligned region20 v56, v159+8
;; @0062                               v160 = iadd.i64 v0, v57  ; v57 = 48
;; @0062                               store notrap aligned region21 v160, v56
;; @0062                               store notrap aligned region20 v156, v159  ; v156 = 1
;; @0062                               store notrap aligned region22 v156, v32+56  ; v156 = 1
;; @0062                               v161 = iconst.i64 120
;; @0062                               v162 = iadd v29, v161  ; v161 = 120
;; @0062                               v67 = load.i64 notrap aligned region23 v162
;; @0062                               v163 = iconst.i64 -24
;; @0062                               v164 = iadd v67, v163  ; v163 = -24
;;                                     v165 = iconst.i64 0x0001_0000_0000
;; @0062                               v70 = stack_switch v164, v164, v165  ; v165 = 0x0001_0000_0000
;; @0062                               v72 = load.i64 notrap aligned region10 v30+80
;; @0062                               v73 = load.i64 notrap aligned region10 v30+88
;; @0062                               store notrap aligned region10 v31, v30+80
;; @0062                               store notrap aligned region10 v32, v30+88
;; @0062                               store notrap aligned region12 v156, v32+32  ; v156 = 1
;; @0058                               v166 = iconst.i32 0
;; @0062                               store notrap aligned region20 v166, v159  ; v166 = 0
;; @0062                               store notrap aligned region19 v166, v159+4  ; v166 = 0
;; @0062                               store notrap aligned region20 v154, v159+8  ; v154 = 0
;; @0062                               store notrap aligned region22 v154, v32+56  ; v154 = 0
;; @0062                               brif v70, block9, block6
;;
;;                                 block9:
;; @0062                               v169 = iconst.i64 32
;; @0062                               v170 = ushr.i64 v70, v169  ; v169 = 32
;; @0062                               v171 = iconst.i64 4
;; @0062                               v172 = icmp eq v170, v171  ; v171 = 4
;; @0062                               brif v172, block8, block7
;;
;;                                 block8 cold:
;; @0062                               v85 = iconst.i32 5
;; @0062                               store notrap aligned region12 v85, v73+32  ; v85 = 5
;; @0062                               v88 = load.i64 notrap aligned region18 v32
;; @0062                               store notrap aligned region1 v88, v30+16
;; @0062                               v89 = load.i64 notrap aligned region6 v32+8
;; @0062                               store notrap aligned region13 v89, v30+64
;; @0062                               v90 = load.i64 notrap aligned region16 v32+16
;; @0062                               store notrap aligned region14 v90, v30+56
;; @0062                               v91 = load.i64 notrap aligned region17 v32+24
;; @0062                               store notrap aligned region15 v91, v30+72
;; @0058                               v178 = iconst.i32 0
;; @0062                               v179 = iconst.i64 144
;; @0062                               v180 = iadd.i64 v73, v179  ; v179 = 144
;; @0062                               store notrap aligned region20 v178, v180  ; v178 = 0
;; @0062                               store notrap aligned region19 v178, v180+4  ; v178 = 0
;; @0062                               v181 = iconst.i64 0
;; @0062                               store notrap aligned region20 v181, v180+8  ; v181 = 0
;; @0062                               v182 = iconst.i64 168
;; @0062                               v183 = iadd.i64 v73, v182  ; v182 = 168
;; @0062                               store notrap aligned region20 v178, v183  ; v178 = 0
;; @0062                               store notrap aligned region19 v178, v183+4  ; v178 = 0
;; @0062                               store notrap aligned region20 v181, v183+8  ; v181 = 0
;; @0062                               call fn3(v0)
;; @0062                               trap user12
;;
;;                                 block7:
;; @0062                               v106 = load.i64 notrap aligned region13 v30+64
;; @0062                               v107 = load.i64 notrap aligned region14 v30+56
;; @0062                               v108 = load.i64 notrap aligned region15 v30+72
;; @0062                               store notrap aligned region6 v106, v73+8
;; @0062                               store notrap aligned region16 v107, v73+16
;; @0062                               store notrap aligned region17 v108, v73+24
;; @0062                               v111 = load.i64 notrap aligned region18 v32
;; @0062                               store notrap aligned region1 v111, v30+16
;; @0062                               v112 = load.i64 notrap aligned region6 v32+8
;; @0062                               store notrap aligned region13 v112, v30+64
;; @0062                               v113 = load.i64 notrap aligned region16 v32+16
;; @0062                               store notrap aligned region14 v113, v30+56
;; @0062                               v114 = load.i64 notrap aligned region17 v32+24
;; @0062                               store notrap aligned region15 v114, v30+72
;; @0062                               v116 = load.i64 notrap aligned region8 v73+104
;; @0062                               jump block10
;;
;;                                 block11 cold:
;; @0062                               trap user12
;;
;;                                 block12:
;; @0062                               v173 = iconst.i64 168
;; @0062                               v174 = iadd.i64 v73, v173  ; v173 = 168
;; @0062                               v125 = load.i64 notrap aligned region20 v174+8
;; @0062                               v126 = load.i32 notrap aligned region21 v125
;; @0058                               v175 = iconst.i32 0
;; @0062                               store notrap aligned region20 v175, v174  ; v175 = 0
;; @0062                               jump block4
;;
;;                                 block10:
;; @0062                               v115 = ireduce.i32 v70
;; @0062                               br_table v115, block11, [block12]
;;
;;                                 block6:
;; @0062                               v130 = load.i64 notrap aligned region18 v32
;; @0062                               store notrap aligned region1 v130, v30+16
;; @0062                               v131 = load.i64 notrap aligned region6 v32+8
;; @0062                               store notrap aligned region13 v131, v30+64
;; @0062                               v132 = load.i64 notrap aligned region16 v32+16
;; @0062                               store notrap aligned region14 v132, v30+56
;; @0062                               v133 = load.i64 notrap aligned region17 v32+24
;; @0062                               store notrap aligned region15 v133, v30+72
;; @0062                               v136 = iconst.i32 4
;; @0062                               store notrap aligned region12 v136, v73+32  ; v136 = 4
;; @0062                               v137 = iconst.i64 144
;; @0062                               v138 = iadd.i64 v73, v137  ; v137 = 144
;; @0062                               v139 = load.i64 notrap aligned region20 v138+8
;; @0058                               v167 = iconst.i32 0
;; @0062                               store notrap aligned region20 v167, v138  ; v167 = 0
;; @0062                               store notrap aligned region19 v167, v138+4  ; v167 = 0
;; @0062                               v168 = iconst.i64 0
;; @0062                               store notrap aligned region20 v168, v138+8  ; v168 = 0
;; @0068                               return
;;
;;                                 block4:
;; @0062                               v118 = uextend.i128 v116
;; @0058                               v176 = iconst.i64 64
;;                                     v177 = ishl v118, v176  ; v176 = 64
;; @0062                               v117 = uextend.i128 v73
;; @0062                               v122 = bor v177, v117
;; @006d                               jump block2(v122)
;; }
