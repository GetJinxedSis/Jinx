//! The replacements of the two programs that sort the screen's tiles into the sun
//! shadow lists: `eae3498e6553afa8` counts the tiles of each class, `b8f3f7979d6bbc50`
//! writes them into the room that was counted. A tile classified differently by the two
//! lands outside its list.

const COUNT: &str = include_str!("../../../shaders/replace/eae3498e6553afa8.compute.hlsl");
const WRITE: &str = include_str!("../../../shaders/replace/b8f3f7979d6bbc50.compute.hlsl");
const RT_COUNT_INC: &str = include_str!("../../../shaders/replace/classification_list_counts.hlsli");
const RT_WRITE: &str = include_str!("../../../shaders/replace/4e9b58cc637d9272.compute.hlsl");

/// The code from `uint mask` to the end of the class selection, without comments and
/// indentation.
fn classes(source: &str) -> Vec<&str> {
    let lines = code(source);
    let start = lines
        .iter()
        .position(|l| l.starts_with("uint mask = 0u;"))
        .expect("the class selection");
    let mut depth = 0i32;
    let mut end = start;
    for (i, l) in lines.iter().enumerate().skip(start + 1) {
        depth += l.matches('{').count() as i32 - l.matches('}').count() as i32;
        if depth == 0 && *l == "}" {
            end = i;
            break;
        }
    }
    assert!(end > start, "the class selection does not close");
    lines[start..=end].to_vec()
}

#[test]
fn the_count_and_the_writer_classify_alike() {
    assert_eq!(classes(COUNT), classes(WRITE));
}

#[test]
fn the_count_depends_on_no_wave_size() {
    let code: String = COUNT
        .lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !code.contains("Wave"),
        "a wave operation or WaveSize in the count"
    );
}

/// The lines of `source` without comments and indentation, empty ones left out.
fn code(source: &str) -> Vec<&str> {
    source
        .lines()
        .map(|l| l.split("//").next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .collect()
}

/// Where `block` begins in `lines` as consecutive lines, if it does.
fn find(lines: &[&str], block: &[&str]) -> Option<usize> {
    lines.windows(block.len()).position(|w| w == block)
}

/// The one line of `lines` that `is` takes; `what` names it in the failure.
fn only<'a>(lines: &[&'a str], what: &str, is: impl Fn(&str) -> bool) -> &'a str {
    let found: Vec<&str> = lines.iter().copied().filter(|l| is(l)).collect();
    assert_eq!(found.len(), 1, "one line {what}: {found:?}");
    found[0]
}

/// The one line of `lines` that begins with `start`.
fn line<'a>(lines: &[&'a str], start: &str) -> &'a str {
    only(lines, &format!("begins with {start:?}"), |l| {
        l.starts_with(start)
    })
}

/// The tile, its liveness and its word, right before the class selection.
const TILE: &[&str] = &[
    "uint gid = (group << 10u) + t;",
    "bool live = edge_x > float((gid % width) << 4u) && edge_y > float((gid / width) << 4u) \
     && gid < count;",
    "uint word = live ? words[min((count << 1u) + gid, MAX_ELEMENT)] : 0u;",
];

/// The 25 counters and group-live flag cleared, and every thread past the clearing before any thread adds.
const CLEARED: &[&str] = &[
    "if (t < 25u)",
    "counts[t] = 0u;",
    "if (t == 0u)",
    "any_live = 0u;",
    "GroupMemoryBarrierWithGroupSync();",
];

/// Right after the class selection: any live tile sets the group-live flag and adds one to
/// the counter of each class in its mask, then every thread passes the barrier.
const ADDED: &[&str] = &[
    "if (live)",
    "InterlockedOr(any_live, 1u);",
    "[unroll]",
    "for (uint c = 0u; c < 25u; c += 1u)",
    "{",
    "if ((mask & (1u << c)) != 0u)",
    "InterlockedAdd(counts[c], 1u);",
    "}",
    "GroupMemoryBarrierWithGroupSync();",
];

/// Right after the adds: threads 0-24 store the group's totals, class c at byte
/// `group * 100 + 4 c` of table 1 +0x40, whenever any tile in the group is live; then the program ends.
const STORED: &[&str] = &[
    "if (any_live != 0u && t < 25u)",
    "{",
    "uint be = list_word(table1, 64u);",
    "uint bs = view_shift(be);",
    "RWByteAddressBuffer bv = ResourceDescriptorHeap[min(be, NULL_SLOT)];",
    "uint off = group * 100u + (t << 2u);",
    "uint off_s = off + bs;",
    "bv.Store(min(off_s < bs ? off : off_s, MAX_BYTE), counts[t]);",
    "}",
    "}",
];

/// The writer fills each class's list from the totals stored here, so they must be exactly
/// the live tiles of each class in the group: each such tile adds one to its classes'
/// group-shared counters, between a barrier after the clearing and one before the store.
#[test]
fn the_count_adds_each_live_tile_to_its_classes_and_stores_the_totals() {
    let lines = code(COUNT);
    let class = classes(COUNT);
    let class_at = find(&lines, &class).expect("the class selection in the count");
    let class_end = class_at + class.len();
    let tile_at = class_at
        .checked_sub(TILE.len())
        .expect("the tile before the classes");

    assert_eq!(find(&lines, TILE), Some(tile_at), "the tile");
    let cleared = find(&lines, CLEARED).expect("the counters cleared");
    assert!(
        cleared < tile_at,
        "the counters cleared before the tile is read"
    );
    assert_eq!(find(&lines, ADDED), Some(class_end), "the adds");
    assert_eq!(
        find(&lines, STORED),
        Some(class_end + ADDED.len()),
        "the store"
    );
    assert_eq!(
        class_end + ADDED.len() + STORED.len(),
        lines.len(),
        "the store ends the program"
    );

    let counters: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| l.contains("counts"))
        .collect();
    assert_eq!(
        counters,
        [
            "groupshared uint counts[25];",
            "counts[t] = 0u;",
            "InterlockedAdd(counts[c], 1u);",
            "bv.Store(min(off_s < bs ? off : off_s, MAX_BYTE), counts[t]);",
        ],
        "the counters are used only to clear, add and store"
    );

    // The blocks can fail to match: the writer counts by waves, not with these adds.
    assert_eq!(find(&code(WRITE), ADDED), None);
}

/// The count and the writer must run on the same groups of the same tiles and read the same
/// word through the same constants, tiles in a row included, or a tile is counted in one
/// class or group and listed in another: the same interface, helpers and bounds, the same
/// group, tables, constants, picture edges and word.
#[test]
fn the_count_and_the_writer_read_the_tile_alike() {
    let count = code(COUNT);
    let write = code(WRITE);
    for start in [
        "cbuffer UserData",
        "ByteAddressBuffer table_lists",
        "ByteAddressBuffer view_shifts",
        "static const uint MAX_BYTE",
        "static const uint MAX_ELEMENT",
        "uint list_word(",
        "uint view_shift(",
        "[numthreads(",
        "uint4 u =",
        "uint table0 =",
        "uint table1 =",
        "uint group =",
        "uint ce =",
        "bool ce_heap =",
        "ByteAddressBuffer cv =",
        "uint4 k =",
        "uint count =",
        "uint width =",
        "uint se =",
        "uint ss =",
        "ByteAddressBuffer sv =",
        "float edge_x =",
        "float edge_y =",
    ] {
        assert_eq!(line(&count, start), line(&write, start), "{start}");
    }

    // The words are an R32_UINT view: both programs declare it RWBuffer<uint> and read the word
    // as it stands, with no asuint and no float4 view (README "Descriptors").
    for (name, lines) in [("count", &count), ("writer", &write)] {
        assert_eq!(
            line(lines, "RWBuffer<"),
            "RWBuffer<uint> words = ResourceDescriptorHeap[min(list_word(table0, 1920u), NULL_SLOT)];",
            "the {name}'s view of the tile words"
        );
        assert_eq!(
            word_read(lines),
            "words[min((count << 1u) + gid, MAX_ELEMENT)]",
            "the {name}'s read of the tile word"
        );
        let code = lines.join("\n");
        assert!(
            !code.contains("asuint("),
            "the {name} reads the words through asuint"
        );
        assert!(!code.contains("float4"), "the {name} has a float4 view");
    }
    // The writer also stores the packed word through the same view, as it is.
    assert_eq!(
        line(&write, "words[min(at, MAX_ELEMENT)]"),
        "words[min(at, MAX_ELEMENT)] = value;",
        "the writer's store of the tile word"
    );
}

/// The expression that reads the tile's word (element 2 count + gid), from `words[` to the
/// end of the expression.
fn word_read<'a>(lines: &[&'a str]) -> &'a str {
    let l = only(lines, "reads the tile's word", |l| {
        l.contains("words[min((count << 1u) + gid,")
    });
    let from = l.find("words[").expect("the read");
    let end = l
        .strip_suffix(" : 0u;")
        .or_else(|| l.strip_suffix(';'))
        .expect("the read's end");
    &l[from..end.len()]
}

/// Every `GroupMemoryBarrierWithGroupSync();` inside `main` must sit at top-level function
/// brace depth (`1`) so no divergent branch can deadlock the workgroup.
fn assert_all_barriers_unconditional(name: &str, source: &str, expected_count: usize) {
    let lines = code(source);
    let main_start = lines
        .iter()
        .position(|l| l.starts_with("void main("))
        .unwrap_or_else(|| panic!("{name}: missing main()"));
    let mut depth = 0i32;
    let mut barriers = 0usize;
    for l in &lines[main_start..] {
        if *l == "GroupMemoryBarrierWithGroupSync();" {
            assert_eq!(
                depth, 1,
                "{name}: GroupMemoryBarrierWithGroupSync() at divergent brace depth {depth}"
            );
            barriers += 1;
        }
        depth += l.matches('{').count() as i32 - l.matches('}').count() as i32;
    }
    assert_eq!(barriers, expected_count, "{name}: barrier count");
}

#[test]
fn all_four_shadow_tile_classifiers_use_group_wide_any_live_and_uint_buffer() {
    for (name, src, expected_barriers) in [
        ("eae3498e6553afa8", COUNT, 2),
        ("b8f3f7979d6bbc50", WRITE, 4),
        ("classification_list_counts.hlsli", RT_COUNT_INC, 2),
        ("4e9b58cc637d9272", RT_WRITE, 4),
    ] {
        let lines = code(src);
        let joined = lines.join("\n");
        assert!(
            joined.contains("groupshared uint any_live;"),
            "{name}: missing groupshared uint any_live"
        );
        assert!(
            joined.contains("InterlockedOr(any_live, 1u);"),
            "{name}: missing InterlockedOr(any_live, 1u)"
        );
        assert!(
            joined.contains("any_live != 0u"),
            "{name}: missing any_live != 0u gate"
        );
        assert!(
            !joined.contains("live0"),
            "{name}: must not gate on thread-0-only live0"
        );
        assert!(
            !joined.contains("t == 0u && live"),
            "{name}: must not gate count store on thread-0-only live"
        );
        assert_eq!(
            line(&lines, "RWBuffer<"),
            "RWBuffer<uint> words = ResourceDescriptorHeap[min(list_word(table0, 1920u), NULL_SLOT)];",
            "{name}: RWBuffer<uint> view"
        );
        assert!(!joined.contains("float4"), "{name}: must not use float4 view");
        assert!(!joined.contains("asuint("), "{name}: must not use asuint()");
        assert_all_barriers_unconditional(name, src, expected_barriers);
    }

    // Both RT and raster count passes stay independent of host wave size.
    let rt_count_code = code(RT_COUNT_INC).join("\n");
    assert!(
        !rt_count_code.contains("Wave"),
        "classification_list_counts.hlsli must not depend on wave size"
    );

    // RT writer stores packed tile words directly to RWBuffer<uint>.
    let rt_write = code(RT_WRITE);
    assert_eq!(
        line(&rt_write, "words[min(at, MAX_ELEMENT)]"),
        "words[min(at, MAX_ELEMENT)] = value;",
        "4e9b58cc637d9272 store"
    );
}

/// Under padded tile-row pitches (e.g. DLSS / dynamic resolution inside a wider tile buffer),
/// thread 0 of a 1024-tile workgroup can fall in the right-margin padding (`live0 == false`)
/// while hundreds of later threads wrap onto live rows. Verify `any_live` rescues every
/// partially-live group and still stays false on completely dead trailing groups.
#[test]
fn padded_pitch_groups_with_dead_thread0_have_live_tiles() {
    fn tile_live(gid: u32, width: u32, edge_x: f32, edge_y: f32, count: u32) -> bool {
        let x = gid % width;
        let y = gid / width;
        edge_x > ((x << 4) as f32) && edge_y > ((y << 4) as f32) && gid < count
    }

    fn group_stats(group: u32, width: u32, edge_x: f32, edge_y: f32, count: u32) -> (bool, usize) {
        let base = group << 10;
        let live0 = tile_live(base, width, edge_x, edge_y, count);
        let live_tiles = (0..1024u32)
            .filter(|&t| tile_live(base + t, width, edge_x, edge_y, count))
            .count();
        (live0, live_tiles)
    }

    // Case 1: 2224x1248 render (139x78 visible tiles) inside a 4K 240-tile row pitch.
    let (width_4k, edge_x_2224, edge_y_1248, count_4k) = (240u32, 2224.0f32, 1248.0f32, 240 * 78);
    let mut rescued_4k = Vec::new();
    for g in 0..((count_4k + 1023) / 1024) {
        let (live0, live_tiles) = group_stats(g, width_4k, edge_x_2224, edge_y_1248, count_4k);
        if !live0 && live_tiles > 0 {
            rescued_4k.push((g, live_tiles));
        }
    }
    // Groups 3 (gid0=3072, x0=192) and 6 (gid0=6144, x0=144) have live0=false yet >550 live tiles.
    let (g3_live0, g3_live) = group_stats(3, width_4k, edge_x_2224, edge_y_1248, count_4k);
    assert!(!g3_live0 && g3_live >= 550, "group 3: live0={g3_live0} live={g3_live}");
    let (g6_live0, g6_live) = group_stats(6, width_4k, edge_x_2224, edge_y_1248, count_4k);
    assert!(!g6_live0 && g6_live >= 550, "group 6: live0={g6_live0} live={g6_live}");
    assert!(rescued_4k.len() >= 6, "expected multiple rescued groups, got {rescued_4k:?}");
    // Past count, any_live stays false so dead trailing groups perform no OOB buffer store/load.
    let (dead_live0, dead_live) = group_stats(20, width_4k, edge_x_2224, edge_y_1248, count_4k);
    assert!(!dead_live0 && dead_live == 0);

    // Case 2: 1920x1080 render (120x68 visible tiles) inside a 160-tile row pitch.
    let (width_160, edge_x_1920, edge_y_1080, count_160) = (160u32, 1920.0f32, 1080.0f32, 160 * 68);
    let mut rescued_160 = Vec::new();
    for g in 0..((count_160 + 1023) / 1024) {
        let (live0, live_tiles) = group_stats(g, width_160, edge_x_1920, edge_y_1080, count_160);
        if !live0 && live_tiles > 0 {
            rescued_160.push((g, live_tiles));
        }
    }
    // Group 2 starts at gid0=2048 -> x0=2048%160=128 >= 120 (live0=false) while ~720 tiles are live.
    let (g2_live0, g2_live) = group_stats(2, width_160, edge_x_1920, edge_y_1080, count_160);
    assert!(!g2_live0 && g2_live >= 700, "group 2: live0={g2_live0} live={g2_live}");
    assert!(!rescued_160.is_empty(), "expected rescued groups for width=160 edge_x=1920");
    let (dead2_live0, dead2_live) = group_stats(12, width_160, edge_x_1920, edge_y_1080, count_160);
    assert!(!dead2_live0 && dead2_live == 0);
}
