severity-error = error
severity-warning = warning
hint = hint: { $hint }

project-not-found = The folder { $folder } is not a Presswork project. A project folder contains a presswork.toml file.
project-invalid = The presswork.toml file is not correct: { $problem }
project-main-outside = The main file { $file } must be in the project folder.
project-main-missing = The main file { $file } does not exist.
project-read = Presswork cannot read { $file }. { $error }

pin-invalid = The Typst pin { $pin } is not valid.
pin-not-built-in = The project needs Typst { $pin }. The command-line tool has only Typst { $version }, so it cannot compile the project.

profile-unknown = The project has no export profile with the name { $name }.

problem-on-page = Page { $page }: { $problem }
problem-resolution = The image has { $ppi } ppi. The profile { $profile } needs { $minimum } ppi.
problem-alt = The image has no alternative text.
problem-heading-level = A heading of level { $level } comes after a heading of level { $previous }. Screen readers use the levels to move through the document.
problem-pdf-image = This image is a PDF file. A PDF/X-4 file cannot contain it. Change the image to an SVG file.
problem-epub = The EPUB file does not have this { $element }. Put it in html.frame() to add it as an image.
problem-table-header = The table has no header row. Add table.header() with the names of the columns.
problem-font = The font family { $family } is not available. Typst uses a different font.
problem-glyphs = No font has these characters: { $characters }
problem-page-size = The page is { $width } × { $height } { $unit }. The profile { $profile } needs { $needed_width } × { $needed_height } { $unit }.
problem-color = The document uses the color { $color }. The profile { $profile } permits only { $permitted }.
problem-gradient = A gradient uses the color space { $space }. The profile { $profile } permits only { $permitted }.
problem-bleed = The page has a bleed of { $bleed } { $unit }. The profile { $profile } needs { $needed }.
problem-near-edge = The text is { $distance } { $unit } from the edge of the page. The profile { $profile } needs { $needed }.
problem-ink = The color has { $percent }% of ink. The profile { $profile } permits { $maximum }%.
problem-widow = The last line of a paragraph is alone at the top of a page or column.
problem-orphan = The first line of a paragraph is alone at the bottom of a page or column.
problem-hyphens = { $lines } lines in sequence end with a hyphen.
problem-short-line = The last line of a paragraph has only { $characters ->
    [one] 1 character
   *[other] { $characters } characters
}.
problem-loose-line = The word spaces in this line are { $spacing }% of their normal width.
problem-outside-margins = This text goes { $distance } mm into the margin.
problem-grid = The baseline of this line is { $offset } { $unit } { $direction ->
    [above] above
   *[below] below
} the baseline grid.
problem-spelling = The word “{ $word }” is not in the dictionary for { $language }.
spelling-missing = Presswork has no dictionary for { $language }, so it did not check the spelling of this text.
problem-style = The house style does not permit “{ $text }”.
problem-style-replacement = { $message } Use “{ $replacement }”.
source-unused-variable = Nothing uses “{ $name }”.
source-unused-import = This file imports “{ $name }” and does not use it.
source-unused-figure = The text has no reference to “{ $name }”.
source-repeated-label = More than one place has the label “{ $name }”. A reference to it is an error.
source-rule-without-effect = This rule changes nothing. No content comes after it in its block or in its file.
source-heading-without-space = This line is not a heading. A heading has a space after “{ $name }”.
source-space-before-footnote = This space puts a gap between the text and the number of the footnote.
source-lost-character = Typst reads “{ $name }” as markup, so the document does not show it.
source-lost-label = “<{ $name }>” is a label, so the document does not show it.
source-comment-in-text = “{ $name }” starts a comment, so the document does not show the text after it.
source-accidental-list = This line starts with “{ $name }”, so it becomes an item of a list.
source-quotes-in-string = In a string, quotation marks stay straight and hyphens do not become dashes. Use square brackets.
source-apostrophe-at-start = Typst shows an opening quotation mark here, and not an apostrophe.
source-space-from-function = The line break at this edge of “{ $name }” puts a space next to a word.
source-repeated-supplement = The reference shows its own word, so the text has “{ $name }” two times.
source-typed-reference = “{ $name }” is typed by hand. It stays the same when the numbers change.
source-figure-without-caption = This figure has no caption, but it counts, so the captions skip a number. Set its numbering to none, or write a caption.
source-typed-heading-number = This heading gets a number from Typst, so it shows two numbers.
source-rule-without-number = This rule shows only “{ $name }”, so the headings lose their numbers.
source-page-rule-in-text = This rule starts a new page.
source-paragraph-rule-in-text = This rule divides the paragraph. A rule for paragraphs applies only to full paragraphs.
source-hidden-name = This name hides the function “{ $name }” of Typst, and the file uses the function.
source-manual-layout = This space or this break can be at a wrong place after the next change.
source-hyphen-as-dash = This is a hyphen. A dash is “--”.
source-space-before-unit = A line can end between the number and the unit in “{ $name }”.
format-syntax = { $path } has a syntax error, so it keeps its format.
format-read = Presswork cannot read { $path }. { $error }
style-error-file = The house style file { $file } is not valid: { $problem }
style-error-missing = Rule { $rule } in { $file } has no text and no pattern.
style-error-both = Rule { $rule } in { $file } has a text and a pattern. Use only one of them.
style-error-empty = Rule { $rule } in { $file } has an empty text or pattern.
style-error-pattern = The pattern of rule { $rule } in { $file } is not valid: { $problem }.
colors-cmyk = CMYK, gray, and spot colors
colors-gray = gray colors

export-outside = The profile { $profile } writes { $path }. This path is outside the project folder.
export-failed = Presswork cannot export the profile { $profile }. { $error }
export-write-failed = Presswork cannot write { $path }. { $error }

verify-no-folder = Presswork found no folder for the checkers of export files. Give a folder with --checkers.
verify-no-list = Presswork cannot read its list of checkers. { $error }
verify-download = The download of { $program } has { $size } MB.
verify-agrees = { $path } agrees with { $standards } ({ $program } { $version }).
verify-missing = The file does not say that it is { $standards }.
verify-fault = { $count ->
    [0] { $message } ({ $rule })
    [one] Page { $pages }: { $message } ({ $rule })
   *[other] Pages { $pages }: { $message } ({ $rule })
}
verify-failed = { $program } did not check { $path }. { $error }
verify-epub = EPUB 3

test-no-project = The folder { $folder } has no presswork.toml or typst.toml file.
test-none = The folder { $folder } has no Python tests. To add them, use --set-up.
test-no-folder = Presswork found no folder for Python and uv.
test-stopped = The tests stopped. { $error }

team-no-token = PRESSWORK_SERVER is set, but PRESSWORK_TOKEN is not. It must be an access token for the server.
team-no-server = PRESSWORK_TOKEN is set, but PRESSWORK_SERVER is not. It must be the address of the server.
team-address = PRESSWORK_SERVER is not a correct address. It must start with https:// or http://.

publish-no-server = Set PRESSWORK_SERVER to the address of the server and PRESSWORK_TOKEN to an access token.
publish-no-organization = You are not an administrator of an organization on this server.
publish-unknown-organization = You are not an administrator of { $names }.
publish-more-organizations = You are an administrator of { $names }. Select one with --organization.
publish-failed = Presswork cannot publish the package. { $error }
publish-done = { $organization } now has { $package }.

shop-data-missing = The data for shops needs { $details }. Complete the table [publication] of presswork.toml.
shop-data-gap-isbn = an ISBN
shop-data-gap-title = a title
shop-data-gap-publisher = the publisher
shop-data-gap-published = the date of publication
shop-data-no-pages = The document has no pages, so Presswork cannot write the data for shops.
