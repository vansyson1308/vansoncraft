//! Everyday words for commands, in English and Vietnamese, for `find_command` (VC-14).
//!
//! Written for VansonCraft: the plain words people use for a task, where they differ from the
//! command's label ("flip" for Reflect, "bo góc" for Live Shape Properties). A command's id,
//! label, menu path and Vietnamese label are searched anyway, so they need no entry here. Diacritics
//! are optional when searching; write them here as the words are spelt. Every id must be in the
//! catalogue and every effect in `effect.list` (`tests::findcmd`).

/// Words for one command, or, for `effect.apply`, for one effect.
pub(crate) struct Synonym {
    /// The command id.
    pub id: &'static str,
    /// Words or short phrases that mean it, English and Vietnamese.
    pub words: &'static [&'static str],
    /// The effect id these words mean, to give `effect.apply` as `effect`.
    pub effect: Option<&'static str>,
}

const fn syn(id: &'static str, words: &'static [&'static str]) -> Synonym {
    Synonym { id, words, effect: None }
}

/// Words for an effect applied with `effect.apply`.
const fn fx(effect: &'static str, words: &'static [&'static str]) -> Synonym {
    Synonym { id: "effect.apply", words, effect: Some(effect) }
}

pub(crate) const SYNONYMS: &[Synonym] = &[
    // Effects.
    fx("blur.gaussian", &["blur", "gaussian blur", "soften", "make blurry", "làm mờ", "làm nhòe", "mờ nhòe", "hiệu ứng mờ"]),
    fx("stylize.dropShadow", &["drop shadow", "shadow", "cast shadow", "đổ bóng", "bóng đổ", "tạo bóng"]),
    fx("stylize.outerGlow", &["glow", "outer glow", "neon", "phát sáng", "tỏa sáng", "hào quang ngoài"]),
    fx("stylize.innerGlow", &["inner glow", "phát sáng bên trong"]),
    fx("stylize.feather", &["feather", "soft edges", "fade edges", "làm mềm cạnh", "viền mờ", "mờ viền"]),
    fx("stylize.roundCorners", &["round corners effect", "hiệu ứng bo góc"]),
    fx("distort.roughen", &["roughen", "rough edges", "jagged", "làm nhám", "răng cưa"]),
    fx("warp.arc", &["warp", "arc", "bend", "uốn cong", "làm cong", "bẻ cong"]),
    // Pictures from a description.
    syn(
        "art.draw",
        &[
            "illustration",
            "picture",
            "paint a picture",
            "character",
            "scenery",
            "still life",
            "vẽ tranh",
            "vẽ minh họa",
            "bức tranh",
            "nhân vật",
            "phong cảnh",
            "tĩnh vật",
        ],
    ),
    syn("art.revise", &["change pose", "change mood", "make older", "sửa tranh", "đổi dáng", "đổi cảm xúc", "đổi ánh sáng"]),
    syn("art.explore", &["thumbnails", "compare compositions", "variations", "so sánh bố cục", "phác thảo nhỏ"]),
    syn("art.look", &["silhouette", "gesture", "squint", "bóng dáng", "xem bóng đen"]),
    syn("art.critique", &["review drawing", "what is wrong", "phê bình", "góp ý"]),
    syn("art.advise", &["looks stiff", "how to improve", "drawing lesson", "trông cứng", "dạy vẽ", "học vẽ"]),
    syn("art.stroke", &["expressive line", "line weight", "hand drawn line", "nét tay", "nét đậm nhạt"]),
    // Shapes and corners.
    syn(
        "object.setLiveShape",
        &["round corners", "rounded corners", "corner radius", "bo góc", "bo tròn góc", "làm tròn góc", "góc bo tròn", "bán kính góc"],
    ),
    syn("shape.rectangle", &["rectangle", "square", "box", "draw rectangle", "hình chữ nhật", "hình vuông", "vẽ hình chữ nhật", "vẽ hình vuông"]),
    syn("shape.ellipse", &["circle", "oval", "draw circle", "draw ellipse", "hình tròn", "hình elip", "hình bầu dục", "vẽ hình tròn", "vòng tròn"]),
    syn("shape.polygon", &["triangle", "hexagon", "pentagon", "tam giác", "lục giác", "ngũ giác", "đa giác"]),
    syn("shape.star", &["star", "hình sao", "ngôi sao"]),
    syn("shape.line", &["line", "straight line", "draw line", "đường thẳng", "kẻ đường thẳng", "vẽ đường thẳng"]),
    // Transform.
    syn(
        "object.reflect",
        &["flip", "flip horizontally", "flip vertically", "mirror", "mirror image", "lật", "lật ngang", "lật dọc", "đối xứng", "lật đối tượng"],
    ),
    syn("object.rotate", &["rotate", "turn", "spin", "xoay", "quay", "xoay đối tượng"]),
    syn(
        "object.scale",
        &["resize", "make bigger", "make smaller", "enlarge", "shrink", "đổi kích thước", "phóng to đối tượng", "thu nhỏ đối tượng", "co giãn"],
    ),
    syn("object.move", &["move", "nudge", "shift", "di chuyển", "dời", "dịch chuyển"]),
    // Arrange.
    syn("object.group", &["group", "group objects", "nhóm", "gộp nhóm", "nhóm lại", "gom nhóm", "nhóm đối tượng"]),
    syn("object.ungroup", &["ungroup", "break apart", "split group", "bỏ nhóm", "rã nhóm", "tách nhóm", "hủy nhóm"]),
    syn(
        "object.align",
        &[
            "align",
            "align left",
            "align right",
            "align center",
            "align top",
            "align bottom",
            "line up",
            "căn",
            "căn trái",
            "căn phải",
            "căn giữa",
            "căn lề",
            "canh lề",
            "canh giữa",
            "thẳng hàng",
        ],
    ),
    syn("object.distribute", &["distribute", "space evenly", "even spacing", "phân bố", "giãn đều", "chia đều", "cách đều"]),
    syn("object.arrange.bringToFront", &["bring to front", "move to top", "on top", "lên trên cùng", "đưa lên trên cùng", "đưa lên đầu"]),
    syn(
        "object.arrange.sendToBack",
        &["send to back", "move to bottom", "behind everything", "xuống dưới cùng", "đưa xuống dưới cùng", "đưa ra sau cùng"],
    ),
    syn("object.lock", &["lock", "lock objects", "freeze", "khóa", "khoá", "khóa đối tượng"]),
    syn("object.hide", &["hide", "hide objects", "ẩn", "ẩn đối tượng", "giấu"]),
    // Paint.
    syn(
        "paint.editGradient",
        &["gradient", "color gradient", "linear gradient", "radial gradient", "color fade", "chuyển sắc", "dải màu", "màu chuyển", "tô chuyển sắc"],
    ),
    syn(
        "paint.setFill",
        &["fill", "fill color", "set fill color", "color", "colour", "paint", "màu tô", "tô màu", "đổ màu", "màu nền", "đổi màu tô"],
    ),
    syn(
        "stroke.set",
        &[
            "stroke width",
            "stroke weight",
            "line width",
            "border",
            "outline thickness",
            "dashed line",
            "độ dày nét",
            "độ dày viền",
            "nét",
            "viền",
            "nét đứt",
        ],
    ),
    syn("transparency.set", &["opacity", "transparency", "see through", "blend mode", "độ trong suốt", "trong suốt", "độ mờ đục", "chế độ hòa trộn"]),
    syn("recolor.apply", &["recolor", "change colors", "swap colors", "đổi màu", "tô màu lại", "thay màu"]),
    // Type.
    syn(
        "type.createOutlines",
        &[
            "outline text",
            "convert text to outlines",
            "text to paths",
            "text to shapes",
            "chuyển chữ thành đường viền",
            "chuyển chữ thành đường dẫn",
            "chữ thành hình",
            "đường viền chữ",
        ],
    ),
    syn("text.create", &["add text", "type text", "write text", "text", "thêm chữ", "viết chữ", "chèn chữ", "văn bản", "chữ", "thêm văn bản"]),
    // Paths and shapes together.
    syn("object.pathfinder.unite", &["merge shapes", "combine shapes", "union", "weld", "hợp nhất hình", "gộp hình", "kết hợp hình", "ghép hình"]),
    syn("object.pathfinder.minusFront", &["subtract", "cut out", "punch hole", "trừ hình", "khoét", "đục lỗ", "cắt bỏ phần trên"]),
    syn("object.pathfinder.intersect", &["intersection", "overlap", "phần giao", "giao nhau"]),
    syn("object.clippingMask.make", &["clipping mask", "clip", "mask", "crop to shape", "mặt nạ cắt", "tạo mặt nạ cắt", "cắt theo hình"]),
    syn("object.path.offsetPath", &["offset path", "inset", "outset", "đường dẫn lệch", "dịch đường viền", "nới rộng đường viền"]),
    syn("object.path.simplify", &["simplify", "simplify path", "reduce points", "đơn giản hóa", "giảm điểm", "bớt điểm neo"]),
    syn("object.path.outlineStroke", &["outline stroke", "stroke to path", "stroke to shape", "chuyển nét thành hình", "chuyển nét thành đường dẫn"]),
    syn("object.repeat.radial", &["radial repeat", "repeat around a circle", "circular pattern", "lặp tròn", "lặp hướng tâm", "lặp quanh tâm"]),
    syn("object.repeat.grid", &["grid repeat", "tile", "lặp lưới", "lát gạch"]),
    syn("object.blend.make", &["blend shapes", "morph", "pha trộn hình", "hòa trộn hình", "chuyển dần hình"]),
    syn("imageTrace.make", &["trace image", "vectorize", "image to vector", "vector hóa", "vector hóa ảnh", "đồ lại ảnh", "dò ảnh"]),
    // Edit.
    syn("edit.duplicate", &["duplicate", "clone", "copy in place", "nhân bản", "nhân đôi", "sao chép tại chỗ"]),
    syn("edit.clear", &["delete", "remove", "erase", "xóa", "xoá", "xóa đối tượng", "bỏ đi"]),
    syn("edit.undo", &["undo", "go back", "take back", "hoàn tác", "quay lại", "hủy thao tác"]),
    syn("edit.redo", &["redo", "làm lại"]),
    syn("select.all", &["select all", "select everything", "chọn tất cả", "chọn hết", "chọn toàn bộ"]),
    syn("select.none", &["deselect", "select nothing", "bỏ chọn", "hủy chọn"]),
    // Documents and files.
    syn("file.close", &["close document", "close file", "đóng tài liệu", "đóng tệp", "đóng file"]),
    syn("file.print", &["print document", "print out", "in tài liệu", "in ấn", "in ra giấy"]),
    syn("layer.setProps", &["rename layer", "layer name", "layer color", "đổi tên lớp", "tên lớp", "tùy chọn lớp"]),
    syn("type.size.increase", &["make text bigger", "bigger text", "larger font", "chữ to hơn", "tăng cỡ chữ", "phóng to chữ"]),
    syn("type.size.decrease", &["make text smaller", "smaller text", "smaller font", "chữ nhỏ hơn", "giảm cỡ chữ", "thu nhỏ chữ"]),
    syn("file.new", &["new document", "new file", "blank document", "tài liệu mới", "tạo tài liệu mới", "tệp mới", "tạo tệp mới"]),
    syn("document.open", &["open file", "open document", "mở tệp", "mở tài liệu", "mở file"]),
    syn("document.save", &["save", "save document", "save file", "lưu", "lưu tài liệu", "lưu tệp", "lưu file"]),
    syn(
        "document.export",
        &[
            "export",
            "export png",
            "export svg",
            "export pdf",
            "save as png",
            "save image",
            "xuất",
            "xuất file",
            "xuất ảnh",
            "xuất tệp",
            "lưu thành ảnh",
        ],
    ),
    syn("file.place", &["place image", "import image", "insert picture", "chèn ảnh", "đặt ảnh", "nhập ảnh", "chèn hình"]),
    syn("layer.new", &["new layer", "add layer", "lớp mới", "thêm lớp", "tạo lớp"]),
    syn("artboard.new", &["new artboard", "add page", "bảng vẽ mới", "thêm bảng vẽ", "thêm trang"]),
    // View.
    syn("view.zoomIn", &["zoom in", "magnify", "phóng to", "phóng to khung nhìn"]),
    syn("view.zoomOut", &["zoom out", "thu nhỏ", "thu nhỏ khung nhìn"]),
];
