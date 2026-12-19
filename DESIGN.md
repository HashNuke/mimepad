---
name: MimePad
description: A private notebook for Markdown and editable drawings.
colors:
  bg: "#fff"
  rail: "#f7f8fa"
  ink: "#21232c"
  accent: "#6040cb"
  solid: "#6543da"
  select: "#eae5ff"
typography:
  title:
    fontFamily: '"Inter Variable", sans-serif'
    fontSize: "clamp(28px, 2.7vw, 39px)"
    fontWeight: 690
    lineHeight: 1.2
    letterSpacing: "-0.038em"
  body:
    fontFamily: '"Source Serif 4 Variable", serif'
    fontSize: "18px"
    lineHeight: 1.68
  control:
    fontFamily: '"Inter Variable", sans-serif'
    fontSize: "14px"
    lineHeight: 1.5
rounded:
  control: "7px"
  panel: "16px"
spacing:
  gap: "8px"
  panel: "26px"
components:
  primary:
    backgroundColor: "{colors.solid}"
    rounded: "{rounded.control}"
    padding: "0 10px"
  button:
    rounded: "{rounded.control}"
    typography: "{typography.control}"
  field:
    rounded: "{rounded.control}"
    backgroundColor: "{colors.rail}"
    padding: "10px 12px"
  folder:
    backgroundColor: "{colors.select}"
    textColor: "{colors.accent}"
  panel:
    backgroundColor: "{colors.bg}"
    rounded: "{rounded.panel}"
    padding: "{spacing.panel}"
---

# Design System: MimePad

## Overview


MimePad pairs writing with annotated figures. Compact folder names and titles help readers scan the notebook before settling into a spacious column of text.

This snapshot describes the Storybook views in `frontend/src`. Design approval is pending.

**Key Characteristics:**

- Cool gray navigation and lilac selection
- Serif paragraphs with sans-serif headings
- Editable figures alongside the text they explain

## Colors

The tokens describe the default light theme. The dark theme in [style.css](frontend/src/style.css) switches to charcoal surfaces, pale text and lavender accents while preserving each role.

### Primary

Violet marks focus and active navigation. Solid violet carries white button text in both themes. Lilac fills selected rows.

### Neutral

White paper sits beside a cool gray rail. Use dark ink for headings, softer charcoal for paragraphs and slate for metadata. Fine gray lines separate panes.

## Typography

**Reading and editing.** Use Source Serif 4 for paragraphs, Inter for navigation and headings, and monospace for Markdown source.

Group labels (12px) sit below controls in size. Section headings (22px) lead into generously spaced paragraphs. The page title scales with the viewport and wraps long words.

## Layout

On wide screens, the folder rail and index sit beside a flexible page. Center the article within 844px including its gutters. At 1120px and below, the rail and index share a slot. At 780px and below, show one pane and provide a way back.

## Elevation & Depth

**Overlays.** Keep reading panes flat. Use diffuse shadows for menus, dialogs and the sign-in panel.

## Shapes

Buttons and fields share small rounded corners. Larger panels use a wider curve and generous inset spacing.

## Components

- **Buttons** use a neutral hover fill for quiet actions and deeper violet for primary actions. Disabled controls dim to 52% opacity.
- **Forms** place labels above tinted fields. A violet outline marks keyboard focus.
- **Navigation** pairs the current folder’s lilac fill with heavier text and matching violet icons.
- **Figures** open into a drawing workspace that uses the available page width.

## Do's and Don'ts

- Do let long titles wrap on the reading page.
- Do respect reduced motion when showing progress.
- Don't rely on a change of hue alone to identify the current folder.
