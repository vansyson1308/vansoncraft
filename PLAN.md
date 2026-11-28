# Kế hoạch 0.26.0: agent vẽ chắc tay qua MCP

> **Trạng thái:** bản 2, đã duyệt (2026-11-28), chế độ tự chạy đến bản 0.26.0. **Bản 1:**
> trinh sát, viết trước khi code. **Nguồn:** buổi dùng thử 0.25.0 ngày 2026-11-13 (poster "Phố cổ
> Hội An lúc hoàng hôn") và trinh sát code ở `main` (d6fa94a8). Mỗi nguyên nhân dưới đây đã được
> đối chiếu trong code; bốn lỗi (VC-08, VC-09, VC-10, VC-16) đã được tái hiện bằng MCP headless
> trên bản build `main`.

Thước đo của mọi quyết định: **việc này giúp agent vẽ đẹp hơn, chắc hơn, nhanh hơn không?**

## 0. Chế độ làm việc (bản 2)

- **Tự chạy đến cuối.** Tôi làm trọn đợt A → B → C → D, tự squash-merge từng PR khi đủ điều kiện ở mục 0.2, và tự phát hành 0.26.0. Anh Sơn nghiệm thu một lần ở bản cuối.
- **Khi phải tự quyết:** chọn phương án an toàn và tương thích ngược, ghi lý do vào mục 9 (Nhật ký quyết định).
- **Báo cáo trong lúc chạy:** một tin ngắn (≤ 5 dòng) khi xong mỗi đợt.

### 0.1 Nhánh và PR

- Mỗi PR có nhánh riêng tách từ `main` mới nhất (`claude/vc-<đợt><số>-<tên>`) và chỉ chứa một nhóm ID.
- Commit nhỏ, mỗi commit một ID (`VC-08: …`).
- Đủ điều kiện thì squash-merge. PR sau rebase lên `main` mới.
- Không ghi công agent trong commit hay PR (quy tắc 12 của repo).

### 0.2 Điều kiện tự merge (đủ tất cả)

1. CI GitHub xanh toàn bộ. PR đụng `packaging/windows/**` thì workflow Release chạy thử (build, cài, gỡ MSI) cũng phải xanh.
2. Test tái hiện của từng ID đỏ trên `main`, xanh trên nhánh. Mô tả PR ghi tên test, kèm kết quả chạy cả hai phía.
3. Một agent reviewer độc lập đã duyệt diff, không còn ý kiến chặn. Kết luận của reviewer ghi trong mô tả PR.
4. Định dạng `.vansoncraft` không đổi theo kiểu phá tương thích. API MCP đã công bố không bị xoá hay đổi nghĩa (chỉ thêm; tên cũ giữ làm alias).
5. Không force-push `main`. Không tắt, bỏ qua hay hạ chuẩn test hoặc CI.

**Khi CI đỏ:** sửa tiếp. Cùng một nguyên nhân đỏ 3 lần không gỡ được thì tách phần đó ra, đánh ⏸ kèm lý do, merge phần còn lại, đi tiếp.

**Khi thiếu thứ anh chưa cấp** (chứng chỉ ký số, secret…): bỏ qua, đánh ⏸, không chặn cả dự án.

### 0.3 Ngân sách hiệu năng

Đo bằng `elapsedMs` trong bộ bài vẽ chuẩn, so 0.25.0 ↔ 0.26.0:
- lệnh vẽ thường < 200 ms;
- `render_preview` A4 1024 px < 1 s.

Ở đây không có GPU. Renderer là CPU (`vello_cpu`), nên số ở đây là cận trên của máy có GPU tích hợp.

### 0.4 Đĩa

Chỉ dọn cache build và `target/` của repo này, không xoá gì ngoài repo. Ngoại lệ đã làm ở bản 1, sẽ không lặp lại: các thư mục tạm `vansoncraft-testkit-*` trong `/tmp`, do test của repo tạo ra.

## 1. Bảng trạng thái VC-01 … VC-19

Cột "Test" là test viết **trước** khi sửa; nó phải đỏ trên `main` và xanh sau khi sửa.
Trạng thái: ☐ chưa làm · ◐ đang làm · ☑ đã sửa · ✗ không tái hiện được · ⏸ để lại (có lý do).

| ID | Mức | Tái hiện | Nguyên nhân đã xác minh | Hướng sửa (bản 2) | PR | Test | TT |
|---|---|---|---|---|---|---|---|
| VC-01 | Chặn | Đọc code (không có Windows ở đây) | MSI (`packaging/windows/vansoncraft.wxs`) không chạy `vansoncraft-cli` lần nào; `setup --apply` chỉ nhận `claude-desktop` (`apps/vansoncraft-cli/src/agents.rs:82`); app không có màn hình kết nối | Crate `vansoncraft-agents` dùng chung cho CLI và app. MSI có một checkbox cho mỗi client: Claude Desktop mặc định bật, Claude Code và Codex chỉ bật khi phát hiện có. Ưu tiên CLI chính thức của client (`claude mcp add --scope user …`, `codex mcp add …`; cú pháp kiểm bằng `--help` thật, không đoán); không có CLI thì sửa file theo văn bản (VC-04). Ghi `~/.claude.json` kiểu atomic (file tạm rồi rename), đọc lại để kiểm, thử lại có giới hạn, có bản sao lưu. Gỡ cài đặt chỉ xoá mục do chính mình ghi **và chưa bị sửa** (so hash lưu lúc ghi); đã sửa thì để nguyên, ghi log. Custom action `WixQuietExec` deferred, impersonated, `Return="ignore"`. Có thêm Help ▸ Connect AI… trong app | A4 | `agents` unit: phát hiện client, ghi/xoá đủ 3 client, so hash; `check-install-policy.ps1`: action, điều kiện và checkbox; `msi.ps1`: cài với cấu hình Claude giả, mục được ghi, gỡ thì mục mất, mục đã sửa được giữ; egui frame test cho hộp thoại | ☐ |
| VC-17 *(mới)* | Nặng | Đọc code | `setup` ghi `mcp --connect 127.0.0.1:7979`, mà với `--connect` server **không khởi động** khi app chưa mở cổng (`apps/vansoncraft-cli/src/main.rs:337`); shortcut menu Start mở app **không** kèm `--control` (`vansoncraft.wxs:91`) | `--launch`, với 4 điều kiện của anh Sơn: (1) **không bao giờ mở cửa sổ thứ hai**: app đã chạy mà không có cổng thì lần chạy thứ hai với `--control` chuyển yêu cầu qua IPC một-phiên-bản; app đang chạy hỏi "Cho phép AI điều khiển?" và chỉ mở cổng khi người dùng đồng ý; (2) automation root mặc định `%USERPROFILE%\Documents\VansonCraft` (Linux/macOS: `~/Documents/VansonCraft`), ghi rõ vào cấu hình client, không nới rộng; (3) có `--no-launch`, `doctor` hiện chế độ đang dùng; (4) app đang khởi động thì lệnh chờ tối đa khoảng 20 s rồi trả lỗi kèm `hint`. Server `--connect` luôn khởi động, kể cả khi cổng đóng | A4 | `cli.rs`: server khởi động khi cổng đóng; `--launch` mở app giả; có app đang chạy thì không có tiến trình thứ hai; hết 20 s trả lỗi có `hint`; ui-egui: hộp thoại đồng ý, từ chối thì không mở cổng | ☐ |
| VC-08 | Nặng | **Có:** elip 140×330, stop cuối opacity 0: trên/dưới alpha 5/255, **trái/phải alpha 152/255** | `GradientGeom::fit` (`crates/color/src/gradient.rs:828`) dựng vòng tròn bán kính = nửa cạnh dài, `aspect: 1`; truyền riêng `aspect` vẫn sai vì bán kính giữ theo cạnh dài (`crates/engine/src/cmd/gradient.rs:484-494`) | `fit: "ellipse"\|"circle"` cho `paint.setFill/setStroke/editGradient/appearance.setItem`. Mặc định của lệnh là `ellipse`: hình học ghim lúc chạy lệnh (vector theo trục, aspect = h/w), nên **không đổi định dạng file**, file cũ vẽ y như trước. Panel Gradient truyền `fit: "circle"`. `doc_inspect` trả `fit` (VC-09). AGENT_GUIDE ghi khác biệt UI ↔ MCP | A1 | Elip 140×330: pixel ở biên alpha ≤ 8; vẫn khớp sau scale ngang 50%, xoay 30°, scale theo artboard; `aspect` không kèm vector cũng khớp; **file mẫu thật của repo** (`examples/*.vansoncraft`) vẽ trùng pixel trước/sau | ☐ |
| VC-16 *(mới)* | Nặng | **Có:** `gradient: {type: "radial"}` (sai khoá, đúng là `kind`) bị bỏ qua lặng lẽ, ra gradient **tuyến tính** | Kiểm tra khoá lạ chỉ áp ở tầng trên cùng của params (docs/mcp.md › Parameter keys), trừ các lệnh export/save | **Làm triệt để:** khoá lạ (kèm "did you mean …") được kiểm trong **mọi object lồng của mọi lệnh**, theo cấu trúc lấy từ chính chuỗi mô tả params mà engine đang dùng (`{gradient?: {kind?, stops?: [{offset, …}]}}`). Alias đã công bố (`name?\|title?`…) vẫn được nhận. Object mô tả là mở (đọc tuỳ ý) thì đánh dấu rõ và không kiểm. Mô tả nào thiếu khoá thì bổ sung, không nới kiểm | A1 | `gradient {type}` bị từ chối, gợi ý `kind`; `command_sweep` phủ **toàn catalogue**: với mỗi lệnh có object lồng, một khoá lạ ở từng tầng lồng đều bị từ chối và không đổi tài liệu; toàn bộ test hiện có (kể cả các lệnh UI tự gọi) vẫn xanh | ☐ |
| VC-10 | Nặng | **Có** (headless) | App: `try_activate_open_document` (`crates/ui-egui/src/io/open.rs:444`) chỉ chuyển tab, trả `activated: true`; headless lại mở **bản thứ hai** từ đĩa (`crates/mcp/src/headless.rs:357`), tức hai backend làm khác nhau | Hai backend chung một hành vi. File đang mở thì kích hoạt và trả `alreadyOpen: true, reloaded: false, uid, dirty, hint`. Với `reload: true`: tab sạch thì đọc lại từ đĩa, ra uid mới; tab đang dirty thì **từ chối** kèm `hint` ("lưu trước, hoặc truyền `discardChanges: true`"). Có `discardChanges: true` mới nạp lại, và phản hồi ghi `discardedChanges: true`. Không bao giờ mở hai tab cùng một path | A2 | `mcp/tests/fileio.rs` (headless + app giả): `alreadyOpen`; `reload` đổi uid và đọc nội dung đĩa; dirty mà không có `discardChanges` thì bị từ chối, tài liệu không đổi; có `discardChanges` thì nạp lại và báo đã bỏ thay đổi; `ui-egui/tests/home.rs` | ☐ |
| VC-11 | Nặng | Đọc code (Sitka chỉ có trên Windows) | (1) Xuất SVG chỉ ghi family điển hình + weight/slant (`crates/svg/src/css.rs:137-147`), mất kiểu "Banner Bold". Khi nhập: chỉ lấy family đầu tiên (`crates/svg/src/import/text.rs:858`), dựng một tên kiểu chung chung, rồi `FontDb::find` chọn mặt **đầu tiên** cùng weight, bỏ qua optical size. (2) Khi nhập, mọi `<path>` nhiều subpath bị tách thành Compound + N con (`crates/svg/src/import/importer.rs:736`); chữ có fill cấp object được xuất thành group + outline + text. (3) Không ghi đơn vị; SVG không đơn vị nhập thành Pixels (`crates/svg/src/import/layers.rs:89`). Export As SVG luôn bỏ dữ liệu chỉnh sửa (`crates/ui-egui/src/dialogs/svg_options.rs:117`) | **Xuất:** `font-family="'Sitka Banner', Sitka, serif"` (family cũ trước, family điển hình sau, generic đúng loại), weight/style, cùng `data-vc-family`, `data-vc-style`, `data-vc-psname`; named instance ghi `font-variation-settings` của nó; `data-vc-path`, `data-vc-role`, `data-vc-units`. `export` qua MCP **mặc định giữ `data-vc-*`**, `clean: true` để bỏ. **Nhập:** ưu tiên `data-vc-*`, sau đó tên PostScript, alias family cũ, rồi thử lần lượt các family trong danh sách | A3 | `svg/tests/it/roundtrip_faces.rs`: font optical-size **tổng hợp trong test** (không commit font), độ rộng chữ lệch < 0,5 pt; số object bằng nhau hoặc có giải thích; đơn vị giữ nguyên; bộ round-trip SVG/PDF/AI chạy chung một tài liệu mẫu; mở file `.vansoncraft` **định dạng 1–4** cũ rồi round-trip | ☐ |
| VC-15 | Nặng | Đọc code | Câu "Device … disconnected" **không có trong repo**: client báo khi đường stdio đứt. Không có khoá idempotency; `Remote` không bao giờ phát lại request (`crates/mcp/src/backend.rs:302-352`) | Mọi tool nhận `request_id` tuỳ chọn, chuyển thành `requestId` trong control request. **App** giữ vòng đệm (256 mục, 10 phút): `requestId → {reply, uid, revision}`. Gửi trùng id thì trả kết quả cũ kèm `replayed: true`; request đó đang chạy thì chờ. Headless giữ bộ đệm như vậy trong tiến trình. `doc_inspect` trả `lastRequestId`, `recentRequests`. Mô tả mọi tool ghi nói rõ "nên truyền `request_id`". AGENT_GUIDE có quy trình: mất kết nối → `doc_inspect` xem `recentRequests` → gửi lại cùng id | A2 | `ui-egui/control/tests.rs`: `edit.undo` gửi 2 lần cùng id chỉ undo 1 lần; MCP qua app giả: **hai tiến trình server khác nhau** gửi cùng id thì lệnh chỉ chạy một lần (`replayed: true`); headless tương tự | ☐ |
| VC-06 | Nhẹ → **Nặng** ở chế độ app | Đọc code | `document.inspect` dùng `has_doc` (`crates/engine/src/cmd.rs:196`). **Hệ quả nặng:** sau khi app khởi động lại, `stale` chỉ được xoá khi `document.inspect` thành công (`crates/mcp/src/backend.rs:343`), nên app chưa có tài liệu thì agent bị khoá mọi lệnh ghi, kể cả `open_file` | `document.inspect` luôn chạy được: không có tài liệu thì trả `documentOpen: false, documents: [], backend, app`; có thì thêm `documents: [{uid, title, path, dirty, active}]`. `stale` được xoá cả khi inspect trả "không có tài liệu" | A2 | Inspect khi chưa có tài liệu trả `backend` + `documents: []`; app giả khởi động lại không có tài liệu → inspect → `open_file` chạy được | ☐ |
| VC-09 | Nhẹ | **Có:** `"fill": "Radial gradient"` | `node_summary_opts` ghi `Paint::label()` (`crates/engine/src/inspect.rs:78`) | Thêm `fillPaint` / `strokePaint` cùng dạng input của `paint.setFill` (kind, `fit`, stops kèm opacity/midpoint, angle, start, end, aspect %, focal, method, spread, swatch; pattern: tên, transform); giữ `fill` dạng nhãn cho tương thích | B | Inspect → setFill với chính giá trị đó cho ra tài liệu giống hệt | ☐ |
| VC-12 | Nhẹ | Đọc code | `expect_document` chỉ có ở `command_run`, `run_command`, `command_batch`, `invoke_menu` (`crates/mcp/src/tools/definitions.rs:113-339`) | Một chỗ trong `dispatch()` bọc backend bằng `Pinned` cho **mọi** tool ghi file hoặc đổi tài liệu; `app.save` vào `Pinned`; app và headless kiểm cho `app.save` | B | Test bảng: mỗi tool ghi, gọi với uid sai → `isError`, tài liệu và đĩa không đổi | ☐ |
| VC-13 | Nhẹ | Đọc code | Không có đo thời gian | `elapsedMs` trong `_meta` **và** trong JSON text (client có thể không đưa `_meta` cho model); `command_batch` ghi `elapsedMs` từng bước; lệnh > 5 s ghi cảnh báo (log MCP + stderr) | B | Mọi tool trả `elapsedMs`; lệnh giả chậm sinh cảnh báo | ☐ |
| VC-14 | Nhẹ | Đọc code | `command_list` chỉ tìm chuỗi con, không xếp hạng; catalogue 1451 mục, khoảng 810 KB | `find_command(intent)`: tách từ, bỏ dấu ("nhom" khớp "Nhóm"); chấm điểm trên id, nhãn, menu, nhãn tiếng Việt (sinh từ `crates/ui-egui/src/i18n/vi.tsv` bằng `cargo xtask ui-commands`) và từ đồng nghĩa EN/VI; trả 3–5 id, kèm ví dụ gọi **đã chạy thử trong test** | B | Bộ câu ý định EN/VI: id đúng nằm trong top 3; mọi ví dụ chạy được | ☐ |
| VC-02 | Nhẹ | Đọc code | Không có `ARPINSTALLLOCATION` (`vansoncraft.wxs:12-15`) | `SetProperty ARPINSTALLLOCATION=[INSTALLFOLDER]` sau `CostFinalize` (execute sequence) | A4 | `check-install-policy.ps1`; `msi.ps1`: `InstallLocation` = thư mục cài | ☐ |
| VC-03 | Nhẹ | Đọc code (hành vi Windows) | Windows thử lại SYN tới cổng loopback đóng (khoảng 2 s), nên timeout 800 ms ra `TimedOut`; `connect_verified` làm mất `ErrorKind` (`crates/mcp/src/backend.rs:94-102`) | Lỗi có kiểu; trên loopback, `TimedOut`/`Refused` báo "app chưa chạy với `--control 7979`"; doctor trả lời < 1 s | A4 | Unit test phân loại lỗi; doctor với cổng đóng < 1 s, đúng câu | ☐ |
| VC-04 | Nhẹ | Đọc code (code tự thừa nhận, `agents.rs:333`) | `serde_json` không giữ thứ tự khoá; ghi lại bằng `to_string_pretty` làm mất BOM, CRLF và thụt lề | Sửa JSON **theo văn bản**: chỉ thay hoặc chèn `mcpServers.vansoncraft`, giữ nguyên phần còn lại | A4 (trước VC-01) | So từng byte; proptest với JSON ngẫu nhiên | ☐ |
| VC-05 | Nhẹ | Đọc code | Doctor không đọc gì về Extensions | Doctor liệt kê extension (chỉ đọc) và đánh dấu cái nào chạy `vansoncraft-cli` | A4 | Cây thư mục giả | ☐ |
| VC-07 | Cần xác minh | **Không phải lỗi** | Bản cài chỉ kèm **một** file tĩnh `assets/fonts/SourceSerif4-Regular.ttf`, không có `fvar`; font variable cài trên máy vẫn được liệt kê theo named instance | Không sửa engine. `text.fontList` thêm `variable` và `source: bundled\|system` | B | Font variable tổng hợp liệt kê đủ instance và trục | ✗ (hành vi đúng) |
| VC-18 *(mới)* | Nhẹ | Đọc code | `vansoncraft.exe` là chương trình GUI nên `--help` gõ trong console không hiện gì; README và `--help` chưa nói rõ exe nào là server MCP | `--help` gắn vào console cha; `--help` của cả hai ghi: **server MCP là `vansoncraft-cli.exe`**, app có cửa sổ là `vansoncraft.exe`; menu Start có mục "VansonCraft – kết nối AI" | D | `--help` chứa câu đó; `msi.ps1` kiểm shortcut | ☐ |
| VC-19 *(mới)* | Nhẹ | Đọc code | `doc_inspect {}` trả cả cây (buổi 13/11: 86 KB) | `doc_inspect {mode: "summary"}`: đếm theo layer/kind, khoảng 1–2 KB | B | 500 object: summary < 4 KB, đủ khoá | ☐ |

## 2. Thứ tự làm

Mỗi đợt kết thúc bằng một lượt chạy bộ bài vẽ chuẩn (mục 5). Lỗi mới từ lượt đó được đưa vào bảng trên.

### Đợt A: lỗi chặn và nặng (ước tính 26–40 giờ agent)

| PR | Việc | Crate | Phụ thuộc | Ước tính |
|---|---|---|---|---|
| A1 | VC-08, VC-16 | color, engine, ui-egui (panel Gradient) | — | 5–8 h |
| A2 | VC-06 (+ khoá `stale`), VC-10, VC-15 | engine (inspect), mcp, ui-egui (control, io) | VC-06 trước VC-15 (`lastRequestId` nằm trong inspect) | 6–9 h |
| A3 | VC-11 + bộ test round-trip SVG/PDF/AI (+ định dạng 1–4) | svg, text, engine, mcp (`export`) | — | 7–11 h |
| A4 | VC-04 → VC-01 + VC-17 → VC-02, VC-03, VC-05 | crate mới `vansoncraft-agents`, cli, app, ui-egui, packaging/windows | VC-04 trước VC-01 | 8–12 h |

### Đợt B: Agent DX (ước tính 14–22 giờ)

VC-09, VC-12, VC-13, VC-14, VC-19, VC-07 (thông tin font), cộng:
- `howto(topic)`: công thức ngắn, mỗi công thức là một test chạy thật.
- `hint` và `related` trong mọi lỗi.
- `command_batch {dry_run: true}`: báo trước, không đổi gì.
- `doc_diff(revA, revB)`.
- `checkpoint.create` / `checkpoint.restore`.
- `doc_lint`.

### Đợt C: năng lực vẽ (ước tính 18–30 giờ)

Đã có sẵn, chỉ cần công thức và ví dụ: `object.repeat.radial|mirror|grid`, `object.objectsOnPath.*`, `object.path.smooth|simplify`, `path.curvature`, `type.createOutlines`, `recolor.*`, `stylize.outerGlow|innerGlow|dropShadow|feather`, `document.compare`, `study.*`.

Làm mới:
- `path.create {through}` (Catmull-Rom → Bézier);
- `effect.preset {glow|softShadow|rimLight}`;
- `guide.layout {golden|thirds|circles|ratio}`;
- `font.coverage(family, "vi")`;
- preset artboard (logo, icon, favicon, social, A4/A3, danh thiếp 90×54 mm có bleed);
- `study.legibility`, `study.contrast`;
- `export.pack`;
- `render_preview {overlay}`.

### Đợt D: đánh bóng và phát hành (ước tính 8–12 giờ)

- VC-18.
- `AGENT_GUIDE.md`, cũng phục vụ qua MCP dưới dạng resource `vansoncraft://guide`.
- `CHANGELOG.md`, `docs/mcp.md` và các tài liệu tiến độ.
- Một PR CI riêng: thêm smoke MSI trên `windows-2022` (Server 2022, gần Windows 10 nhất trong các runner có sẵn).
- `cargo xtask version set 0.26.0`, workflow Release, bộ bài vẽ chuẩn, báo cáo cuối.

**Tổng ước tính: 66–104 giờ agent.** Đợt C co giãn được, ưu tiên theo những gì bộ bài vẽ cần.

## 3. Phòng dev: ai làm gì, chạy song song đến đâu

Giới hạn thật của môi trường:
- Linux, 4 nhân, khoảng 6 GB đĩa trống;
- build engine khoảng 7 phút;
- CI GitHub khoảng 70 phút một lượt;
- không có Windows, không có Claude Desktop.

Vì vậy **khâu viết code đi tuần tự**, trên một thư mục build. Trong lúc CI của PR trước chạy, tôi viết PR kế tiếp trên nhánh của nó.

| Vai trò | Ai | Làm gì |
|---|---|---|
| Tech Lead | tôi | kế hoạch, code các PR theo thứ tự, gộp, review cuối, giữ tương thích ngược, merge |
| Kiến trúc sư | agent con, trước mỗi đợt | ADR trong `docs/adr/`: 0001 radial fit, 0002 `request_id`, 0003 `vansoncraft-agents` + MSI + `--launch`, 0004 đánh dấu round-trip SVG, 0005 khoá lồng (VC-16), 0006 `find_command`/`howto` |
| Reviewer chéo | agent con độc lập, mỗi PR một lượt | đọc diff mà không biết kết luận của người viết: identifier có thật, test đỏ khi bỏ fix, không panic, không đổi thứ không liên quan, tương thích ngược |
| QA tự động | agent con | mở rộng `command_sweep`, `protocol_props`, `import_fuzz` |
| Designer-agent | agent con, **chỉ gọi MCP** bằng một client JSON-RPC nhỏ (headless; app dưới Xvfb ở chế độ remote) | bộ bài vẽ chuẩn, nhật ký lỗi |
| Tài liệu | agent con, đợt D | AGENT_GUIDE, CHANGELOG, docs/mcp.md |

**Cổng chất lượng trước mỗi commit:**
- fmt;
- clippy `-D warnings` và test của các crate bị đụng;
- `cargo xtask layers|assets|brands`;
- `cargo check -p vansoncraft-engine --target wasm32-unknown-unknown`.

Toàn bộ `cargo xtask ci` thì dựa vào CI GitHub.

## 4. Quyết định Q1–Q6 (đã chốt 2026-11-28)

| # | Chốt |
|---|---|
| Q1 | Mỗi PR một nhánh riêng tách từ `main`; tự squash-merge khi đủ mục 0.2; PR sau rebase lên `main` |
| Q2 | `--launch`, với 4 điều kiện ở dòng VC-17 |
| Q3 | Lệnh/MCP mặc định khớp elip, UI giữ vòng tròn. `doc_inspect` trả `fit`; AGENT_GUIDE ghi khác biệt UI ↔ MCP; có test biến đổi và test file mẫu thật |
| Q4 | `alreadyOpen` + `reload`. Tab dirty thì từ chối, trừ khi có `discardChanges: true`. Không mở hai tab cùng path |
| Q5 | Anh Sơn cho phép tôi tự phát hành 0.26.0 (ngoại lệ có chủ đích với quy tắc 8). GitHub release `v0.26.0`, đủ MSI + CLI, kèm SHA256; release notes ghi rõ chưa ký số nên SmartScreen sẽ cảnh báo. Tôi chọn **pre-release**, lý do ở mục 9 (Q5a) |
| Q6 | Mỗi client một checkbox; ưu tiên CLI chính thức; ghi atomic, đọc lại kiểm, sao lưu; gỡ cài đặt so hash |

## 5. Bộ bài vẽ chuẩn

Designer-agent chạy 5 bài chỉ qua MCP, trên 0.25.0 (gói Linux tải từ trang release) và trên bản mới:
1. Poster "Phố cổ Hội An lúc hoàng hôn".
2. Logo monogram quán cà phê (lưới tròn, đối xứng, `export.pack`, đọc được ở 16 px).
3. Bộ 4 icon line trên lưới 24 px.
4. Danh thiếp 2 mặt 90×54 mm có bleed, xuất PDF in.
5. Huy hiệu tròn có chữ trên path.

Ghi cho từng bài:
- số lệnh lỗi;
- số chỗ phải đoán (tìm id, gọi sai khoá);
- tổng `elapsedMs`, kèm số lệnh vượt 200 ms và thời gian `render_preview`;
- kết quả lint;
- round-trip.

Bài đạt khi:
- không còn lỗi chặn hoặc nặng;
- round-trip `.vansoncraft` lệch 0 pixel;
- round-trip SVG lệch kích thước chữ < 0,5 pt;
- lint sạch;
- không phải đoán id lệnh nào.

Ảnh lưu ở `examples/benchmark/`: ảnh nhỏ, mỗi ảnh có dòng trong `ASSETS.md`.

Ở đây không có Sitka: poster dùng font kèm theo có đủ dấu tiếng Việt. Phần Sitka của VC-11 được kiểm bằng font tổng hợp trong test, và trên máy Windows thật ở bước nghiệm thu.

## 6. Rủi ro lớn nhất

1. **Không có Windows và Claude Desktop ở đây.** VC-01/02/03/05/17 chỉ được kiểm bằng script trên runner Windows Server, chưa phải trên máy Windows 10/11 có Claude Desktop thật. Đỡ bằng: smoke MSI có cấu hình Claude giả; checklist nghiệm thu trên máy thật.
2. **Sửa cấu hình người dùng lúc cài đặt.** Đỡ bằng:
   - VC-04 làm trước;
   - ưu tiên CLI chính thức của client;
   - ghi atomic, đọc lại kiểm, có bản sao lưu;
   - file không đọc được thì không ghi;
   - action `Return="ignore"`;
   - fuzz.
3. **Đổi mặc định làm đổi kết quả** (radial fit, `open_file` ở headless, kiểm khoá lồng có thể từ chối lệnh trước đây vẫn chạy). Đỡ bằng:
   - file cũ không đổi một pixel;
   - UI giữ hành vi cũ;
   - chỉ thêm khoá mới;
   - alias đã công bố vẫn được nhận;
   - mọi thay đổi hành vi ghi trong CHANGELOG.

Các rủi ro khác:
- Vòng lặp chậm vì đĩa và CPU hạn chế, CI mất khoảng 70 phút một lượt.
- Bộ đệm idempotency mất khi app khởi động lại; agent được báo nhờ cơ chế `instance`.
- IPC một-phiên-bản là mã mới trên Windows (named pipe hoặc cổng loopback cố định).
- Phạm vi đợt C rộng.

## 7. Giả định (sẽ kiểm lại khi có dữ liệu)

- **G1.** Máy anh Sơn chạy Windows; chưa rõ bản 10 hay 11. Test trên `windows-2025` (gần Windows 11), và thêm `windows-2022` (gần Windows 10) ở PR CI của đợt D. Buổi 13/11 chạy ở chế độ app (`--connect`): VC-06 chỉ xảy ra ở chế độ này.
- **G2.** "Device … disconnected before responding" là câu của client khi đường stdio đứt.
- **G3.** Extension của Claude Desktop nằm trong thư mục cấu hình của nó (`Claude Extensions\<id>\manifest.json`, `extensions-installations.json`). Doctor đọc theo kiểu phòng thủ.
- **G4.** Chưa biết Sitka trên Windows là TTC tĩnh hay font variable; test cả hai đường.
- **G5.** Số object "160 → 702" là `Node::count`, tính cả layer và con của compound.
- **G6.** Mọi hành vi tham chiếu chỉ lấy từ tài liệu công khai, có trích URL. Không mở, chạy hay đo ứng dụng của Adobe.

## 8. Lịch sử

| Ngày | Thay đổi |
|---|---|
| 2026-11-28 | Bản 1: trinh sát, bảng trạng thái (thêm VC-16…VC-19), đợt A–D, câu hỏi Q1–Q6 |
| 2026-11-28 | Bản 2: đã duyệt; chế độ tự chạy (mục 0), điều kiện merge, Q1–Q6 chốt kèm điều kiện, VC-16 phủ mọi object lồng, VC-15 dùng được qua nhiều tiến trình server, VC-11 `data-vc-*` mặc định và round-trip định dạng 1–4, ngân sách hiệu năng, nhật ký quyết định |

## 9. Nhật ký quyết định tự chọn

| # | Ngày | Quyết định | Lý do |
|---|---|---|---|
| Q5a | 2026-11-28 | 0.26.0 phát hành dạng **pre-release** | Mục 4 của phê duyệt ghi "pre-release v0.26.0 đã đăng". Pre-release không thành "latest" và updater trong app không đẩy nó cho mọi người dùng; với bản chưa ký số, cách này an toàn hơn. Workflow Release mặc định `prerelease: true` |
| D-1 | 2026-11-28 | Cấu trúc khoá lồng của VC-16 lấy từ chuỗi mô tả params sẵn có, không viết schema mới | Engine đã kiểm tầng trên cùng theo chuỗi này (docs/mcp.md › Parameter keys). Một nguồn duy nhất thì tài liệu và hành vi không lệch nhau; mô tả thiếu khoá thì sửa mô tả, nhờ đó agent đọc cũng thấy đủ |
