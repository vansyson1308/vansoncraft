//! What a teacher would say, kept as things to try. Each lesson is found by what is wrong with the
//! picture, in the words someone would use for it (English or Vietnamese), and comes with changes
//! already written for the scene at hand, what they should do and how to tell whether they did.

use serde_json::{Map, Value, json};

use crate::scene::Scene;

/// The version of this library.
pub const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug)]
enum To {
    /// JSON.
    Set(&'static str),
    Times(f64),
}

/// One thing to try: a setting of the first thing of a kind (or, with no kind, of the scene).
#[derive(Clone, Copy, Debug)]
struct Try {
    kind: &'static str,
    set: &'static str,
    to: To,
}

const fn set(kind: &'static str, set: &'static str, to: &'static str) -> Try {
    Try { kind, set, to: To::Set(to) }
}
const fn times(kind: &'static str, set: &'static str, k: f64) -> Try {
    Try { kind, set, to: To::Times(k) }
}

pub struct Lesson {
    pub id: &'static str,
    pub topic: &'static str,
    /// What to know.
    pub principle: &'static str,
    pub helps: &'static str,
    /// When not to.
    pub not_when: &'static str,
    /// What someone says or sees when it is needed.
    pub signs: &'static [&'static str],
    /// Which view shows it.
    pub look: &'static str,
    tries: &'static [Try],
    pub expect: &'static str,
    pub check: &'static str,
    pub fails: &'static str,
}

pub const LESSONS: &[Lesson] = &[
    Lesson {
        id: "gesture",
        topic: "gesture",
        principle: "A pose is one movement running from the head through the spine into a leg. Limbs that mirror each other, level shoulders and an upright head stop it.",
        helps: "A character that stands like a doll, or does something without seeming to mean it.",
        not_when: "A guard, a statue or a proud figure is upright on purpose.",
        signs: &[
            "stiff",
            "wooden",
            "robotic pose",
            "lifeless",
            "static pose",
            "doll",
            "cứng",
            "cứng quá",
            "đơ",
            "thiếu sức sống",
            "gượng",
            "không tự nhiên",
        ],
        look: "gesture",
        tries: &[
            set("figure", "sway", "7"),
            set("figure", "headTilt", "-9"),
            set("figure", "shoulders", "0.45"),
            set("figure", "curl", "12"),
            set("figure", "rightHand", "\"hip\""),
        ],
        expect: "One curve through the whole body, and arms that differ.",
        check: "Look at `gesture`: the main line bends one way and the arms don't mirror.",
        fails: "Bending everything at once gives a snake: one main curve, small answers to it.",
    },
    Lesson {
        id: "waiting",
        topic: "acting",
        principle: "Waiting shows in where the attention is: the body rests here, the head and one hand are with the place someone else should be.",
        helps: "Waiting, longing or loneliness without tears, words or a sad mouth.",
        not_when: "The character is busy: then the task leads.",
        signs: &[
            "waiting for someone",
            "lonely",
            "alone",
            "misses",
            "longing",
            "đợi",
            "chờ",
            "đang đợi một ai đó",
            "cô đơn",
            "một mình",
            "nhớ",
            "dáng ngồi",
            "đừng vẽ thêm nước mắt",
        ],
        look: "silhouette",
        tries: &[
            set("figure", "mood", "\"waiting\""),
            set("figure", "along", "-0.55"),
            set("figure", "rightHand", "\"bench\""),
            set("bench", "length", "260"),
        ],
        expect: "An empty place beside the character that the picture is about.",
        check: "In `silhouette`, the gap is as easy to see as the character.",
        fails: "Filling the empty place with something pretty.",
    },
    Lesson {
        id: "sadder",
        topic: "acting",
        principle: "Heaviness shows as weight that is let down: head, shoulders and spine give way to gravity, and hands stay low and near the body.",
        helps: "Sadness, defeat.",
        not_when: "The feeling is quiet: a small slump says more than a collapse.",
        signs: &["sad", "sadder", "defeated", "depressed", "heavier feeling", "buồn", "buồn hơn", "chán nản", "thất vọng", "tuyệt vọng"],
        look: "silhouette",
        tries: &[set("figure", "mood", "\"defeated\""), set("figure", "moodAmount", "0.8")],
        expect: "The outline alone reads as let down.",
        check: "Cover the face: is it still sad?",
        fails: "Adding tears or a frown while the body stays cheerful.",
    },
    Lesson {
        id: "tired",
        topic: "acting",
        principle: "Tiredness is not sadness: the weight sinks onto one leg, the arms hang from the shoulders, the head tips to one side and the lids come down, and nothing resists.",
        helps: "Fatigue, sleepiness, the end of a long day.",
        not_when: "The figure is grieving: that closes the body, tiredness only lets it drop.",
        signs: &["tired", "more tired", "exhausted", "weary", "sleepy", "worn out", "fatigue", "mệt", "mệt mỏi", "mệt hơn", "kiệt sức", "buồn ngủ"],
        look: "silhouette",
        tries: &[set("figure", "mood", "\"tired\""), set("figure", "moodAmount", "1.2")],
        expect: "Head, shoulders and one hip all sit lower; the rest of the picture is as it was.",
        check: "Cover the face: would you offer them a chair?",
        fails: "Making the mouth sad while the body still stands ready.",
    },
    Lesson {
        id: "hopeful",
        topic: "acting",
        principle: "Hope opens the body: the chin comes up, the spine lengthens and the eyes go out of the picture's middle distance.",
        helps: "Turning a low mood without changing what happens.",
        not_when: "The ending should stay open: raise only the head.",
        signs: &["hopeful", "hope", "optimistic", "less sad", "instead of defeated", "hy vọng", "đầy hy vọng", "lạc quan", "bớt buồn"],
        look: "silhouette",
        tries: &[set("figure", "mood", "\"hopeful\"")],
        expect: "The head rises and the back straightens; nothing else in the scene moves.",
        check: "Compare silhouettes before and after.",
        fails: "Making it joyful: raised arms are an answer, hope is a question.",
    },
    Lesson {
        id: "weight",
        topic: "balance",
        principle: "A body leans against what it carries until the shared weight is over the feet, and the load hangs, sags and pulls its strap straight.",
        helps: "A load that looks empty, or a figure that would fall over.",
        not_when: "The point is that it is light, or magic.",
        signs: &[
            "heavy",
            "weightless",
            "no weight",
            "struggles to carry",
            "looks light",
            "floating",
            "falls over",
            "nặng",
            "nặng hơn",
            "không có trọng lượng",
            "bồng bềnh",
            "mang vác",
        ],
        look: "construction",
        tries: &[set("bag", "weight", "1"), times("bag", "size", 1.2), set("figure", "mood", "\"tired\"")],
        expect: "The trunk leans away from the load and the bag bulges low.",
        check: "The critique's balance note is quiet, and a line down from the middle of the mass lands between the feet.",
        fails: "Bending the knees alone: the lean carries the message.",
    },
    Lesson {
        id: "older-flower",
        topic: "growth",
        principle: "A flower ages from its stem's end: the head grows heavy, the stem gives in one long curve, petals fall back, curl and drop.",
        helps: "Making a plant feel older, heavier or more fragile, one stem at a time.",
        not_when: "The whole bunch: if everything wilts, nothing is old.",
        signs: &[
            "older flower",
            "wilting",
            "withered",
            "droop",
            "bend toward the table",
            "heavier and older",
            "héo",
            "tàn",
            "già hơn",
            "rũ xuống",
            "cúi xuống",
        ],
        look: "color",
        tries: &[set("bouquet", "leftmost.age", "0.85"), set("bouquet", "leftmost.weight", "2.6"), set("bouquet", "leftmost.bend", "0.8")],
        expect: "That flower only: its stem bows and its petals drop; its neighbours stay.",
        check: "`changed` in the reply names one flower.",
        fails: "Turning the head without bending the stem: it looks broken, not old.",
    },
    Lesson {
        id: "less-perfect",
        topic: "variation",
        principle: "Living things differ because they grew, not because they shook: vary size, age and direction together, and keep edges clean.",
        helps: "Work that feels machine-made or cold.",
        not_when: "Marks, machines and buildings: their exactness is their character.",
        signs: &[
            "too perfect",
            "too clean",
            "mechanical",
            "computer generated",
            "cold",
            "sterile",
            "identical",
            "bớt hoàn hảo",
            "gần gũi hơn",
            "quá hoàn hảo",
            "máy móc",
            "lạnh lẽo",
            "giống nhau quá",
        ],
        look: "color",
        tries: &[
            set("", "style.organic", "0.9"),
            set("bouquet", "variety", "0.9"),
            set("table", "wear", "0.8"),
            set("chair", "age", "0.75"),
            set("bench", "wear", "0.7"),
        ],
        expect: "Things differ from each other and show use; outlines stay calm.",
        check: "No two flowers, slats or folds are copies.",
        fails: "Roughening every line: noise is not life.",
    },
    Lesson {
        id: "simplify",
        topic: "restraint",
        principle: "Take detail away from the least important first. What carries the feeling is the pose, the gap and the light, and none of them is detail.",
        helps: "A busy picture, or detail that competes with the subject.",
        not_when: "The detail is the story, such as the wear on an old chair.",
        signs: &[
            "too busy",
            "simplify",
            "simpler",
            "cluttered",
            "too much detail",
            "remove half the decorative detail",
            "less detail",
            "đơn giản hóa",
            "đơn giản hơn",
            "rối",
            "rối mắt",
            "quá nhiều chi tiết",
            "bớt chi tiết",
        ],
        look: "shapes",
        tries: &[times("", "style.detail", 0.5)],
        expect: "Fewer small marks; the same silhouette, pose and light.",
        check: "Compare `silhouette` before and after: they are the same.",
        fails: "Removing the meaningful object along with the decoration.",
    },
    Lesson {
        id: "focus",
        topic: "hierarchy",
        principle: "One thing is seen first because it differs most from what is around it, in value, then colour, then size and detail. Quieting the rest works as well as raising it.",
        helps: "The eye doesn't know where to go, or goes to the wrong thing.",
        not_when: "Patterns and textures want no first place.",
        signs: &[
            "no focus",
            "focal point",
            "stand out",
            "more important",
            "second most important",
            "doesn't read",
            "where to look",
            "nổi bật",
            "nổi bật hơn",
            "quan trọng hơn",
            "không biết nhìn vào đâu",
            "điểm nhấn",
        ],
        look: "values",
        tries: &[set("*", "emphasis", "0.7")],
        expect: "The named thing parts from its background; the rest is unchanged.",
        check: "`seenInOrder` in the critique puts it where you want it.",
        fails: "Raising everything: then nothing leads.",
    },
    Lesson {
        id: "values",
        topic: "light",
        principle: "A picture holds together in three values: one dark, one middle and one light family, with the subject on the edge between two of them.",
        helps: "Flat, muddy or faint pictures.",
        not_when: "Fog and high-key scenes live in a narrow range on purpose.",
        signs: &["flat", "muddy", "faint", "washed out", "low contrast", "dull", "nhạt", "nhạt nhòa", "phẳng", "đục", "thiếu tương phản", "mờ nhạt"],
        look: "values",
        tries: &[set("", "light.strength", "1.4"), set("", "light.fill", "0.7")],
        expect: "Lit and shaded sides separate, and shadows join into larger shapes.",
        check: "`values` shows three clear groups and the subject on a border between two.",
        fails: "Adding outlines to a picture that lacks values.",
    },
    Lesson {
        id: "warm-light",
        topic: "light",
        principle: "Warm light makes cool shadows. The hour sets direction, length of shadow and colour together, so change the hour, not each colour.",
        helps: "Mood that should come from light: evening, morning, cold.",
        not_when: "A mark or a flat graphic has no hour.",
        signs: &["warmer", "cozy", "sunset", "evening light", "golden hour", "ấm áp", "ấm hơn", "nắng chiều", "hoàng hôn", "ấm cúng"],
        look: "color",
        tries: &[set("", "light", "\"lateAfternoon\"")],
        expect: "Long shadows from one side and warm tops against cooler shade.",
        check: "Every shadow falls the same way.",
        fails: "Laying orange over everything, shadows included.",
    },
    Lesson {
        id: "after-rain",
        topic: "light",
        principle: "After rain the air is clear, the light comes back low and the ground still mirrors it: the wet stays when the rain has gone.",
        helps: "Turning a rainy scene into the morning after, with everyone where they were.",
        not_when: "The rain is what the character is up against.",
        signs: &["after the rain", "morning after", "rain stops", "clears up", "sau cơn mưa", "tạnh mưa", "buổi sáng", "trời sáng", "hết mưa"],
        look: "color",
        tries: &[set("", "light", "\"morningAfterRain\""), set("rain", "", "null")],
        expect: "The same pose in new light, with puddles left.",
        check: "The reply shows no change of place for the figure, and `silhouette` is the same.",
        fails: "Drying the ground: then it never rained.",
    },
    Lesson {
        id: "viewpoint",
        topic: "camera",
        principle: "The eye's height says how we stand to someone: below, they are large; above, they are small and alone; level, we are with them. Far flattens, near dramatises.",
        helps: "The same scene seen another way.",
        not_when: "The change would hide the hand or the object that tells the story.",
        signs: &[
            "angle",
            "viewpoint",
            "point of view",
            "perspective",
            "camera",
            "look down",
            "look up",
            "đổi góc nhìn",
            "góc nhìn",
            "nhìn từ trên",
            "nhìn từ dưới",
            "phối cảnh",
        ],
        look: "silhouette",
        tries: &[set("", "camera.view", "\"high\""), set("", "camera.azimuth", "22")],
        expect: "Everything turns together: the character keeps its pose.",
        check: "Contacts still hold: feet, seat and shadows meet.",
        fails: "Turning so far that the telling gesture is seen end on.",
    },
    Lesson {
        id: "space",
        topic: "composition",
        principle: "Room is part of the picture. Put the subject off the middle, with the larger space on the side it looks or moves to.",
        helps: "A cramped or a static picture.",
        not_when: "Symmetry says something: ceremony, stillness, a face-to-face.",
        signs: &[
            "cramped",
            "crowded",
            "boring composition",
            "centered",
            "static composition",
            "negative space",
            "bố cục",
            "chật",
            "chật chội",
            "bố cục nhàm chán",
            "khoảng trống",
            "ở giữa",
        ],
        look: "silhouette",
        tries: &[set("", "camera.placeX", "0.36"), set("", "camera.fill", "0.45")],
        expect: "One large quiet area and one small active one.",
        check: "At thumbnail size the two areas differ clearly in size.",
        fails: "Pushing the subject to the edge it looks at.",
    },
    Lesson {
        id: "tangent",
        topic: "composition",
        principle: "Two outlines that only just touch pull the eye and flatten depth. Overlap things clearly or part them clearly.",
        helps: "A spot that bothers without saying why.",
        not_when: "The touch is the story: a finger about to reach.",
        signs: &["tangent", "touching edges", "awkward overlap", "kissing edges", "chạm mép", "dính vào nhau", "chồng lên nhau khó hiểu"],
        look: "silhouette",
        tries: &[set("", "camera.azimuth", "8")],
        expect: "Each pair either overlaps or has a gap.",
        check: "The critique no longer names the pair.",
        fails: "Moving one thing into the next tangent: look again after.",
    },
    Lesson {
        id: "presence",
        topic: "storytelling",
        principle: "Someone who isn't there is shown by what they left: a dent in a cushion, a chair turned from the table, wear where a hand always rests.",
        helps: "An object that should feel lived with, or an absence.",
        not_when: "A product picture, where wear is a fault.",
        signs: &["lived in", "human presence", "someone was here", "empty chair", "memory", "có người từng ở đây", "dấu vết", "kỷ niệm", "hơi ấm"],
        look: "color",
        tries: &[set("chair", "age", "0.8"), set("chair", "cushion", "true"), set("", "light", "\"lateAfternoon\"")],
        expect: "The object reads as used by one person for a long time.",
        check: "Ask someone who was here, and see whether they answer.",
        fails: "Adding props until it is a shop.",
    },
    Lesson {
        id: "old-tree",
        topic: "growth",
        principle: "Age in a tree is in the trunk: thick for its height, twisted, leaning with the wind it has always had. Leaves are this year's.",
        helps: "A tree that should have stood here for centuries.",
        not_when: "A young or planted tree.",
        signs: &["old tree", "ancient", "hundreds of years", "hàng trăm năm", "cổ thụ", "cái cây này có cảm giác đã sống ở đây", "lâu đời"],
        look: "gesture",
        tries: &[set("tree", "age", "1"), set("tree", "leaves", "0.5"), set("tree", "wind", "0.45")],
        expect: "A heavier trunk, fewer leaves, branches that all answer one wind.",
        check: "In `gesture`, the branches lean the same way.",
        fails: "Only making it larger.",
    },
    Lesson {
        id: "anticipation",
        topic: "gesture",
        principle: "Movement is shown just before it happens: the body winds up the opposite way, low and compressed, with the eye already on the goal.",
        helps: "A jump, a throw or a start that looks posed.",
        not_when: "Rest.",
        signs: &["about to jump", "more dynamic", "action", "energy", "motion", "sắp nhảy", "năng động", "chuyển động", "mạnh mẽ hơn"],
        look: "gesture",
        tries: &[set("cat", "pose", "\"crouch\""), set("cat", "tension", "1"), set("figure", "pose", "\"run\""), set("figure", "moodAmount", "1.2")],
        expect: "A coiled shape that points where it is going.",
        check: "In `silhouette`, you can say which way it will go.",
        fails: "Drawing the middle of the leap, where nothing pushes.",
    },
    Lesson {
        id: "hesitation",
        topic: "acting",
        principle: "Hesitation is a gap: the hand is up but short of the door, the weight still on the back foot.",
        helps: "Doubt, shyness, a decision not made.",
        not_when: "The decision is made: close the gap.",
        signs: &["hesitate", "hesitant", "doubt", "unsure", "shy", "about to knock", "do dự", "ngập ngừng", "lưỡng lự", "ngại", "rụt rè"],
        look: "silhouette",
        tries: &[set("figure", "mood", "\"hesitant\""), set("figure", "leftHand", "\"knock\"")],
        expect: "A clear space between the hand and what it is about to touch.",
        check: "The gap is visible in `silhouette`.",
        fails: "Letting the hand overlap the door from this viewpoint: turn the camera.",
    },
    Lesson {
        id: "form-line",
        topic: "line",
        principle: "Line gets heavier away from the light and where forms overlap, and thins to nothing where the form turns into light. Hatching runs round the form, not across the page.",
        helps: "Outlines like wire, or flat hatching.",
        not_when: "Marks and technical drawings want one weight.",
        signs: &[
            "outline too heavy",
            "wire",
            "uniform line",
            "coloring book",
            "flat hatching",
            "line weight",
            "nét vẽ",
            "nét đều quá",
            "viền",
            "nét cứng",
            "tranh tô màu",
        ],
        look: "color",
        tries: &[set("", "style.family", "\"ink\""), set("", "style.line", "0.6")],
        expect: "Lines that swell in shade and open on the lit side.",
        check: "The lit edge has gaps and the form still reads.",
        fails: "Shading and outlining everything equally.",
    },
    Lesson {
        id: "palette",
        topic: "color",
        principle: "A few related colours and one stranger. The strongest colour covers least and sits at the focus.",
        helps: "Colours that quarrel.",
        not_when: "A market or a carnival is meant to be loud.",
        signs: &[
            "too many colors",
            "colors clash",
            "garish",
            "too colorful",
            "color harmony",
            "màu sắc",
            "lòe loẹt",
            "nhiều màu quá",
            "màu chói",
            "phối màu",
        ],
        look: "color",
        tries: &[set("", "palette.name", "\"clay\"")],
        expect: "Two or three hue families and one accent.",
        check: "Half-close your eyes: one spot of colour is left.",
        fails: "Turning everything grey: keep the accent.",
    },
    Lesson {
        id: "contact",
        topic: "contact",
        principle: "A thing rests on another when their edges overlap, the shadow is darkest and thinnest where they meet, and neither passes through the other.",
        helps: "Things that float or are pasted on.",
        not_when: "It is meant to be in the air.",
        signs: &["floating object", "pasted", "doesn't touch", "not grounded", "no shadow", "lơ lửng", "không chạm đất", "như dán vào", "thiếu bóng"],
        look: "construction",
        tries: &[],
        expect: "A dark line of contact and a shadow that starts at it.",
        check: "Give the thing `on: \"…\"` instead of x, y, z, and see that the critique has no contact finding.",
        fails: "Adding a soft blob under something that still isn't level with its ground.",
    },
    Lesson {
        id: "keep-mine",
        topic: "authorship",
        principle: "What someone drew by hand is theirs. The engine never writes over a shape or colour they changed; it can also be told to leave whole things alone.",
        helps: "Going on with the picture after someone has worked on it.",
        not_when: "They ask for their change to be redrawn.",
        signs: &[
            "don't touch what I drew",
            "keep my changes",
            "keep mine",
            "protect",
            "my edits",
            "đừng sửa",
            "đừng sửa những phần tôi vừa tự vẽ",
            "giữ nguyên",
            "tôi tự vẽ",
            "giữ lại",
        ],
        look: "color",
        tries: &[],
        expect: "Revisions list what they kept.",
        check: "`art.status` lists hand-made changes; `art.resolve` with `as: \"mine\"` lets go of a part for good.",
        fails: "Redrawing the scene under a new name on top of their work.",
    },
];

/// Lower case, without accents, so that "cứng" is found in "cung" and the other way round.
fn fold(s: &str) -> String {
    let plain = |c: char| match c {
        'à'..='å' | 'ă' | 'ạ' | 'ả' | 'ấ' | 'ầ' | 'ẩ' | 'ẫ' | 'ậ' | 'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ' => 'a',
        'è'..='ë' | 'ẹ' | 'ẻ' | 'ẽ' | 'ế' | 'ề' | 'ể' | 'ễ' | 'ệ' => 'e',
        'ì'..='ï' | 'ĩ' | 'ỉ' | 'ị' => 'i',
        'ò'..='ö' | 'ơ' | 'ọ' | 'ỏ' | 'ố' | 'ồ' | 'ổ' | 'ỗ' | 'ộ' | 'ớ' | 'ờ' | 'ở' | 'ỡ' | 'ợ' => 'o',
        'ù'..='ü' | 'ũ' | 'ư' | 'ụ' | 'ủ' | 'ứ' | 'ừ' | 'ử' | 'ữ' | 'ự' => 'u',
        'ý' | 'ỳ' | 'ỵ' | 'ỷ' | 'ỹ' => 'y',
        'đ' => 'd',
        c if c.is_alphanumeric() => c,
        _ => ' ',
    };
    // Decomposed accents are dropped.
    let s: String = s.to_lowercase().chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).map(plain).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

const COMMON: &[&str] = &[
    "the", "a", "an", "is", "it", "too", "to", "of", "and", "looks", "look", "this", "that", "make", "more", "very", "in", "on", "for", "my", "i",
    "qua", "nay", "co", "cho", "la", "mot", "hon", "toi", "cai", "va", "thi", "cam", "giac", "buc", "tranh", "nhan", "vat", "trong", "ve", "hay",
    "bang", "nhung", "phan", "vua", "someone", "no", "not", "chu", "lam", "dung", "them", "s", "t", "are", "be", "bi", "o", "duoc",
];

fn score(l: &Lesson, said: &str) -> f64 {
    let padded = format!(" {said} ");
    let words: Vec<&str> = said.split(' ').filter(|w| !COMMON.contains(w)).collect();
    let mut best: f64 = if l.id == said || l.topic == said { 50.0 } else { 0.0 };
    let mut sum = 0.0;
    for s in l.signs {
        let f = fold(s);
        if padded.contains(&format!(" {f} ")) {
            // The longer the phrase that is met, the surer.
            let solid = f.split(' ').filter(|w| !COMMON.contains(w)).count();
            best = best.max(6.0 + 4.0 * solid as f64);
            sum += 1.0;
            continue;
        }
        let own: Vec<&str> = f.split(' ').filter(|w| !COMMON.contains(w)).collect();
        let met =
            own.iter().filter(|w| words.iter().any(|q| q == *w || (w.len() > 4 && q.len() > 4 && (q.starts_with(*w) || w.starts_with(q))))).count();
        if met > 0 {
            best = best.max(5.0 * met as f64 / own.len() as f64);
        }
    }
    best + sum
}

/// The lessons that answer what someone says is wrong, the best first.
pub fn find(problem: &str, most: usize) -> Vec<&'static Lesson> {
    let said = fold(problem);
    let mut v: Vec<(f64, &Lesson)> = LESSONS.iter().map(|l| (score(l, &said), l)).filter(|(s, _)| *s >= 2.4).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    let top = v.first().map_or(0.0, |f| f.0);
    v.into_iter().filter(|(s, _)| *s >= top * 0.45).take(most).map(|(_, l)| l).collect()
}

impl Lesson {
    /// What to change in this scene, ready to be given to a revision.
    pub fn changes(&self, scene: Option<&Scene>, about: Option<&str>) -> Map<String, Value> {
        let mut out = Map::new();
        let Some(scene) = scene else { return out };
        for t in self.tries {
            let on = match t.kind {
                "" => None,
                "*" => match about.and_then(|a| scene.named(a)).or_else(|| crate::things::subject(scene)) {
                    Some(t) => Some(t),
                    None => continue,
                },
                k => match about.and_then(|a| scene.named(a)).filter(|t| t.kind.id == k).or_else(|| scene.first(k)) {
                    Some(t) => Some(t),
                    None => continue,
                },
            };
            let path = match on {
                None => t.set.to_string(),
                Some(th) if t.set.is_empty() => th.id.clone(),
                Some(th) => format!("{}.{}", th.id, t.set),
            };
            let now = || match on {
                Some(th) => Some(th.num(t.set)),
                None => {
                    let (part, key) = t.set.split_once('.')?;
                    let given = scene.to_json().get(part).and_then(|p| p.get(key)).and_then(Value::as_f64);
                    given.or_else(|| {
                        crate::spec::STYLE.iter().chain(crate::spec::LIGHT).find(|q| q.name == key).and_then(|q| match q.holds {
                            crate::spec::Holds::Num(_, _, d) => Some(d),
                            _ => None,
                        })
                    })
                }
            };
            let v = match t.to {
                To::Set(j) => serde_json::from_str(j).unwrap_or(Value::Null),
                To::Times(k) => match now().filter(|n| n.is_finite()) {
                    Some(n) => json!(((n * k) * 100.0).round() / 100.0),
                    None => continue,
                },
            };
            // A bench is what makes "sit beside the empty place" mean something.
            if path.ends_with("Hand") && v == "bench" && scene.first("bench").is_none() || path.ends_with(".along") && scene.first("bench").is_none()
            {
                continue;
            }
            out.insert(path, v);
        }
        out
    }

    pub fn to_json(&self, scene: Option<&Scene>, about: Option<&str>) -> Value {
        let mut o = json!({
            "id": self.id, "topic": self.topic, "principle": self.principle, "helps": self.helps, "notWhen": self.not_when,
            "lookAt": self.look, "expect": self.expect, "check": self.check, "mistake": self.fails,
        });
        let c = self.changes(scene, about);
        if let Some(m) = o.as_object_mut().filter(|_| !c.is_empty()) {
            m.insert("changes".into(), c.into());
        }
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn problems_in_plain_words_find_their_lesson() {
        for (said, id) in [
            ("The character appears stiff.", "gesture"),
            ("Nhân vật này trông cứng quá.", "gesture"),
            ("Cho chú robot có cảm giác đang đợi một ai đó.", "waiting"),
            ("Đừng vẽ thêm nước mắt, hãy thể hiện bằng dáng ngồi.", "waiting"),
            ("Tôi muốn cái cây này có cảm giác đã sống ở đây hàng trăm năm.", "old-tree"),
            ("Giữ nguyên nhân vật nhưng đổi góc nhìn.", "viewpoint"),
            ("Cho bức tranh bớt hoàn hảo và gần gũi hơn.", "less-perfect"),
            ("Đơn giản hóa nhưng đừng làm mất cảm xúc.", "simplify"),
            ("Đừng sửa những phần tôi vừa tự vẽ.", "keep-mine"),
            ("Make the flower on the left feel heavier and older. Let it bend toward the table.", "older-flower"),
            ("Make the robot look hopeful instead of defeated.", "hopeful"),
            ("Keep the pose but make it morning after the rain.", "after-rain"),
            ("Make the child look more tired, and keep everything else the same.", "tired"),
            ("Trông bé phải mệt hơn.", "tired"),
            ("Remove half the decorative detail.", "simplify"),
            ("Make the paper boat the second most important visual element.", "focus"),
        ] {
            let f = find(said, 3);
            assert_eq!(f.first().map(|l| l.id), Some(id), "{said}: {:?}", f.iter().map(|l| (l.id, score(l, &fold(said)))).collect::<Vec<_>>());
        }
        assert!(find("quarterly tax return", 3).is_empty());
    }

    #[test]
    fn every_change_a_lesson_offers_is_one_the_scene_takes() {
        let s = Scene::new(&json!({"things": [
            "bench", {"kind": "robot", "on": "bench"}, "tree", "cat", "chair", "bag", "table", {"kind": "vase", "on": "table"}, {"kind": "bouquet", "in": "vase"}, "rain"]}))
        .unwrap();
        let mut ids = std::collections::BTreeSet::new();
        for l in LESSONS {
            assert!(ids.insert(l.id), "{} twice", l.id);
            assert!(crate::stage::STAGES.iter().any(|q| q.0 == l.look) || l.look == "values", "{}", l.look);
            let c = l.changes(Some(&s), None);
            assert_eq!(c.is_empty(), l.tries.is_empty(), "{}", l.id);
            let (c, _) = crate::select::resolve(&s, None, &c).unwrap_or_else(|e| panic!("{}: {e}", l.id));
            s.with(&c).unwrap_or_else(|e| panic!("{}: {e}", l.id));
        }
    }
}
