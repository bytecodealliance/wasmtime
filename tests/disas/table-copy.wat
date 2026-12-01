;;! target = "x86_64"

(module $n
  (table $t (import "m" "t") 6 funcref)

  (func $i (param i32 i32 i32 i32 i32 i32) (result i32) (local.get 3))
  (func $j (param i32 i32 i32 i32 i32 i32) (result i32) (local.get 4))
  (func $k (param i32 i32 i32 i32 i32 i32) (result i32) (local.get 5))

  (table $u (export "u") funcref (elem $i $j $k $i $j $k))

  (func (export "copy_to_t_from_u") (param i32 i32 i32 i32) (result i32)
    local.get 0
    local.get 1
    local.get 2
    local.get 3
    table.copy $t $u)

  (func (export "copy_to_u_from_t") (param i32 i32 i32 i32) (result i32)
    local.get 0
    local.get 1
    local.get 2
    local.get 3
    table.copy $u $t))

;; function u0:0(i64 vmctx, i64, i32, i32, i32, i32, i32, i32) -> i32 tail {
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32, v5: i32, v6: i32, v7: i32):
;; @007b                               jump block1
;;
;;                                 block1:
;; @007b                               return v5
;; }
;;
;; function u0:1(i64 vmctx, i64, i32, i32, i32, i32, i32, i32) -> i32 tail {
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32, v5: i32, v6: i32, v7: i32):
;; @0080                               jump block1
;;
;;                                 block1:
;; @0080                               return v6
;; }
;;
;; function u0:2(i64 vmctx, i64, i32, i32, i32, i32, i32, i32) -> i32 tail {
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32, v5: i32, v6: i32, v7: i32):
;; @0085                               jump block1
;;
;;                                 block1:
;; @0085                               return v7
;; }
;;
;; function u0:3(i64 vmctx, i64, i32, i32, i32, i32) -> i32 tail {
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     region2 = 1342177280 "VMTableImport+0x0"
;;     region3 = 671088640 "VMTableDefinition+0x0"
;;     region4 = 671088648 "VMTableDefinition+0x8"
;;     region5 = 268435456 "PublicTable"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     sig0 = (i64 vmctx, i32, i64) -> i64 tail
;;     fn0 = colocated u805306368:7 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32, v5: i32):
;; @0090                               v6 = load.i64 notrap aligned readonly can_move region2 v0+48
;; @0090                               v7 = load.i64 notrap aligned region4 v6+8
;; @0090                               v8 = ireduce.i32 v7
;; @0090                               v9 = uextend.i64 v8
;; @0090                               v10 = uextend.i64 v3
;; @0090                               v11 = uextend.i64 v5
;; @0090                               v12 = iconst.i64 1
;; @0090                               v13 = imul v11, v12  ; v12 = 1
;; @0090                               v14 = iadd v10, v13
;; @0090                               v15 = icmp ugt v14, v9
;; @0090                               trapnz v15, user6
;; @0090                               v16 = load.i64 notrap aligned readonly can_move region2 v0+48
;; @0090                               v17 = load.i64 notrap aligned region3 v16
;; @0090                               v18 = uextend.i64 v3
;; @0090                               v19 = iconst.i64 8
;; @0090                               v20 = imul v18, v19  ; v19 = 8
;; @0090                               v21 = iadd v17, v20
;; @0090                               v22 = iconst.i64 0
;; @0090                               v23 = select_spectre_guard v15, v22, v21  ; v22 = 0
;; @0090                               v24 = iconst.i32 6
;; @0090                               v25 = uextend.i64 v24  ; v24 = 6
;; @0090                               v26 = uextend.i64 v4
;; @0090                               v27 = uextend.i64 v5
;; @0090                               v28 = iconst.i64 1
;; @0090                               v29 = imul v27, v28  ; v28 = 1
;; @0090                               v30 = iadd v26, v29
;; @0090                               v31 = icmp ugt v30, v25
;; @0090                               trapnz v31, user6
;; @0090                               v32 = load.i64 notrap aligned readonly can_move region3 v0+72
;; @0090                               v33 = uextend.i64 v4
;; @0090                               v34 = iconst.i64 8
;; @0090                               v35 = imul v33, v34  ; v34 = 8
;; @0090                               v36 = iadd v32, v35
;; @0090                               v37 = iconst.i64 0
;; @0090                               v38 = select_spectre_guard v31, v37, v36  ; v37 = 0
;; @0090                               v39 = uextend.i64 v5
;; @0090                               v40 = iconst.i64 0
;; @0090                               v41 = select_spectre_guard v15, v40, v39  ; v40 = 0
;; @0090                               v42 = iconst.i64 0
;; @0090                               v43 = select_spectre_guard v31, v42, v41  ; v42 = 0
;; @0090                               v44 = iconst.i64 8
;; @0090                               v45 = imul v43, v44  ; v44 = 8
;; @0090                               v46 = iconst.i64 8
;; @0090                               v47 = imul v43, v46  ; v46 = 8
;; @0090                               brif v43, block2, block5
;;
;;                                 block2:
;; @0090                               v48 = icmp.i64 ult v23, v38
;; @0090                               v49 = iconst.i64 8
;; @0090                               v50 = imul.i64 v43, v49  ; v49 = 8
;; @0090                               v51 = iconst.i64 8
;; @0090                               v52 = imul.i64 v43, v51  ; v51 = 8
;; @0090                               v53 = iadd.i64 v23, v50
;; @0090                               v54 = iadd.i64 v38, v52
;; @0090                               v55 = ireduce.i32 v43
;; @0090                               v56 = iadd.i32 v4, v55
;; @0090                               brif v48, block3(v23, v38, v4), block4(v53, v54, v56)
;;
;;                                 block3(v57: i64, v58: i64, v59: i32):
;; @0090                               v60 = iconst.i32 6
;; @0090                               v61 = icmp uge v59, v60  ; v60 = 6
;; @0090                               v62 = uextend.i64 v59
;; @0090                               v63 = load.i64 notrap aligned readonly can_move region3 v0+72
;; @0090                               v64 = iconst.i64 3
;; @0090                               v65 = ishl v62, v64  ; v64 = 3
;; @0090                               v66 = iadd v63, v65
;; @0090                               v67 = iconst.i64 0
;; @0090                               v68 = select_spectre_guard v61, v67, v66  ; v67 = 0
;; @0090                               v69 = load.i64 user6 aligned region5 v68
;; @0090                               v70 = iconst.i64 -2
;; @0090                               v71 = band v69, v70  ; v70 = -2
;; @0090                               brif v69, block7(v71), block6
;;
;;                                 block4(v85: i64, v86: i64, v87: i32):
;; @0090                               v88 = iconst.i64 8
;; @0090                               v89 = isub v85, v88  ; v88 = 8
;; @0090                               v90 = iconst.i64 8
;; @0090                               v91 = isub v86, v90  ; v90 = 8
;; @0090                               v92 = iconst.i32 1
;; @0090                               v93 = isub v87, v92  ; v92 = 1
;; @0090                               v94 = iconst.i32 6
;; @0090                               v95 = icmp uge v93, v94  ; v94 = 6
;; @0090                               v96 = uextend.i64 v93
;; @0090                               v97 = load.i64 notrap aligned readonly can_move region3 v0+72
;; @0090                               v98 = iconst.i64 3
;; @0090                               v99 = ishl v96, v98  ; v98 = 3
;; @0090                               v100 = iadd v97, v99
;; @0090                               v101 = iconst.i64 0
;; @0090                               v102 = select_spectre_guard v95, v101, v100  ; v101 = 0
;; @0090                               v103 = load.i64 user6 aligned region5 v102
;; @0090                               v104 = iconst.i64 -2
;; @0090                               v105 = band v103, v104  ; v104 = -2
;; @0090                               brif v103, block9(v105), block8
;;
;;                                 block5:
;; @0094                               jump block1
;;
;;                                 block6 cold:
;; @0090                               v73 = iconst.i32 1
;; @0090                               v74 = uextend.i64 v59
;; @0090                               v75 = call fn0(v0, v73, v74)  ; v73 = 1
;; @0090                               jump block7(v75)
;;
;;                                 block7(v72: i64):
;; @0090                               v76 = iconst.i64 1
;; @0090                               v77 = bor v72, v76  ; v76 = 1
;; @0090                               store notrap aligned region5 v77, v57
;; @0090                               v78 = iconst.i64 8
;; @0090                               v79 = iadd.i64 v57, v78  ; v78 = 8
;; @0090                               v80 = iconst.i64 8
;; @0090                               v81 = iadd.i64 v58, v80  ; v80 = 8
;; @0090                               v82 = iconst.i32 1
;; @0090                               v83 = iadd.i32 v59, v82  ; v82 = 1
;; @0090                               v84 = icmp eq v81, v54
;; @0090                               brif v84, block5, block3(v79, v81, v83)
;;
;;                                 block8 cold:
;; @0090                               v107 = iconst.i32 1
;; @0090                               v108 = uextend.i64 v93
;; @0090                               v109 = call fn0(v0, v107, v108)  ; v107 = 1
;; @0090                               jump block9(v109)
;;
;;                                 block9(v106: i64):
;; @0090                               v110 = iconst.i64 1
;; @0090                               v111 = bor v106, v110  ; v110 = 1
;; @0090                               store notrap aligned region5 v111, v89
;; @0090                               v112 = icmp.i64 eq v91, v38
;; @0090                               brif v112, block5, block4(v89, v91, v93)
;;
;;                                 block1:
;; @0094                               return v2
;; }
;;
;; function u0:4(i64 vmctx, i64, i32, i32, i32, i32) -> i32 tail {
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     region2 = 671088640 "VMTableDefinition+0x0"
;;     region3 = 1342177280 "VMTableImport+0x0"
;;     region4 = 671088648 "VMTableDefinition+0x8"
;;     region5 = 268435456 "PublicTable"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     sig0 = (i64 vmctx, i32, i64) -> i64 tail
;;     fn0 = colocated u805306368:7 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32, v5: i32):
;; @009f                               v6 = iconst.i32 6
;; @009f                               v7 = uextend.i64 v6  ; v6 = 6
;; @009f                               v8 = uextend.i64 v3
;; @009f                               v9 = uextend.i64 v5
;; @009f                               v10 = iconst.i64 1
;; @009f                               v11 = imul v9, v10  ; v10 = 1
;; @009f                               v12 = iadd v8, v11
;; @009f                               v13 = icmp ugt v12, v7
;; @009f                               trapnz v13, user6
;; @009f                               v14 = load.i64 notrap aligned readonly can_move region2 v0+72
;; @009f                               v15 = uextend.i64 v3
;; @009f                               v16 = iconst.i64 8
;; @009f                               v17 = imul v15, v16  ; v16 = 8
;; @009f                               v18 = iadd v14, v17
;; @009f                               v19 = iconst.i64 0
;; @009f                               v20 = select_spectre_guard v13, v19, v18  ; v19 = 0
;; @009f                               v21 = load.i64 notrap aligned readonly can_move region3 v0+48
;; @009f                               v22 = load.i64 notrap aligned region4 v21+8
;; @009f                               v23 = ireduce.i32 v22
;; @009f                               v24 = uextend.i64 v23
;; @009f                               v25 = uextend.i64 v4
;; @009f                               v26 = uextend.i64 v5
;; @009f                               v27 = iconst.i64 1
;; @009f                               v28 = imul v26, v27  ; v27 = 1
;; @009f                               v29 = iadd v25, v28
;; @009f                               v30 = icmp ugt v29, v24
;; @009f                               trapnz v30, user6
;; @009f                               v31 = load.i64 notrap aligned readonly can_move region3 v0+48
;; @009f                               v32 = load.i64 notrap aligned region2 v31
;; @009f                               v33 = uextend.i64 v4
;; @009f                               v34 = iconst.i64 8
;; @009f                               v35 = imul v33, v34  ; v34 = 8
;; @009f                               v36 = iadd v32, v35
;; @009f                               v37 = iconst.i64 0
;; @009f                               v38 = select_spectre_guard v30, v37, v36  ; v37 = 0
;; @009f                               v39 = uextend.i64 v5
;; @009f                               v40 = iconst.i64 0
;; @009f                               v41 = select_spectre_guard v13, v40, v39  ; v40 = 0
;; @009f                               v42 = iconst.i64 0
;; @009f                               v43 = select_spectre_guard v30, v42, v41  ; v42 = 0
;; @009f                               v44 = iconst.i64 8
;; @009f                               v45 = imul v43, v44  ; v44 = 8
;; @009f                               v46 = iconst.i64 8
;; @009f                               v47 = imul v43, v46  ; v46 = 8
;; @009f                               brif v43, block2, block5
;;
;;                                 block2:
;; @009f                               v48 = icmp.i64 ult v20, v38
;; @009f                               v49 = iconst.i64 8
;; @009f                               v50 = imul.i64 v43, v49  ; v49 = 8
;; @009f                               v51 = iconst.i64 8
;; @009f                               v52 = imul.i64 v43, v51  ; v51 = 8
;; @009f                               v53 = iadd.i64 v20, v50
;; @009f                               v54 = iadd.i64 v38, v52
;; @009f                               v55 = ireduce.i32 v43
;; @009f                               v56 = iadd.i32 v4, v55
;; @009f                               brif v48, block3(v20, v38, v4), block4(v53, v54, v56)
;;
;;                                 block3(v57: i64, v58: i64, v59: i32):
;; @009f                               v60 = load.i64 notrap aligned readonly can_move region3 v0+48
;; @009f                               v61 = load.i64 notrap aligned region4 v60+8
;; @009f                               v62 = ireduce.i32 v61
;; @009f                               v63 = icmp uge v59, v62
;; @009f                               v64 = uextend.i64 v59
;; @009f                               v65 = load.i64 notrap aligned readonly can_move region3 v0+48
;; @009f                               v66 = load.i64 notrap aligned region2 v65
;; @009f                               v67 = iconst.i64 3
;; @009f                               v68 = ishl v64, v67  ; v67 = 3
;; @009f                               v69 = iadd v66, v68
;; @009f                               v70 = iconst.i64 0
;; @009f                               v71 = select_spectre_guard v63, v70, v69  ; v70 = 0
;; @009f                               v72 = load.i64 user6 aligned region5 v71
;; @009f                               v73 = iconst.i64 -2
;; @009f                               v74 = band v72, v73  ; v73 = -2
;; @009f                               brif v72, block7(v74), block6
;;
;;                                 block4(v88: i64, v89: i64, v90: i32):
;; @009f                               v91 = iconst.i64 8
;; @009f                               v92 = isub v88, v91  ; v91 = 8
;; @009f                               v93 = iconst.i64 8
;; @009f                               v94 = isub v89, v93  ; v93 = 8
;; @009f                               v95 = iconst.i32 1
;; @009f                               v96 = isub v90, v95  ; v95 = 1
;; @009f                               v97 = load.i64 notrap aligned readonly can_move region3 v0+48
;; @009f                               v98 = load.i64 notrap aligned region4 v97+8
;; @009f                               v99 = ireduce.i32 v98
;; @009f                               v100 = icmp uge v96, v99
;; @009f                               v101 = uextend.i64 v96
;; @009f                               v102 = load.i64 notrap aligned readonly can_move region3 v0+48
;; @009f                               v103 = load.i64 notrap aligned region2 v102
;; @009f                               v104 = iconst.i64 3
;; @009f                               v105 = ishl v101, v104  ; v104 = 3
;; @009f                               v106 = iadd v103, v105
;; @009f                               v107 = iconst.i64 0
;; @009f                               v108 = select_spectre_guard v100, v107, v106  ; v107 = 0
;; @009f                               v109 = load.i64 user6 aligned region5 v108
;; @009f                               v110 = iconst.i64 -2
;; @009f                               v111 = band v109, v110  ; v110 = -2
;; @009f                               brif v109, block9(v111), block8
;;
;;                                 block5:
;; @00a3                               jump block1
;;
;;                                 block6 cold:
;; @009f                               v76 = iconst.i32 0
;; @009f                               v77 = uextend.i64 v59
;; @009f                               v78 = call fn0(v0, v76, v77)  ; v76 = 0
;; @009f                               jump block7(v78)
;;
;;                                 block7(v75: i64):
;; @009f                               v79 = iconst.i64 1
;; @009f                               v80 = bor v75, v79  ; v79 = 1
;; @009f                               store notrap aligned region5 v80, v57
;; @009f                               v81 = iconst.i64 8
;; @009f                               v82 = iadd.i64 v57, v81  ; v81 = 8
;; @009f                               v83 = iconst.i64 8
;; @009f                               v84 = iadd.i64 v58, v83  ; v83 = 8
;; @009f                               v85 = iconst.i32 1
;; @009f                               v86 = iadd.i32 v59, v85  ; v85 = 1
;; @009f                               v87 = icmp eq v84, v54
;; @009f                               brif v87, block5, block3(v82, v84, v86)
;;
;;                                 block8 cold:
;; @009f                               v113 = iconst.i32 0
;; @009f                               v114 = uextend.i64 v96
;; @009f                               v115 = call fn0(v0, v113, v114)  ; v113 = 0
;; @009f                               jump block9(v115)
;;
;;                                 block9(v112: i64):
;; @009f                               v116 = iconst.i64 1
;; @009f                               v117 = bor v112, v116  ; v116 = 1
;; @009f                               store notrap aligned region5 v117, v92
;; @009f                               v118 = icmp.i64 eq v94, v38
;; @009f                               brif v118, block5, block4(v92, v94, v96)
;;
;;                                 block1:
;; @00a3                               return v2
;; }
