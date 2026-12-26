//! Styles.xaml içindeki simge ve marka çizimleri (24 birimlik kutu; marka 56 birim).
pub fn icon(n: &str) -> &'static str {
    match n {
        "copy" => "M8,8 H20 V20 H8 Z M16,8 V4 H4 V16 H8",
        "save" => "M12,3 V15 M7,10 L12,15 L17,10 M4,16 V20 H20 V16",
        "pin" => "M8,4 H16 M9,4 V11 L6,14 H18 L15,11 V4 M12,14 V21",
        "search" => "M4,9 V4 H9 M15,4 H20 V9 M4,15 V20 H9 M7.5,11.5 A4,4 0 1 1 15.5,11.5 A4,4 0 1 1 7.5,11.5 Z M14.5,14.5 L20.5,20.5",
        "ocr" => "M4,9 V4 H9 M15,4 H20 V9 M4,15 V20 H9 M20,15 V20 H15 M8.5,8.5 H15.5 M12,8.5 V16",
        "ai" => "M5,4 H19 A2,2 0 0 1 21,6 V15 A2,2 0 0 1 19,17 H11 L6,21 V17 H5 A2,2 0 0 1 3,15 V6 A2,2 0 0 1 5,4 Z M12,6 C12.5,9 13.5,10 16.5,10.5 C13.5,11 12.5,12 12,15 C11.5,12 10.5,11 7.5,10.5 C10.5,10 11.5,9 12,6",
        "drag" => "M11,4 H4 V20 H20 V13 M14,4 H20 V10 M20,4 L11,13",
        "Select" => "M5,4 L19,10.5 L13,13 L10.5,19 Z",
        "Arrow" => "M5,19 L19,5 M9,5 H19 V15",
        "Text" => "M5,8 V5 H19 V8 M12,5 V19 M9,19 H15",
        "Ruler" => "M3,8 H21 V16 H3 Z M7.5,8 V12 M12,8 V12 M16.5,8 V12",
        "Rect" => "M4,6 H20 V18 H4 Z",
        "Backdrop" => "M3,4 H21 V20 H3 Z M8,9 H16 V15 H8 Z",
        "Pen" => "M5,19 L6,14 L16,4 L20,8 L10,18 Z M13,7 L17,11",
        "Magnifier" => "M4,10.5 A6.5,6.5 0 1 1 17,10.5 A6.5,6.5 0 1 1 4,10.5 Z M15.3,15.3 L21,21",
        "more" => "M5.0,11.5 H6.0 V12.5 H5.0 Z M11.5,11.5 H12.5 V12.5 H11.5 Z M18.0,11.5 H19.0 V12.5 H18.0 Z",
        "addcap" => "M4,9 V4 H9 M15,4 H20 V9 M4,15 V20 H9 M20,15 V20 H15 M12,9 V15 M9,12 H15",
        "Blur" => "M4,4 H20 V20 H4 Z M4,12 H20 M12,4 V20",
        "Highlight" => "M8,11 L15,4 L20,9 L13,16 H8 Z M4,20 H20",
        "Spotlight" => "M8,12 A4,4 0 1 1 16,12 A4,4 0 1 1 8,12 Z M12,3 V4.5 M12,19.5 V21 M3,12 H4.5 M19.5,12 H21 M5.6,5.6 L6.6,6.6 M17.4,17.4 L18.4,18.4 M18.4,5.6 L17.4,6.6 M6.6,17.4 L5.6,18.4",
        "Counter" => "M3.5,12 A8.5,8.5 0 1 1 20.5,12 A8.5,8.5 0 1 1 3.5,12 Z M10.5,8.5 H12.5 V16",
        "Oval" => "M3.5,12 A8.5,6.5 0 1 1 20.5,12 A8.5,6.5 0 1 1 3.5,12 Z",
        "Line" => "M5,19 L19,5",
        "history" => "M3.5,12 A8.5,8.5 0 1 0 6,6 M3.5,4.5 V8.5 H7.5 M12,7.5 V12 L15,14",
        "Cut" => "M5,8.5 V4 H19 V8.5 M5,15.5 V20 H19 V15.5 M3,12 H5.5 M9,12 H15 M18.5,12 H21",
        "paste" => "M4,5 H20 V19 H4 Z M4,16 L9,11 L13,15 L15.5,12.5 L20,17 M15.0,8.2 H16.0 V9.2 H15.0 Z",
        "crop" => "M7,3 V17 H21 M3,7 H17 V21",
        "fit" => "M9,4 V9 H4 M15,4 V9 H20 M9,20 V15 H4 M15,20 V15 H20",
        "pad" => "M9,9 H15 V15 H9 Z M4,8 V4 H8 M16,4 H20 V8 M20,16 V20 H16 M8,20 H4 V16",
        "erase" => "M9,19 L4,14 L13,5 L20,12 L13,19 Z M8.5,9.5 L15.5,16.5 M13,19 H21",
        "close" => "M6,6 L18,18 M18,6 L6,18",
        "undo" => "M9,4 L4,9 L9,14 M4,9 H20 V19 H9",
        "redo" => "M15,4 L20,9 L15,14 M20,9 H4 V19 H15",
        "edit" => "M5,19 L6,14 L16,4 L20,8 L10,18 Z M13,7 L17,11",
        "gear" => "M3,7 H21 M3,17 H21 M8,4 V10 M16,14 V20",
        "key" => "M3,6 H21 V18 H3 Z M7,10 H7.1 M10.4,10 H10.5 M13.6,10 H13.7 M17,10 H17.1 M8,14 H16",
        "min" => "M6,12 H18",
        "max" => "M6,6 H18 V18 H6 Z",
        _ => "",
    }
}
#[cfg_attr(not(test), allow(dead_code))]
pub const ALL: &[&str] = &["copy", "save", "pin", "search", "ai", "ocr", "drag", "Select", "Arrow", "Text", "Ruler", "Rect", "Backdrop", "Pen", "Magnifier", "more", "addcap", "Blur", "Highlight", "Spotlight", "Counter", "Oval", "Line", "Cut", "history", "paste", "crop", "fit", "pad", "erase", "close", "undo", "redo", "edit", "gear", "key", "min", "max"];
pub const MARK: &str = "M0,0 H56 V26 H26 V56 H0 Z M33,33 H56 V56 H33 Z";
pub const WORD: &str = "M0,0 H16.5 L30,39 L43.5,0 H60 L38,60 H22 Z M66,0 H81 V60 H66 Z M66,-23 H81 V-8 H66 Z M90,0 H139 V12.5 L109,47 H139 V60 H89 V47.5 L119,13 H90 Z M146,30 A31.5,31.5 0 1 1 209,30 A31.5,31.5 0 1 1 146,30 Z M161,30 A16.5,17.5 0 1 0 194,30 A16.5,17.5 0 1 0 161,30 Z M159,-23 H174 V-8 H159 Z M181,-23 H196 V-8 H181 Z M217,0 H231.5 V8.5 C235,2 241,-1 249.500,-1 V14 C238,14 232,20 232,32 V60 H217 Z";
