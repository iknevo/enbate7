---
name: Enbate7
description: A quiet app in the colours of a living room at night, and a site that is a film set in it
colors:
  ink: "#0E1C19"
  wall: "#14504B"
  wall-deep: "#0D3834"
  cream: "#F3EAD0"
  lamplight: "#F2B445"
  subtitle: "#FFE65A"
  paper: "#FCF9F0"
  film-black: "#0B0908"
  film-ink: "#15100A"
  film-soft: "#D9CDAE"
  wine: "#5E1621"
  night: "#14224A"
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
  film-title:
    fontFamily: "Aref Ruqaa"
    fontSize: "74px"
    fontWeight: 700
    lineHeight: 1.12
  film-subtitle:
    fontFamily: "Encode Sans Semi Condensed"
    fontSize: "74px"
    fontWeight: 700
    lineHeight: 1.14
  film-speech:
    fontFamily: "IBM Plex Sans Arabic"
    fontSize: "46px"
    fontWeight: 700
    lineHeight: 1.55
  film-body:
    fontFamily: "Encode Sans Semi Condensed"
    fontSize: "19px"
    fontWeight: 500
    lineHeight: 1.5
rounded:
  sm: "4px"
  md: "6px"
  lg: "8px"
components:
  button-primary:
    backgroundColor: "{colors.lamplight}"
    textColor: "{colors.ink}"
    rounded: "{rounded.sm}"
---

# Design System: Enbate7

## Overview

One room, seen two ways. **The site and the icon** are an old Egyptian film: a cat
in his living room at night, in pixel art. **The app** is the same room with
nobody in it: its colours and its lamp, but no pixels, no cat and no film
lettering, because settings are for reading. Only the first-run pages show the
light itself, as a grainy gradient.

Layout, sizes and components are in `docs/design-system.md`. This file is about
the look.

## Colors

`src/rune_ui/theme.rs` holds the app's colours.

- **Ink**: a green so dark it is nearly black. The dark theme's panel, and the
  light theme's text.
- **Lamplight**: in the dark theme, whatever is on or can be pressed: switches,
  links, primary buttons and the selected page's icon. What lies on it is ink.
- **Wall**: the same in the light theme, where lamplight is too pale. What lies on
  it is white.
- **Cream**: the dark theme's text. **Paper** is the light theme's panel, with a
  deeper cream beside it.
- **Subtitle yellow**: English being typed, and in the dark theme the focus ring.

The dictation indicator follows the system's theme, and its colours are the
site's: cream while the person speaks, as his Arabic is, and subtitle yellow while
Enbate7 writes. On the light panel they are wall green and then a brown amber.
Around the notch it is always dark.

Red, bright green and orange are only for errors, success and warnings. Orange,
not amber, so that a warning never looks like a switch that is on.

**The Gradient Rule.** The gradient never goes behind settings. Where it is used,
words sit where it is plain, and its brightest pixel behind them still gives
4.5:1.

## Typography

Inter for everything in the app. Arabic falls back to the system's Arabic
typeface, or on Linux, which may not have one, to IBM Plex Sans Arabic, which
comes with the app.

## The Film

The site (`:root` in `site/index.html` holds its colours) is one film. He talks
in his sleep, in Arabic, and English appears underneath, which is what the app does.

- **Subtitle yellow** is only for English that has been typed and for the action.
- **Wall green, wine, night and lamplight** are the set. Each part of the page is
  one of them from edge to edge, with no cards.
- **Film black** is the bars over and under the picture, and the end; **cream** is the
  text on all of them but lamplight, which takes film ink.
- **Aref Ruqaa** letters the titles, the name انبطح and النهاية. **IBM Plex Sans
  Arabic** sets the Arabic he says, so it reads quickly. **Encode Sans Semi
  Condensed** sets subtitles, text and the English words he mixes in.
- **Pixel art** draws him and his world. In one scene every pixel is the same size
  and a whole number of the screen's. Light is dithered between flat colours,
  never a smooth gradient. Buttons and keys have notched corners to match; the
  letters stay smooth.
- He is always lying on his front, asleep: an orange tabby cat's head on a
  man's body in striped pyjamas and slippers. He never has a person's face. The
  stripes follow his back, and his hands and feet are orange.
- Motion is his: his leg swings, he lets out z's, his mouth moves and his hand goes
  down while the key is held, and the subtitle types itself. Reduce Motion stops all
  of it.

The icon is the same scene, 64 pixels square (`app/enbate7/icon.png`). At 48
pixels and under it is only his head (`icon-small.png`), and in the menu bar the
one-colour head in 16.

## Elevation & Depth

Panels differ by shade, with hairline borders. Shadows are for controls and
overlays, never for groups of settings.

## Do's and Don'ts

- **Do** change a colour in `theme.rs`, then run its contrast tests.
- **Do** edit the icon as a picture, then run `app/enbate7/draw.swift`, which
  writes every file that uses it.
- **Don't** bring the pixel art or the film's lettering into the app's window, or
  the gradient to the site.
- **Don't** write a colour in a view.
- **Don't** put more than one primary button on a screen.
