//! Window styles as ShareX's Inspect window lists them: the value cast to its WindowStyles
//! [Flags] enum (ShareX.HelpersLib/Native/NativeEnums.cs:1597-1880, window and extended styles in
//! one enum) and written by .NET's Enum.ToString.

/// The enum's names in .NET's sorted order (by value; equal values in the order .NET keeps them,
/// as `Enum.GetNames` lists them).
const NAMES: &[(&str, u32)] = &[
    ("WS_OVERLAPPED", 0),
    ("WS_EX_RIGHTSCROLLBAR", 0),
    ("WS_EX_LEFT", 0),
    ("WS_TILED", 0),
    ("WS_EX_LTRREADING", 0),
    ("WS_EX_DLGMODALFRAME", 0x1),
    ("WS_EX_NOPARENTNOTIFY", 0x4),
    ("WS_EX_TOPMOST", 0x8),
    ("WS_EX_ACCEPTFILES", 0x10),
    ("WS_EX_TRANSPARENT", 0x20),
    ("WS_EX_MDICHILD", 0x40),
    ("WS_EX_TOOLWINDOW", 0x80),
    ("WS_EX_WINDOWEDGE", 0x100),
    ("WS_EX_PALETTEWINDOW", 0x188),
    ("WS_EX_CLIENTEDGE", 0x200),
    ("WS_EX_OVERLAPPEDWINDOW", 0x300),
    ("WS_EX_CONTEXTHELP", 0x400),
    ("WS_EX_RIGHT", 0x1000),
    ("WS_EX_RTLREADING", 0x2000),
    ("WS_EX_LEFTSCROLLBAR", 0x4000),
    ("WS_EX_CONTROLPARENT", 0x10000),
    ("WS_MAXIMIZEBOX", 0x10000),
    ("WS_TABSTOP", 0x10000),
    ("WS_GROUP", 0x20000),
    ("WS_EX_STATICEDGE", 0x20000),
    ("WS_MINIMIZEBOX", 0x20000),
    ("WS_THICKFRAME", 0x40000),
    ("WS_EX_APPWINDOW", 0x40000),
    ("WS_SIZEBOX", 0x40000),
    ("WS_SYSMENU", 0x80000),
    ("WS_EX_LAYERED", 0x80000),
    ("WS_EX_NOINHERITLAYOUT", 0x100000),
    ("WS_HSCROLL", 0x100000),
    ("WS_VSCROLL", 0x200000),
    ("WS_DLGFRAME", 0x400000),
    ("WS_EX_LAYOUTRTL", 0x400000),
    ("WS_BORDER", 0x800000),
    ("WS_CAPTION", 0xC00000),
    ("WS_OVERLAPPEDWINDOW", 0xCF0000),
    ("WS_TILEDWINDOW", 0xCF0000),
    ("WS_MAXIMIZE", 0x1000000),
    ("WS_CLIPCHILDREN", 0x2000000),
    ("WS_EX_COMPOSITED", 0x2000000),
    ("WS_CLIPSIBLINGS", 0x4000000),
    ("WS_EX_NOACTIVATE", 0x8000000),
    ("WS_DISABLED", 0x8000000),
    ("WS_VISIBLE", 0x10000000),
    ("WS_ICONIC", 0x20000000),
    ("WS_MINIMIZE", 0x20000000),
    ("WS_CHILD", 0x40000000),
    ("WS_CHILDWINDOW", 0x40000000),
    ("WS_POPUP", 0x80000000),
    ("WS_POPUPWINDOW", 0x80880000),
];

/// .NET's [Flags] Enum.ToString: from the largest value down, every name whose bits are all
/// still set takes them; the names are listed smallest first, ", " apart. Zero is the first
/// name with value zero; bits no name covers make it the plain number.
pub fn flags_text(v: u32) -> String {
    if v == 0 {
        return NAMES[0].0.to_string();
    }
    let mut rest = v;
    let mut found = Vec::new();
    for (i, (_, val)) in NAMES.iter().enumerate().rev() {
        if *val != 0 && rest & val == *val {
            rest &= !val;
            found.push(i);
        }
    }
    if rest != 0 {
        return v.to_string();
    }
    found.reverse();
    found.iter().map(|&i| NAMES[i].0).collect::<Vec<_>>().join(", ")
}

/// BorderlessWindowManager.MakeWindowBorderless: the styles without a caption, maximize box,
/// system menu or sizing frame, and without client, dialog or static edges.
pub fn borderless(style: u32, ex_style: u32) -> (u32, u32) {
    const WS_CAPTION: u32 = 0x00C0_0000;
    const WS_MAXIMIZEBOX: u32 = 0x0001_0000;
    const WS_SYSMENU: u32 = 0x0008_0000;
    const WS_THICKFRAME: u32 = 0x0004_0000;
    const WS_EX_CLIENTEDGE: u32 = 0x200;
    const WS_EX_DLGMODALFRAME: u32 = 0x1;
    const WS_EX_STATICEDGE: u32 = 0x0002_0000;
    (style & !(WS_CAPTION | WS_MAXIMIZEBOX | WS_SYSMENU | WS_THICKFRAME), ex_style & !(WS_EX_CLIENTEDGE | WS_EX_DLGMODALFRAME | WS_EX_STATICEDGE))
}

/// NativeMethods.SearchWindow's second step: a main window title containing `search`, ignoring
/// case (the first step is an exact match).
pub fn title_matches(title: &str, search: &str) -> bool {
    title.to_lowercase().contains(&search.to_lowercase())
}

/// As the Inspect window shows them: one name per line.
pub fn lines(v: u32) -> String {
    flags_text(v).replace(", ", "\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_read_as_dotnet_writes_them() {
        // Checked against .NET 9's Enum.ToString of ShareX's WindowStyles.
        assert_eq!(flags_text(0), "WS_OVERLAPPED");
        assert_eq!(flags_text(0x14CF0000), "WS_TILEDWINDOW, WS_CLIPSIBLINGS, WS_VISIBLE");
        assert_eq!(flags_text(0x20000), "WS_MINIMIZEBOX");
        assert_eq!(flags_text(0x10000), "WS_TABSTOP");
        assert_eq!(flags_text(0x40000), "WS_SIZEBOX");
        assert_eq!(flags_text(0x80000), "WS_EX_LAYERED");
        assert_eq!(flags_text(0xC00000), "WS_CAPTION");
        assert_eq!(flags_text(0x40000000), "WS_CHILDWINDOW");
        assert_eq!(flags_text(0x20000000), "WS_MINIMIZE");
        assert_eq!(flags_text(0x108), "WS_EX_TOPMOST, WS_EX_WINDOWEDGE");
        assert_eq!(flags_text(0x300), "WS_EX_OVERLAPPEDWINDOW");
        assert_eq!(flags_text(0x40100), "WS_EX_WINDOWEDGE, WS_SIZEBOX");
        assert_eq!(flags_text(0x200008), "WS_EX_TOPMOST, WS_VSCROLL");
        assert_eq!(flags_text(2), "2");
        assert_eq!(lines(0x108), "WS_EX_TOPMOST\r\nWS_EX_WINDOWEDGE");
    }

    #[test]
    fn borderless_drops_the_frame_and_keeps_the_rest() {
        // A normal window: visible, clip siblings, overlapped window; window edge.
        let (s, e) = borderless(0x14CF_0000, 0x0000_0300);
        assert_eq!(flags_text(s), "WS_MINIMIZEBOX, WS_CLIPSIBLINGS, WS_VISIBLE");
        assert_eq!(flags_text(e), "WS_EX_WINDOWEDGE");
        assert!(title_matches("Minecraft 1.21 - Singleplayer", "minecraft"));
        assert!(!title_matches("Notepad", "pad2"));
    }
}
