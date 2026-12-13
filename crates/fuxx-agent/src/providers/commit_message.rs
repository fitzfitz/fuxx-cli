//! The commit message an agent is asked for (M11aq's ✦): the prompt from the staged diff, and what fuxx
//! keeps of the answer.

/// The prompt for a commit message from the staged `diff` (M11aq's ✦): one imperative summary
/// line, the reply nothing but that line; what was left out (secret-looking files) or cut said.
pub fn commit_message_prompt(diff: &fuxx_git::commit::StagedDiff) -> String {
    let mut prompt = String::from(
        "Write a git commit message for the staged changes below. Reply with only the message: \
         one summary line in the imperative mood, at most 72 characters, no quotes, no code \
         fences, no explanation.\n",
    );
    if !diff.skipped.is_empty() {
        prompt.push_str(&format!(
            "(Also staged but not shown, as they may hold secrets: {}.)\n",
            diff.skipped.join(", ")
        ));
    }
    if diff.cut {
        prompt.push_str("(The diff was cut to fit; summarise what is shown.)\n");
    }
    prompt.push('\n');
    prompt.push_str(&diff.text);
    prompt
}

/// The message in an agent's answer: its first line with text, out of any code fence, without
/// quotes or a "Commit message:" label; none when nothing is left.
pub fn clean_message(raw: &str) -> Option<String> {
    let line = raw
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("```"))?;
    let line = line
        .strip_prefix("Commit message:")
        .or_else(|| line.strip_prefix("commit message:"))
        .unwrap_or(line)
        .trim();
    let line = line
        .trim_matches(|c| c == '"' || c == '\'' || c == '`')
        .trim();
    (!line.is_empty()).then(|| line.to_string())
}
