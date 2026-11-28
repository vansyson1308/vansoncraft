# Kế hoạch 0.26.0: agent vẽ chắc tay qua MCP

> **Trạng thái:** bản kế hoạch 1, viết sau trinh sát, trước khi code đợt A. **Ngày:** 2026-11-28.
> **Nguồn:** buổi dùng thử 0.25.0 ngày 2026-11-13 (poster "Phố cổ Hội An lúc hoàng hôn") và trinh
> sát code ở `main` (d6fa94a8). Mỗi nguyên nhân dưới đây đã được đối chiếu trong code; bốn lỗi
> (VC-08, VC-09, VC-10, VC-16) đã được tái hiện bằng MCP headless trên bản build `main`.

Thước đo của mọi quyết định: **việc này giúp agent vẽ đẹp hơn, chắc hơn, nhanh hơn không?**

## 1. Bảng trạng thái VC-01 … VC-19

Cột "Test" là test sẽ viết **trước** khi sửa; nó phải đỏ trên `main` và xanh sau khi sửa.
Trạng thái: ☐ chưa làm · ◐ đang làm · ☑ đã sửa · ✗ không tái hiện được · ⏸ để lại (có lý do).

| ID | Mức | Tái hiện | Nguyên nhân đã xác minh | Hướng sửa | Đợt | Test sẽ viết | TT |
|---|---|---|---|---|---|---|---|
| VC-01 | Chặn | Đọc code (không có Windows ở đây) | MSI (`packaging/windows/vansoncraft.wxs`) không có bước nào chạy `vansoncraft-cli`; `setup --apply` chỉ nhận `claude-desktop` (`apps/vansoncraft-cli/src/agents.rs:82`); app không có màn hình kết nối | Logic setup/doctor tách thành crate `vansoncraft-agents` dùng chung cho CLI và app; `setup --all --apply --detected` ghi cho Claude Desktop, Claude Code (`~/.claude.json`) và Codex (`config.toml`, qua `toml_edit`); MSI có checkbox "Kết nối với AI" (mặc định bật) và custom action `WixQuietExec` deferred, impersonated, `Return="ignore"`; gỡ cài đặt thì xoá mục do chính bản này ghi; Help ▸ Connect AI… trong app | A4 | `agents` unit: phát hiện client, ghi/xoá đủ 3 client; `check-install-policy.ps1` có CA và điều kiện; `packaging/smoke/msi.ps1`: cài với `%APPDATA%\Claude` giả, kiểm mục được ghi, gỡ thì mục mất; egui frame test cho hộp thoại | ☐ |
| VC-17 *(mới)* | Nặng | Đọc code | `setup` ghi `mcp --connect 127.0.0.1:7979`; với `--connect`, server **không khởi động** khi app chưa mở cổng (`apps/vansoncraft-cli/src/main.rs:337`); shortcut menu Start mở app **không** kèm `--control` (`vansoncraft.wxs:91`). Sửa VC-01 xong, Claude Desktop vẫn thấy server lỗi | Server `--connect` luôn khởi động; lệnh đầu tiên cần app thì trả lỗi có `hint`, hoặc với `--launch` (setup ghi mặc định) tự mở `vansoncraft.exe --control 7979` cạnh CLI rồi chờ cổng | A4 | `cli.rs`: server khởi động khi cổng đóng; `--launch` mở app giả và kết nối | ☐ |
| VC-08 | Nặng | **Có:** elip 140×330, stop cuối opacity 0: trên/dưới alpha 5/255, **trái/phải alpha 152/255** | `GradientGeom::fit` (`crates/color/src/gradient.rs:828`) dựng vòng tròn bán kính = nửa cạnh dài, `aspect: 1`; chỉ truyền `aspect` vẫn sai vì bán kính giữ theo cạnh dài (`crates/engine/src/cmd/gradient.rs:484-494`) | Thêm `fit: "ellipse"\|"circle"` cho `paint.setFill/setStroke/editGradient/appearance.setItem`; mặc định của lệnh là `ellipse`: hình học được ghim lúc chạy lệnh (vector theo trục, aspect = h/w), nên **không đổi định dạng file** và file cũ vẽ y như trước; panel Gradient truyền `fit: "circle"` để giữ hành vi chuẩn | A1 | `engine/tests/gradient.rs`: elip 140×330, pixel ở biên alpha ≤ 8; file cũ `geom: null` vẽ trùng pixel trước/sau; `aspect` không kèm vector cũng khớp elip | ☐ |
| VC-16 *(mới)* | Nặng | **Có:** `gradient: {type: "radial"}` (sai khoá, đúng là `kind`) bị bỏ qua lặng lẽ, ra gradient **tuyến tính**, không lỗi | Kiểm tra khoá lạ chỉ áp ở tầng trên cùng của params; object lồng (`gradient`, `stops[]`) không được kiểm | Kiểm tra khoá lạ trong `gradient` và từng stop, báo "did you mean `kind`?" như tầng trên | A1 | `mcp/tests/gradient.rs`: `type` bị từ chối và gợi ý `kind`; `command_sweep` mở rộng | ☐ |
| VC-10 | Nặng | **Có** (headless) | App: `try_activate_open_document` (`crates/ui-egui/src/io/open.rs:444`) chỉ chuyển tab, trả `activated: true`; headless lại mở **bản thứ hai** từ đĩa (`crates/mcp/src/headless.rs:357`): hai backend làm khác nhau | Hai backend cùng một hành vi: file đang mở → kích hoạt, trả `alreadyOpen: true, reloaded: false, uid, dirty, hint`; `reload: true` → đọc lại từ đĩa, uid mới, thay tab nếu sạch; nếu tab đang dirty thì **giữ** tab đó (không mất việc), mở bản đĩa bên cạnh, kèm cảnh báo | A2 | `mcp/tests/fileio.rs` (headless + app giả): `alreadyOpen`, `reload` đổi uid và đọc nội dung đĩa, dirty thì cảnh báo và giữ tab; `ui-egui/tests/home.rs` | ☐ |
| VC-11 | Nặng | Đọc code (Sitka chỉ có trên Windows) | (1) Xuất SVG chỉ ghi family điển hình + weight/slant (`crates/svg/src/css.rs:137-147`), mất kiểu "Banner Bold"; nhập chỉ lấy family đầu tiên (`crates/svg/src/import/text.rs:858`), dựng tên kiểu chung chung, rồi `FontDb::find` chọn mặt **đầu tiên** cùng weight, bỏ qua optical size. (2) Nhập tách mọi `<path>` nhiều subpath thành Compound + N con (`crates/svg/src/import/importer.rs:736`); chữ có fill cấp object xuất thành group + outline + text. (3) Không ghi đơn vị; SVG không đơn vị nhập thành Pixels (`crates/svg/src/import/layers.rs:89`). Export As SVG luôn bỏ dữ liệu chỉnh sửa (`crates/ui-egui/src/dialogs/svg_options.rs:117`) | Xuất: `font-family="'Sitka Banner', Sitka, serif"` (family cũ trước, family điển hình sau, generic đúng loại) + weight/style + `data-vc-family`, `data-vc-style`, `data-vc-psname`; named instance ghi `font-variation-settings` của nó. Nhập: ưu tiên `data-vc-*`, sau đó PostScript, alias family cũ, rồi thử lần lượt các family trong danh sách; `data-vc-path` giữ path nhiều subpath là một object; vai trò phụ (outline của chữ, mảnh appearance) đánh dấu để gộp lại; `data-vc-units` trên gốc. `export` (MCP) nhận `preserveEditing` | A3 | `svg/tests/it/roundtrip_faces.rs`: font optical-size **tổng hợp trong test** (không commit font), độ rộng chữ lệch < 0,5 pt; số object bằng nhau hoặc có giải thích; đơn vị giữ; bộ round-trip SVG/PDF/AI chạy chung một tài liệu mẫu | ☐ |
| VC-15 | Nặng | Đọc code | Thông báo "Device … disconnected" **không có trong repo**: do client báo khi đường stdio đứt. Server không có khoá idempotency; `Remote` không bao giờ phát lại request (`crates/mcp/src/backend.rs:302-352`) | Mọi tool nhận `request_id` tuỳ chọn, chuyển thành `requestId` trong control request. **App** giữ vòng đệm (256 mục, 10 phút) `requestId → {reply, uid, revision}`: trùng thì trả kết quả cũ kèm `replayed: true`, không chạy lại; đang chạy thì chờ. Headless giữ bộ đệm như vậy trong tiến trình. `doc_inspect` trả `lastRequestId` và `recentRequests` | A2 | `ui-egui/control/tests.rs`: `edit.undo` gửi 2 lần cùng id thì chỉ undo 1 lần; MCP qua app giả: đứt kết nối rồi gửi lại thì `replayed: true`; headless tương tự | ☐ |
| VC-06 | Nhẹ → **Nặng** ở chế độ app | Đọc code | `document.inspect` dùng `has_doc` (`crates/engine/src/cmd.rs:196`). **Hệ quả nặng hơn:** sau khi app khởi động lại, `stale` chỉ được xoá khi `document.inspect` thành công (`crates/mcp/src/backend.rs:343`); app chưa có tài liệu thì agent bị khoá mọi lệnh ghi, kể cả `open_file` | `document.inspect` luôn chạy được: không có tài liệu thì trả `documentOpen: false, documents: [], backend, app`; có tài liệu thì thêm `documents: [{uid, title, path, dirty, active}]`; `stale` xoá cả khi inspect trả "không có tài liệu" | A2 | MCP: inspect khi chưa có tài liệu trả `backend` + `documents: []`; app giả khởi động lại không có tài liệu → inspect → `open_file` chạy được | ☐ |
| VC-09 | Nhẹ | **Có:** `"fill": "Radial gradient"` | `node_summary_opts` ghi `Paint::label()` (`crates/engine/src/inspect.rs:78`) | Thêm `fillPaint` / `strokePaint` cùng dạng với input của `paint.setFill` (kind, stops kèm opacity/midpoint, angle, start, end, aspect %, focal, method, spread, swatch; pattern: tên, transform); giữ `fill` dạng nhãn cho tương thích | B | `mcp/tests/gradient.rs`: inspect → setFill với chính giá trị đó cho ra tài liệu giống hệt | ☐ |
| VC-12 | Nhẹ | Đọc code | `expect_document` chỉ có ở `command_run`, `run_command`, `command_batch`, `invoke_menu` (`crates/mcp/src/tools/definitions.rs:113-339`) | Một chỗ trong `dispatch()` bọc backend bằng `Pinned` cho **mọi** tool ghi file hoặc đổi tài liệu; thêm `app.save` vào `Pinned`; app và headless kiểm cho `app.save` | B | Test bảng: mỗi tool ghi, gọi với uid sai → `isError`, tài liệu và đĩa không đổi | ☐ |
| VC-13 | Nhẹ | Đọc code | Không có đo thời gian nào trong phản hồi | `elapsedMs` trong `_meta` **và** trong JSON text (client như Claude Desktop có thể không đưa `_meta` cho model); `command_batch` có thêm `elapsedMs` từng bước; lệnh > 5 s ghi cảnh báo (log MCP + stderr) | B | Contract test: mọi tool trả `elapsedMs`; lệnh giả chậm sinh cảnh báo | ☐ |
| VC-14 | Nhẹ | Đọc code | `command_list` chỉ tìm chuỗi con, không xếp hạng; catalogue 1451 mục, ~810 KB | Tool `find_command(intent)`: tách từ, bỏ dấu ("nhom" khớp "Nhóm"), chấm điểm trên id, nhãn, menu, nhãn tiếng Việt (sinh từ `crates/ui-egui/src/i18n/vi.tsv` bằng `cargo xtask ui-commands`, như `ui_catalog.rs`), từ đồng nghĩa EN/VI soạn tay; trả 3–5 id kèm ví dụ gọi **đã chạy thử trong test** | B | Bộ câu ý định EN/VI ("tạo chữ" → `text.create`, "dời object" → `object.move`…): id đúng nằm trong top 3; mọi ví dụ chạy được trên headless | ☐ |
| VC-02 | Nhẹ | Đọc code | Không có `ARPINSTALLLOCATION` (`vansoncraft.wxs:12-15`) | `SetProperty ARPINSTALLLOCATION=[INSTALLFOLDER]` sau `CostFinalize` (execute sequence) | A4 | `check-install-policy.ps1` kiểm action; `msi.ps1` kiểm `InstallLocation` = thư mục cài | ☐ |
| VC-03 | Nhẹ | Đọc code (hành vi Windows) | Windows thử lại SYN tới cổng loopback đóng (~2 s) nên timeout 800 ms báo `TimedOut`; `connect_verified` biến lỗi thành chuỗi, mất `ErrorKind` (`crates/mcp/src/backend.rs:94-102`) | Lỗi có kiểu (`Refused`, `TimedOut`, `NotVansonCraft`…); trên loopback, `TimedOut` hoặc `Refused` đều báo "app chưa chạy với `--control 7979`"; doctor trả lời < 1 s | A4 | Unit test phân loại lỗi; `cli.rs`: doctor với cổng đóng < 1 s và đúng câu | ☐ |
| VC-04 | Nhẹ | Đọc code (code tự thừa nhận, `agents.rs:333`) | `serde_json` không bật `preserve_order` (BTreeMap); ghi lại bằng `to_string_pretty`, mất BOM, CRLF và thụt lề gốc | Bộ sửa JSON **theo văn bản**: chỉ thay hoặc chèn đúng mục `mcpServers.vansoncraft`, giữ nguyên thứ tự, thụt lề, CRLF, BOM. Không bật `preserve_order` toàn workspace (2 test đang dựa vào khoá có thứ tự) | A4 (trước VC-01) | So từng byte: file trước/sau chỉ khác đúng đoạn chèn; proptest trên JSON ngẫu nhiên (đầu vào không tin cậy) | ☐ |
| VC-05 | Nhẹ | Đọc code | Doctor không đọc gì về Extensions | Doctor liệt kê (chỉ đọc) extension trong thư mục cấu hình Claude Desktop, đánh dấu cái nào chạy `vansoncraft-cli` | A4 | Unit test với cây thư mục giả | ☐ |
| VC-07 | Cần xác minh | **Không phải lỗi** | Bản cài chỉ kèm **một** file tĩnh `assets/fonts/SourceSerif4-Regular.ttf`, không có bảng `fvar`; font variable cài trên máy được liệt kê theo named instance (`crates/text/src/fontdb/traits.rs:341`) | Không sửa engine. `text.fontList` thêm `variable: false` và `source: "bundled"\|"system"` để agent khỏi đoán; ghi vào AGENT_GUIDE | B | `text.fontList` trả `variable`/`source`; font variable tổng hợp liệt kê đủ instance và trục | ✗ (hành vi đúng) |
| VC-18 *(mới)* | Nhẹ | Đọc code | `vansoncraft.exe` là chương trình GUI nên `--help`/`--version` gõ trong console không hiện gì; README/`--help` chưa nói rõ exe nào là server MCP | `vansoncraft.exe --help` gắn vào console cha; `--help` của cả hai nêu rõ: **server MCP là `vansoncraft-cli.exe`**, app có cửa sổ là `vansoncraft.exe`; menu Start thêm mục "VansonCraft – kết nối AI" (mở Help ▸ Connect AI) | D | `cli.rs`/app: `--help` chứa câu đó; `msi.ps1` kiểm shortcut | ☐ |
| VC-19 *(mới)* | Nhẹ | Đọc code | `doc_inspect {}` trả cả cây (buổi 13/11: 86 KB) | `doc_inspect {mode: "summary"}`: đếm theo layer/kind, bounds, số chữ, số ảnh; ~1–2 KB | B | Tài liệu 500 object: summary < 4 KB và đủ khoá | ☐ |

## 2. Thứ tự làm

Mỗi đợt kết thúc bằng một lượt chạy bộ bài vẽ chuẩn (mục 5). Lỗi mới từ lượt đó được đưa vào bảng trên.

### Đợt A: lỗi chặn và nặng (ước tính 22–34 giờ agent)

| PR | Việc | Crate | Phụ thuộc | Ước tính |
|---|---|---|---|---|
| A1 | VC-08, VC-16 | color, engine, ui-egui (panel Gradient) | — | 3–5 h |
| A2 | VC-06 (+ khoá `stale`), VC-10, VC-15 | engine (inspect), mcp, ui-egui (control, io) | VC-06 trước VC-15, vì `lastRequestId` nằm trong inspect | 6–9 h |
| A3 | VC-11 + bộ test round-trip SVG/PDF/AI | svg, text, engine | — | 7–11 h |
| A4 | VC-04 → VC-01 + VC-17 → VC-02, VC-03, VC-05 | crate mới `vansoncraft-agents`, cli, ui-egui, packaging/windows | VC-04 trước VC-01 (ghi tự động phải an toàn) | 6–9 h |

PR A4 đụng `packaging/windows/**` nên workflow Release tự chạy **thử** (build MSI, cài và gỡ trên
Windows Server 2025, không xuất bản), mất khoảng 1,5–2 giờ runner, miễn phí với repo công khai.
CI không đổi trong đợt này.

### Đợt B: Agent DX (ước tính 14–22 giờ)

VC-09, VC-12, VC-13, VC-14, VC-19, VC-07 (thông tin font), cộng:
- `howto(topic)`: công thức ngắn (gradient mềm, glow, chữ trên path, logo đơn sắc, đối xứng…). **Mỗi công thức là một test chạy thật**, để công thức không bị lỗi thời.
- Mọi lỗi trả về có `hint` (cách gọi đúng) và `related` (id lệnh liên quan).
- `command_batch {dry_run: true}`: kiểm tham số và báo trước object nào sẽ đổi. Cách làm: chạy trong nhóm undo rồi huỷ; ghi file và mở tài liệu thì bị từ chối trong chế độ này.
- `doc_diff(revA, revB)`: object thêm / xoá / đổi (kèm thuộc tính nào), dựa trên lịch sử chia sẻ cấu trúc sẵn có.
- `checkpoint.create(name)` / `checkpoint.restore(name)`: điểm khôi phục có tên trong lịch sử; khôi phục là một bước undo.
- `doc_lint`: object ngoài artboard, không tên, rỗng hoặc vô hình, chữ tràn khung, chữ bị object khác đè, điểm neo thừa, ảnh bitmap đứng thay hình vẽ, dấu tiếng Việt bị cắt hoặc thiếu glyph.

### Đợt C: năng lực vẽ (ước tính 18–30 giờ)

Đã có sẵn, chỉ cần công thức và ví dụ: `object.repeat.radial|mirror|grid` (live), `object.objectsOnPath.*` (lặp dọc path), `object.path.smooth|simplify`, `path.curvature`, `type.createOutlines`, `recolor.*`, `stylize.outerGlow|innerGlow|dropShadow|feather`, `document.compare` (so với PNG tham chiếu), `study.*`.

Làm mới:
- `path.create {through: [...]}`: Catmull-Rom → Bézier, để agent khỏi tự tính handle.
- Preset hiệu ứng một lệnh: `effect.preset {glow|softShadow|rimLight}`.
- Lưới: `guide.layout {golden|thirds|circles|ratio}` (guide thật, sửa được).
- `font.coverage(family, "vi")`: đủ glyph, dấu xếp chồng, cắt dấu.
- Preset artboard: logo, icon app, favicon, social, A4/A3, danh thiếp 90×54 mm có bleed.
- `study.legibility`: 16/32/64 px, đơn sắc và đảo màu, có điểm số.
- `study.contrast`: tỷ lệ WCAG.
- `export.pack`: SVG + PDF + PNG nhiều cỡ + đơn sắc/đảo màu + `manifest.json`.
- `render_preview {overlay: grid|guides|thirds|golden}`.

### Đợt D: đánh bóng và phát hành (ước tính 8–12 giờ)

VC-18; `AGENT_GUIDE.md` (1–2 trang, phục vụ luôn qua MCP dưới dạng resource `vansoncraft://guide` và nhắc tới trong `initialize`); `CHANGELOG.md` (repo chưa có); `docs/mcp.md`; các tài liệu tiến độ theo AGENTS.md; `cargo xtask version set 0.26.0`; kết quả bộ bài vẽ chuẩn; báo cáo cuối.

**Tổng ước tính: 62–98 giờ agent.** Đợt C co giãn được: nếu thiếu thời gian, ưu tiên những thứ mà bộ bài vẽ chuẩn cần.

## 3. Phòng dev: ai làm gì, chạy song song đến đâu

**Giới hạn thật của môi trường đợt này:**
- Linux, 4 nhân, khoảng 6 GB đĩa trống.
- Mỗi bản build engine tốn khoảng 7 phút.
- Không có Windows, không có Claude Desktop.

Vì vậy **khâu viết code đi tuần tự** trên một thư mục build. Mỗi agent cần một target riêng khoảng 30 GB, nên không thể build song song. Song song được ở khâu đọc, thiết kế, review, viết tài liệu và chạy bài vẽ.

| Vai trò | Ai | Làm gì |
|---|---|---|
| Tech Lead | tôi | kế hoạch, chia việc, viết code các PR A1–A4 theo thứ tự, gộp kết quả, review cuối mọi diff, giữ tương thích ngược |
| Kiến trúc sư | agent con, chạy trước mỗi đợt | ADR trong `docs/adr/`: 0001 radial fit, 0002 `request_id` và idempotency, 0003 `vansoncraft-agents` + MSI custom action + `--launch`, 0004 đánh dấu round-trip SVG (`data-vc-*`), 0005 `find_command`/`howto` |
| Engine & Render, MCP & Agent DX, Chữ & Nhập/Xuất, Installer & DevOps | agent con, **mỗi lúc một agent** dùng chung thư mục build, mỗi agent chỉ sửa crate mình phụ trách | code + test cho PR của mình |
| Reviewer chéo | agent con độc lập, chạy song song với PR kế tiếp | đọc diff mà không biết kết luận của người viết: identifier có thật, test đỏ khi bỏ fix, không có panic, không đổi thứ không liên quan |
| QA tự động | agent con | mở rộng `command_sweep`, `protocol_props`, `import_fuzz` cho tham số và tool mới |
| Designer-agent | agent con, **chỉ gọi MCP** bằng một client JSON-RPC nhỏ (headless, và app dưới Xvfb ở chế độ remote) | bộ bài vẽ chuẩn, nhật ký lỗi kiểu buổi 13/11 |
| Tài liệu | agent con, đợt D | AGENT_GUIDE, CHANGELOG, docs/mcp.md |

**Cổng chất lượng trước mỗi commit:** fmt, clippy `-D warnings` và test của các crate bị đụng, `cargo xtask layers|assets|brands`, `cargo check -p vansoncraft-engine --target wasm32-unknown-unknown`. Toàn bộ `cargo xtask ci` (clippy và test cả workspace, wasm đầy đủ) **không chạy nổi ở đây vì thiếu đĩa**; mỗi PR dựa vào CI GitHub và chỉ chuyển ready khi CI xanh.

## 4. Quyết định cần anh Sơn chốt

Nếu anh không trả lời, tôi làm theo phương án **in đậm**.

| # | Câu hỏi | Đề xuất |
|---|---|---|
| Q1 | Mỗi đợt một nhánh/PR riêng, hay dồn vào nhánh `claude/clever-dijkstra-2o2vgb` hiện có? | **Một PR nháp cho mỗi đợt trên nhánh hiện có.** Commit nhỏ, mỗi commit một ID. Anh merge xong thì đợt sau bắt đầu lại từ `main`. Nếu anh cho phép thêm nhánh thì A1–A4 có thể review song song. |
| Q2 | Claude Desktop khởi động khi app chưa mở (VC-17) | **`--launch`:** server luôn chạy, chỉ mở app khi agent gọi lệnh đầu tiên cần đến app. Không mở cổng điều khiển mặc định cho shortcut menu Start. |
| Q3 | Gradient radial mặc định khớp elip (VC-08) cho cả UI? | **Chỉ lệnh/MCP mặc định elip.** Panel Gradient giữ vòng tròn (aspect 100%), theo tài liệu công khai của ứng dụng tham chiếu (ADR 0001 sẽ trích URL; nếu tài liệu nói khác thì theo tài liệu). Đây là lựa chọn riêng của VansonCraft, ghi trong ADR. |
| Q4 | `open_file` trên file đang mở ở headless (VC-10) | **Thống nhất với app:** kích hoạt và trả `alreadyOpen: true`; muốn đọc lại đĩa thì dùng `reload: true`. Headless hiện mở bản thứ hai từ đĩa, nên đây là thay đổi hành vi; ghi vào CHANGELOG. |
| Q5 | Phát hành 0.26.0 | **Tôi chuẩn bị đến bước workflow Release chạy thử xanh.** Bấm "publish" là việc của anh (quy tắc 8). Bản vẫn chưa ký số như 0.25.0, trừ khi anh có chứng chỉ. |
| Q6 | MSI tự ghi cấu hình của Claude Code (`~/.claude.json`) và Codex | **Có, khi phát hiện client và checkbox đang bật.** Có bản sao lưu, giữ nguyên định dạng, gỡ cài đặt thì xoá đúng mục mình ghi. |

## 5. Bộ bài vẽ chuẩn

Designer-agent chạy 5 bài chỉ qua MCP, trên 0.25.0 (gói Linux tải từ trang release) và trên bản build mới:
1. Poster "Phố cổ Hội An lúc hoàng hôn".
2. Logo monogram quán cà phê.
3. Bộ 4 icon line trên lưới 24 px.
4. Danh thiếp 2 mặt có bleed.
5. Huy hiệu tròn có chữ trên path.

Ghi cho từng bài: số lệnh lỗi, số chỗ phải đoán (gọi `command_list`/`find_command` để tìm id, hay gọi sai khoá), tổng `elapsedMs`, kết quả lint, round-trip.

Bài đạt khi:
- không còn lỗi chặn hoặc nặng;
- round-trip `.vansoncraft` lệch 0 pixel;
- round-trip SVG lệch kích thước chữ < 0,5 pt;
- lint sạch;
- không phải đoán id lệnh nào.

Ảnh PNG và số liệu lưu ở `examples/benchmark/`: chỉ ảnh nhỏ, có dòng trong `ASSETS.md`, không commit fixture lớn.

**Khác với buổi 13/11:** ở đây không có Windows nên không có Sitka. Bài poster dùng font kèm theo có đủ dấu tiếng Việt (Source Serif 4, Source Sans 3). Phần Sitka của VC-11 được kiểm bằng font tổng hợp trong test, và bằng một lần chạy thật trên máy Windows của anh.

## 6. Rủi ro lớn nhất

1. **Không có Windows và Claude Desktop ở đây.** VC-01/02/03/05 chỉ được kiểm bằng script trên runner Windows Server 2025, chưa phải trên máy Windows 10/11 có Claude Desktop thật. Cách đỡ: smoke MSI dựng thư mục `%APPDATA%\Claude` giả; anh chạy thử một lần trên máy thật trước khi xuất bản.
2. **Sửa cấu hình của người dùng lúc cài đặt.** Một custom action ghi hỏng `claude_desktop_config.json` sẽ làm Claude Desktop mất mọi server. Cách đỡ:
   - VC-04 (sửa theo văn bản, so từng byte) làm trước;
   - có bản sao lưu;
   - file không đọc được thì bỏ qua, không ghi đè;
   - action `Return="ignore"`, nên cài đặt không bao giờ hỏng vì nó;
   - fuzz bộ sửa JSON.
3. **Đổi mặc định làm đổi kết quả của agent hoặc người đang dùng** (radial fit, `open_file` ở headless). Cách đỡ:
   - file cũ không đổi một pixel (hình học được ghim lúc chạy lệnh, không thêm trường);
   - UI giữ hành vi cũ;
   - khoá cũ của MCP giữ nguyên, chỉ thêm khoá mới;
   - mọi thay đổi hành vi ghi trong CHANGELOG.

Các rủi ro khác:
- Đĩa và CPU hạn chế nên vòng lặp chậm và không chạy được CI đầy đủ: dựa vào CI GitHub.
- Bộ đệm idempotency nằm trong RAM của app, nên mất khi app khởi động lại. Khi đó agent được báo "app đã khởi động lại" nhờ cơ chế `instance` sẵn có.
- Phạm vi đợt C rộng: ưu tiên theo lỗi mà bộ bài vẽ chuẩn bắt được.

## 7. Giả định (sẽ kiểm lại khi có dữ liệu)

- **G1.** Buổi 13/11 chạy trên Windows 11, ở chế độ app (`--connect`). VC-06 chỉ xảy ra ở chế độ này: headless luôn có sẵn một tài liệu.
- **G2.** "Device … disconnected before responding" là câu của client khi đường stdio đứt; server không nhìn thấy nó.
- **G3.** Claude Desktop lưu extension trong thư mục cấu hình của nó (`Claude Extensions\<id>\manifest.json`, `extensions-installations.json`). Doctor đọc theo kiểu phòng thủ; cần kiểm trên máy thật.
- **G4.** Chưa biết Sitka trên Windows 11 là TTC tĩnh hay font variable; xử lý và test cả hai đường.
- **G5.** Số object "160 → 702" là `Node::count`, tính cả layer và từng con của compound.
- **G6.** Mọi hành vi tham chiếu chỉ lấy từ tài liệu công khai, có trích URL. Không mở, chạy hay đo ứng dụng của Adobe (quy tắc clean-room).

## 8. Lịch sử

| Ngày | Thay đổi |
|---|---|
| 2026-11-28 | Bản 1: trinh sát, bảng trạng thái (thêm VC-16…VC-19 phát hiện khi trinh sát), đợt A–D, câu hỏi Q1–Q6 |
