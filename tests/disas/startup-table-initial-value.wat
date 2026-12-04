;;! target = 'x86_64'
;;! test = 'optimize'
;;! filter = 'module_start'
;;! flags = '-Wgc -Wfunction-references'

(module
  (table 10 (ref i31) (ref.i31 (i32.const 0)))
)
;; function u2415919104:1(i64 vmctx, i64, i64, i64) -> i8 system_v {
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108936 "VMStoreContext+0x48"
;;     region2 = 67108928 "VMStoreContext+0x40"
;;     region3 = 67108944 "VMStoreContext+0x50"
;;     region4 = 67109000 "VMStoreContext+0x88"
;;     sig0 = (i64 vmctx, i64) tail
;;     fn0 = colocated u2415919104:0 sig0
;;
;; block0(v0: i64, v1: i64, v2: i64, v3: i64):
;;     jump block1
;;
;; block1:
;;     v5 = get_frame_pointer.i64 
;;     v4 = load.i64 notrap aligned readonly can_move region0 v0+8
;;     store notrap aligned region1 v5, v4+72
;;     v6 = get_stack_pointer.i64 
;;     store notrap aligned region2 v6, v4+64
;;     v7 = get_exception_handler_address.i64 block1, 0
;;     store notrap aligned region3 v7, v4+80
;;     try_call fn0(v0, v1), sig0, block2, [ default: block3 ]
;;
;; block2:
;;     v8 = iconst.i8 1
;;     return v8  ; v8 = 1
;;
;; block3:
;;     v9 = iconst.i64 1
;;     store notrap aligned region4 v9, v4+136  ; v9 = 1
;;     v10 = iconst.i8 0
;;     return v10  ; v10 = 0
;; }
;;
;; function u2415919104:0(i64 vmctx, i64) tail {
;;     region0 = 671088640 "VMTableDefinition+0x0"
;;     region1 = 671088648 "VMTableDefinition+0x8"
;;     region2 = 335544320 "DefinedTable(StaticModuleIndex(0), DefinedTableIndex(0))"
;;
;; block0(v0: i64, v1: i64):
;;     v9 = load.i64 notrap aligned region1 v0+56
;;     v10 = ireduce.i32 v9
;;     v11 = uextend.i64 v10
;;     v43 = iconst.i64 10
;;     v55 = icmp ult v11, v43  ; v43 = 10
;;     trapnz v55, user6
;;     v18 = load.i64 notrap aligned region0 v0+48
;;     v42 = iconst.i64 0
;;     v27 = select_spectre_guard v55, v42, v43  ; v42 = 0, v43 = 10
;;     v32 = icmp eq v27, v42  ; v42 = 0
;;     v24 = select_spectre_guard v55, v42, v18  ; v42 = 0
;;     v3 = iconst.i32 1
;;     v20 = iconst.i64 4
;;     v57 = iconst.i64 2
;;     v64 = ishl v27, v57  ; v57 = 2
;;     v30 = iadd v24, v64
;;     brif v32, block2, block1(v24)
;;
;; block1(v33: i64):
;;     v66 = iconst.i32 1
;;     store notrap aligned region2 v66, v33  ; v66 = 1
;;     v67 = iconst.i64 4
;;     v68 = iadd v33, v67  ; v67 = 4
;;     v36 = icmp eq v68, v30
;;     brif v36, block2, block1(v68)
;;
;; block2:
;;     return
;; }
