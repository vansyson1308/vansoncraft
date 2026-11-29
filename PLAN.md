# Kế hoạch 0.26.0: agent vẽ chắc tay qua MCP

> **In English:** the plan and status table for 0.26.0. It is built from the maintainer's trial of
> 0.25.0, in which an agent drew an A4 poster over MCP, and lists the defects it found (VC-01 to
> VC-15) plus those found while reading the code (VC-16 to VC-19). For each defect it gives:
> - the cause, located in the code;
> - the fix;
> - the test written first;
> - its status.
>
> The work goes in four batches:
> - A: blocking and serious defects;
> - B: agent tooling;
> - C: drawing commands;
> - D: polish and the 0.26.0 release.
>
> The rest is in Vietnamese, the maintainer's language. Code, ADRs (`docs/adr/`) and the other
> docs stay in English.

> **Trạng thái:** bản 2 (2026-11-28), đã được người bảo trì (@vansyson1308) duyệt cùng chế độ tự
> chạy đến 0.26.0. Bản 2 có sửa theo review độc lập của PR #5. **0.26.0 đã phát hành** dạng
> pre-release ngày 2026-11-29 (https://github.com/vansyson1308/vansoncraft/releases/tag/v0.26.0, run
> 46242020234): 16 mục ☑, 3 mục ◐ (VC-01, VC-16, VC-18); phần chưa làm của ba mục ◐ ghi ⏸ ở cột Trạng thái
> của mục 1. Kết quả bộ bài vẽ chuẩn ở mục 5.
> **Nguồn:** buổi dùng thử 0.25.0 do người bảo trì thực hiện. Hiện tượng trong bảng được chép
> nguyên văn từ báo cáo đó. Mọi nguyên nhân đều đã được đối chiếu trong code ở `main` (d6fa94a8);
> bốn lỗi (VC-08, VC-09, VC-10, VC-16) đã được tái hiện bằng MCP headless trên bản build `main`.

Thước đo của mọi quyết định: **việc này giúp agent vẽ đẹp hơn, chắc hơn, nhanh hơn không?**

## 0. Cách làm

- Đi lần lượt đợt A → B → C → D. Mỗi PR được squash-merge khi đủ điều kiện ở mục 0.2, rồi 0.26.0 được phát hành.
  Người bảo trì đã cho phép merge và phát hành theo cách này cho riêng loạt việc 0.26.0. Đây là ngoại lệ có chủ đích với quy tắc 8 của AGENTS.md.
- Gặp chỗ phải tự quyết thì chọn phương án an toàn và tương thích ngược, ghi lý do vào mục 9.

### 0.1 Nhánh và PR

- Mỗi PR có nhánh riêng tách từ `main` mới nhất và chỉ chứa một nhóm ID.
- Commit nhỏ, mỗi commit một ID (`VC-08: …`).
- PR sau rebase lên `main` khi PR trước đã merge.
- Commit và PR không ghi công agent (quy tắc 12).

### 0.2 Điều kiện merge (đủ tất cả)

1. CI GitHub xanh toàn bộ. PR đụng `packaging/windows/**` thì workflow Release chạy thử (build, cài, gỡ MSI) cũng phải xanh.
2. Test tái hiện của từng ID: đỏ trên `main`, xanh trên nhánh. Mô tả PR ghi tên test và kết quả chạy ở cả hai phía.
3. Một lượt review độc lập (người review chỉ đọc diff, không đọc lập luận của người viết) đã duyệt, không còn ý kiến chặn.
4. Định dạng `.vansoncraft` không đổi theo kiểu phá tương thích (định dạng 1–4 vẫn mở được, file cũ vẽ y như trước).
   API MCP đã công bố không bị xoá hay đổi nghĩa: chỉ thêm, tên cũ giữ làm alias.
   **Ngoại lệ đã được duyệt:**
   - VC-16 từ chối khoá viết sai, mà trước đây bị bỏ qua lặng lẽ.
   - VC-10 thống nhất `open_file` ở headless.

   Cả hai ghi trong CHANGELOG.
5. Không force-push `main`. Không tắt, bỏ qua hay hạ chuẩn test hoặc CI.

**CI đỏ:** sửa tiếp. Nếu cùng một nguyên nhân đỏ 3 lần không gỡ được thì tách phần đó ra, đánh ⏸ kèm lý do, merge phần còn lại.

**Thiếu thứ chưa được cấp** (chứng chỉ ký số, secret…): đánh ⏸, không chặn cả dự án.

### 0.3 Ngân sách hiệu năng

Đo bằng `elapsedMs` trong bộ bài vẽ chuẩn, so 0.25.0 ↔ 0.26.0:
- lệnh vẽ thường < 200 ms;
- `render_preview` A4 1024 px < 1 s.

Báo cáo ghi rõ số được đo trên máy nào (có GPU hay renderer CPU).

## 1. Bảng trạng thái VC-01 … VC-19

Cột "Test" là test viết **trước** khi sửa: nó đỏ trên `main` và xanh sau khi sửa.
Trạng thái: ☐ chưa làm · ◐ đang làm · ☑ đã sửa · ✗ không tái hiện được · ⏸ để lại (có lý do).

| ID | Mức | Tái hiện | Nguyên nhân đã xác minh | Hướng sửa | PR | Test | TT |
|---|---|---|---|---|---|---|---|
| VC-01 | Chặn | Đọc code (cần Windows) | MSI (`packaging/windows/vansoncraft.wxs`) không chạy `vansoncraft-cli` lần nào; `setup --apply` chỉ nhận `claude-desktop` (`apps/vansoncraft-cli/src/agents.rs:82`); app không có màn hình kết nối | Crate `vansoncraft-agents` dùng chung cho CLI và app. MSI có một checkbox cho mỗi client: Claude Desktop mặc định bật; Claude Code và Codex chỉ bật khi phát hiện có. Ưu tiên CLI chính thức của client (cú pháp kiểm bằng `--help` thật). Không có CLI thì sửa file theo văn bản (VC-04): ghi atomic, đọc lại để kiểm, thử lại có giới hạn, có bản sao lưu. Gỡ cài đặt chỉ xoá mục do chính mình ghi **và chưa bị sửa** (so hash). Custom action `WixSilentExec` deferred, impersonated, `Return="ignore"`, chỉ khi cài mới (không khi sửa chữa); với cài cho mọi người dùng, nó chỉ ghi cấu hình của người đang cài (ghi rõ trên màn hình). Thêm Help ▸ Connect AI… | A4 | [`packaging/smoke/msi.ps1`](packaging/smoke/msi.ps1) (cài MSI trên Windows sạch: cài đặt của Claude Desktop và Claude Code được cấy trước có mục `vansoncraft` với `--launch`; người dùng gỡ mục Claude Desktop rồi cài lại thì không bị nối lại, mục Claude Code giữ nguyên từng byte; gỡ thì các file về đúng từng byte); `check-install-policy.ps1`. Help ▸ Connect AI… để PR sau (D-8) | ◐ (A4b: MSI; Help ▸ Connect AI… ⏸, D-8) |
| VC-17 *(mới)* | Nặng | Đọc code | `setup` ghi `mcp --connect 127.0.0.1:7979`, mà khi app chưa mở cổng thì server **không khởi động** (`apps/vansoncraft-cli/src/main.rs:340`). Shortcut menu Start mở app **không** kèm `--control` (`vansoncraft.wxs:91`) | `--launch` (ADR 0003): (1) không bao giờ mở cửa sổ thứ hai (bảng dưới); (2) automation root mặc định `Documents/VansonCraft` của người dùng: `--launch` truyền root cho app nó khởi động, `app.identity` báo root app đang dùng, và server **từ chối** một app không có root hoặc có root rộng hơn cấu hình; (3) có `--no-launch`, `doctor` hiện chế độ; (4) app đang khởi động thì chờ tối đa khoảng 20 s rồi trả lỗi kèm `hint`. `--connect` vẫn giữ hai luật cũ: không lùi về headless, kiểm danh tính mỗi lần kết nối lại | A4 | [`mcp/src/tests/launch.rs`](crates/mcp/src/tests/launch.rs) (server lên không cần app; lời gọi đầu mở app một lần; app không giới hạn, rộng hơn hay cũ bị từ chối; hết thời gian chờ thì báo cách làm); [`single_instance.rs`](apps/vansoncraft/src/single_instance.rs) (lần mở cho agent hỏi app đang chạy); [`ui-egui/src/tests/agent_control.rs`](crates/ui-egui/src/tests/agent_control.rs) (Allow chỉ sau 0,5 s, không bao giờ từ automation) | ☑ (A4c) |
| VC-08 | Nặng | **Có:** elip 140×330, stop cuối opacity 0, sát biên 3 pt: trên/dưới alpha 5/255, **trái/phải alpha 152/255** | `GradientGeom::fit` (`crates/color/src/gradient.rs:823`) dựng vòng tròn bán kính bằng nửa cạnh dài, `aspect: 1`; truyền riêng `aspect` vẫn sai vì bán kính giữ theo cạnh dài (`crates/engine/src/cmd/gradient.rs:484-494`) | Thêm `fit: "circle"\|"ellipse"` (ADR 0001). **Engine giữ mặc định `circle`**, nên UI, journal, action đã ghi và script chạy y như cũ. **Lớp MCP** điền `fit: "ellipse"` khi agent không truyền. `fit` chỉ quyết định cách đặt một radial **chưa có vị trí**: sửa stops không ghim hình học mới, swatch gradient giữ vị trí của nó. `ellipse` ghim hình học lúc chạy lệnh (vector theo trục, aspect = h/w), không đổi định dạng file. `doc_inspect` trả `fit` (VC-09). AGENT_GUIDE ghi khác biệt UI ↔ MCP | A1 ([#6](https://github.com/vansyson1308/vansoncraft/pull/6)) | `tests::radial_fit` (engine), `tests::gradient::an_agents_radial_gradient_fits_the_ellipse_of_its_object` (mcp): pixel đậm nhất trong dải 2 px sát mép của elip 140×330 có alpha ≤ 24/255 (trên `main`: 151); sau scale ngang 50%, xoay 30° và scale theo artboard ≤ 40 (bán kính ngắn còn 26–35 pt, dải 2 px là 6–8% cuối của dải màu; trên `main`: 154); `aspect` không kèm vector cũng khớp; không có `fit` thì engine giữ vòng tròn; 7 file `examples/*.vansoncraft` xuất PNG trùng từng byte với `main` | ☑ |
| VC-16 *(mới)* | Nặng | **Có:** `gradient: {type: "radial"}` (sai khoá, đúng là `kind`) bị bỏ qua lặng lẽ, ra gradient **tuyến tính** | Hai tầng: (1) `paint.setFill`, `paint.editGradient`, `paint.setGradientGeom`, `appearance.setItem` và 121 lệnh khác nằm trong `UNCHECKED` (`crates/engine/src/cmd/params.rs:398`), vì mô tả của chúng chưa được chứng minh là đủ khoá; với các lệnh này, đến tầng trên cùng cũng không được kiểm. (2) Với các lệnh được kiểm, chỉ tầng trên cùng được kiểm (docs/mcp.md › Parameter keys), trừ các lệnh export/save và params của effect. Cơ chế schema có kiểu (`CommandSpec::schema`, `crates/engine/src/schemas.rs`) kiểm được mọi tầng, nhưng mới có 7 lệnh dùng | (a) Kiểm khoá lồng `{…}` / `[{…}]` cho mọi lệnh đã được kiểm, theo chính chuỗi mô tả params (ADR 0005); object có khoá là dữ liệu thì đánh dấu mở (`…`) ngay trong mô tả. (b) Dò code rồi đưa ra khỏi `UNCHECKED` các lệnh agent dùng nhiều nhất (paint, gradient, style chữ, transparency); số còn lại dò tiếp ở đợt B, và lệnh nào chưa dò kịp thì ghi ⏸. (c) `Session::replay` (journal, action đã ghi) vẫn bỏ qua kiểm khoá như hiện nay. (d) Gợi ý đồng nghĩa: `type`→`kind`, `colour`→`color`, `alpha`→`opacity`, `position`→`offset` | A1 ([#6](https://github.com/vansyson1308/vansoncraft/pull/6)) + B | `tests::params::a_misspelt_gradient_key_is_refused_with_the_key_it_meant` (trên `main`: được nhận), `every_object_inside_a_value_is_accounted_for` (toàn catalogue), `keys_inside_objects_are_checked_and_named_by_their_path`; replay vẫn chạy; toàn bộ test engine xanh. **A1:** `paint.setFill`/`setStroke` được kiểm, 18 object lồng được kiểm. **Còn lại (đợt B):** `paint.editGradient`, `appearance.setItem`, style chữ, transparency và các lệnh khác trong `UNCHECKED`; các object lồng còn "mở" vì chưa dò | ◐ (lệnh còn trong `UNCHECKED` ⏸: chưa dò kịp trước 0.26.0) |
| VC-10 | Nặng | **Có** (headless) | App: `try_activate_open_document` (`crates/ui-egui/src/io/open.rs:447`) chỉ chuyển tab, trả `activated: true`; headless mở **bản thứ hai** từ đĩa (`crates/mcp/src/headless.rs:357`) | Hai backend chung một hành vi. File đang mở → kích hoạt, trả `activated: true` (giữ khoá cũ) cùng `alreadyOpen: true, reloaded: false, uid, dirty, hint`. Với `reload: true`: tab sạch → đọc lại đĩa, uid mới; tab dirty → **từ chối** kèm `hint`, trừ khi có `discardChanges: true` (khi đó phản hồi ghi `discardedChanges: true`). Không bao giờ có hai tab cùng path | A2 ([#7](https://github.com/vansyson1308/vansoncraft/pull/7)) | `mcp/tests/fileio.rs` (headless + app giả); `crates/ui-egui/src/tests/home.rs` | ☑ |
| VC-11 | Nặng | Đọc code (Sitka chỉ có trên Windows) | (1) Xuất SVG chỉ ghi family điển hình + weight/slant (`crates/svg/src/css.rs:137-147`). Nhập chỉ lấy family đầu tiên (`crates/svg/src/import/text.rs:859`) rồi chọn mặt **đầu tiên** cùng weight, bỏ qua optical size (`crates/text/src/fontdb/lookup.rs:383`). (2) Nhập tách mọi `<path>` nhiều subpath thành Compound + N con (`crates/svg/src/import/importer.rs:736`); chữ có fill cấp object được xuất thành group + outline + text. (3) Không ghi đơn vị; SVG không đơn vị nhập thành Pixels (`crates/svg/src/import/layers.rs:89`) | **Xuất:** `font-family="'Sitka Banner', Sitka, serif"` + weight/style + `data-vc-family`, `data-vc-style`, `data-vc-psname`; named instance ghi `font-variation-settings`; thêm `data-vc-path`, `data-vc-role`, `data-vc-units`. Các thuộc tính `data-vc-*` vốn đã được ghi mặc định (`data-vc-layer`, `data-vc-midpoint`), cả từ UI lẫn MCP, nên thuộc tính mới cũng vậy. `clean: true` (mới) bỏ hết. **Nhập:** ưu tiên `data-vc-*`, sau đó tên PostScript, alias family cũ, rồi các family còn lại trong danh sách (ADR 0004) | A3 | [`engine/tests/svg_roundtrip.rs`](crates/engine/tests/svg_roundtrip.rs) (font optical-size tổng hợp từ font có sẵn, chỉ thay bảng `name`, không commit font): độ rộng chữ lệch < 0,5 pt; loại và số object bằng nhau; đơn vị giữ; SVG từ nơi khác ghi family cũ tìm đúng mặt; `clean`; `.vansoncraft` định dạng 1–4 → SVG → mở lại; PDF và `.ai`. Chữ có fill cấp object vẫn về thành group (ghi trong ADR 0004 và `docs/gaps.md`) | ☑ (A3) |
| VC-15 | Nặng | Đọc code | Câu "Device … disconnected" **không có trong repo**: client báo khi đường stdio đứt. Không có khoá idempotency; `Remote` không phát lại request (`crates/mcp/src/backend.rs:302-352`) | Mọi tool nhận `request_id` tuỳ chọn (do agent chọn). Đi xuống app dưới tên `idempotencyKey`, để không lẫn với `requestId` (id JSON-RPC) đã dùng trong `notifications/cancelled`. **App** giữ vòng đệm (256 mục, 10 phút): gửi trùng khoá → trả kết quả cũ kèm `replayed: true`; đang chạy → chờ. Headless giữ bộ đệm như vậy trong tiến trình. `doc_inspect` trả `lastRequestId`, `recentRequests`. Mô tả mọi tool ghi nói rõ "nên truyền `request_id`". AGENT_GUIDE có quy trình khôi phục (ADR 0002) | A2 ([#7](https://github.com/vansyson1308/vansoncraft/pull/7)) | control: `edit.undo` hai lần cùng khoá chỉ undo một lần; **hai tiến trình server khác nhau** gửi cùng khoá → chạy một lần; headless | ☑ |
| VC-06 | Nhẹ → **Nặng** ở chế độ app | Đọc code | `document.inspect` dùng `has_doc` (`crates/engine/src/cmd/edit.rs:41`). Sau khi app khởi động lại, `stale` chỉ được xoá khi `document.inspect` thành công (`crates/mcp/src/backend.rs:343`), nên app chưa có tài liệu thì mọi lệnh ghi bị khoá, kể cả `open_file` | `document.inspect` luôn chạy được: `documentOpen: false, documents: [], backend, app`; có tài liệu thì thêm `documents: [{uid, title, path, dirty, active}]`; `stale` được xoá cả khi không có tài liệu | A2 ([#7](https://github.com/vansyson1308/vansoncraft/pull/7)) | inspect khi chưa có tài liệu; app giả khởi động lại → inspect → `open_file` chạy được | ☑ |
| VC-09 | Nhẹ | **Có:** `"fill": "Radial gradient"` | `node_summary_opts` ghi `Paint::label()` (`crates/engine/src/inspect.rs:78`) | Thêm `fillPaint` / `strokePaint` cùng dạng input của `paint.setFill` (có `fit`); giữ `fill` dạng nhãn | B | [`engine/src/tests/inspect_paint.rs`](crates/engine/src/tests/inspect_paint.rs) (inspect → `paint.setFill`/`setStroke` với chính `fillPaint`/`strokePaint` cho lại đúng paint: màu RGB, CMYK, xám, swatch global có tint, gradient tuyến tính đặt vị trí, radial chưa đặt và fit ellipse, conic, diamond, stop nối swatch, freeform, pattern; RGB trong tài liệu CMYK); [`mcp/src/tests/inspect.rs`](crates/mcp/src/tests/inspect.rs) (qua tool MCP) | ☑ (B1) |
| VC-12 | Nhẹ | Đọc code | `expect_document` chỉ có ở 4 tool (`crates/mcp/src/tools/definitions.rs:113-339`) | Mọi tool ghi file hoặc đổi tài liệu; `app.save` vào `Pinned` | B | [`mcp/src/tests/pinned.rs`](crates/mcp/src/tests/pinned.rs) (bảng: 17 tool, `expect_document` của tài liệu không active thì bị từ chối, không đổi gì, không ghi file; đúng tài liệu thì chạy) | ☑ (B1) |
| VC-13 | Nhẹ | Đọc code | Không có đo thời gian | `elapsedMs` trong `_meta` và trong **một khối text riêng** của phản hồi, không trộn vào dữ liệu (`document.json`, inspect). `command_batch` ghi theo từng bước. Lệnh > 5 s ghi cảnh báo | B | [`mcp/src/tests/inspect.rs`](crates/mcp/src/tests/inspect.rs) `every_reply_says_how_long_it_took_apart_from_its_data`; `tools/dispatch.rs` `a_call_s_time_goes_in_its_meta_and_a_slow_one_says_so` | ☑ (B1) |
| VC-14 | Nhẹ | Đọc code | `command_list` chỉ tìm chuỗi con, catalogue 1451 mục | `find_command(intent)` (ADR 0006): bỏ dấu, nhãn tiếng Việt sinh từ `crates/ui-egui/src/i18n/vi.tsv` bằng `cargo xtask ui-commands`, từ đồng nghĩa EN/VI, ví dụ đã chạy thử | B2 | [`mcp/src/tests/findcmd.rs`](crates/mcp/src/tests/findcmd.rs): 95 câu ý định (45 tiếng Anh, trong đó 5 câu gõ sai; 50 tiếng Việt: 36 có dấu, 10 không dấu, 4 sai dấu): id đúng trong top 3 (trên `main`: tool chưa có, `unknown tool`); `limit` và thứ tự, ý định rỗng bị từ chối, `enabled_only`; mọi nhãn tiếng Việt của app có trong `vi_labels.tsv`; `ui-commands --check` | ☑ (B2) |
| VC-02 | Nhẹ | Đọc code | Không có `ARPINSTALLLOCATION` (`vansoncraft.wxs:12-15`) | `SetProperty` sau `CostFinalize` | A4 | [`packaging/smoke/msi.ps1`](packaging/smoke/msi.ps1): mục gỡ cài đặt có `InstallLocation` đúng thư mục cài | ☑ (A4b) |
| VC-03 | Nhẹ | Đọc code (hành vi Windows) | Windows thử lại SYN tới cổng loopback đóng (khoảng 2 s), nên timeout 800 ms ra `TimedOut`; `connect_verified` làm mất `ErrorKind` (`crates/mcp/src/backend.rs:94-102`) | Lỗi có kiểu; trên loopback, `TimedOut`/`Refused` → "app chưa chạy với `--control 7979`"; < 1 s | A4 | [`mcp/src/tests/launch.rs`](crates/mcp/src/tests/launch.rs) `nothing_listening_is_told_apart_and_said_at_once` (< 1 s, kiểu `NothingListens`, câu nhắc `--control`) | ☑ (A4c) |
| VC-04 | Nhẹ | Đọc code (`agents.rs:333` tự ghi nhận) | `serde_json` không giữ thứ tự khoá; ghi lại làm mất BOM, CRLF và thụt lề | Sửa JSON theo văn bản, chỉ chèn hoặc thay đúng mục của mình | A4a | [`agents/src/jsonedit.rs`](crates/agents/src/jsonedit.rs), [`agents/tests/prop_jsonedit.rs`](crates/agents/tests/prop_jsonedit.rs) (proptest: mọi bố cục, BOM, CRLF, tab; thêm rồi xoá giống từng byte), [`agents/src/tomledit.rs`](crates/agents/src/tomledit.rs), [`agents/src/tests.rs`](crates/agents/src/tests.rs); `packaging/smoke/mcp_smoke.py --setup` trên bản cài | ☑ (A4a) |
| VC-05 | Nhẹ | Đọc code | Doctor không đọc Extensions | Liệt kê, chỉ đọc | A4a | [`agents/src/extensions.rs`](crates/agents/src/extensions.rs) (cây thư mục giả, kiểm không file nào đổi); `doctor` cảnh báo khi extension cũng chạy VansonCraft | ☑ (A4a) |
| VC-07 | Cần xác minh | **Không phải lỗi** | Bản cài kèm 9 font tĩnh (`crates/text/src/fontdb/face.rs:74-85`), Source Serif 4 chỉ có `SourceSerif4-Regular.ttf`, không có `fvar`. Font variable cài trên máy được liệt kê theo named instance | `text.fontList` thêm `variable`, `source: bundled\|system` | B | [`engine/src/tests/fontinfo.rs`](crates/engine/src/tests/fontinfo.rs) (`Source Sans 3`: `variable: false`, `source: bundled`; font variable tổng hợp `test_fonts::variable_font`: `variable: true`, `source: added`, trục `wght`; `font.coverage` tiếng Việt đủ 186 chữ, chữ thiếu được liệt kê mỗi chữ một lần, kiểu chữ không có thì báo mặt thay thế, quá 10000 ký tự thì `truncated`); [`text/src/tests.rs`](crates/text/src/tests.rs) `a_face_says_where_it_comes_from` (font kèm theo, bộ font web tải về: `bundled`; file trong thư mục quét: `system`; bytes khác: `added`) | ☑ (C2) |
| VC-18 *(mới)* | Nhẹ | Đọc code | `vansoncraft.exe` là chương trình GUI nên `--help` gõ trong console không hiện gì; chưa nói rõ exe nào là server MCP | `--help` gắn vào console cha; ghi rõ **server MCP là `vansoncraft-cli.exe`**, app có cửa sổ là `vansoncraft.exe`; menu Start có mục kết nối AI | D | [`apps/vansoncraft/src/tests.rs`](apps/vansoncraft/src/tests.rs) `the_help_names_the_mcp_server` (lời trợ giúp nói server MCP là `vansoncraft-cli.exe` và cách nối); `--help`/`--version` và lỗi dòng lệnh gắn vào console cha qua `AttachConsole` (`apps/vansoncraft/src/windows_console.rs`): job Windows của CI chỉ dịch được mã này (bản debug là chương trình console), chưa ai chạy thử trên Windows. Mục Start menu: chưa làm, trang "Connect AI apps" của MSI (A4b) đã nối ứng dụng AI lúc cài | ◐ (D1; mục kết nối AI trong menu Start ⏸) |
| VC-19 *(mới)* | Nhẹ | Đọc code | `doc_inspect {}` trả cả cây (báo cáo dùng thử: 86 KB) | `doc_inspect {mode: "summary"}` | B | [`mcp/src/tests/inspect.rs`](crates/mcp/src/tests/inspect.rs) `a_summary_stays_small_whatever_the_document_holds` (500 object: < 4 KB; bản đầy đủ khoảng 450 KB) | ☑ (B1) |

**Một-cửa-sổ cho VC-17** (rào chắn của `apps/vansoncraft/src/single_instance.rs`, #4892, và cách thiết kế trả lời từng rào chắn, theo quy tắc 10):

| Rào chắn hiện có | Vì sao có | Thiết kế mới giữ nó thế nào |
|---|---|---|
| "Nothing received is ever run" | Tiến trình khác không được dùng app đang chạy để chạy lệnh | Tin chuyển tiếp mới chỉ là **lời xin** `{port, roots}`. App đang chạy luôn hiện hộp thoại "Cho phép AI điều khiển?" kèm thư mục; không đồng ý thì không làm gì |
| Lần chạy có `--control` không chuyển tiếp, không lắng nghe | Harness test và nhiều agent chạy nhiều app cạnh nhau | Giữ nguyên. Chỉ cờ mới `--launch-for-agent`, do `--launch` truyền vào, mới bật hành vi chuyển tiếp hoặc làm primary |
| Tắt trên macOS | Finder tự giao file cho app đang chạy | Trên macOS không chuyển tiếp: Help ▸ Connect AI… (có trên mọi nền tảng) mở cổng có giới hạn root, cũng sau khi người dùng đồng ý; server chờ cổng mở |

## 2. Thứ tự làm

Mỗi đợt kết thúc bằng một lượt chạy bộ bài vẽ chuẩn (mục 5). Lỗi mới từ lượt đó được đưa vào bảng trên.

### Đợt A: lỗi chặn và nặng

| PR | Việc | Crate | Phụ thuộc | Ước tính |
|---|---|---|---|---|
| A1 | VC-08, VC-16 | color, engine, mcp | — | 8–12 h |
| A2 | VC-06 (+ khoá `stale`), VC-10, VC-15 | engine (inspect), mcp, ui-egui (control, io) | VC-06 trước VC-15 | 6–9 h |
| A3 | VC-11 + round-trip SVG/PDF/AI (+ định dạng 1–4) | svg, text, engine, mcp | — | 7–11 h |
| A4 | VC-04 → VC-01 + VC-17 → VC-02, VC-03, VC-05 | `vansoncraft-agents` (mới), cli, app, ui-egui, packaging/windows | VC-04 trước VC-01 | 10–15 h |

### Đợt B: công cụ cho agent

VC-09, VC-12, VC-13, VC-14, VC-19, VC-07 (thông tin font), phần còn lại của VC-16 (dò các lệnh còn trong `UNCHECKED`), cộng:
- `howto(topic)`: mỗi công thức là một test chạy thật. ☑ (B4: 10 công thức, `crates/mcp/src/tests/howto.rs`)
- `hint` và `related` trong lỗi. ☑ (khối JSON cuối, sau chữ của lỗi, `crates/mcp/src/tools/help.rs`, test `crates/mcp/src/tests/errhelp.rs`)
- `command_batch {dry_run: true}`.
- `doc_diff(revA, revB)` và `checkpoint.create` / `checkpoint.restore`: chỉ sống trong phiên làm việc, không lưu vào tài liệu, nên không đổi định dạng file.
- `doc_lint`.

### Đợt C: năng lực vẽ

Đã có sẵn, chỉ cần công thức và ví dụ: `object.repeat.radial|mirror|grid`, `object.objectsOnPath.*`, `object.path.smooth|simplify`, `path.curvature`, `type.createOutlines`, `recolor.*`, `stylize.outerGlow|innerGlow|dropShadow|feather`, `document.compare`, `study.*`.

Làm mới:
- `path.create {through}` (Catmull-Rom → Bézier);
- `effect.preset {glow|softShadow|rimLight}`;
- `guide.layout {golden|thirds|circles|ratio}`;
- `font.coverage(family, "vi")`;
- preset artboard (logo, icon, favicon, social, A4/A3, danh thiếp 90×54 mm có bleed);
- `study.legibility`, `study.contrast`;
- `export.pack`;
- `render_preview {overlay}`;
- radial `fit: ellipse` cho hình vẽ mới khi paint mặc định là radial (A1 chưa làm, ADR 0001).

### Đợt D: đánh bóng và phát hành

- VC-18.
- `AGENT_GUIDE.md`, cũng phục vụ qua MCP dưới dạng `vansoncraft://guide`. ☑ (D2: [`mcp/src/resources.rs`](crates/mcp/src/resources.rs) `the_agent_guide_is_served_and_names_real_tools`)
- `CHANGELOG.md`, `docs/mcp.md`, `docs/gaps.md`, `docs/roadmap.md` và các tài liệu tiến độ.
- Một PR CI riêng: smoke MSI trên `windows-2022` (gần Windows 10 nhất), có ghi thời gian runner phải trả.
- `cargo xtask version set 0.26.0`, workflow Release, bộ bài vẽ chuẩn, báo cáo cuối.

## 3. Kiểm tra trước mỗi commit

- fmt;
- clippy `-D warnings` và test của các crate bị đụng;
- `cargo xtask layers|assets|brands`;
- `cargo check -p vansoncraft-engine --target wasm32-unknown-unknown`.

Toàn bộ `cargo xtask ci` chạy trên CI GitHub, và là điều kiện merge (mục 0.2).

## 4. Quyết định Q1–Q6 (người bảo trì chốt 2026-11-28)

| # | Chốt |
|---|---|
| Q1 | Mỗi PR một nhánh riêng tách từ `main`; squash-merge khi đủ mục 0.2 |
| Q2 | `--launch`, với 4 điều kiện ở dòng VC-17 |
| Q3 | MCP mặc định khớp elip, UI giữ vòng tròn. `doc_inspect` trả `fit`; có test biến đổi và test trên file mẫu thật |
| Q4 | `alreadyOpen` + `reload`. Tab dirty thì từ chối, trừ khi có `discardChanges: true` |
| Q5 | Phát hành `v0.26.0` trên GitHub: MSI + CLI, SHA256; release notes ghi rõ chưa ký số nên SmartScreen sẽ cảnh báo. Dạng **pre-release** (mục 9, Q5a) |
| Q6 | Mỗi client một checkbox; ưu tiên CLI chính thức; ghi atomic, đọc lại để kiểm, có sao lưu; gỡ cài đặt so hash |

## 5. Bộ bài vẽ chuẩn

Chạy 5 bài chỉ qua MCP, trên 0.25.0 (gói tải từ trang release) và trên bản mới:
1. Poster "Phố cổ Hội An lúc hoàng hôn".
2. Logo monogram quán cà phê (lưới tròn, đối xứng, `export.pack`, đọc được ở 16 px).
3. Bộ 4 icon line trên lưới 24 px.
4. Danh thiếp 2 mặt 90×54 mm có bleed, xuất PDF in.
5. Huy hiệu tròn có chữ trên path.

Ghi cho từng bài:
- số lệnh lỗi;
- số chỗ phải đoán (tìm id, gọi sai khoá);
- tổng `elapsedMs`, số lệnh vượt 200 ms, thời gian `render_preview`;
- kết quả lint;
- round-trip.

Bài đạt khi:
- không còn lỗi chặn hoặc nặng;
- round-trip `.vansoncraft` lệch 0 pixel;
- round-trip SVG lệch kích thước chữ < 0,5 pt;
- lint sạch;
- không phải đoán id lệnh nào.

Ảnh lưu ở `examples/benchmark/`, mỗi ảnh có dòng trong `ASSETS.md` (xem D-14: lần này ảnh không đưa vào repo). Bài poster dùng font kèm theo có đủ dấu tiếng Việt (Source Serif 4, Source Sans 3). Font optical-size (như Sitka) được kiểm bằng font tổng hợp trong test và ở bước nghiệm thu trên Windows.

### Kết quả (2026-11-29, gói Linux phát hành của 0.25.0 và 0.26.0)

Cách chạy:
- Một script Python (không nằm trong repo) gọi MCP headless (`vansoncraft-cli mcp --headless` với thư mục đọc/ghi
  riêng) và vẽ 5 bài theo đúng công cụ mỗi bản có.
- Đây là chuỗi lệnh viết sẵn, không phải một agent thật tự dò: số "chỗ phải đoán" đo riêng bằng bài tìm lệnh bên dưới.
- Máy: container Linux x86_64 dùng để phát triển, chạy tay; load average 0,07 lúc bắt đầu (đo bằng `uptime`, không lưu
  vào file kết quả); renderer CPU của bản headless.
- Cả hai gói tải từ trang release và khớp `SHA256SUMS.txt` của bản mình.
- "Giây" là thời gian khứ hồi phía client (`perf_counter` quanh mỗi `tools/call`), không phải `elapsedMs` mà mục 0.3
  nói; "byte trả về" là độ dài mỗi phản hồi JSON-RPC sau khi script ghi lại bằng `json.dumps`, không phải số byte trên
  đường truyền.

| Bài | 0.25.0: lệnh / lỗi / byte trả về / giây | 0.26.0: lệnh / lỗi / byte trả về / giây |
|---|---|---|
| Poster | 24 / 0 / 23 285 / 0,44 | 29 / 0 / 31 411 / 0,26 |
| Logo | 11 / 0 / 15 155 / 0,08 | 10 / 0 / 13 181 / 0,08 |
| Bộ icon | 9 / 0 / 2 437 / 0,03 | 11 / 0 / 2 970 / 0,04 |
| Danh thiếp | 12 / 0 / 4 683 / 0,41 | 12 / 0 / 4 732 / 0,09 |
| Huy hiệu | 7 / 0 / 1 422 / 0,15 | 8 / 0 / 2 124 / 0,12 |
| **Tổng** | **63 / 0 / 46 982 / 1,11** | **70 / 0 / 54 418 / 0,59** |

0.26.0 gọi thêm 5 lệnh kiểm tra (`doc_lint` ở 4 bài, `font.coverage` ở poster) mà 0.25.0 không có.

Chất lượng (đo trên ảnh và file xuất):
- **Quầng sáng poster (VC-08):** điểm ảnh cách mép trên của ellipse 3 pt vào trong, so với 3 pt ra ngoài (nền trời):
  0.25.0 là (218, 166, 130) so với (174, 92, 100), tức một viền cứng; 0.26.0 là (176, 96, 102) so với (174, 92, 100),
  mờ dần tới mép. Ở mép bên, cả hai bản đều (162, 86, 106) so với (160, 83, 105).
- **Đường cong:** trái tim trong bộ icon có 6 đoạn cong (C) trong SVG ở 0.26.0 (`path.create {through}`), 0 ở 0.25.0
  (ra một polygon); ba mái nhà ở poster cũng trơn thay cho gấp khúc. Chuông giống hệt nhau ở hai bản.
- **Tiếng Việt:** `font.coverage` báo font của tiêu đề poster đủ chữ (0.25.0 không kiểm được).
- **Lint:** 0 phát hiện ở cả 4 bài kiểm (0.25.0 không có lint).
- **Danh thiếp PDF:** MediaBox 272,126 × 170,079 pt (96 × 60 mm, tức 90 × 54 mm cộng bleed 3 mm), TrimBox thụt 8,504 pt
  (3 mm), ở cả hai bản.

Tìm lệnh và đọc tài liệu:
- 6 ý định ("blur", "làm mờ", "bo tròn góc", "flip horizontally", "lat ngang", "căn giữa"): 0.25.0 tìm ra 0/6 bằng
  `command_list {filter}`; 0.26.0 tìm ra 6/6 trong 5 kết quả đầu bằng `find_command`.
- Đọc tài liệu 500 đối tượng: `doc_inspect` đầy đủ 512 332 byte (0.25.0) và 689 747 byte (0.26.0, có thêm
  `fillPaint`/`strokePaint`); `doc_inspect {mode: "summary"}` mới 2 022 byte.

Chưa đo trong bộ bài lần này:
- round-trip `.vansoncraft` theo pixel (`crates/format/tests/prop_format.rs` kiểm round-trip theo cấu trúc, không theo
  pixel);
- cỡ chữ sau round-trip SVG (`crates/engine/tests/svg_roundtrip.rs` của VC-11 kiểm độ rộng chữ lệch < 0,5 pt);
- số lệnh vượt 200 ms riêng lẻ (cả bài poster 29 lệnh hết 0,26 s);
- thời gian `render_preview`;
- `export.pack` cho logo.

## 6. Rủi ro lớn nhất

1. **Phần Windows chỉ được kiểm bằng script** trên runner Windows Server, chưa trên máy Windows 10/11 có Claude Desktop thật. Đỡ bằng: smoke MSI có cấu hình Claude giả; checklist nghiệm thu trên máy thật.
2. **Sửa cấu hình người dùng lúc cài đặt.** Đỡ bằng:
   - VC-04 làm trước;
   - ưu tiên CLI chính thức của client;
   - ghi atomic, đọc lại để kiểm, có sao lưu;
   - file không đọc được thì không ghi;
   - action `Return="ignore"`;
   - fuzz.
3. **Kiểm khoá chặt hơn có thể từ chối lời gọi trước đây vẫn chạy** (VC-16). Đỡ bằng:
   - chỉ kiểm theo mô tả đã dò đối chiếu với code;
   - object có khoá là dữ liệu được đánh dấu mở;
   - replay vẫn bỏ qua kiểm khoá;
   - toàn bộ test hiện có phải xanh;
   - CHANGELOG ghi rõ.

Các rủi ro khác:
- Bộ đệm idempotency mất khi app khởi động lại (agent được báo nhờ cơ chế `instance`).
- Phạm vi đợt C rộng.

## 7. Giả định (sẽ kiểm lại khi có dữ liệu)

- **G1.** Máy dùng thử chạy Windows, chưa rõ 10 hay 11. Test trên `windows-2025`, và thêm `windows-2022` ở đợt D. Buổi dùng thử chạy ở chế độ app (`--connect`): VC-06 chỉ xảy ra ở chế độ này.
- **G2.** "Device … disconnected before responding" là câu của client khi đường stdio đứt.
- **G3.** Extension của Claude Desktop nằm trong thư mục cấu hình của nó (`Claude Extensions\<id>\manifest.json`, `extensions-installations.json`). Doctor đọc theo kiểu phòng thủ.
- **G4.** Chưa biết Sitka trên Windows là TTC tĩnh hay font variable; test cả hai đường.
- **G5.** Số object "160 → 702" là `Node::count`, tính cả layer và con của compound.
- **G6.** Mọi hành vi tham chiếu chỉ lấy từ tài liệu công khai, có trích URL. Không mở, chạy hay đo ứng dụng của Adobe. Trang trợ giúp công khai về gradient từ chối truy cập tự động (HTTP 403), nên VC-08 không dựa vào tuyên bố nào về hành vi của ứng dụng tham chiếu: UI chỉ giữ hành vi hiện có.

## 8. Lịch sử

| Ngày | Thay đổi |
|---|---|
| 2026-11-28 | Bản 1: trinh sát, bảng trạng thái (thêm VC-16…VC-19), đợt A–D, câu hỏi Q1–Q6 |
| 2026-11-29 | Sau 0.26.0: lỗi của tool có thêm `hint` và `related` (khối JSON cuối, chữ của lỗi và các ghi chú giữ nguyên): lệnh không có thì gợi ý lệnh gần nhất kèm nhãn, id lệnh đưa nhầm làm tên tool thì bảo dùng `run_command`, tool viết sai thì gợi ý tool gần nhất; params sai, lệnh chưa chạy được, chưa mở tài liệu, id cũ thì chỉ chỗ xem. `find_command` ghép nguyên âm tiếng Việt viết tách dấu (NFD), bỏ qua ký tự không độ rộng, và trả mỗi id một lần. Theo các ghi chú không chặn của review VC-14 |
| 2026-11-29 | 0.26.0 phát hành dạng pre-release từ `main` 0eb6c57a (run 46242020234: build Windows và Linux, kiểm trên runner mới, cài và gỡ MSI, tải lại từ trang công khai, đều đạt). Kết quả bộ bài vẽ chuẩn ở mục 5 |
| 2026-11-29 | D2: `AGENT_GUIDE.md` (cả `vansoncraft://guide`; `instructions` của server bảo đọc trước): chương trình nào là gì, thứ tự làm việc, giữ an toàn cho tài liệu của người dùng, lỗi nghĩa là gì. Test kiểm mọi id lệnh (`path.create`…) và tên tool dạng snake_case nó nêu đều có thật; `cargo xtask brands` quét cả file này |
| 2026-11-29 | C1: bốn lệnh vẽ mới cho agent, mỗi lệnh một bước undo. `path.create {through, tension}` vẽ đường cong trơn qua các điểm (Catmull-Rom hướng tâm → Bézier bậc ba; mỗi điểm là một anchor, hai tay cầm thẳng hàng). `guide.layout {thirds\|golden\|circles\|ratio}` dựng guide trên artboard hiện hành (hoặc artboard được chỉ định); vòng tròn và khung tỉ lệ là guide path, vì ruler guide chỉ là đường thẳng. `artboard.preset` và `artboard.presets` (logo, icon, favicon, social, A4/A3, danh thiếp 90×54 mm); bleed là thiết lập của cả tài liệu, nên danh thiếp chỉ đặt 3 mm khi tài liệu chưa có bleed. `effect.preset {glow\|softShadow\|rimLight}` |
| 2026-11-29 | D1: VC-18 ◐. `vansoncraft --help` và `--version` gõ trong cmd, PowerShell hay Windows Terminal gắn vào console cha để in chữ ở đó (job Windows của CI dịch mã này; chưa ai chạy thử trên Windows); trên macOS lời trợ giúp nói phải mở app với `--control` trước; lời trợ giúp nói server MCP là `vansoncraft-cli.exe` và lệnh `setup … --apply`. Mục Start menu để sau |
| 2026-11-29 | C2: VC-07 ☑. `text.fontList {family}` thêm `variable` và `source` (bundled, system, added); `font.coverage` (mặc định 93 chữ tiếng Việt cả hai kiểu chữ, hoặc `text`) |
| 2026-11-29 | B2: VC-14 ☑. Tool `find_command` (ADR 0006): so từ đã bỏ dấu, nhãn và tên menu tiếng Việt của app sinh từ `vi.tsv` vào `crates/mcp/src/vi_labels.tsv` bằng `cargo xtask ui-commands` (CI kiểm), bảng từ đồng nghĩa EN/VI, chịu được một lỗi gõ; 95 câu ý định (45 tiếng Anh, 50 tiếng Việt) đều có id đúng trong top 3. Không thêm `unicode-normalization` (D-10) |
| 2026-11-28 | B1: VC-09, VC-12, VC-13, VC-19 ☑. `doc_inspect {mode: "summary"}` (< 4 KB với 500 object); `fillPaint`/`strokePaint` cùng dạng tham số của `paint.setFill`; `_meta.elapsedMs` và thời gian từng bước của `command_batch`; `expect_document` cho mọi tool đổi tài liệu hay ghi file, `app.save`/`app.export` kiểm trong app (D-9) |
| 2026-11-28 | A4b, review vòng 1: custom action nối chỉ chạy khi cài mới (`NOT Installed`), nên sửa chữa không nối lại client người dùng đã bỏ; `WixSilentExec` để log MSI không giữ cài đặt của mục bị thay; `msi.ps1` trả cài đặt của máy chạy trong `finally` và kiểm từng byte sau khi cài lại; sửa lời mô tả VC-02 (mục gỡ cài đặt ghi `InstallLocation`) |
| 2026-11-28 | A4c, review vòng 2 (không chặn): server biết lần mở app kết thúc thế nào (cửa sổ đang mở đã nhận câu hỏi, hay từ chối) và báo cho agent đúng việc cần làm; cửa sổ đã có cổng điều khiển thì từ chối câu hỏi ngay; khi bấm Allow, thư mục phải đúng như đã hiện; `--launch` chỉ nhận `127.0.0.1`; `doctor` trên macOS không khuyên chạy lại setup |
| 2026-11-28 | A4c, review vòng 1: kiểm thư mục ở mọi kết nối mới (cả khi kết nối lại); app được mở lại sau khi đóng tính là khởi động lại (chỉ đọc đến khi `doc_inspect`); thử lại theo kiểu lỗi, không theo chuỗi; nghỉ 60 s sau khi bỏ cuộc; app đang chạy từ chối thì lần mở kết thúc kèm lỗi; app được mở tách khỏi server; `--launch` chỉ cho địa chỉ trên máy này, không có trên macOS (D-7) |
| 2026-11-28 | A4b: VC-02 ☑, VC-01 phần MSI. Trang "Connect AI apps" (Claude Desktop bật sẵn; Claude Code và Codex bật khi tìm thấy), custom action deferred, impersonated, `Return="ignore"`: `setup <client> --apply --record --if-installed`, khi gỡ là `setup --remove-recorded`; `NOAGENTS=1` để không nối gì. `ARPINSTALLLOCATION` (D-8) |
| 2026-11-28 | A4c: VC-17, VC-03 ☑. `mcp --launch [--folder]` (ADR 0003): server lên không cần app, lời gọi đầu mở app bên cạnh CLI với `--agent-launch`; app đang mở thì hỏi người dùng “Cho phép AI điều khiển VansonCraft?” thay vì mở cửa sổ thứ hai; `app.identity` báo `automationRoots`, app rộng hơn thư mục bị từ chối; chờ 20 s rồi báo cách làm. Lỗi kết nối có kiểu, loopback bỏ cuộc sau 500 ms |
| 2026-11-28 | A4a: VC-04, VC-05 ☑. Crate `vansoncraft-agents` (sửa JSON/TOML theo văn bản, ghi atomic, đọc lại, thử lại, bản sao lưu, sổ ghi mục đã viết theo hash); `setup --apply` cho cả ba client, `--record`, `--remove-recorded`, `--if-installed`; A4 chia làm A4a, A4b (MSI, VC-01, VC-02), A4c (VC-17, VC-03) (D-6) |
| 2026-11-28 | B3 (đợt B): `checkpoint` (create/list/restore/delete, chỉ sống trong phiên, không lưu, restore là một bước undo), `doc_diff`, `doc_lint` (7 quy tắc, mỗi phát hiện kèm cách sửa), `command_batch {dry_run}` qua `engine.check` mới (app và headless; `features: engineCheck`) |
| 2026-11-28 | A3: VC-11 ☑. SVG của VansonCraft mở lại với mặt chữ, đường, compound và đơn vị như lúc xuất; `clean: true` bỏ `data-vc-*`; round-trip cả `.vansoncraft` định dạng 1–4, PDF và `.ai` (D-5) |
| 2026-11-28 | A2 (#7): VC-06, VC-10, VC-15 ☑. Theo review độc lập: chỉ giữ yêu cầu đã chạy, xoá theo cả nhóm `request_id`, đối chiếu dấu vân tay của lời gọi, reload giữ view và chờ hộp thoại; app khai báo `features` (`idempotencyKey`, `openReload`, `radialFit`) thay cho so phiên bản |
| 2026-11-28 | A1 (#6): VC-08 ☑, VC-16 phần A1 (object mà lệnh đã tự kiểm thì giữ câu lỗi của lệnh) |
| 2026-11-28 | Bản 2: được duyệt; điều kiện merge; Q1–Q6 chốt. Theo review: nguyên nhân VC-16 có cả `UNCHECKED` và schema có kiểu, replay vẫn dễ dãi; VC-08 để engine mặc định `circle`, MCP mặc định `ellipse`; VC-17 trả lời các rào chắn một-phiên-bản và kiểm root của app; VC-15 dùng `idempotencyKey` xuống app; VC-13 để `elapsedMs` ngoài dữ liệu; VC-10 giữ `activated`; sửa các tham chiếu bị lệch; bỏ tên cá nhân và ghi chú về một máy cụ thể; thêm tóm tắt tiếng Anh |

## 9. Nhật ký quyết định tự chọn

| # | Ngày | Quyết định | Lý do |
|---|---|---|---|
| Q5a | 2026-11-28 | 0.26.0 phát hành dạng **pre-release** | Phần duyệt về bước cuối nói "pre-release `v0.26.0`". Pre-release không thành "latest", và updater trong app không đẩy nó cho mọi người; với bản chưa ký số, cách này an toàn hơn. Workflow Release mặc định `prerelease: true` |
| D-1 | 2026-11-28 | Khoá lồng (VC-16) được kiểm theo chuỗi mô tả params sẵn có, không viết `ParamSchema` cho mọi lệnh | Cơ chế schema có kiểu kiểm được mọi tầng nhưng mới có 7 lệnh dùng; viết schema cho khoảng 850 lệnh không vừa đợt này. Chuỗi mô tả là thứ engine đã kiểm ở tầng trên và là thứ agent đọc, nên một nguồn duy nhất giữ tài liệu và hành vi khớp nhau. Lệnh nào có schema thì schema vẫn chạy như cũ |
| D-2 | 2026-11-28 | VC-08: engine mặc định `fit: "circle"`, lớp MCP điền `"ellipse"` | Đổi mặc định trong engine sẽ làm action và journal ghi từ 0.25.0 phát lại khác đi, và buộc mọi chỗ trong UI (Swatches, Appearance, Graphic Styles, Color Guide, Symbols…) phải truyền `circle`. Điền ở lớp MCP vẫn đúng Q3 mà engine chỉ có thêm, không đổi |
| D-3 | 2026-11-28 | VC-15: tham số tool là `request_id` (theo yêu cầu); xuống app là `idempotencyKey` | `requestId` đã mang nghĩa id JSON-RPC trong `notifications/cancelled` và lỗi "busy" |
| D-4 | 2026-11-28 | VC-13: `elapsedMs` nằm trong `_meta` và một khối text riêng | Không làm bẩn dữ liệu (`document.json`, vòng inspect → setFill) |
| D-5 | 2026-11-28 | VC-11: đường compound đánh dấu bằng `data-vc-kind="compound"` thay cho `data-vc-path`/`data-vc-role` trong kế hoạch | Chỉ cần một thuộc tính trên đường compound: mọi `<path>` khác trong SVG của VansonCraft (gốc có `data-vc-units`) là một đường. Font biến thể có named instance đã ghi `font-variation-settings` từ trước. Chữ có fill cấp object chưa ghép lại được thành một object: để đợt D, ghi trong `docs/gaps.md` |
| D-6 | 2026-11-28 | A4 chia làm ba PR: A4a (crate `vansoncraft-agents`, VC-04, VC-05, `setup --apply` mọi client), A4b (MSI, VC-01, VC-02, Help ▸ Connect AI…), A4c (VC-17, VC-03) | PR nhỏ hơn thì review chắc hơn; chỉ A4b đụng `packaging/windows/**`, nên dry-run Release (dựng, cài, gỡ MSI) chạy đúng chỗ cần. Mục bị gỡ theo đường đã ghi: ghi bằng sửa file thì gỡ bằng sửa file, để file về đúng từng byte |
| D-7 | 2026-11-28 | macOS chưa có `--launch`: `mcp --launch` bị từ chối kèm cách làm, `setup` ghi mục cũ (`--connect`) | macOS không dùng kênh một-phiên-bản (Finder đưa file cho app đang chạy), nên không giữ được điều kiện 1 (không cửa sổ thứ hai); app đóng gói cũng không nằm cạnh CLI. Theo review A4c (B3) |
| D-8 | 2026-11-28 | Help ▸ Connect AI… (VC-01) tách khỏi A4b thành PR riêng | A4b chỉ đụng `packaging/windows/**` và `packaging/smoke/**`, nên dry-run Release (dựng, cài, gỡ MSI) kiểm đúng phần đó. Hộp thoại trong app là phần giao diện khác (lệnh UI, `ui_catalog`, bản dịch, test egui) |
| D-9 | 2026-11-28 | VC-13: `elapsedMs` luôn nằm trong `_meta`; khối text riêng chỉ thêm cho lời gọi quá 5 s (kèm ghi log), thay vì cho mọi lời gọi như D-4 | Khối text thêm vào mọi phản hồi làm đổi hình dạng của mọi phản hồi, và client nào nối các khối text lại để đọc JSON sẽ hỏng. `_meta` là chỗ MCP dành cho siêu dữ liệu, không lẫn vào dữ liệu. Lời gọi chậm mới cần agent thấy ngay |
| D-10 | 2026-11-29 | VC-14: bỏ dấu bằng một bảng chữ cái viết tay (mọi nguyên âm tiếng Việt có dấu thanh, `đ`, chữ Latin có dấu thường gặp) và bỏ dấu kết hợp, không thêm crate `unicode-normalization` | Giấy phép của nó là `(MIT OR Apache-2.0) AND Unicode-3.0`, mà `Unicode-3.0` không có trong danh sách cho phép của AGENTS.md (như `crates/scriptcheck` và `crates/js` đã ghi khi ghim `unicode-properties`). Việc bỏ dấu chỉ cần bảng nhỏ, có test cho từng chữ |
| D-11 | 2026-11-29 | VC-14: nhãn lấy từ mã nguồn định nghĩa lệnh (bảng `UI_COMMANDS`, chuỗi đứng sau id lệnh và mảng menu sau nó trong `crates/engine/src/cmd*`, có mở `concat!`, lệnh host của server); test so với catalogue thật. Kết quả có thêm `ui` (lệnh menu desktop), `effect` (id effect cho `effect.apply`) và `hint` khi không có gì khớp | Đọc catalogue thật trong xtask sẽ phải build cả engine cho mỗi lần `--check`. Chỉ quét chuỗi literal thì sót nhãn dựng bằng `concat!` và thừa gần 800 dòng. Các trường mới chỉ thêm, giúp agent chạy được ngay lệnh tìm thấy |
| D-12 | 2026-11-29 | `find_command` ghép nguyên âm viết tách dấu bằng bảng tiếng Việt viết tay (12 nguyên âm × 5 thanh, dấu theo thứ tự bất kỳ), không dùng crate `unicode-normalization` | Giấy phép của crate đó là `(MIT OR Apache-2.0) AND Unicode-3.0`, mà `Unicode-3.0` không có trong danh sách cho phép; chữ có dấu không thành nguyên âm tiếng Việt được để nguyên, và `fold` vẫn bỏ dấu của nó |
| D-13 | 2026-11-29 | `hint`/`related` là khối text JSON cuối cùng, sau lỗi và các ghi chú của nó (`replayed`, `elapsedMs`), chữ của lỗi giữ nguyên | Client chỉ đọc khối đầu không thấy gì đổi, test và agent đang so chuỗi lỗi vẫn đúng; khối JSON đọc được bằng máy. Chỉ lệnh/tool không có mới hỏi backend thêm (danh mục lệnh), không kèm khoá `request_id` hay ghim `expect_document` |
| D-14 | 2026-11-29 | Ảnh bộ bài vẽ chuẩn không đưa vào `examples/benchmark/` như mục 5 định | Bản phát hành không cần đến các ảnh này; số đo ghi ở mục 5, ảnh đã gửi riêng cho người bảo trì, và người bảo trì quyết định có đưa vào `examples/benchmark/` (kèm dòng `ASSETS.md`) hay không |
