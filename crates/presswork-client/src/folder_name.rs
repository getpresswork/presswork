/// The name of the folder on this computer for the files of a server.
#[must_use]
pub fn folder_name(server: &str) -> String {
    server
        .split_once("://")
        .map_or(server, |(_, host)| host)
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '-') {
                character
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_has_one_folder_without_special_characters() {
        assert_eq!(
            folder_name("https://books.example.org"),
            "books.example.org"
        );
        assert_eq!(folder_name("http://127.0.0.1:7878"), "127.0.0.1_7878");
        assert_eq!(folder_name("https://a.org/x"), "a.org_x");
    }
}
