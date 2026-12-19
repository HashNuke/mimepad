# MimePad

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

People who keep private Markdown notes with their AI assistants and want to browse, edit and sketch in the same self-hosted notebook.

## Product Purpose

Give people and MCP clients access to the same documents. Preserve Markdown source, keep drawings editable and let both kinds of documents share flat folders.

## Operating Context

The web app will ship inside the Rust binary. Browser accounts have separate libraries. The UI review uses fictional fixtures in Storybook. See [the notebook milestone](docs/milestones/notebook-and-canvases.md) for planned capabilities.

## Product Principles

- Preserve the user's original text and protect drafts when concurrent edits occur.
- Keep the notebook useful without external services.
- Review real presentational components in isolation before integrating them.

## Accessibility & Inclusion

Support keyboard operation, small screens, light and dark themes, reduced motion and announced status changes.
