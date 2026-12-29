// The highlighter of mdBook does not know Typst. This file adds the parts that the
// examples of the guide use, and colors the examples.
(() => {
  const string = { className: "string", begin: '"', end: '"', contains: [{ begin: /\\./ }] };
  const number = {
    className: "number",
    begin: /\b\d+(\.\d+)?(pt|mm|cm|in|em|fr|deg|rad)?\b|\b\d+(\.\d+)?%/,
  };
  const comment = [hljs.C_LINE_COMMENT_MODE, hljs.C_BLOCK_COMMENT_MODE];
  const words = "let|set|show|import|include|context|if|else|for|while|in|return|not|and|or|as";

  hljs.registerLanguage("typst", () => ({
    name: "Typst",
    contains: [
      ...comment,
      string,
      number,
      { className: "keyword", begin: new RegExp(`#(${words})\\b`) },
      { className: "literal", begin: /\b(true|false|none|auto)\b/ },
      { className: "title", begin: /#?[A-Za-z][\w-]*(?=[(\[])/ },
      { className: "variable", begin: /#[A-Za-z][\w-]*(\.[A-Za-z][\w-]*)*/ },
      { className: "keyword", begin: new RegExp(`(?<=[{=(] ?|^ +)(${words})\\b|(?<=\\} )else\\b`) },
      { className: "symbol", begin: /<[\w:.-]+>|@[\w:-]+/ },
      { className: "section", begin: /^=+ .*$/m },
    ],
  }));

  document.querySelectorAll("code.language-typst").forEach((block) => {
    hljs.highlightBlock(block);
  });
})();
