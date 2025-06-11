pub fn unescape_description(description: String) -> String {
    description
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", r#"""#)
        .replace("&apos;", "'")
}
