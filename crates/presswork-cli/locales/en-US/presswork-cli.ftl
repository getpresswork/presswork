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
