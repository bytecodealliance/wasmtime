;;! target = "x86_64"
;;! test = "optimize"
;;! filter = "wasm[0]--function[1]"
;;! flags = ["-Cinlining=y", "-Wexceptions=yes", "-Wgc=yes"]

;; `$thrower` has no handler, so its `throw` is a plain `call`. Once it is
;; inlined into a `try_table`, that call must become a `try_call` to the
;; caller's handler.

(module
  (tag $e (param i32))

  (func $thrower (param i32) (result i32)
    (if (i32.gt_s (local.get 0) (i32.const 10))
      (then (throw $e (local.get 0))))
    (i32.add (local.get 0) (i32.const 1)))

  (func (export "run") (param i32) (result i32)
    (block $h (result i32)
      (try_table (result i32) (catch $e $h)
        (call $thrower (local.get 0))))))
;; function u0:1(i64 vmctx, i64, i32) -> i32 tail {
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 160 ""
;;     region3 = 196 ""
;;     region4 = 200 ""
;;     region5 = 65 ""
;;     region6 = 210 ""
;;     region7 = 115 ""
;;     region8 = 77 ""
;;     region9 = 130 ""
;;     region10 = 116 ""
;;     region11 = 87 ""
;;     region12 = 175 ""
;;     region13 = 229 ""
;;     region14 = 96 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     gv3 = vmctx
;;     gv4 = load.i64 notrap aligned readonly can_move region0 gv3+8
;;     gv5 = load.i64 notrap aligned region1 gv4+16
;;     sig0 = (i64 vmctx, i64, i32) -> i32 tail
;;     sig1 = (i64 vmctx) -> i32 tail
;;     sig2 = (i64 vmctx, i32, i32, i32, i32) -> i32 tail
;;     sig3 = (i64 vmctx, i32) -> i8 tail
;;     fn0 = colocated u0:0 sig0
;;     fn1 = colocated u805306368:43 sig1
;;     fn2 = colocated u805306368:23 sig2
;;     fn3 = colocated u805306368:44 sig3
;;     stack_map_regions = 256..288
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32):
;; @0042                               jump block3
;;
;;                                 block5(v3: i64):
;;                                     v86 = load.i64 notrap aligned readonly can_move region0 v0+8
;;                                     v87 = load.i64 notrap aligned readonly can_move region2 v86+24
;; @0042                               v4 = ireduce.i32 v3
;; @0042                               v5 = uextend.i64 v4
;; @0042                               v8 = iadd v87, v5
;;                                     v88 = iconst.i64 24
;; @0042                               v10 = iadd v8, v88  ; v88 = 24
;; @0042                               v11 = load.i32 user2 little region4 v10
;; @0042                               jump block2(v11)
;;
;;                                 block3:
;; @004a                               jump block7
;;
;;                                 block7:
;;                                     v16 = iconst.i32 10
;;                                     v17 = icmp.i32 sgt v2, v16  ; v16 = 10
;;                                     brif v17, block9, block10
;;
;;                                 block9:
;;                                     try_call fn1(v0), sig1, block14(ret0), [ context v0, tag0: block5(exn0) ]
;;
;;                                 block14(v60: i32):
;;                                     v22 = load.i64 notrap aligned readonly can_move region5 v0+32
;;                                     v23 = load.i32 notrap aligned region6 v22
;;                                     v24 = load.i32 notrap aligned region7 v22+4
;;                                     v30 = uextend.i64 v23
;;                                     v63 = iconst.i64 32
;;                                     v31 = iadd v30, v63  ; v63 = 32
;;                                     v32 = uextend.i64 v24
;;                                     v33 = icmp ule v31, v32
;;                                     brif v33, block11, block12
;;
;;                                 block11:
;;                                     v79 = iconst.i32 32
;;                                     v77 = iadd.i32 v23, v79  ; v79 = 32
;;                                     store notrap aligned region6 v77, v22
;;                                     v80 = iconst.i32 0x0400_0002
;;                                     v81 = load.i64 notrap aligned readonly can_move region0 v0+8
;;                                     v82 = load.i64 notrap aligned readonly can_move region2 v81+24
;;                                     v38 = iadd v82, v30
;;                                     store user2 region8 v80, v38  ; v80 = 0x0400_0002
;;                                     v83 = load.i64 notrap aligned readonly can_move region9 v0+40
;;                                     v84 = load.i32 notrap aligned readonly can_move region10 v83+8
;;                                     store user2 region11 v84, v38+4
;;                                     v85 = iconst.i64 32
;;                                     istore32 user2 region12 v85, v38+8  ; v85 = 32
;;                                     jump block13(v23, v38)
;;
;;                                 block12 cold:
;;                                     v49 = iconst.i32 0x0400_0002
;;                                     v50 = load.i64 notrap aligned readonly can_move region9 v0+40
;;                                     v51 = load.i32 notrap aligned readonly can_move region10 v50+8
;;                                     v21 = iconst.i32 32
;;                                     v52 = iconst.i32 16
;;                                     try_call fn2(v0, v49, v51, v21, v52), sig2, block16(ret0), [ context v0, tag0: block5(exn0) ]  ; v49 = 0x0400_0002, v21 = 32, v52 = 16
;;
;;                                 block16(v62: i32):
;;                                     v54 = load.i64 notrap aligned readonly can_move region0 v0+8
;;                                     v55 = load.i64 notrap aligned readonly can_move region2 v54+24
;;                                     v56 = uextend.i64 v62
;;                                     v57 = iadd v55, v56
;;                                     jump block13(v62, v57)
;;
;;                                 block13(v14: i32, v15: i64):
;;                                     v42 = iconst.i64 24
;;                                     v43 = iadd v15, v42  ; v42 = 24
;;                                     store.i32 user2 little region4 v2, v43
;;                                     v44 = iconst.i64 16
;;                                     v45 = iadd v15, v44  ; v44 = 16
;;                                     store.i32 user2 little region13 v60, v45
;;                                     v20 = iconst.i32 0
;;                                     v46 = iconst.i64 20
;;                                     v47 = iadd v15, v46  ; v46 = 20
;;                                     store user2 little region14 v20, v47  ; v20 = 0
;;                                     try_call fn3(v0, v14), sig3, block15(ret0), [ context v0, tag0: block5(exn0) ]
;;
;;                                 block15(v61: i8):
;;                                     trap user12
;;
;;                                 block10:
;;                                     jump block8
;;
;;                                 block8:
;;                                     jump block6
;;
;;                                 block6:
;; @004c                               jump block4
;;
;;                                 block4:
;;                                     v58 = iconst.i32 1
;;                                     v59 = iadd.i32 v2, v58  ; v58 = 1
;; @004d                               jump block2(v59)
;;
;;                                 block2(v13: i32):
;; @004e                               jump block1
;;
;;                                 block1:
;; @004e                               return v13
;; }
