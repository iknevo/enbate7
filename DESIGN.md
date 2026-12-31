---
name: Oolha
description: Dictation that stays out of the way, in ink, blue and paper
colors:
  ink: "#101318"
  navy: "#102471"
  cobalt: "#1D48A4"
  cobalt-on-ink: "#3F6CBE"
  sky: "#759ED8"
  paper: "#EEEFE8"
  pearl: "#E3DCCB"
typography:
  title:
    fontFamily: "Inter"
    fontSize: "26px"
    fontWeight: 580
    lineHeight: "32px"
    letterSpacing: "-0.35px"
  body:
    fontFamily: "Inter"
    fontSize: "13px"
    fontWeight: 440
    lineHeight: "20px"
    letterSpacing: "-0.04px"
rounded:
  sm: "4px"
  md: "6px"
  lg: "8px"
components:
  button-primary:
    backgroundColor: "{colors.cobalt}"
    textColor: "#FFFFFF"
    rounded: "{rounded.sm}"
---

# Design System: Oolha

## Overview

A dark blue gradient with film grain, light breaking in at its edges. The app
takes its colours from that picture and keeps the picture itself for three
places: the app icon, the first-run pages and the top of the site.

Layout, sizes and components are in `docs/design-system.md`. This file is about
the look.

## Colors

`src/rune_ui/theme.rs` holds the app's colours, and `:root` in
`site/index.html` the site's.

- **Ink**: the dark theme's panel, and the light theme's text.
- **Navy**: tints the borders and hovers of the light theme, and the gradient.
- **Cobalt**: primary buttons, and in the light theme switches and links. On ink
  it is a step brighter (cobalt-on-ink), or a switch would not stand out.
- **Sky**: links, the selected page's icon and focus rings in the dark theme,
  and the dictation indicator while the person speaks.
- **Paper**: the light theme's sidebar, and the dark theme's text.
- **Pearl**: highlights on the site.

The dictation indicator follows the system's theme. On ink its traces are sky
while the person speaks and cobalt-on-ink while Oolha writes; on the light
panel, cobalt and then a lighter blue. Around the notch it is always dark.

Red, green and amber are only for errors, success and warnings.

**The Gradient Rule.** The gradient never goes behind settings. Where it is used,
words sit where it is plain, and its brightest pixel behind them still gives
4.5:1.

## Typography

Inter for everything. Arabic falls back to the system's Arabic typeface.

## Elevation & Depth

Panels differ by shade, with hairline borders. Shadows are for controls and
overlays, never for groups of settings.

## Do's and Don'ts

- **Do** change a colour in `theme.rs`, then run its contrast tests.
- **Do** draw icons and gradients in `app/oolha/draw.swift`, which writes every
  file that uses them.
- **Don't** write a colour in a view.
- **Don't** put more than one primary button on a screen.
