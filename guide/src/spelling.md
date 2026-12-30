# Spelling and house style

Presswork checks the text of your documents after each compilation. It examines only the text that the pages show. It does not examine code, math, or raw text.

## Download the dictionaries

1. Select **Typst versions and dictionaries** in the Presswork menu, or click **Dictionaries…** in the [settings](settings.md). The Toolchains panel opens at the bottom of the window.
2. In the dictionaries column, click **Download** next to each language that you need.

There are 14 dictionaries. They are English (United States and United Kingdom), German (Germany, Austria, and Switzerland), French, Spanish, and Italian. They are also Dutch, Portuguese (Brazil and Portugal), Polish, Russian, and Danish. Presswork checks the digest of each file.

The language of the text comes from the Typst `lang` and `region` settings, for example:

```typst
#set text(lang: "en", region: "gb")
```

A language without a region uses the first dictionary of that language, for example `en` uses English (United States).

## Spelling problems

![A word with a spelling error, and the list with the suggestion and the two word lists](../images/corrections.png)

- A misspelled word has a dotted red line. Keep the mouse pointer on it to see the problem.
- Right-click the word, or push Ctrl+. on it, to see the suggestions of the dictionary. Select one.
- **Add "word" to the word list** adds the word to `presswork-words.txt` in the project folder. Your team shares this list.
- **Add "word" to the personal dictionary** adds the word to your personal dictionary. The word is then correct in all your projects.
- To change your personal dictionary, select **Settings…** in the Presswork menu, then **Open personal dictionary**. It opens in the text editor of your system.

The word list has one word on each line. Lines that start with `#` are comments. A word in small letters also permits the same word with capital letters.

## House style

The file `presswork-style.toml` in the project folder holds the house style rules of your team. Each `[[rule]]` table is one rule:

```toml
[[rule]]
text = "organise"
replacement = "organize"

[[rule]]
text = "in order to"
replacement = "to"
message = "Use the short form."

[[rule]]
pattern = '(\d+)-(\d+)'
replacement = '$1–$2'
message = "Use an en dash between two numbers."
```

- `text` finds whole words. A text in small letters also finds words with capital letters.
- `pattern` is a regular expression. In the replacement, `$1` gives the first group.
- `replacement` and `message` are optional.

A house style problem has a dotted line in the warning color. Push Ctrl+. on it to apply the replacement. If the file has an error, a notice at the corner of the window describes the problem.

### The rules of an organization

An organization on a Presswork server can have its own rules. Each server project of the organization uses them together with the rules in its `presswork-style.toml`. The tooltip of a problem shows if the rule comes from the organization.

If two rules find the same text, the replacement of the project comes first.

To change the rules, you must be an administrator of the organization:

1. Select **Administration…** in the Presswork menu.
2. Select **House style**.
3. Write the rules in the same format as in `presswork-style.toml`.
4. Click **Save**. If a rule is not valid, the panel describes the problem, and you cannot save.

Your open project uses the new rules immediately. The other members get them when they open a project again.
