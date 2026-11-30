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
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     region2 = 67108864 "VMStoreContext+0x0"
;;     region3 = 469762048 "DefinedGlobal(StaticModuleIndex(0), DefinedGlobalIndex(0))"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     sig0 = (i64 vmctx) -> i8 tail
;;     fn0 = colocated u805306368:12 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: f64, v3: i32):
;; @0031                               v4 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0031                               v5 = load.i64 notrap aligned region2 v4
;; @0031                               v6 = iconst.i64 1
;; @0031                               v7 = iadd v5, v6  ; v6 = 1
;; @0031                               v8 = iconst.i64 0
;; @0031                               v9 = icmp sge v7, v8  ; v8 = 0
;; @0031                               brif v9, block2, block3(v7)
;;
;;                                 block2:
;;                                     v75 = iadd.i64 v5, v6  ; v6 = 1
;; @0031                               store notrap aligned region2 v75, v4
;; @0031                               v11 = call fn0(v0)
;; @0031                               v13 = load.i64 notrap aligned region2 v4
;; @0031                               jump block3(v13)
;;
;;                                 block3(v56: i64):
;; @0032                               jump block4(v56, v2)
;;
;;                                 block4(v15: i64, v22: f64):
;;                                     v76 = iconst.i64 0
;;                                     v77 = icmp sge v15, v76  ; v76 = 0
;; @0032                               brif v77, block6, block7(v15)
;;
;;                                 block6:
;; @0032                               store.i64 notrap aligned region2 v15, v4
;; @0032                               v18 = call fn0(v0)
;; @0032                               v20 = load.i64 notrap aligned region2 v4
;; @0032                               jump block7(v20)
;;
;;                                 block7(v25: i64):
;; @0042                               v26 = iconst.i64 4
;; @0042                               v27 = iadd v25, v26  ; v26 = 4
;; @0042                               jump block8(v27)
;;
;;                                 block8(v29: i64):
;;                                     v78 = iconst.i64 0
;;                                     v79 = icmp sge v29, v78  ; v78 = 0
;; @0042                               brif v79, block10, block11(v29)
;;
;;                                 block10:
;; @0042                               store.i64 notrap aligned region2 v29, v4
;; @0042                               v32 = call fn0(v0)
;; @0042                               v34 = load.i64 notrap aligned region2 v4
;; @0042                               jump block11(v34)
;;
;;                                 block11(v37: i64):
;; @0046                               v38 = iconst.i64 2
;; @0046                               v39 = iadd v37, v38  ; v38 = 2
;; @0046                               brif.i32 v3, block12, block13(v39)
;;
;;                                 block12:
;; @0036                               v23 = f64const 0x1.0000000000000p0
;; @003f                               v24 = fadd.f64 v22, v23  ; v23 = 0x1.0000000000000p0
;; @004a                               v42 = sqrt v24
;; @004b                               v43 = sqrt v42
;; @004c                               v44 = sqrt v43
;; @004d                               store notrap aligned region3 v44, v0+48
;;                                     v60 = iconst.i64 7
;;                                     v65 = iadd.i64 v37, v60  ; v60 = 7
;; @004f                               jump block13(v65)
;;
;;                                 block13(v48: i64):
;;                                     v80 = iconst.i64 2
;;                                     v81 = iadd v48, v80  ; v80 = 2
;; @0052                               brif.i32 v3, block8(v81), block14
;;
;;                                 block14:
;; @0054                               jump block9
;;
;;                                 block9:
;;                                     v68 = iconst.i64 3
;;                                     v73 = iadd.i64 v48, v68  ; v68 = 3
;;                                     v82 = f64const 0x1.0000000000000p0
;;                                     v83 = fadd.f64 v22, v82  ; v82 = 0x1.0000000000000p0
;; @0055                               jump block4(v73, v83)
;; }
