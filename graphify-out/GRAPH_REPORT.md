# Graph Report - Orbita App  (2026-12-29)

## Corpus Check
- Corpus is ~27,601 words - fits in a single context window. You may not need a graph.

## Summary
- 435 nodes · 986 edges · 24 communities (16 shown, 8 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 42 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- Server Routes and Handlers
- Design Docs and Domain Concepts
- Client State and Navigation
- Server Wiring and API Tests
- Client API Layer
- Vikey AI Client
- Session Auth and PINs
- App Shell and List Screens
- Attention Badge and Siswa Detail
- Student Row and Kejadian UI
- Login and Bottom Navigation
- Android JNI Back Bridge
- Back Handler and Hari Ini
- App Bar Icons Role Picker
- Android MainActivity
- Bottom Sheet and Pesan Sheet
- Button and Kasus Detail
- Kelas Saya Screen
- Assets and Entry Point
- Client Crate Manifest
- Server Crate Manifest

## God Nodes (most connected - your core abstractions)
1. `AppState` - 31 edges
2. `use_app_state()` - 31 edges
3. `AppData` - 24 edges
4. `AppState` - 23 edges
5. `Role` - 20 edges
6. `Icon()` - 19 edges
7. `run_ai()` - 18 edges
8. `send()` - 17 edges
9. `Screen` - 16 edges
10. `app_with()` - 15 edges

## Surprising Connections (you probably didn't know these)
- `ai::context_for` --semantically_similar_to--> `AI Data Sent to Vikey`  [INFERRED] [semantically similar]
  DESIGN.md → server/README.md
- `Backend Server (Axum + SQLite)` --semantically_similar_to--> `STARLORD API Endpoints`  [INFERRED] [semantically similar]
  DESIGN.md → server/README.md
- `can_read_konseling` --implements--> `Confidentiality of Counseling Notes`  [EXTRACTED]
  docs/plans/2026-12-29-starlord-frontend.md → DESIGN.md
- `SearchBox with Counseling Gating` --implements--> `Confidentiality of Counseling Notes`  [EXTRACTED]
  docs/plans/2026-12-29-starlord-frontend.md → DESIGN.md
- `Tahap 2b: AI Provider Moved to Vikey` --conceptually_related_to--> `StarLord AI (Vikey API via Server)`  [EXTRACTED]
  docs/plans/ledger.md → DESIGN.md

## Import Cycles
- None detected.

## Hyperedges (group relationships)
- **Counseling Confidentiality Model** — design_konseling_confidentiality, design_bootstrap_filtering, design_ai_context_for, server_readme_ai_data_policy [EXTRACTED 1.00]
- **Android Back Navigation Stack** — design_no_router_navigation, design_back_stack, design_jni_back_bridge, docs_plans_2026_12_29_starlord_frontend_mainactivity_jni_back, docs_plans_ledger_jni_back_button_finish [EXTRACTED 1.00]
- **Vikey AI Request Pipeline** — design_ai_vikey, design_ai_context_for, design_ai_anonymize, design_ai_restore_name, server_readme_env_vars [EXTRACTED 1.00]

## Communities (24 total, 8 thin omitted)

### Community 0 - "Server Routes and Handlers"
Cohesion: 0.10
Nodes (40): bearer_token(), ai_pesan_orang_tua(), ai_ringkasan(), ApiError, ApiResult, AppState, bootstrap(), create_kejadian() (+32 more)

### Community 1 - "Design Docs and Domain Concepts"
Cohesion: 0.05
Nodes (48): Accessibility Requirements, ai::anonymize, ai::restore_name, StarLord AI (Vikey API via Server), Android Primary Target, Screen Enum dan Back Stack, BK Role, /api/bootstrap Role Filtering (+40 more)

### Community 2 - "Client State and Navigation"
Cohesion: 0.06
Nodes (23): exit_app(), default_server_url(), AppState, BackOutcome, AskDiscard, AtRoot, ClosedOverlay, Exit (+15 more)

### Community 3 - "Server Wiring and API Tests"
Cohesion: 0.13
Nodes (23): open_database(), router(), test_state(), main(), ai_hak_akses_dan_pesan_error_tanpa_kunci(), ai_tanpa_model_error_jelas_dan_tidak_membocorkan_kunci(), ai_vikey_http_error_jadi_502_tanpa_membocorkan_kunci(), ai_vikey_mengirim_tanpa_nama_dan_konseling_lalu_mengembalikan_nama() (+15 more)

### Community 4 - "Client API Layer"
Cohesion: 0.13
Nodes (26): ai_call(), ai_pesan_orang_tua(), ai_ringkasan(), AiRes, bootstrap(), BootstrapRes, client(), create_kejadian() (+18 more)

### Community 5 - "Vikey AI Client"
Cohesion: 0.09
Nodes (16): AI_LABEL, AiKind, PesanOrangTua, Ringkasan, anonymize(), call_vikey(), context_for(), DEFAULT_BASE_URL (+8 more)

### Community 6 - "Session Auth and PINs"
Cohesion: 0.13
Nodes (7): Session, Sessions, verify_pin(), Role, Bk, GuruMapel, WaliKelas

### Community 7 - "App Shell and List Screens"
Cohesion: 0.25
Nodes (8): App(), ProfileMenu(), Shell(), Snackbars(), KejadianSheet(), KasusList(), SiswaList(), use_app_state()

### Community 8 - "Attention Badge and Siswa Detail"
Cohesion: 0.21
Nodes (8): AttentionList(), build_groups(), Group, Item, push_unique(), Badge(), SiswaDetail(), can_read_konseling()

### Community 9 - "Student Row and Kejadian UI"
Cohesion: 0.19
Nodes (6): Avatar(), initials(), JENIS, MAX_CATATAN, StudentRow(), Student

### Community 10 - "Login and Bottom Navigation"
Cohesion: 0.21
Nodes (7): BottomNav(), Login(), menu_for(), Role, Bk, GuruMapel, WaliKelas

### Community 11 - "Android JNI Back Bridge"
Cohesion: 0.29
Nodes (5): ACTIVITY, BACK_TX, Java_dev_dioxus_main_MainActivity_onBack(), JAVA_VM, register_back_handler()

### Community 12 - "Back Handler and Hari Ini"
Cohesion: 0.20
Nodes (3): GlobalBackHandler(), DemoNote(), HariIni()

### Community 13 - "App Bar Icons Role Picker"
Cohesion: 0.18
Nodes (3): AppBar(), Icon(), RolePicker()

### Community 14 - "Android MainActivity"
Cohesion: 0.27
Nodes (3): BuildConfig, MainActivity, OnBackPressedCallback

### Community 17 - "Kelas Saya Screen"
Cohesion: 0.43
Nodes (5): HARI_INI_DUMMY, KelasSaya(), KelasSnapshot, Row, snapshot()

## Knowledge Gaps
- **28 isolated node(s):** `starlord`, `starlord-server`, `Ringkasan`, `PesanOrangTua`, `GuruMapel` (+23 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 121 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **8 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `AppState` connect `Client State and Navigation` to `Server Wiring and API Tests`, `Client API Layer`, `App Shell and List Screens`, `Login and Bottom Navigation`?**
  _High betweenness centrality (0.140) - this node is a cross-community bridge._
- **Are the 16 inferred relationships involving `use_app_state()` (e.g. with `GlobalBackHandler()` and `App()`) actually correct?**
  _`use_app_state()` has 16 INFERRED edges - model-reasoned connections that need verification._
- **What connects `starlord`, `starlord-server`, `Ringkasan` to the rest of the system?**
  _28 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Server Routes and Handlers` be split into smaller, more focused modules?**
  _Cohesion score 0.09569798068481124 - nodes in this community are weakly interconnected._
- **Why does `use_app_state()` connect `App Shell and List Screens` to `Client State and Navigation`, `Attention Badge and Siswa Detail`, `Student Row and Kejadian UI`, `Login and Bottom Navigation`, `Back Handler and Hari Ini`, `App Bar Icons Role Picker`, `Bottom Sheet and Pesan Sheet`, `Button and Kasus Detail`, `Kelas Saya Screen`?**
  _High betweenness centrality (0.089) - this node is a cross-community bridge._
- **Should `Design Docs and Domain Concepts` be split into smaller, more focused modules?**
  _Cohesion score 0.05194805194805195 - nodes in this community are weakly interconnected._
- **Why does `AppData` connect `Client API Layer` to `Client State and Navigation`, `Attention Badge and Siswa Detail`, `Student Row and Kejadian UI`, `Kelas Saya Screen`?**
  _High betweenness centrality (0.065) - this node is a cross-community bridge._