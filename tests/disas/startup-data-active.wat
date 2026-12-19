;;! target = 'x86_64'
;;! test = 'optimize'
;;! filter = 'module_start'
;;! flags = '-Wgc -Wfunction-references'

(module
  (memory 1)

  (data (i32.const 1) "hi")
)
;; function u2415919104:1(i64 vmctx, i64, i64, i64) -> i8 system_v {
;;     region0 = 123 ""
;;     region1 = 243 ""
;;     region2 = 72 ""
;;     region3 = 231 ""
;;     region4 = 67 ""
;;     region5 = 68 ""
;;     sig0 = (i64 vmctx, i64) tail
;;     fn0 = colocated u2415919104:0 sig0
;;     stack_map_regions = 256..288
;;
;; block0(v0: i64, v1: i64, v2: i64, v3: i64):
;;     jump block1
;;
;; block1:
;;     v7 = get_frame_pointer.i64 
;;     v6 = load.i64 notrap aligned readonly can_move region0 v0+8
;;     store notrap aligned region1 v7, v6+64
;;     v8 = get_stack_pointer.i64 
;;     store notrap aligned region2 v8, v6+56
;;     v9 = get_exception_handler_address.i64 block1, 0
;;     store notrap aligned region3 v9, v6+72
;;     try_call fn0(v0, v1), sig0, block2, [ default: block3 ]
;;
;; block2:
;;     v14 = iconst.i8 1
;;     return v14  ; v14 = 1
;;
;; block3:
;;     v11 = iconst.i64 1
;;     store notrap aligned region4 v11, v6+120  ; v11 = 1
;;     v4 = iconst.i64 0
;;     store notrap aligned region5 v4, v6+136  ; v4 = 0
;;     v13 = iconst.i8 0
;;     return v13  ; v13 = 0
;; }
;;
;; function u2415919104:0(i64 vmctx, i64) tail {
;;     region0 = 174 ""
;;     region1 = 10 ""
;;     region2 = 105 ""
;;     region3 = 215 ""
;;     sig0 = (i64 vmctx, i64, i64, i64) tail
;;     fn0 = colocated u805306368:1 sig0
;;     stack_map_regions = 256..288
;;
;; block0(v0: i64, v1: i64):
;;     v2 = load.i64 notrap aligned region0 v0+112
;;     v3 = iconst.i64 0
;;     v4 = icmp eq v2, v3  ; v3 = 0
;;     brif v4, block2, block1
;;
;; block1:
;;     v6 = load.i32 notrap aligned region1 v0+120
;;     v8 = load.i64 notrap aligned region2 v0+64
;;     v10 = uextend.i64 v6
;;     v14 = icmp ugt v10, v8
;;     trapnz v14, heap_oob
;;     v15 = load.i64 notrap aligned readonly can_move region3 v0+56
;;     v51 = iconst.i64 0
;;     v52 = select_spectre_guard v14, v51, v15  ; v51 = 0
;;     v53 = select_spectre_guard v14, v51, v10  ; v51 = 0
;;     call fn0(v0, v52, v2, v53)
;;     jump block2
;;
;; block2:
;;     return
;; }
