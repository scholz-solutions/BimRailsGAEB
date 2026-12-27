# Accessibility

Everyone should be able to use BimRailsGAEB and contribute to it, also with a screen
reader, only with a keyboard or without seeing colours. The library has no user interface.
What matters here is its output, its documentation and the example program.

## What you can expect

- **Library:** errors and notices are plain text, without colours or symbols that carry a
  meaning. Programs can also read the parts of a notice one by one. If you build a user
  interface with the library, its accessibility is up to you.
- **Documentation:** it consists of Markdown files with headings, lists and tables, and no
  images of text. You can read them on GitHub or in any editor.

We have not tested the documentation with assistive technology and do not claim to conform to
a standard such as WCAG.

## Known limitations

- **Diagrams:** the Mermaid diagrams in the documentation have no text alternative. The text
  around them explains the most important points, but not every line. Their source in the
  Markdown file is text. For the [diagram of the model](../docs/model/README.md), the
  [Python API](../bindings/python/python/bimrails_gaeb/_core.pyi) lists all types and fields.
- **Example program:** `just example` prints wide tables with frames, and pictures made of
  characters. Only the colour marks the lowest bid and costs above the budget, but the
  amounts are next to it. The environment variable `NO_COLOR=1` turns the colours off.
- **Language:** the documentation is in English and contains many German terms, which are not
  marked as German. The [glossary](../docs/gaeb-schema/README.md#glossary) explains them.

## Reporting a barrier

Please [open an issue](https://github.com/scholz-solutions/BimRailsGAEB/issues/new) and
describe what you wanted to do and what got in the way. It helps to know which browser,
editor or assistive technology you use, but you do not have to say so, and you never have to
explain why you need it. We treat a barrier as a bug.

## Contributing

- Describe in the text what a diagram shows, and do not let only a colour carry a meaning.
- Use headings in order, and links whose text says where they lead.
- Write errors and notices so that they can be understood without seeing the file.
