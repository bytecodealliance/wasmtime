;;! target = "x86_64"
;;! test = "optimize"

(module
  (tag $t)
  (func $f)
  (func $a
    (block
      (try_table (catch $t 0) (catch_all 0)
        (call $f))
    )
  )
  (func $b
    (block
      (try_table (catch_all 0) (catch $t 0)
        (call $f))
    )
  )
)
;; function u0:0(i64 vmctx, i64) tail {
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64):
;; @001e                               return
;; }
;;
;; function u0:1(i64 vmctx, i64) tail {
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     sig0 = (i64 vmctx, i64) tail
;;     fn0 = colocated u0:0 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64):
;; @0023                               jump block3
;;
;;                                 block5(v2: i64):
;; @0023                               return
;;
;;                                 block6(v4: i64):
;; @0023                               return
;;
;;                                 block3:
;; @002b                               try_call fn0(v0, v0), sig0, block7, [ context v0, tag0: block6(exn0), default: block5(exn0) ]
;;
;;                                 block7:
;; @002d                               return
;; }
;;
;; function u0:2(i64 vmctx, i64) tail {
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     sig0 = (i64 vmctx, i64) tail
;;     fn0 = colocated u0:0 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64):
;; @0034                               jump block3
;;
;;                                 block6(v4: i64):
;; @0034                               return
;;
;;                                 block3:
;; @003c                               try_call fn0(v0, v0), sig0, block7, [ context v0, default: block6(exn0) ]
;;
;;                                 block7:
;; @003e                               return
;; }
