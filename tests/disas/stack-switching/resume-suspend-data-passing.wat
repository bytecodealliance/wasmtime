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
;; @003c                               v3 = iconst.i32 10
;; @0044                               v7 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0044                               v26 = iconst.i64 160
;; @0044                               v29 = stack_addr.i64 ss0
;; @0044                               v33 = iconst.i64 0
;; @0044                               v39 = iconst.i64 112
;; @0044                               v42 = iconst.i64 -24
;;                                     v70 = iconst.i64 0x0002_0000_0000
;; @0044                               v35 = iconst.i64 32
;; @0044                               v47 = iconst.i64 5
;; @0040                               jump block2(v3)  ; v3 = 10
;;
;;                                 block2(v4: i32):
;; @0044                               v8 = load.i64 notrap aligned region2 v7+80
;; @0044                               v11 = iconst.i64 40
;; @003a                               v2 = iconst.i32 0
;; @0044                               jump block4(v8, v4)
;;
;;                                 block4(v9: i64, v64: i32):
;; @0044                               v10 = load.i64 notrap aligned region3 v9+88
;; @0044                               trapz v10, user22
;; @0044                               jump block5
;;
;;                                 block5:
;; @0044                               v73 = iconst.i64 40
;; @0044                               v74 = iadd.i64 v10, v73  ; v73 = 40
;; @0044                               v13 = load.i64 notrap aligned region4 v74+8
;; @0044                               v14 = load.i32 notrap aligned region5 v10+56
;; @003a                               v75 = iconst.i32 0
;;                                     v67 = iconst.i32 3
;; @0044                               v5 = iconst.i64 48
;; @0044                               v6 = iadd.i64 v0, v5  ; v5 = 48
;; @0044                               v24 = iconst.i32 1
;; @0044                               jump block6(v75)  ; v75 = 0
;;
;;                                 block6(v16: i32):
;; @0044                               v17 = icmp ult v16, v14
;; @0044                               brif v17, block7, block4(v10, v64)
;;
;;                                 block7:
;;                                     v76 = iconst.i32 3
;;                                     v77 = ishl.i32 v16, v76  ; v76 = 3
;; @0044                               v20 = uextend.i64 v77
;; @0044                               v21 = iadd.i64 v13, v20
;; @0044                               v22 = load.i64 notrap aligned region6 v21
;; @0044                               v78 = iadd.i64 v0, v5  ; v5 = 48
;; @0044                               v79 = icmp eq v22, v78
;; @0044                               v80 = iconst.i32 1
;; @0044                               v81 = iadd.i32 v16, v80  ; v80 = 1
;; @0044                               brif v79, block8, block6(v81)
;;
;;                                 block8:
;; @0044                               store.i64 notrap aligned region7 v9, v8+96
;; @0044                               v82 = iconst.i32 1
;; @0044                               v83 = iconst.i64 160
;; @0044                               v84 = iadd.i64 v8, v83  ; v83 = 160
;; @0044                               store notrap aligned region8 v82, v84+4  ; v82 = 1
;; @0044                               store.i64 notrap aligned region4 v29, v84+8
;; @0044                               store.i32 notrap aligned region6 v4, v29
;; @0044                               store notrap aligned region4 v82, v84  ; v82 = 1
;;                                     v85 = iconst.i32 3
;; @0044                               store notrap aligned region9 v85, v8+32  ; v85 = 3
;; @0044                               v86 = iconst.i64 0
;; @0044                               store notrap aligned region3 v86, v9+88  ; v86 = 0
;; @0044                               v87 = iconst.i64 112
;; @0044                               v88 = iadd.i64 v9, v87  ; v87 = 112
;; @0044                               v41 = load.i64 notrap aligned region10 v88
;; @0044                               v89 = iconst.i64 -24
;; @0044                               v90 = iadd v41, v89  ; v89 = -24
;; @0044                               v37 = uextend.i64 v16
;;                                     v91 = iconst.i64 0x0002_0000_0000
;;                                     v92 = bor v37, v91  ; v91 = 0x0002_0000_0000
;; @0044                               v44 = stack_switch v90, v90, v92
;; @0044                               v93 = iconst.i64 32
;; @0044                               v94 = ushr v44, v93  ; v93 = 32
;; @0044                               v95 = iconst.i64 5
;; @0044                               v96 = icmp eq v94, v95  ; v95 = 5
;; @0044                               brif v96, block10, block11
;;
;;                                 block10 cold:
;; @0044                               v102 = iadd.i64 v8, v83  ; v83 = 160
;; @0044                               v51 = load.i64 notrap aligned region4 v102+8
;; @0044                               v52 = load.i32 notrap aligned region6 v51
;; @003a                               v103 = iconst.i32 0
;; @0044                               store notrap aligned region4 v103, v102  ; v103 = 0
;; @0044                               store notrap aligned region8 v103, v102+4  ; v103 = 0
;; @0044                               v104 = iconst.i64 0
;; @0044                               store notrap aligned region4 v104, v102+8  ; v104 = 0
;; @0044                               v56 = call fn0(v0, v52)
;; @0044                               trap user12
;;
;;                                 block11:
;; @0044                               v97 = iadd.i64 v8, v83  ; v83 = 160
;; @0044                               v59 = load.i64 notrap aligned region4 v97+8
;; @003a                               v98 = iconst.i32 0
;; @0044                               store notrap aligned region4 v98, v97  ; v98 = 0
;; @0044                               store notrap aligned region8 v98, v97+4  ; v98 = 0
;; @0044                               v99 = iconst.i64 0
;; @0044                               store notrap aligned region4 v99, v97+8  ; v99 = 0
;; @0044                               v100 = iconst.i32 1
;; @004a                               v101 = isub.i32 v64, v100  ; v100 = 1
;; @004d                               brif v101, block2(v101), block12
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
;;                                     v132 = ishl v14, v15  ; v15 = 64
;; @0058                               v13 = uextend.i128 v11
;; @0058                               v18 = bor v132, v13
;; @0062                               v27 = iconst.i64 1
;; @0062                               v30 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0062                               v32 = iconst.i64 0
;; @0062                               v34 = iconst.i32 1
;; @0062                               v35 = iconst.i32 2
;; @0062                               v49 = iconst.i64 40
;; @0062                               v52 = stack_addr.i64 ss0
;; @0062                               v53 = iconst.i64 48
;; @0062                               v54 = iadd v0, v53  ; v53 = 48
;; @0062                               v61 = iconst.i64 112
;; @0062                               v64 = iconst.i64 -24
;;                                     v136 = iconst.i64 0x0001_0000_0000
;; @0062                               v59 = iconst.i64 32
;; @0062                               v76 = iconst.i64 4
;; @0062                               v114 = iconst.i64 160
;; @005c                               jump block2(v18)
;;
;;                                 block2(v19: i128):
;; @0062                               jump block5
;;
;;                                 block5:
;; @0062                               v20 = ireduce.i64 v19
;; @0062                               trapz v20, user16
;; @0062                               v25 = load.i64 notrap aligned region8 v20+104
;; @0058                               v139 = iconst.i64 64
;;                                     v140 = ushr.i128 v19, v139  ; v139 = 64
;; @0062                               v24 = ireduce.i64 v140
;; @0062                               v26 = icmp eq v25, v24
;; @0062                               trapz v26, user23
;; @0062                               v141 = iconst.i64 1
;; @0062                               v142 = iadd v25, v141  ; v141 = 1
;; @0062                               store notrap aligned region8 v142, v20+104
;; @0062                               v29 = load.i64 notrap aligned region9 v20+96
;; @0062                               v31 = load.i64 notrap aligned region10 v30+80
;; @0062                               store notrap aligned region11 v31, v29+88
;; @0062                               v143 = iconst.i64 0
;; @0062                               store notrap aligned region9 v143, v20+96  ; v143 = 0
;; @0062                               store notrap aligned region10 v20, v30+80
;; @0062                               v144 = iconst.i32 1
;; @0062                               store notrap aligned region12 v144, v20+32  ; v144 = 1
;; @0062                               v145 = iconst.i32 2
;; @0062                               store notrap aligned region12 v145, v31+32  ; v145 = 2
;; @0062                               v39 = load.i64 notrap aligned region13 v30+64
;; @0062                               v40 = load.i64 notrap aligned region14 v30+56
;; @0062                               v41 = load.i64 notrap aligned region15 v30+72
;; @0062                               store notrap aligned region6 v39, v31+8
;; @0062                               store notrap aligned region16 v40, v31+16
;; @0062                               store notrap aligned region17 v41, v31+24
;; @0062                               v42 = load.i64 notrap aligned region1 v30+16
;; @0062                               store notrap aligned region18 v42, v31
;; @0062                               v45 = load.i64 notrap aligned region18 v20
;; @0062                               store notrap aligned region1 v45, v30+16
;; @0062                               v46 = load.i64 notrap aligned region6 v20+8
;; @0062                               store notrap aligned region13 v46, v30+64
;; @0062                               v47 = load.i64 notrap aligned region16 v20+16
;; @0062                               store notrap aligned region14 v47, v30+56
;; @0062                               v48 = load.i64 notrap aligned region17 v20+24
;; @0062                               store notrap aligned region15 v48, v30+72
;; @0062                               v146 = iconst.i64 40
;; @0062                               v147 = iadd v31, v146  ; v146 = 40
;; @0062                               store notrap aligned region19 v144, v147+4  ; v144 = 1
;; @0062                               store.i64 notrap aligned region20 v52, v147+8
;; @0062                               v148 = iadd.i64 v0, v53  ; v53 = 48
;; @0062                               store notrap aligned region21 v148, v52
;; @0062                               store notrap aligned region20 v144, v147  ; v144 = 1
;; @0062                               store notrap aligned region22 v144, v31+56  ; v144 = 1
;; @0062                               v149 = iconst.i64 112
;; @0062                               v150 = iadd v29, v149  ; v149 = 112
;; @0062                               v63 = load.i64 notrap aligned region23 v150
;; @0062                               v151 = iconst.i64 -24
;; @0062                               v152 = iadd v63, v151  ; v151 = -24
;;                                     v153 = iconst.i64 0x0001_0000_0000
;; @0062                               v66 = stack_switch v152, v152, v153  ; v153 = 0x0001_0000_0000
;; @0062                               v68 = load.i64 notrap aligned region10 v30+80
;; @0062                               store notrap aligned region10 v31, v30+80
;; @0062                               store notrap aligned region12 v144, v31+32  ; v144 = 1
;; @0058                               v154 = iconst.i32 0
;; @0062                               store notrap aligned region20 v154, v147  ; v154 = 0
;; @0062                               store notrap aligned region19 v154, v147+4  ; v154 = 0
;; @0062                               store notrap aligned region20 v143, v147+8  ; v143 = 0
;; @0062                               store notrap aligned region22 v143, v31+56  ; v143 = 0
;; @0062                               brif v66, block9, block6
;;
;;                                 block9:
;; @0062                               v157 = iconst.i64 32
;; @0062                               v158 = ushr.i64 v66, v157  ; v157 = 32
;; @0062                               v159 = iconst.i64 4
;; @0062                               v160 = icmp eq v158, v159  ; v159 = 4
;; @0062                               brif v160, block8, block7
;;
;;                                 block8 cold:
;; @0062                               v78 = iconst.i32 5
;; @0062                               store notrap aligned region12 v78, v68+32  ; v78 = 5
;; @0062                               v81 = load.i64 notrap aligned region18 v31
;; @0062                               store notrap aligned region1 v81, v30+16
;; @0062                               v82 = load.i64 notrap aligned region6 v31+8
;; @0062                               store notrap aligned region13 v82, v30+64
;; @0062                               v83 = load.i64 notrap aligned region16 v31+16
;; @0062                               store notrap aligned region14 v83, v30+56
;; @0062                               v84 = load.i64 notrap aligned region17 v31+24
;; @0062                               store notrap aligned region15 v84, v30+72
;; @0058                               v166 = iconst.i32 0
;; @0062                               v167 = iconst.i64 136
;; @0062                               v168 = iadd.i64 v68, v167  ; v167 = 136
;; @0062                               store notrap aligned region20 v166, v168  ; v166 = 0
;; @0062                               store notrap aligned region19 v166, v168+4  ; v166 = 0
;; @0062                               v169 = iconst.i64 0
;; @0062                               store notrap aligned region20 v169, v168+8  ; v169 = 0
;; @0062                               v170 = iconst.i64 160
;; @0062                               v171 = iadd.i64 v68, v170  ; v170 = 160
;; @0062                               store notrap aligned region20 v166, v171  ; v166 = 0
;; @0062                               store notrap aligned region19 v166, v171+4  ; v166 = 0
;; @0062                               store notrap aligned region20 v169, v171+8  ; v169 = 0
;; @0062                               call fn3(v0)
;; @0062                               trap user12
;;
;;                                 block7:
;; @0062                               v97 = load.i64 notrap aligned region13 v30+64
;; @0062                               v98 = load.i64 notrap aligned region14 v30+56
;; @0062                               v99 = load.i64 notrap aligned region15 v30+72
;; @0062                               store notrap aligned region6 v97, v68+8
;; @0062                               store notrap aligned region16 v98, v68+16
;; @0062                               store notrap aligned region17 v99, v68+24
;; @0062                               v102 = load.i64 notrap aligned region18 v31
;; @0062                               store notrap aligned region1 v102, v30+16
;; @0062                               v103 = load.i64 notrap aligned region6 v31+8
;; @0062                               store notrap aligned region13 v103, v30+64
;; @0062                               v104 = load.i64 notrap aligned region16 v31+16
;; @0062                               store notrap aligned region14 v104, v30+56
;; @0062                               v105 = load.i64 notrap aligned region17 v31+24
;; @0062                               store notrap aligned region15 v105, v30+72
;; @0062                               v107 = load.i64 notrap aligned region8 v68+104
;; @0062                               jump block10
;;
;;                                 block11 cold:
;; @0062                               trap user12
;;
;;                                 block12:
;; @0062                               v161 = iconst.i64 160
;; @0062                               v162 = iadd.i64 v68, v161  ; v161 = 160
;; @0062                               v116 = load.i64 notrap aligned region20 v162+8
;; @0062                               v117 = load.i32 notrap aligned region21 v116
;; @0058                               v163 = iconst.i32 0
;; @0062                               store notrap aligned region20 v163, v162  ; v163 = 0
;; @0062                               jump block4
;;
;;                                 block10:
;; @0062                               v106 = ireduce.i32 v66
;; @0062                               br_table v106, block11, [block12]
;;
;;                                 block6:
;; @0062                               v121 = load.i64 notrap aligned region18 v31
;; @0062                               store notrap aligned region1 v121, v30+16
;; @0062                               v122 = load.i64 notrap aligned region6 v31+8
;; @0062                               store notrap aligned region13 v122, v30+64
;; @0062                               v123 = load.i64 notrap aligned region16 v31+16
;; @0062                               store notrap aligned region14 v123, v30+56
;; @0062                               v124 = load.i64 notrap aligned region17 v31+24
;; @0062                               store notrap aligned region15 v124, v30+72
;; @0062                               v125 = iconst.i32 4
;; @0062                               store notrap aligned region12 v125, v68+32  ; v125 = 4
;; @0062                               v126 = iconst.i64 136
;; @0062                               v127 = iadd.i64 v68, v126  ; v126 = 136
;; @0062                               v128 = load.i64 notrap aligned region20 v127+8
;; @0058                               v155 = iconst.i32 0
;; @0062                               store notrap aligned region20 v155, v127  ; v155 = 0
;; @0062                               store notrap aligned region19 v155, v127+4  ; v155 = 0
;; @0062                               v156 = iconst.i64 0
;; @0062                               store notrap aligned region20 v156, v127+8  ; v156 = 0
;; @0068                               return
;;
;;                                 block4:
;; @0062                               v109 = uextend.i128 v107
;; @0058                               v164 = iconst.i64 64
;;                                     v165 = ishl v109, v164  ; v164 = 64
;; @0062                               v108 = uextend.i128 v68
;; @0062                               v113 = bor v165, v108
;; @006d                               jump block2(v113)
;; }
