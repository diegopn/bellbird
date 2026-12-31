pub fn escape_latex(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    escape_latex_into(input, &mut escaped);
    escaped
}

pub(crate) fn escape_latex_into(input: &str, escaped: &mut String) {
    if input.bytes().all(|byte| {
        !matches!(
            byte,
            b'\\' | b'{' | b'}' | b'$' | b'&' | b'%' | b'#' | b'_' | b'^' | b'~'
        )
    }) {
        escaped.push_str(input);
        return;
    }
    for character in input.chars() {
        escaped.push_str(match character {
            '\\' => r"\textbackslash{}",
            '{' => r"\{",
            '}' => r"\}",
            '$' => r"\$",
            '&' => r"\&",
            '%' => r"\%",
            '#' => r"\#",
            '_' => r"\_",
            '^' => r"\textasciicircum{}",
            '~' => r"\textasciitilde{}",
            _ => {
                escaped.push(character);
                continue;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaping_appends_plain_and_special_text() {
        let mut output = "prefix: ".to_owned();
        escape_latex_into("Olá, mundo. ", &mut output);
        escape_latex_into(r"\{}$&%#_^~", &mut output);
        assert_eq!(
            output,
            r"prefix: Olá, mundo. \textbackslash{}\{\}\$\&\%\#\_\textasciicircum{}\textasciitilde{}"
        );
        assert_eq!(escape_latex("αβγ"), "αβγ");
    }
}
