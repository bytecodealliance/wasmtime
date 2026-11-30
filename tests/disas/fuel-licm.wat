;;! target = 'x86_64'
;;! test = 'optimize'
;;! flags = '-Wfuel=100'

;; When fuel is enabled, LICM is disabled: the `f64.sqrt` chain in the untaken
;; `then` arm must stay in that arm (where its fuel is charged) rather than
;; being hoisted into the inner loop's preheader, where it would execute on
;; every entry to the inner loop without consuming any fuel.

(module
  (global $g (mut f64) (f64.const 0))
  (func (export "spin") (param $v f64) (param $never i32)
    (loop $forever
      (local.set $v (f64.add (local.get $v) (f64.const 1)))
      (loop $inner
        (if (local.get $never)
          (then
            local.get $v
            f64.sqrt
            f64.sqrt
            f64.sqrt
            global.set $g))
        (br_if $inner (local.get $never)))
      (br $forever))))
;; function u0:0(i64 vmctx, i64, f64, i32) tail {
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly gv0+8
;;     gv2 = load.i64 notrap aligned gv1+16
;;     gv3 = vmctx
;;     gv4 = load.i64 notrap aligned readonly can_move gv3+8
;;     sig0 = (i64 vmctx) -> i8 tail
;;     fn0 = colocated u1:15 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: f64, v3: i32):
;; @0031                               v4 = load.i64 notrap aligned readonly can_move v0+8
;; @0031                               v5 = load.i64 notrap aligned v4
;;                                     v68 = iconst.i64 1
;; @0031                               v6 = iadd v5, v68  ; v68 = 1
;; @0031                               v7 = iconst.i64 0
;; @0031                               v8 = icmp sge v6, v7  ; v7 = 0
;; @0031                               brif v8, block2, block3(v6)
;;
;;                                 block2:
;;                                     v88 = iadd.i64 v5, v68  ; v68 = 1
;; @0031                               store notrap aligned v88, v4
;; @0031                               v11 = call fn0(v0)
;; @0031                               v13 = load.i64 notrap aligned v4
;; @0031                               jump block3(v13)
;;
;;                                 block3(v54: i64):
;; @0032                               jump block4(v54, v2)
;;
;;                                 block4(v15: i64, v23: f64):
;;                                     v89 = iconst.i64 0
;;                                     v90 = icmp sge v15, v89  ; v89 = 0
;; @0032                               brif v90, block6, block7(v15)
;;
;;                                 block6:
;; @0032                               store.i64 notrap aligned v15, v4
;; @0032                               v19 = call fn0(v0)
;; @0032                               v21 = load.i64 notrap aligned v4
;; @0032                               jump block7(v21)
;;
;;                                 block7(v26: i64):
;;                                     v63 = iconst.i64 4
;; @0042                               v27 = iadd v26, v63  ; v63 = 4
;; @0042                               jump block8(v27)
;;
;;                                 block8(v29: i64):
;;                                     v91 = iconst.i64 0
;;                                     v92 = icmp sge v29, v91  ; v91 = 0
;; @0042                               brif v92, block10, block11(v29)
;;
;;                                 block10:
;; @0042                               store.i64 notrap aligned v29, v4
;; @0042                               v33 = call fn0(v0)
;; @0042                               v35 = load.i64 notrap aligned v4
;; @0042                               jump block11(v35)
;;
;;                                 block11(v38: i64):
;;                                     v60 = iconst.i64 2
;; @0046                               v39 = iadd v38, v60  ; v60 = 2
;; @0046                               brif.i32 v3, block12, block13(v39)
;;
;;                                 block12:
;; @0036                               v24 = f64const 0x1.0000000000000p0
;; @003f                               v25 = fadd.f64 v23, v24  ; v24 = 0x1.0000000000000p0
;; @004a                               v42 = sqrt v25
;; @004b                               v43 = sqrt v42
;; @004c                               v44 = sqrt v43
;; @004d                               store notrap aligned table v44, v0+48
;;                                     v80 = iconst.i64 7
;;                                     v86 = iadd.i64 v38, v80  ; v80 = 7
;; @004f                               jump block13(v86)
;;
;;                                 block13(v48: i64):
;;                                     v93 = iconst.i64 2
;;                                     v94 = iadd v48, v93  ; v93 = 2
;; @0052                               brif.i32 v3, block8(v94), block14
;;
;;                                 block14:
;; @0054                               jump block9
;;
;;                                 block9:
;;                                     v71 = iconst.i64 3
;;                                     v77 = iadd.i64 v48, v71  ; v71 = 3
;;                                     v95 = f64const 0x1.0000000000000p0
;;                                     v96 = fadd.f64 v23, v95  ; v95 = 0x1.0000000000000p0
;; @0055                               jump block4(v77, v96)
;; }
