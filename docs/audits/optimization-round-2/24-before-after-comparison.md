# 24 · Önce ve sonra

Bu dosyadaki tablolar `benchmark-data/final/` verilerinden üretildi. Tüm değerler koşuların medyanı. **%10'dan küçük farklar gürültü olabilir.**

## CPU, p50 µs (tahsis)

| Senaryo | n | Tur 0 | Tur 1 | Tur 2 | 0 → 2 | 1 → 2 |
|---|---:|---:|---:|---:|---:|---:|
| tree_build | 100 | 68,5 (113) | 68,6 (119) | 68,8 (119) | ±%0 | ±%0 |
| scene_warm_mostly_offscreen | 100 | 10,1 (35) | 7,70 (40) | 6,00 (6) | −%41 | −%22 |
| pointer_move_hit | 100 | 1,30 (0) | 0,20 (0) | 0,20 (0) | −%85 | ±%0 |
| set_bounds_all | 100 | 12,9 (0) | 2,10 (0) | 2,00 (0) | −%84 | −%5 |
| semantics_full | 100 | 26,2 (209) | 15,6 (211) | 15,4 (211) | −%41 | −%1 |
| remove_all_individually | 100 | 199,2 (100) | 9,90 (5) | 11,5 (5) | −%94 | +%16 |
| remove_group | 100 | 11,0 (6) | 4,70 (6) | 4,80 (6) | −%56 | +%2 |
| tree_build | 1000 | 587,0 (1020) | 274,1 (1029) | 301,8 (1029) | −%49 | +%10 |
| scene_warm_mostly_offscreen | 1000 | 57,2 (35) | 21,8 (40) | 19,6 (6) | −%66 | −%10 |
| pointer_move_hit | 1000 | 14,3 (0) | 2,10 (0) | 2,10 (0) | −%85 | ±%0 |
| set_bounds_all | 1000 | 130,1 (0) | 21,3 (0) | 21,4 (0) | −%84 | ±%0 |
| semantics_full | 1000 | 420,1 (2012) | 333,6 (2014) | 328,1 (2014) | −%22 | −%2 |
| remove_all_individually | 1000 | 17.172 (1000) | 82,8 (8) | 89,9 (8) | −%99 | +%9 |
| remove_group | 1000 | 109,4 (9) | 42,1 (9) | 42,9 (9) | −%61 | +%2 |
| tree_build | 10000 | 5.249 (10027) | 2.628 (10040) | 2.973 (10040) | −%43 | +%13 |
| scene_warm_mostly_offscreen | 10000 | 575,8 (35) | 162,9 (40) | 156,3 (6) | −%73 | −%4 |
| pointer_move_hit | 10000 | 188,9 (0) | 21,1 (0) | 21,2 (0) | −%89 | ±%0 |
| set_bounds_all | 10000 | 1.405 (0) | 217,9 (0) | 224,4 (0) | −%84 | +%3 |
| semantics_full | 10000 | 4.050 (20016) | 2.747 (20018) | 2.643 (20018) | −%35 | −%4 |
| remove_all_individually | 10000 | 2.208.876 (10000) | 823,6 (12) | 909,5 (12) | −%100 | +%10 |
| remove_group | 10000 | 1.257 (13) | 460,4 (13) | 450,5 (13) | −%64 | −%2 |
| tree_build | 100000 | 48.622 (100033) | 25.129 (100049) | 25.173 (100049) | −%48 | ±%0 |
| scene_warm_mostly_offscreen | 100000 | 9.988 (35) | 1.579 (40) | 1.529 (6) | −%85 | −%3 |
| pointer_move_hit | 100000 | 4.108 (0) | 210,6 (0) | 210,7 (0) | −%95 | ±%0 |
| set_bounds_all | 100000 | 19.027 (0) | 3.230 (0) | 3.229 (0) | −%83 | ±%0 |
| semantics_full | 100000 | 59.050 (200019) | 35.210 (200021) | 34.980 (200021) | −%41 | −%1 |
| remove_group | 100000 | 24.590 (16) | 6.445 (16) | 6.907 (16) | −%72 | +%7 |
| font_system_load | 1 | 34.811 (5914) | 34.610 (5915) | 34.573 (5916) | −%1 | ±%0 |
| label_cold_ascii | 14 | 18,6 (35) | 10,0 (39) | 10,1 (39) | −%46 | +%1 |
| editor_frame_unchanged | 16 | 7,40 (32) | 0,80 (8) | 0,70 (6) | −%91 | −%13 |
| editor_frame_unchanged | 128 | 38,1 (84) | 0,90 (8) | 0,80 (6) | −%98 | −%11 |
| editor_frame_unchanged | 512 | 141,7 (245) | 3,20 (19) | 2,60 (9) | −%98 | −%19 |
| scene_unique_labels_x1 | 100 | 19,9 (106) | 16,4 (113) | 11,8 (8) | −%41 | −%28 |
| scene_unique_labels_x1 | 200 | 39,3 (207) | 31,6 (215) | 23,5 (9) | −%40 | −%26 |
| scene_unique_labels_x1 | 400 | 78,3 (408) | 63,9 (417) | 48,7 (10) | −%38 | −%24 |
| scene_unique_labels_x1 | 800 | 162,9 (809) | 131,2 (819) | 103,2 (11) | −%37 | −%21 |
| scene_unique_labels_x1 | 1600 | 23.586 (54535) | 266,0 (1621) | 212,4 (12) | −%99 | −%20 |
| scene_unique_labels_x1 | 2000 | 29.586 (68168) | 337,7 (2021) | 269,5 (12) | −%99 | −%20 |
| scene_unique_labels_x1 | 2100 | 29.934 (71576) | 367,2 (2123) | 288,2 (13) | −%99 | −%22 |
| scene_unique_labels_x1 | 4000 | 59.438 (136326) | 700,8 (4023) | 558,4 (13) | −%99 | −%20 |
| scene_elided | 64 | 25,6 (261) | 13,9 (75) | 9,90 (7) | −%61 | −%29 |
| scene_shrunk | 64 | 19,4 (133) | 21,4 (203) | 12,4 (7) | −%36 | −%42 |
| scene_elided | 120 | 48,1 (486) | 25,7 (133) | 18,1 (8) | −%62 | −%30 |
| scene_shrunk | 120 | 36,2 (246) | 39,9 (373) | 23,0 (8) | −%36 | −%42 |
| scene_elided | 140 | 1.829 (6727) | 30,1 (155) | 21,2 (9) | −%99 | −%30 |
| scene_shrunk | 140 | 1.804 (6447) | 46,6 (435) | 27,4 (9) | −%98 | −%41 |
| scene_elided | 500 | 6.551 (24008) | 109,4 (517) | 80,4 (10) | −%99 | −%27 |
| scene_shrunk | 500 | 6.502 (23008) | 176,2 (1517) | 109,1 (10) | −%98 | −%38 |
| cpu_paint_form | 720 | 881,3 | 259,3 | 202,6 | −%77 | −%22 |
| cpu_paint_1000_labels | 720 | 17.956 | 2.584 | 1.215 | −%93 | −%53 |
| cpu_paint_translucent_fullscreen | 720 | 6.392 | 515,4 | 493,9 | −%92 | −%4 |
| cpu_paint_image_fullscreen | 720 | 8.687 | 548,8 | 490,5 | −%94 | −%11 |
| cpu_clear_only | 720 | 55,4 | 52,4 | 52,2 | −%6 | ±%0 |
| cpu_paint_form | 1080 | 1.392 | 435,8 | 347,0 | −%75 | −%20 |
| cpu_paint_1000_labels | 1080 | 18.034 | 2.660 | 1.280 | −%93 | −%52 |
| cpu_paint_translucent_fullscreen | 1080 | 14.392 | 1.147 | 1.098 | −%92 | −%4 |
| cpu_paint_image_fullscreen | 1080 | 19.549 | 1.233 | 1.099 | −%94 | −%11 |
| cpu_clear_only | 1080 | 122,1 | 117,7 | 117,5 | −%4 | ±%0 |
| cpu_paint_form | 1440 | 2.448 | 741,8 | 595,2 | −%76 | −%20 |
| cpu_paint_1000_labels | 1440 | 32.169 | 4.844 | 2.466 | −%92 | −%49 |
| cpu_paint_translucent_fullscreen | 1440 | 25.686 | 2.036 | 1.946 | −%92 | −%4 |
| cpu_paint_image_fullscreen | 1440 | 34.865 | 2.231 | 2.007 | −%94 | −%10 |
| cpu_clear_only | 1440 | 214,9 | 208,6 | 208,4 | −%3 | ±%0 |
| cpu_paint_form | 2160 | 6.068 | 2.166 | 1.894 | −%69 | −%13 |
| cpu_paint_1000_labels | 2160 | 70.543 | 10.239 | 5.256 | −%93 | −%49 |
| cpu_paint_translucent_fullscreen | 2160 | 58.381 | 5.136 | 4.961 | −%92 | −%3 |
| cpu_paint_image_fullscreen | 2160 | 79.440 | 5.750 | 5.238 | −%93 | −%9 |
| cpu_clear_only | 2160 | 907,9 | 910,1 | 904,3 | ±%0 | −%1 |
| table_scroll_1row_update | 100 | 41,0 (466) | 37,9 (465) | 38,5 (471) | −%6 | +%2 |
| table_scroll_1row_update_scene | 100 | 274,9 (841) | 91,9 (848) | 78,5 (487) | −%71 | −%15 |
| table_scroll_1row_update | 10000 | 41,7 (466) | 38,3 (465) | 38,5 (471) | −%8 | +%1 |
| table_scroll_1row_update_scene | 10000 | 283,0 (834) | 91,8 (840) | 78,6 (479) | −%72 | −%14 |
| table_scroll_1row_update | 1000000 | 41,4 (466) | 38,1 (465) | 38,4 (471) | −%7 | +%1 |
| table_scroll_1row_update_scene | 1000000 | 281,8 (834) | 91,6 (840) | 78,7 (479) | −%72 | −%14 |
| table_scroll_1row_update | 100000000 | 41,3 (466) | 38,3 (465) | 38,4 (471) | −%7 | ±%0 |
| table_scroll_1row_update_scene | 100000000 | 280,8 (834) | 91,6 (840) | 79,0 (479) | −%72 | −%14 |
| list_scroll_with_other_controls | 0 | 3,60 (3) | 1,60 (2) | 2,10 (7) | −%42 | +%31 |
| list_scroll_with_other_controls | 1000 | 13,9 (3) | 1,50 (2) | 2,10 (7) | −%85 | +%40 |
| list_scroll_with_other_controls | 10000 | 106,2 (3) | 1,60 (2) | 1,80 (7) | −%98 | +%12 |
| list_scroll_with_other_controls | 100000 | 1.031 (3) | 1,60 (2) | 1,90 (7) | −%100 | +%19 |
| signal_publish | 100 | 1,80 (1) | 2,00 (1) | 2,00 (1) | +%11 | ±%0 |
| signal_publish | 1000 | 20,2 (1) | 23,0 (1) | 22,0 (1) | +%9 | −%4 |
| signal_publish | 10000 | 290,3 (1) | 413,8 (1) | 283,1 (1) | −%2 | −%32 |
| stack_arrange_changed | 100 | 0,60 (0) | 0,60 (0) | 0,60 (0) | ±%0 | ±%0 |
| stack_arrange_changed | 1000 | 5,60 (0) | 5,80 (0) | 5,70 (0) | +%2 | −%2 |
| stack_arrange_changed | 10000 | 56,5 (0) | 57,9 (0) | 57,6 (0) | +%2 | −%1 |
| stack_arrange_changed | 100000 | 578,0 (0) | 593,2 (0) | 588,8 (0) | +%2 | −%1 |

Boyama satırlarında n ekran yüksekliğidir.

## Kareler

| Yük | Ölçüm | Tur 0 | Tur 1 | Tur 2 |
|---|---|---:|---:|---:|
| vulkan static | kare/s | 243,3 | 242,6 | 242,5 |
| vulkan static | aralık ortalama ms | 4,12 | 4,13 | 4,14 |
| vulkan static | aralık p50 ms | 4,16 | 4,16 | 4,17 |
| vulkan static | aralık p95 ms | 4,21 | 4,21 | 4,21 |
| vulkan static | aralık p99 ms | 4,35 | 4,38 | 4,25 |
| vulkan static | aralık maks ms | 4,45 | 4,41 | 4,35 |
| vulkan static | CPU p50 ms | 0,32 | 0,31 | 0,30 |
| vulkan static | özel bellek MiB | 160,2 | 139,5 | 143,6 |
| vulkan static | VRAM MiB | 72,7 | 54,7 | 56,7 |
| vulkan scroll | kare/s | 242,6 | 242,5 | 242,5 |
| vulkan scroll | aralık ortalama ms | 4,13 | 4,13 | 4,13 |
| vulkan scroll | aralık p50 ms | 4,15 | 4,16 | 4,16 |
| vulkan scroll | aralık p95 ms | 4,29 | 4,21 | 4,22 |
| vulkan scroll | aralık p99 ms | 4,38 | 4,41 | 4,38 |
| vulkan scroll | aralık maks ms | 4,50 | 4,86 | 4,46 |
| vulkan scroll | CPU p50 ms | 1,19 | 0,49 | 0,47 |
| vulkan scroll | özel bellek MiB | 160,1 | 147,9 | 145,1 |
| vulkan scroll | VRAM MiB | 70,7 | 56,7 | 54,7 |
| vulkan resize | kare/s | 117,4 | 126,5 | 126,2 |
| vulkan resize | aralık ortalama ms | 8,51 | 7,90 | 7,92 |
| vulkan resize | aralık p50 ms | 8,42 | 7,87 | 7,84 |
| vulkan resize | aralık p95 ms | 9,43 | 8,94 | 8,74 |
| vulkan resize | aralık p99 ms | 10,2 | 9,88 | 9,55 |
| vulkan resize | aralık maks ms | 11,1 | 9,92 | 9,64 |
| vulkan resize | CPU p50 ms | 5,51 | 5,32 | 5,32 |
| vulkan resize | özel bellek MiB | 153,6 | 136,9 | 138,0 |
| vulkan resize | VRAM MiB | 81,1 | 62,1 | 56,4 |
| dx12 scroll | kare/s | 212,0 | 240,9 | 240,9 |
| dx12 scroll | aralık ortalama ms | 4,71 | 4,16 | 4,16 |
| dx12 scroll | aralık p50 ms | 4,55 | 4,16 | 4,17 |
| dx12 scroll | aralık p95 ms | 5,41 | 4,24 | 4,24 |
| dx12 scroll | aralık p99 ms | 5,99 | 4,33 | 4,28 |
| dx12 scroll | aralık maks ms | 6,95 | 4,42 | 4,40 |
| dx12 scroll | CPU p50 ms | 3,54 | 0,70 | 0,68 |
| dx12 scroll | özel bellek MiB | 196,1 | 160,6 | 160,2 |
| dx12 scroll | VRAM MiB | 78,3 | 65,7 | 65,7 |
| cpu scroll | kare/s | 240,0 | 480,8 | 507,3 |
| cpu scroll | aralık ortalama ms | 4,17 | 2,08 | 1,97 |
| cpu scroll | aralık p50 ms | 4,17 | 1,83 | 2,19 |
| cpu scroll | aralık p95 ms | 4,22 | 2,94 | 2,92 |
| cpu scroll | aralık p99 ms | 4,61 | 3,22 | 3,28 |
| cpu scroll | aralık maks ms | 5,79 | 3,34 | 3,30 |
| cpu scroll | CPU p50 ms | 3,55 | 1,26 | 1,04 |
| cpu scroll | özel bellek MiB | 16,1 | 16,8 | 16,6 |
| cpu static | kare/s | 588,7 | 589,0 | 593,1 |
| cpu static | aralık ortalama ms | 1,70 | 1,70 | 1,69 |
| cpu static | aralık p50 ms | 2,11 | 2,11 | 2,11 |
| cpu static | aralık p95 ms | 2,89 | 2,90 | 2,89 |
| cpu static | aralık p99 ms | 2,96 | 2,99 | 2,98 |
| cpu static | aralık maks ms | 3,08 | 3,03 | 3,03 |
| cpu static | CPU p50 ms | 0,53 | 0,52 | 0,51 |
| cpu static | özel bellek MiB | 13,6 | 12,6 | 12,2 |
| dx12 static | kare/s | 483,3 | 240,9 | 240,9 |
| dx12 static | aralık ortalama ms | 2,07 | 4,16 | 4,16 |
| dx12 static | aralık p50 ms | 0,69 | 4,16 | 4,17 |
| dx12 static | aralık p95 ms | 3,79 | 4,22 | 4,24 |
| dx12 static | aralık p99 ms | 3,96 | 4,29 | 4,35 |
| dx12 static | aralık maks ms | 4,06 | 4,37 | 4,40 |
| dx12 static | CPU p50 ms | 0,40 | 0,46 | 0,45 |
| dx12 static | özel bellek MiB | 153,1 | 148,3 | 148,1 |
| dx12 static | VRAM MiB | 78,2 | 65,7 | 65,7 |

## Boşta

| Program | Çizim | Pencere | Ölçüm | Tur 0 | Tur 1 | Tur 2 |
|---|---|---|---|---:|---:|---:|
| controls 200 | auto | görünür | CPU ms/s | 1,18 | 1,08 | 1,09 |
| controls 200 | auto | görünür | uyanma/s | 245,5 | 227,7 | 227,9 |
| controls 200 | auto | görünür | özel MiB | 151,6 | 136,6 | 136,9 |
| controls 200 | auto | görünür | VRAM MiB | 32,4 | 23,1 | 23,1 |
| controls 200 | dx12 | görünür | CPU ms/s | 0,34 | 0,32 | 0,33 |
| controls 200 | dx12 | görünür | uyanma/s | 88,7 | 86,9 | 87,7 |
| controls 200 | dx12 | görünür | özel MiB | 134,7 | 131,1 | 130,9 |
| controls 200 | dx12 | görünür | VRAM MiB | 55,1 | 50,3 | 50,3 |
| controls 200 | cpu | görünür | CPU ms/s | 0,00 | 0,00 | 0,00 |
| controls 200 | cpu | görünür | uyanma/s | 0,10 | 0,10 | 0,10 |
| controls 200 | cpu | görünür | özel MiB | 5,00 | 4,70 | 4,80 |
| controls 200 | adaptive | görünür | CPU ms/s | – | – | 0,00 |
| controls 200 | adaptive | görünür | uyanma/s | – | – | 0,10 |
| controls 200 | adaptive | görünür | özel MiB | – | – | 4,80 |
| controls 200 | auto | simge | CPU ms/s | 0,72 | 0,71 | 0,00 |
| controls 200 | auto | simge | uyanma/s | 155,0 | 152,0 | 0,20 |
| controls 200 | auto | simge | özel MiB | 151,1 | 137,8 | 46,3 |
| controls 200 | auto | simge | VRAM MiB | 32,4 | 23,1 | 0,00 |
| controls 200 | auto | gizli | CPU ms/s | 0,72 | 0,72 | 0,00 |
| controls 200 | auto | gizli | uyanma/s | 152,9 | 152,3 | 0,20 |
| controls 200 | auto | gizli | özel MiB | 150,1 | 137,0 | 46,3 |
| controls 200 | auto | gizli | VRAM MiB | 32,4 | 23,1 | 0,00 |
| tick 60 | auto | simge | CPU ms/s | 8,91 | 8,68 | 8,38 |
| tick 60 | auto | simge | uyanma/s | 459,2 | 319,0 | 314,1 |
| tick 60 | auto | simge | özel MiB | 153,8 | 140,4 | 47,8 |
| tick 60 | auto | simge | VRAM MiB | 33,2 | 23,1 | 0,00 |
| tick 60 | auto | görünür | CPU ms/s | 51,8 | 55,4 | 57,0 |
| tick 60 | auto | görünür | uyanma/s | 982,5 | 980,3 | 1.006 |
| tick 60 | auto | görünür | özel MiB | 160,0 | 143,6 | 144,4 |
| tick 60 | auto | görünür | VRAM MiB | 32,4 | 23,9 | 23,1 |
| tick 60 | cpu | görünür | CPU ms/s | 21,8 | 16,1 | 16,5 |
| tick 60 | cpu | görünür | uyanma/s | 145,3 | 151,3 | 153,6 |
| tick 60 | cpu | görünür | özel MiB | 8,50 | 6,10 | 6,20 |
| tick 60 | adaptive | görünür | CPU ms/s | – | – | 14,9 |
| tick 60 | adaptive | görünür | uyanma/s | – | – | 140,3 |
| tick 60 | adaptive | görünür | özel MiB | – | – | 6,20 |

Açılış ve gecikme: [13](13-startup-shutdown-and-lifecycle.md), [12](12-input-latency-and-frame-pacing.md).

## Gerileyenler

`tree_build` ve `remove_all_individually` (1.000–10.000 kontrol), `list_scroll_with_other_controls`. Nedenleri [03](03-cpu-optimization.md) ve [02](02-datagrid-improvements.md) içinde. Sürekli yeni metinde önbellek belleği tur 0'dan yüksek ([04](04-ram-optimization.md)).
