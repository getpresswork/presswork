# Book index

A book index lists the important terms of a book with their pages. You mark the terms in the text, and Typst makes the index with the correct page numbers.

![The Book index tool window with its terms and their pages](../images/book-index.png)

## Mark a term

1. Open a project and a Typst file.
2. Select the words, or put the cursor in a word.
3. Push Alt+Shift+X (Cmd+Shift+X on macOS).

Presswork puts a mark after the words, for example `paper#index("paper")`. The mark does not show on the page. If you mark words in a heading, the mark goes below the heading, so that the table of contents does not repeat it.

At the first mark, Presswork makes the file `index.typ` next to the main file of the project. It also adds an `#import` line for the function `index` at the top of each file with marks. The project then compiles with the Typst command-line tool too.

## See the terms

Push Alt+5, or click **Book index** at the left edge of the window. The tool window shows each term with its pages.

- Click a term to go to its mark. Click it again to go to its next mark.
- Click the pencil next to a selected term to change its name. Presswork changes all marks of the term in all files. If a different term already has the new name, the two terms become one term.

## Show the index in the document

In the tool window, click **Put the index at the end of the document**. Presswork adds `#print-index()` and its `#import` line to the main file. The index has two columns. For three or more pages in sequence it shows a range, for example 12–15.

You can move this line to a different place, or change it:

```typst
#print-index(title: [Subject index], columns: 3)
```

## Subentries and references

Change the mark in the source to make a subentry or a reference to a different term:

```typst
#index("paper", "grain")
#index("stock", see: "paper")
```

The first line puts "grain" below "paper". The second line shows "stock, *see* paper" without a page number.

To change the look of the index, change the file `index.typ`. Presswork makes the file only one time and does not change it later.
