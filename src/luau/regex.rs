use regex::Regex;

fn compile(pattern: &str) -> Result<Regex, String> {
    Regex::new(pattern).map_err(|error| error.to_string())
}

pub(super) fn find(pattern: &str, text: &str) -> Result<(String, usize), String> {
    let regex = compile(pattern)?;
    let found = regex.find(text).ok_or_else(|| "no match".to_owned())?;

    Ok((found.as_str().to_owned(), found.start() + 1))
}

pub(super) fn find_all(pattern: &str, text: &str) -> Result<Vec<String>, String> {
    let regex = compile(pattern)?;
    Ok(regex.find_iter(text).map(|found| found.as_str().to_owned()).collect())
}

pub(super) fn replace(pattern: &str, text: &str, replacement: &str) -> Result<(String, usize), String> {
    let regex = compile(pattern)?;
    let count = regex.find_iter(text).count();
    Ok((regex.replace_all(text, replacement).into_owned(), count))
}

pub(super) fn split(pattern: &str, text: &str) -> Result<Vec<String>, String> {
    let regex = compile(pattern)?;
    Ok(regex.split(text).map(|part| part.to_owned()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_match_reports_text_and_position() {
        let (found, start) = find(r"\d+", "order 42 ships").expect("match");

        assert_eq!(found, "42");
        assert_eq!(start, 7);
        assert!(find(r"\d+", "nothing").is_err());
        assert!(find("[", "text").is_err());
    }

    #[test]
    fn all_matches_are_collected_in_order() {
        let found = find_all(r"[a-z]+", "one two 3 three").expect("all");

        assert_eq!(found, vec!["one", "two", "three"]);
        assert!(find_all(r"[a-z]+", "123").expect("none").is_empty());
    }

    #[test]
    fn replace_uses_capture_groups_and_counts() {
        let (text, count) = replace(r"(\w+)@(\w+)", "mail me or ping them", "$2:$1").expect("replace");

        assert_eq!(count, 0);
        assert_eq!(text, "mail me or ping them");

        let (text, count) = replace(r"(\w+)@(\w+)", "a@b and c@d", "$2:$1").expect("replace");
        assert_eq!(count, 2);
        assert_eq!(text, "b:a and d:c");
    }

    #[test]
    fn split_cuts_on_the_pattern() {
        let parts = split(r"\s*,\s*", "a , b,c").expect("split");

        assert_eq!(parts, vec!["a", "b", "c"]);
        let parts = split(r"\d+", "x1y22z").expect("digits");
        let texts: Vec<&str> = parts.iter().map(String::as_str).collect();
        assert_eq!(texts, ["x", "y", "z"]);
    }
}