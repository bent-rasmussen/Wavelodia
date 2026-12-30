//! What Windows wants beside the program itself.
//!
//! Rust's own MinGW lacks the import library for shlwapi, which the window needs; `native/libshlwapi.a` is the one
//! from the winapi crate (MIT or Apache-2.0). It has no resource compiler either, so the icon that Explorer and the
//! taskbar show is put here, as the object file such a compiler would have made.
const ICON: &str = "packaging/wavelodia.ico";
/// Where all lies that makes the sound.
const SOUND: [&str; 3] = ["src/engine", "src/formats", "src/song.rs"];

/// Every file there, always in the same order.
fn files(at: &std::path::Path, all: &mut Vec<std::path::PathBuf>) {
    let Ok(within) = std::fs::read_dir(at) else { return all.push(at.into()) };
    let mut within: Vec<_> = within.flatten().map(|f| f.path()).collect();
    within.sort();
    within.iter().for_each(|f| files(f, all));
}

/// A number that is another one when the sound may be. What was measured with an older program can be used again as long as it stays.
fn sound() -> u64 {
    let mut all = Vec::new();
    SOUND.iter().for_each(|s| files(s.as_ref(), &mut all));
    let text = all.iter().flat_map(|f| std::fs::read(f).unwrap_or_default());
    text.filter(|b| *b != b'\r').fold(0xcbf2_9ce4_8422_2325, |s, b| (s ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

fn main() {
    for file in ["native", "build.rs", ICON].iter().chain(&SOUND) {
        println!("cargo:rerun-if-changed={file}");
    }
    println!("cargo:rustc-env=SOUND={:016x}", sound());
    let of = |name: &str| std::env::var(name).unwrap_or_default();
    if of("CARGO_CFG_TARGET_OS") != "windows" {
        return;
    }
    if of("CARGO_CFG_TARGET_ENV") == "gnu" {
        println!("cargo:rustc-link-search=native={}/native", of("CARGO_MANIFEST_DIR"));
    }
    // The machine, and its name for an address counted from where the program starts.
    let (machine, address) = match of("CARGO_CFG_TARGET_ARCH").as_str() {
        "x86_64" => (0x8664, 3),
        "aarch64" => (0xaa64, 2),
        _ => return,
    };
    let path = format!("{}/icon.o", of("OUT_DIR"));
    let icon = std::fs::read(ICON).expect(ICON);
    std::fs::write(&path, object(&icon, machine, address)).expect("the icon's object file");
    println!("cargo:rustc-link-arg-bin=wavelodia-gui={path}");
}

fn put(into: &mut Vec<u8>, bytes: usize, value: usize) {
    into.extend_from_slice(&(value as u32).to_le_bytes()[..bytes]);
}

/// A COFF object with one section, `.rsrc`: a tree of kind, number and language, and then the data.
fn object(icon: &[u8], machine: usize, address: usize) -> Vec<u8> {
    const ICON: usize = 3;
    const GROUP: usize = 14;
    // The file begins with a list of its pictures. Windows wants the same list, but with each one's number for its place.
    let number = |at: usize, bytes: usize| (0..bytes).fold(0, |n, i| n | usize::from(icon[at + i]) << (8 * i));
    let count = number(4, 2);
    let mut data = Vec::new();
    let mut group = icon[..6].to_vec();
    for i in 0..count {
        let entry = 6 + 16 * i;
        let from = number(entry + 12, 4);
        data.push(icon[from..from + number(entry + 8, 4)].to_vec());
        group.extend_from_slice(&icon[entry..entry + 12]);
        put(&mut group, 2, i + 1);
    }
    data.push(group);

    let n = data.len();
    // A table is 16 bytes, and 8 more for each of its entries.
    let kinds = 16 + 2 * 8;
    let languages = kinds + 16 + 8 * count + 16 + 8;
    let entries = languages + 24 * n;
    let mut start = (entries + 16 * n).next_multiple_of(8);
    let mut tree = Vec::new();
    let table = |tree: &mut Vec<u8>, items: &[(usize, usize)]| {
        for (bytes, value) in [(4, 0), (4, 0), (4, 0), (2, 0), (2, items.len())] {
            put(tree, bytes, value);
        }
        for &(id, at) in items {
            put(tree, 4, id);
            put(tree, 4, at);
        }
    };
    const DEEPER: usize = 1 << 31;
    table(&mut tree, &[(ICON, DEEPER | kinds), (GROUP, DEEPER | (kinds + 16 + 8 * count))]);
    table(&mut tree, &(0..count).map(|i| (i + 1, DEEPER | (languages + 24 * i))).collect::<Vec<_>>());
    table(&mut tree, &[(1, DEEPER | (languages + 24 * count))]);
    for i in 0..n {
        table(&mut tree, &[(0x409, entries + 16 * i)]);
    }
    for d in &data {
        for value in [start, d.len(), 0, 0] {
            put(&mut tree, 4, value);
        }
        start = (start + d.len()).next_multiple_of(8);
    }
    for d in &data {
        tree.resize(tree.len().next_multiple_of(8), 0);
        tree.extend_from_slice(d);
    }
    tree.resize(tree.len().next_multiple_of(8), 0);

    let (raw, relocations) = (20 + 40, 20 + 40 + tree.len());
    let mut o = Vec::new();
    for (bytes, value) in [(2, machine), (2, 1), (4, 0), (4, relocations + 10 * n), (4, 1), (2, 0), (2, 0)] {
        put(&mut o, bytes, value);
    }
    o.extend_from_slice(b".rsrc\0\0\0");
    // Data that is there from the start and can be read, on a multiple of eight.
    for (bytes, value) in [(4, 0), (4, 0), (4, tree.len()), (4, raw), (4, relocations), (4, 0), (2, n), (2, 0), (4, 0x4040_0040)] {
        put(&mut o, bytes, value);
    }
    o.extend(tree);
    for i in 0..n {
        for (bytes, value) in [(4, entries + 16 * i), (4, 0), (2, address)] {
            put(&mut o, bytes, value);
        }
    }
    // The one symbol: the section itself. After it comes an empty table of long names.
    o.extend_from_slice(b".rsrc\0\0\0");
    for (bytes, value) in [(4, 0), (2, 1), (2, 0), (1, 3), (1, 0), (4, 4)] {
        put(&mut o, bytes, value);
    }
    o
}
