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
;; @0043                               v5 = func_addr.i64 fn1
;; @0043                               store notrap aligned region4 v5, v0+88
;; @0043                               v4 = func_addr.i64 fn0
;; @0043                               store notrap aligned region5 v4, v0+96
;; @0043                               store notrap aligned region6 v0, v0+112
;; @0043                               v6 = load.i64 notrap aligned readonly can_move region2 v0+40
;; @0043                               v7 = load.i32 notrap aligned readonly can_move region3 v6
;; @0043                               store notrap aligned region7 v7, v0+104
;; @0043                               v8 = iconst.i64 88
;; @0043                               v9 = iadd v0, v8  ; v8 = 88
;; @0045                               trapz v9, user16
;; @0045                               v10 = iconst.i32 0
;; @0045                               v13 = call fn2(v0, v9, v10, v10, v10)  ; v10 = 0, v10 = 0, v10 = 0
;; @0045                               v14 = load.i64 notrap aligned region8 v13+104
;; @004e                               jump block3
;;
;;                                 block3:
;; @0045                               v15 = iconcat.i64 v13, v14
;; @004e                               v16, v17 = isplit v15
;; @004e                               trapz v16, user16
;; @004e                               v18 = load.i64 notrap aligned region8 v16+104
;; @004e                               v19 = icmp eq v18, v17
;; @004e                               trapz v19, user23
;; @004e                               v20 = iconst.i64 1
;; @004e                               v21 = iadd v18, v20  ; v20 = 1
;; @004e                               store notrap aligned region8 v21, v16+104
;; @004e                               v22 = load.i64 notrap aligned region9 v16+96
;; @004e                               v23 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @004e                               v24 = load.i64 notrap aligned region10 v23+80
;; @004e                               store notrap aligned region11 v24, v22+88
;; @0040                               v2 = iconst.i64 0
;; @004e                               store notrap aligned region9 v2, v16+96  ; v2 = 0
;; @004e                               store notrap aligned region10 v16, v23+80
;; @004e                               v27 = iconst.i32 1
;; @004e                               store notrap aligned region12 v27, v16+32  ; v27 = 1
;; @004e                               v28 = iconst.i32 2
;; @004e                               store notrap aligned region12 v28, v24+32  ; v28 = 2
;; @004e                               v32 = load.i64 notrap aligned region13 v23+64
;; @004e                               v33 = load.i64 notrap aligned region14 v23+56
;; @004e                               v34 = load.i64 notrap aligned region15 v23+72
;; @004e                               store notrap aligned region6 v32, v24+8
;; @004e                               store notrap aligned region16 v33, v24+16
;; @004e                               store notrap aligned region17 v34, v24+24
;; @004e                               v35 = load.i64 notrap aligned region1 v23+16
;; @004e                               store notrap aligned region18 v35, v24
;; @004e                               v38 = load.i64 notrap aligned region18 v16
;; @004e                               store notrap aligned region1 v38, v23+16
;; @004e                               v39 = load.i64 notrap aligned region6 v16+8
;; @004e                               store notrap aligned region13 v39, v23+64
;; @004e                               v40 = load.i64 notrap aligned region16 v16+16
;; @004e                               store notrap aligned region14 v40, v23+56
;; @004e                               v41 = load.i64 notrap aligned region17 v16+24
;; @004e                               store notrap aligned region15 v41, v23+72
;; @004e                               v42 = iconst.i64 40
;; @004e                               v43 = iadd v24, v42  ; v42 = 40
;; @004e                               store notrap aligned region19 v27, v43+4  ; v27 = 1
;; @004e                               v45 = stack_addr.i64 ss0
;; @004e                               store notrap aligned region20 v45, v43+8
;; @004e                               v46 = iconst.i64 48
;; @004e                               v47 = iadd.i64 v0, v46  ; v46 = 48
;; @004e                               store notrap aligned region21 v47, v45
;; @004e                               store notrap aligned region20 v27, v43  ; v27 = 1
;; @004e                               store notrap aligned region22 v27, v24+56  ; v27 = 1
;; @004e                               v54 = iconst.i64 112
;; @004e                               v55 = iadd v22, v54  ; v54 = 112
;; @004e                               v56 = load.i64 notrap aligned region23 v55
;; @004e                               v57 = iconst.i64 -24
;; @004e                               v58 = iadd v56, v57  ; v57 = -24
;;                                     v124 = iconst.i64 0x0001_0000_0000
;; @004e                               v59 = stack_switch v58, v58, v124  ; v124 = 0x0001_0000_0000
;; @004e                               v61 = load.i64 notrap aligned region10 v23+80
;; @004e                               store notrap aligned region10 v24, v23+80
;; @004e                               store notrap aligned region12 v27, v24+32  ; v27 = 1
;; @0045                               v125 = iconst.i32 0
;; @004e                               store notrap aligned region20 v125, v43  ; v125 = 0
;; @004e                               store notrap aligned region19 v125, v43+4  ; v125 = 0
;; @004e                               store notrap aligned region20 v2, v43+8  ; v2 = 0
;; @004e                               store notrap aligned region22 v2, v24+56  ; v2 = 0
;; @004e                               brif v59, block7, block4
;;
;;                                 block7:
;; @004e                               v52 = iconst.i64 32
;; @004e                               v68 = ushr.i64 v59, v52  ; v52 = 32
;; @004e                               v69 = iconst.i64 4
;; @004e                               v70 = icmp eq v68, v69  ; v69 = 4
;; @004e                               brif v70, block6, block5
;;
;;                                 block6 cold:
;; @004e                               v71 = iconst.i32 5
;; @004e                               store notrap aligned region12 v71, v61+32  ; v71 = 5
;; @004e                               v74 = load.i64 notrap aligned region18 v24
;; @004e                               store notrap aligned region1 v74, v23+16
;; @004e                               v75 = load.i64 notrap aligned region6 v24+8
;; @004e                               store notrap aligned region13 v75, v23+64
;; @004e                               v76 = load.i64 notrap aligned region16 v24+16
;; @004e                               store notrap aligned region14 v76, v23+56
;; @004e                               v77 = load.i64 notrap aligned region17 v24+24
;; @004e                               store notrap aligned region15 v77, v23+72
;; @0045                               v130 = iconst.i32 0
;; @004e                               v131 = iconst.i64 136
;; @004e                               v132 = iadd.i64 v61, v131  ; v131 = 136
;; @004e                               store notrap aligned region20 v130, v132  ; v130 = 0
;; @004e                               store notrap aligned region19 v130, v132+4  ; v130 = 0
;; @0040                               v133 = iconst.i64 0
;; @004e                               store notrap aligned region20 v133, v132+8  ; v133 = 0
;; @004e                               v134 = iconst.i64 160
;; @004e                               v135 = iadd.i64 v61, v134  ; v134 = 160
;; @004e                               store notrap aligned region20 v130, v135  ; v130 = 0
;; @004e                               store notrap aligned region19 v130, v135+4  ; v130 = 0
;; @004e                               store notrap aligned region20 v133, v135+8  ; v133 = 0
;; @004e                               call fn3(v0)
;; @004e                               trap user12
;;
;;                                 block5:
;; @004e                               v90 = load.i64 notrap aligned region13 v23+64
;; @004e                               v91 = load.i64 notrap aligned region14 v23+56
;; @004e                               v92 = load.i64 notrap aligned region15 v23+72
;; @004e                               store notrap aligned region6 v90, v61+8
;; @004e                               store notrap aligned region16 v91, v61+16
;; @004e                               store notrap aligned region17 v92, v61+24
;; @004e                               v95 = load.i64 notrap aligned region18 v24
;; @004e                               store notrap aligned region1 v95, v23+16
;; @004e                               v96 = load.i64 notrap aligned region6 v24+8
;; @004e                               store notrap aligned region13 v96, v23+64
;; @004e                               v97 = load.i64 notrap aligned region16 v24+16
;; @004e                               store notrap aligned region14 v97, v23+56
;; @004e                               v98 = load.i64 notrap aligned region17 v24+24
;; @004e                               store notrap aligned region15 v98, v23+72
;; @004e                               v100 = load.i64 notrap aligned region8 v61+104
;; @004e                               jump block8
;;
;;                                 block9 cold:
;; @004e                               trap user12
;;
;;                                 block10:
;; @004e                               v102 = iconst.i64 160
;; @004e                               v103 = iadd.i64 v61, v102  ; v102 = 160
;; @004e                               v104 = load.i64 notrap aligned region20 v103+8
;; @0045                               v129 = iconst.i32 0
;; @004e                               store notrap aligned region20 v129, v103  ; v129 = 0
;; @004e                               v101 = iconcat.i64 v61, v100
;; @004e                               jump block2(v101)
;;
;;                                 block8:
;; @004e                               v99 = ireduce.i32 v59
;; @004e                               br_table v99, block9, [block10]
;;
;;                                 block4:
;; @004e                               v108 = load.i64 notrap aligned region18 v24
;; @004e                               store notrap aligned region1 v108, v23+16
;; @004e                               v109 = load.i64 notrap aligned region6 v24+8
;; @004e                               store notrap aligned region13 v109, v23+64
;; @004e                               v110 = load.i64 notrap aligned region16 v24+16
;; @004e                               store notrap aligned region14 v110, v23+56
;; @004e                               v111 = load.i64 notrap aligned region17 v24+24
;; @004e                               store notrap aligned region15 v111, v23+72
;; @004e                               v112 = iconst.i32 4
;; @004e                               store notrap aligned region12 v112, v61+32  ; v112 = 4
;; @004e                               v113 = iconst.i64 136
;; @004e                               v114 = iadd.i64 v61, v113  ; v113 = 136
;; @004e                               v115 = load.i64 notrap aligned region20 v114+8
;; @0045                               v126 = iconst.i32 0
;; @004e                               store notrap aligned region20 v126, v114  ; v126 = 0
;; @004e                               store notrap aligned region19 v126, v114+4  ; v126 = 0
;; @0040                               v127 = iconst.i64 0
;; @004e                               store notrap aligned region20 v127, v114+8  ; v127 = 0
;;                                     v128 = uextend.i128 v127  ; v127 = 0
;; @0056                               jump block2(v128)
;;
;;                                 block2(v121: i128):
;; @0058                               jump block1
;;
;;                                 block1:
;; @0058                               return
;; }
