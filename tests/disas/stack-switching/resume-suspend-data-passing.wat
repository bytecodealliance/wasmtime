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
;; @0058                               v13 = iconcat v11, v12
;; @0062                               v19 = iconst.i64 1
;; @0062                               v22 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0062                               v24 = iconst.i64 0
;; @0062                               v26 = iconst.i32 1
;; @0062                               v27 = iconst.i32 2
;; @0062                               v41 = iconst.i64 40
;; @0062                               v44 = stack_addr.i64 ss0
;; @0062                               v45 = iconst.i64 48
;; @0062                               v46 = iadd v0, v45  ; v45 = 48
;; @0062                               v53 = iconst.i64 112
;; @0062                               v56 = iconst.i64 -24
;;                                     v119 = iconst.i64 0x0001_0000_0000
;; @0062                               v51 = iconst.i64 32
;; @0062                               v68 = iconst.i64 4
;; @0062                               v101 = iconst.i64 160
;; @005c                               jump block2(v13)
;;
;;                                 block2(v14: i128):
;; @0062                               jump block5
;;
;;                                 block5:
;; @0062                               v15, v16 = isplit.i128 v14
;; @0062                               trapz v15, user16
;; @0062                               v17 = load.i64 notrap aligned region8 v15+104
;; @0062                               v18 = icmp eq v17, v16
;; @0062                               trapz v18, user23
;; @0062                               v120 = iconst.i64 1
;; @0062                               v121 = iadd v17, v120  ; v120 = 1
;; @0062                               store notrap aligned region8 v121, v15+104
;; @0062                               v21 = load.i64 notrap aligned region9 v15+96
;; @0062                               v23 = load.i64 notrap aligned region10 v22+80
;; @0062                               store notrap aligned region11 v23, v21+88
;; @0062                               v122 = iconst.i64 0
;; @0062                               store notrap aligned region9 v122, v15+96  ; v122 = 0
;; @0062                               store notrap aligned region10 v15, v22+80
;; @0062                               v123 = iconst.i32 1
;; @0062                               store notrap aligned region12 v123, v15+32  ; v123 = 1
;; @0062                               v124 = iconst.i32 2
;; @0062                               store notrap aligned region12 v124, v23+32  ; v124 = 2
;; @0062                               v31 = load.i64 notrap aligned region13 v22+64
;; @0062                               v32 = load.i64 notrap aligned region14 v22+56
;; @0062                               v33 = load.i64 notrap aligned region15 v22+72
;; @0062                               store notrap aligned region6 v31, v23+8
;; @0062                               store notrap aligned region16 v32, v23+16
;; @0062                               store notrap aligned region17 v33, v23+24
;; @0062                               v34 = load.i64 notrap aligned region1 v22+16
;; @0062                               store notrap aligned region18 v34, v23
;; @0062                               v37 = load.i64 notrap aligned region18 v15
;; @0062                               store notrap aligned region1 v37, v22+16
;; @0062                               v38 = load.i64 notrap aligned region6 v15+8
;; @0062                               store notrap aligned region13 v38, v22+64
;; @0062                               v39 = load.i64 notrap aligned region16 v15+16
;; @0062                               store notrap aligned region14 v39, v22+56
;; @0062                               v40 = load.i64 notrap aligned region17 v15+24
;; @0062                               store notrap aligned region15 v40, v22+72
;; @0062                               v125 = iconst.i64 40
;; @0062                               v126 = iadd v23, v125  ; v125 = 40
;; @0062                               store notrap aligned region19 v123, v126+4  ; v123 = 1
;; @0062                               store.i64 notrap aligned region20 v44, v126+8
;; @0062                               v127 = iadd.i64 v0, v45  ; v45 = 48
;; @0062                               store notrap aligned region21 v127, v44
;; @0062                               store notrap aligned region20 v123, v126  ; v123 = 1
;; @0062                               store notrap aligned region22 v123, v23+56  ; v123 = 1
;; @0062                               v128 = iconst.i64 112
;; @0062                               v129 = iadd v21, v128  ; v128 = 112
;; @0062                               v55 = load.i64 notrap aligned region23 v129
;; @0062                               v130 = iconst.i64 -24
;; @0062                               v131 = iadd v55, v130  ; v130 = -24
;;                                     v132 = iconst.i64 0x0001_0000_0000
;; @0062                               v58 = stack_switch v131, v131, v132  ; v132 = 0x0001_0000_0000
;; @0062                               v60 = load.i64 notrap aligned region10 v22+80
;; @0062                               store notrap aligned region10 v23, v22+80
;; @0062                               store notrap aligned region12 v123, v23+32  ; v123 = 1
;; @0058                               v133 = iconst.i32 0
;; @0062                               store notrap aligned region20 v133, v126  ; v133 = 0
;; @0062                               store notrap aligned region19 v133, v126+4  ; v133 = 0
;; @0062                               store notrap aligned region20 v122, v126+8  ; v122 = 0
;; @0062                               store notrap aligned region22 v122, v23+56  ; v122 = 0
;; @0062                               brif v58, block9, block6
;;
;;                                 block9:
;; @0062                               v136 = iconst.i64 32
;; @0062                               v137 = ushr.i64 v58, v136  ; v136 = 32
;; @0062                               v138 = iconst.i64 4
;; @0062                               v139 = icmp eq v137, v138  ; v138 = 4
;; @0062                               brif v139, block8, block7
;;
;;                                 block8 cold:
;; @0062                               v70 = iconst.i32 5
;; @0062                               store notrap aligned region12 v70, v60+32  ; v70 = 5
;; @0062                               v73 = load.i64 notrap aligned region18 v23
;; @0062                               store notrap aligned region1 v73, v22+16
;; @0062                               v74 = load.i64 notrap aligned region6 v23+8
;; @0062                               store notrap aligned region13 v74, v22+64
;; @0062                               v75 = load.i64 notrap aligned region16 v23+16
;; @0062                               store notrap aligned region14 v75, v22+56
;; @0062                               v76 = load.i64 notrap aligned region17 v23+24
;; @0062                               store notrap aligned region15 v76, v22+72
;; @0058                               v143 = iconst.i32 0
;; @0062                               v144 = iconst.i64 136
;; @0062                               v145 = iadd.i64 v60, v144  ; v144 = 136
;; @0062                               store notrap aligned region20 v143, v145  ; v143 = 0
;; @0062                               store notrap aligned region19 v143, v145+4  ; v143 = 0
;; @0062                               v146 = iconst.i64 0
;; @0062                               store notrap aligned region20 v146, v145+8  ; v146 = 0
;; @0062                               v147 = iconst.i64 160
;; @0062                               v148 = iadd.i64 v60, v147  ; v147 = 160
;; @0062                               store notrap aligned region20 v143, v148  ; v143 = 0
;; @0062                               store notrap aligned region19 v143, v148+4  ; v143 = 0
;; @0062                               store notrap aligned region20 v146, v148+8  ; v146 = 0
;; @0062                               call fn3(v0)
;; @0062                               trap user12
;;
;;                                 block7:
;; @0062                               v89 = load.i64 notrap aligned region13 v22+64
;; @0062                               v90 = load.i64 notrap aligned region14 v22+56
;; @0062                               v91 = load.i64 notrap aligned region15 v22+72
;; @0062                               store notrap aligned region6 v89, v60+8
;; @0062                               store notrap aligned region16 v90, v60+16
;; @0062                               store notrap aligned region17 v91, v60+24
;; @0062                               v94 = load.i64 notrap aligned region18 v23
;; @0062                               store notrap aligned region1 v94, v22+16
;; @0062                               v95 = load.i64 notrap aligned region6 v23+8
;; @0062                               store notrap aligned region13 v95, v22+64
;; @0062                               v96 = load.i64 notrap aligned region16 v23+16
;; @0062                               store notrap aligned region14 v96, v22+56
;; @0062                               v97 = load.i64 notrap aligned region17 v23+24
;; @0062                               store notrap aligned region15 v97, v22+72
;; @0062                               v99 = load.i64 notrap aligned region8 v60+104
;; @0062                               jump block10
;;
;;                                 block11 cold:
;; @0062                               trap user12
;;
;;                                 block12:
;; @0062                               v140 = iconst.i64 160
;; @0062                               v141 = iadd.i64 v60, v140  ; v140 = 160
;; @0062                               v103 = load.i64 notrap aligned region20 v141+8
;; @0062                               v104 = load.i32 notrap aligned region21 v103
;; @0058                               v142 = iconst.i32 0
;; @0062                               store notrap aligned region20 v142, v141  ; v142 = 0
;; @0062                               jump block4
;;
;;                                 block10:
;; @0062                               v98 = ireduce.i32 v58
;; @0062                               br_table v98, block11, [block12]
;;
;;                                 block6:
;; @0062                               v108 = load.i64 notrap aligned region18 v23
;; @0062                               store notrap aligned region1 v108, v22+16
;; @0062                               v109 = load.i64 notrap aligned region6 v23+8
;; @0062                               store notrap aligned region13 v109, v22+64
;; @0062                               v110 = load.i64 notrap aligned region16 v23+16
;; @0062                               store notrap aligned region14 v110, v22+56
;; @0062                               v111 = load.i64 notrap aligned region17 v23+24
;; @0062                               store notrap aligned region15 v111, v22+72
;; @0062                               v112 = iconst.i32 4
;; @0062                               store notrap aligned region12 v112, v60+32  ; v112 = 4
;; @0062                               v113 = iconst.i64 136
;; @0062                               v114 = iadd.i64 v60, v113  ; v113 = 136
;; @0062                               v115 = load.i64 notrap aligned region20 v114+8
;; @0058                               v134 = iconst.i32 0
;; @0062                               store notrap aligned region20 v134, v114  ; v134 = 0
;; @0062                               store notrap aligned region19 v134, v114+4  ; v134 = 0
;; @0062                               v135 = iconst.i64 0
;; @0062                               store notrap aligned region20 v135, v114+8  ; v135 = 0
;; @0068                               return
;;
;;                                 block4:
;; @0062                               v100 = iconcat.i64 v60, v99
;; @006d                               jump block2(v100)
;; }
