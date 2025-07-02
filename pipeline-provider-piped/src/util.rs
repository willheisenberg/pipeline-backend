pub fn unescape_description(description: String) -> String {
    description
        .replace("<br>", "\n")
        .replace("&nbsp;", "\u{00A0}")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", r#"""#)
        .replace("&apos;", "'")
}
