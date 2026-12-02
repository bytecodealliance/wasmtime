;;! target = "x86_64"
;;! test = "optimize"
;;! flags = ["-Wepoch-interruption=y"]

(module (func (loop (br 0))))

;; function u0:0(i64 vmctx, i64) tail {
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 235 ""
;;     region3 = 6 ""
;;     region4 = 109 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     sig0 = (i64 vmctx) preserve_all
;;     fn0 = colocated u1073741824:12 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64):
;; @0016                               v2 = load.i64 notrap aligned region2 v0+24
;; @0016                               v3 = load.i64 notrap aligned region3 v2
;; @0016                               v4 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0016                               v5 = load.i64 notrap aligned region4 v4+8
;; @0016                               v6 = icmp uge v3, v5
;; @0016                               brif v6, block3, block2(v5)
;;
;;                                 block3 cold:
;; @0016                               call fn0(v0)
;; @0016                               v8 = load.i64 notrap aligned region4 v4+8
;; @0016                               jump block2(v8)
;;
;;                                 block2(v20: i64):
;; @0017                               jump block4(v20)
;;
;;                                 block4(v11: i64):
;; @0017                               v10 = load.i64 notrap aligned region3 v2
;; @0017                               v12 = icmp uge v10, v11
;; @0017                               brif v12, block7, block6(v11)
;;
;;                                 block7 cold:
;; @0017                               v14 = load.i64 notrap aligned region4 v4+8
;; @0017                               v15 = icmp.i64 uge v10, v14
;; @0017                               brif v15, block8, block6(v14)
;;
;;                                 block8 cold:
;; @0017                               call fn0(v0)
;; @0017                               v17 = load.i64 notrap aligned region4 v4+8
;; @0017                               jump block6(v17)
;;
;;                                 block6(v21: i64):
;; @0019                               jump block4(v21)
;; }
